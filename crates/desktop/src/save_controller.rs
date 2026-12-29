// Source: core/src/mindustry/game/Saves.java
// Source: core/src/mindustry/ui/dialogs/LoadDialog.java
// Source: core/src/mindustry/ui/dialogs/SaveDialog.java
// Source: core/src/mindustry/ui/dialogs/PausedDialog.java (runExitSave)
// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: core/src/mindustry/core/UI.java (loadAnd)
// Source: core/src/mindustry/core/World.java (loadMap)
// Source: core/src/mindustry/core/Control.java (playMap, dispose)
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
//! Application-thread save commands. SaveRuntime alone borrows the canonical Logic.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::native_file_dialog::NativeFileDialog;
#[cfg(any(target_os = "android", target_os = "ios"))]
use crate::platform::PlatformRequest;
use crate::{
    asset_runtime::NativeAssetRuntime, campaign_context::DesktopCampaignHooks,
    ui_actions::NativeUiFileRequest,
};
use mindustry::{
    arc::math::Vec2,
    core::State,
    game::{
        Gamemode, Rules, SaveExportRequest, Saves, Team,
        saves::{SaveBackend, SaveFrame, SavePreviewBackend},
    },
    io::{
        SaveOptions, save_io,
        save_runtime::{SaveClient, SaveRuntime, SaveRuntimeHooks},
    },
    modding::data_manager::DataAssetRuntime,
    type_::Planet,
    ui::{
        dialogs::{
            file_chooser_dialog::FileChooserDialog,
            load_dialog::{SaveDialogCommand, SaveDialogKind},
        },
        file_chooser::{FileChooser, FileChooserRequest},
    },
};

type DesktopSaveRuntime<'a, 'hooks> = SaveRuntime<'a, DesktopCampaignHooks<'hooks>>;
use std::{
    collections::{HashMap, VecDeque},
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

enum NativeFilePurpose {
    Save {
        kind: SaveDialogKind,
        command: SaveDialogCommand,
    },
    Ui(NativeUiFileRequest),
    Canvas(crate::native_building_config::CanvasFileRequest),
}

#[derive(Default)]
pub(super) struct NativeFileQueue {
    requests: VecDeque<(FileChooserRequest, NativeFilePurpose)>,
    active: Option<(FileChooserRequest, NativeFilePurpose)>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    worker: Option<NativeFileDialog>,
    #[cfg(target_os = "android")]
    legacy: bool,
}

struct NativeSavePreviews<'a> {
    renderer: &'a mut crate::renderer::Renderer,
}

impl SavePreviewBackend for NativeSavePreviews<'_> {
    type Texture = mindustry::graphics::draw::TextureRegion;
    fn loaded(&self, asset_path: &Path) -> bool {
        self.renderer.save_preview_loaded(asset_path)
    }
    fn unload(&mut self, asset_path: &Path) {
        self.renderer.unload_save_preview(asset_path);
    }
    fn save_preview(&mut self, png_path: &Path) -> io::Result<()> {
        let pixmap = self
            .renderer
            .minimap_pixmap()
            .ok_or_else(|| io::Error::other("Minimap pixmap is not initialized"))?;
        image::save_buffer_with_format(
            png_path,
            &pixmap.pixels,
            pixmap.width,
            pixmap.height,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .map_err(io::Error::other)
    }
    fn load_preview(&mut self, asset_path: &Path) {
        if let Err(error) = self.renderer.load_save_preview(asset_path) {
            crate::native_log::error!("{}: {error}", asset_path.display());
        }
    }
    fn texture(&self, asset_path: &Path) -> Option<&Self::Texture> {
        self.renderer.save_preview_region(asset_path)
    }
}

impl super::Application {
    pub(super) fn with_save_runtime<R>(
        &mut self,
        action: impl FnOnce(&mut DesktopSaveRuntime<'_, '_>) -> io::Result<R>,
    ) -> io::Result<R> {
        // LogicFilter.apply also updates the client globals outside game ticks.
        self.sample_logic_control();
        let mods = self.mods.mod_strings();
        let directory = self.ui.settings.settings.get_data_directory().join("maps");
        let sector_preset_name = self
            .logic
            .state
            .rules
            .sector
            .and_then(|key| self.planets.all[key.planet as usize].sectors[key.id as usize].preset)
            .map(|id| self.sector_presets.all[id as usize].name.clone());
        let linear = self.ui.settings.settings.get_bool("linear");
        let effect_viewport = self.native.as_ref().map(|native| {
            let size = native.window.inner_size();
            self.camera.view(size.width, size.height)
        });
        let mut camera_position = Vec2::new(self.camera.x, self.camera.y);
        let result = {
            let (mut native_assets, script_bundle) = match self.native.as_mut() {
                Some(native) => (Some(NativeAssetRuntime {
                    owner: self.logic.state.data.clone(),
                    renderer: &mut native.renderer,
                    audio: self.audio.as_mut(),
                    bundle: &mut self.ui.bundle,
                    state: &mut self.native_assets,
                    linear,
                }), None),
                None => (None, Some(&self.ui.bundle)),
            };
            let mut hooks = DesktopCampaignHooks {
                script_runtime: self.scripts.as_mut(),
                script_bundle,
                planets: &mut self.planets,
                presets: &mut self.sector_presets,
                tech_tree: &self.tech_tree,
                settings: &mut self.ui.settings.settings,
                universe: &mut self.universe,
                planet_renderer: &mut self.planet_renderer,
                landing_buildings: &mut self.landing_buildings,
                events: &mut self.campaign_events,
                saves: &mut self.saves,
                net: &mut self.net,
                net_server: &mut self.net_server,
                net_client: &mut self.net_client,
                player_units: &mut self.player_units,
                runtime_events: &self.simulation_events,
                service: self.service.as_mut(),
                achievement: mindustry::service::AchievementContext {
                    console_shown: self.ui.menu.console_shown(),
                    username: &self.os_username,
                },
                blocks: &mut self.blocks,
                fog_renderer: &mut self.fog_renderer,
                local_player_id: self.local_player_id,
                command_selection: self.desktop_input.handler.command_units.clone(),
                mobile_input: self.mobile_input.as_mut(),
                app_tasks: &self.native_app_tasks,
                effect_viewport,
                world_ui: mindustry::ui::WorldUiReset {
                    announcements: self.ui.announcements.clone(),
                    labels: &mut self.ui.labels,
                    config: &mut self.ui.config,
                    inventory: &mut self.ui.inventory,
                    placement: &mut self.ui.placement,
                    research_dialog: &mut self.ui.research_dialog,
                    planet_dialog: &mut self.ui.planet_dialog,
                    restart: &mut self.ui.restart,
                    hud: &mut self.ui.hud,
                },
            };
            let mut runtime = SaveRuntime {
                logic: &mut self.logic,
                registry: &mut self.content,
                waves: &mut self.waves,
                asset_runtime: native_assets
                    .as_mut()
                    .map(|assets| assets as &mut dyn DataAssetRuntime),
                asset_cache: &mut self.asset_cache,
                maps: &self.ui.custom.list.maps,
                custom_map_directory: &directory,
                client: Some(SaveClient {
                    player_id: self.local_player_id,
                    camera_position: &mut camera_position,
                    input: &mut self.desktop_input.handler,
                }),
                hooks: &mut hooks,
                custom_chunks: &mut self.custom_chunks,
                entity_mapping: &self.entity_mapping,
                build: self.version.build,
                mods: &mods,
                sector_preset_name: sector_preset_name.as_deref(),
                context_sector: None,
                is_map: false,
                finish_map_load: true,
            };
            action(&mut runtime)
        };
        self.camera.x = camera_position.x;
        self.camera.y = camera_position.y;
        result
    }

    pub(super) fn handle_save_command(
        &mut self,
        kind: SaveDialogKind,
        command: SaveDialogCommand,
    ) -> io::Result<()> {
        if let Some(ticks) = command.delay_ticks() {
            self.ui.begin_save_command(kind, &command);
            self.run_native_after(ticks, move |app| app.process_save_command(kind, command));
            return Ok(());
        }
        self.process_save_command(kind, command)
    }

    /// Shared by the load dialog and a save imported through desktop file drop.
    pub(super) fn run_load_save(&mut self, id: i32) -> io::Result<()> {
        let missing = self.saves.slot(id).missing_mods(&self.mods.mod_strings());
        let command = SaveDialogCommand::Load(id);
        if missing.is_empty() {
            self.handle_save_command(SaveDialogKind::Load, command)?;
        } else {
            self.ui.menus.confirm(
                "@warning",
                self.ui.bundle.format("mod.missing", &[&missing.join("\n")]),
                mindustry::ui::menus::MenuCommand::SaveDialog(SaveDialogKind::Load, command),
            );
        }
        Ok(())
    }

    fn process_save_command(
        &mut self,
        kind: SaveDialogKind,
        command: SaveDialogCommand,
    ) -> io::Result<()> {
        // Both source dialogs hide before entering the save/load try block.
        self.ui.save_command_started(kind, &command);
        if matches!(command, SaveDialogCommand::Load(_)) {
            self.ui.paused_dialog.shown = false;
            self.ui.paused = false;
        }
        let result = self.execute_save_command(kind, &command);
        match result {
            Ok(deferred) => {
                if !deferred {
                    self.ui.save_command_completed(kind, &command);
                }
            }
            Err(error) => {
                // New-slot loadAnd has no SaveDialog.save catch. Its task error
                // escapes before loadAnd hides the loading fragment.
                if matches!(command, SaveDialogCommand::Add(_)) {
                    return Err(error);
                }
                crate::native_log::error!("{error}");
                match command {
                    SaveDialogCommand::Load(_) => {
                        self.reset_saved_game()?;
                        self.ui.show_error_message("@save.corrupted");
                    }
                    SaveDialogCommand::Save(_) => {
                        let message = format!("[accent]{}", self.ui.bundle.resolve("@savefail"));
                        self.ui.show_exception(&message, &error);
                    }
                    _ => self.ui.show_error_message(error.to_string()),
                }
                self.ui.save_command_failed(kind);
            }
        }
        Ok(())
    }

    fn execute_save_command(
        &mut self,
        kind: SaveDialogKind,
        command: &SaveDialogCommand,
    ) -> io::Result<bool> {
        match command {
            SaveDialogCommand::CautiousLoad(id) => {
                self.run_load_save(*id)?;
                return Ok(true);
            }
            SaveDialogCommand::Load(id) => self.load_saved_game(*id)?,
            SaveDialogCommand::Save(id) => self.save_game_slot(*id)?,
            SaveDialogCommand::Add(name) => {
                self.add_game_save(name.clone())?;
                // SaveDialog.addSetup defers the list rebuild for two app drains.
                self.post_native(|app| {
                    app.post_native(|app| {
                        app.ui.save_dialog.setup();
                        Ok(())
                    });
                    Ok(())
                });
            }
            SaveDialogCommand::Delete(id) => self.delete_game_save(*id)?,
            SaveDialogCommand::Rename(id, name) => {
                self.saves.slot(*id).set_name(name.clone(), &mut self.ui.settings.settings);
            }
            SaveDialogCommand::Import => {
                let request = FileChooser::open(["msav"])
                    .submit_multi(&self.ui.bundle)
                    .map_err(io::Error::other)?;
                self.queue_native_file(
                    request,
                    NativeFilePurpose::Save {
                        kind,
                        command: command.clone(),
                    },
                )?;
                return Ok(true);
            }
            SaveDialogCommand::Export(id) => {
                let request = FileChooser::export_request(
                    self.saves.slot(*id).name(&self.ui.settings.settings),
                    "msav",
                    &self.ui.bundle,
                )
                .map_err(io::Error::other)?;
                self.queue_native_file(
                    request,
                    NativeFilePurpose::Save {
                        kind,
                        command: command.clone(),
                    },
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn add_game_save(&mut self, name: String) -> io::Result<i32> {
        // addSave allocates/names the slot before writing. A write exception leaves
        // that slot in the store; its commit phase publishes current/meta on success.
        let id = self
            .saves
            .prepare_add_save(name, &mut self.ui.settings.settings);
        self.save_game_slot(id)?;
        Ok(id)
    }

    pub(super) fn save_game_slot(&mut self, id: i32) -> io::Result<()> {
        let request = self.saves.prepare_slot_save(id);
        let meta =
            self.with_save_runtime(|runtime| runtime.save(&request.file, &SaveOptions::default()))?;
        self.saves
            .commit_slot_saved(request, meta, self.logic.state.is_game());
        Ok(())
    }

    pub(super) fn save_current_game(&mut self) -> io::Result<()> {
        if let Some(sector) = self.logic.state.rules.sector {
            let id = self.saves.prepare_sector_save(
                &mut self.planets.all[sector.planet as usize].sectors[sector.id as usize],
                &mut self.ui.settings.settings,
                &self.content,
            );
            self.save_game_slot(id)?;
            self.saves
                .commit_sector_save(id, &mut self.ui.settings.settings);
        } else if let Some(id) = self.saves.get_current().map(|slot| slot.id) {
            self.save_game_slot(id)?;
        }
        Ok(())
    }

    /// Control.dispose writes the file directly, without SaveSlot.save bookkeeping.
    pub(super) fn save_on_dispose(&mut self) {
        let Some(slot) = self.saves.get_current() else {
            return;
        };
        if !slot.is_autosave(&self.ui.settings.settings)
            || self.net.client()
            || self.logic.state.is_menu()
            || self.logic.state.game_over
        {
            return;
        }
        let file = slot.file.clone();
        let result = self
            .with_save_runtime(|runtime| runtime.save_file(&file, &SaveOptions::default()))
            .and_then(|()| self.ui.settings.settings.force_save());
        match result {
            Ok(()) => crate::native_log::info!("Saved on exit."),
            Err(error) => crate::native_log::error!("{error}"),
        }
    }

    pub(super) fn load_saved_game(&mut self, id: i32) -> io::Result<()> {
        self.net.close_server()?;
        self.net_client.disconnect_no_reset(&mut self.net)?;
        self.logic.network_client = self.net.client();
        self.logic.units.network_client = self.net.client();
        let request = self.saves.prepare_slot_load(id);
        let meta = self.with_save_runtime(|runtime| runtime.load(&request.file))?;
        self.saves.commit_slot_loaded(request.id, meta);
        self.logic.state.rules.editor = false;
        self.logic.state.rules.sector = None;
        self.with_simulation(|logic, services| logic.set_state(State::Playing, services))?;
        self.map_render_dirty = true;
        self.refresh_minimap()
            .map_err(|error| io::Error::other(error.to_string()))?;
        let missing = self
            .logic
            .state
            .data
            .borrow()
            .get_missing_assets(&self.asset_cache)
            .into_iter()
            .map(|asset| {
                let base = asset.base();
                format!("[accent]{}: [lightgray]{}", base.asset_type.name(), base.path)
            })
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            self.ui.error_message.show_missing_assets(missing);
        }
        Ok(())
    }

    pub(super) fn reset_saved_game(&mut self) -> io::Result<()> {
        self.with_save_runtime(|runtime| runtime.reset_game())?;
        self.map_render_dirty = true;
        Ok(())
    }

    /// PausedDialog.runExitSave, shared by pause-menu and campaign-complete UI.
    pub(super) fn run_exit_save(&mut self, save: bool) -> io::Result<()> {
        let was_client = self.net.client();
        if was_client {
            self.net_client.disconnect_quietly(&mut self.net)?;
            self.logic.network_client = self.net.client();
            self.logic.units.network_client = self.net.client();
        }
        if self.logic.state.is_editor() && !was_client {
            self.with_editor_simulation(|editor, logic, services| {
                let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                editor.resume_editing(&mut logic.world, &mut access, &mut frame)
            })?;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            self.editor_presence_shown();
            return Ok(());
        }
        if self
            .resume_editor_playtest()
            .map_err(|error| io::Error::other(error.to_string()))?
        {
            return Ok(());
        }
        let autosave = self
            .saves
            .get_current()
            .is_some_and(|slot| slot.is_autosave(&self.ui.settings.settings));
        if !autosave
            || was_client
            || self.logic.state.game_over
            || self.ui.paused_dialog.disable_save
        {
            return self.reset_saved_game();
        }
        if save {
            self.load_and("@saving", |app| {
                let result = app
                    .saves
                    .get_current()
                    .map(|slot| slot.id)
                    .ok_or_else(|| io::Error::other("Current save is null in runExitSave task"))
                    .and_then(|id| app.save_game_slot(id));
                if let Err(error) = result {
                    crate::native_log::error!("{error}");
                    let message = format!("[accent]{}", app.ui.bundle.resolve("@savefail"));
                    app.ui.show_exception(&message, &error);
                }
                app.reset_saved_game()
            });
        }
        Ok(())
    }

    /// Control.playMap's load/rule phase. PlayEvent, view changes and auto-save
    /// follow this method in the desktop control flow, including invalid maps.
    pub(super) fn load_custom_map(
        &mut self,
        path: &Path,
        mode: Gamemode,
        edited_rules: Option<Rules>,
        playtest: Option<mindustry::maps::Map>,
    ) -> io::Result<()> {
        let selected = playtest.as_ref()
            .or_else(|| self.ui.custom.play.last_map.as_ref().filter(|map| map.file == path))
            .or_else(|| self.ui.custom.list.maps.iter().find(|map| map.file == path));
        let map = match selected {
            Some(map) => map.clone(),
            None => mindustry::io::map_io::read_map_info(path, &mut self.logic.world, &self.content)?,
        };
        let mut rules = match edited_rules {
            Some(rules) => rules,
            None => map
                .apply_rules(mode, &self.content, &mut self.waves, &mut self.logic.state.rules.teams)
                .map_err(io::Error::other)?,
        };
        // Control.playMap resets before World.loadMap; SaveIO's stream overload
        // performs a second reset inside World's exception boundary.
        self.with_save_runtime(|runtime| runtime.reset_game())?;
        if let Some(loader) = self.logic.world.map_loader(&map) {
            self.with_save_runtime(|runtime| loader(runtime))?;
        } else {
            let result = self.with_save_runtime(|runtime| {
                runtime.is_map = true;
                runtime.load_with_filter(&map, &mut |map, logic, registry, hooks, resources| {
                    hooks.with_runtime_services(logic, registry, resources, &mut |logic, services| {
                        let default_team = logic.state.rules.default_team;
                        let wave_team = logic.state.rules.wave_team;
                        let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                            state: &mut logic.state,
                            paths: &mut logic.pathfinder,
                            fog: &mut logic.fog,
                            players: &mut logic.players,
                            effects: &mut logic.effects,
                            spawner: &mut logic.spawner,
                            unit_physics: &mut logic.physics,
                            services,
                        };
                        map.apply_filters(
                            &mut logic.world,
                            &mut logic.combat,
                            &mut mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                            &mut frame,
                            registry,
                            default_team,
                            wave_team,
                            |filter, world, combat, access, frame| {
                                mindustry::world::blocks::logic::runtime::LogicRuntime::run_map_filter(
                                    filter,
                                    world,
                                    &mut *access.world,
                                    combat,
                                    mindustry::core::logic::ScriptFrame {
                                        weather: &mut logic.weather,
                                        time: &logic.time,
                                        events: &mut logic.events,
                                        mouse_world: logic.script_mouse_world,
                                    },
                                    frame,
                                    1.0,
                                )
                                .map(|_| ())
                                .map_err(|error| error.to_string())
                            },
                        )
                        .map_err(io::Error::other)
                    })
                })?;
                Ok(())
            });
            match result {
                Ok(()) => {
                    self.logic.state.map = map;
                    self.logic.world.set_invalid_map(false);
                    let message =
                        if !rules.pvp && self.logic.state.teams.cores(rules.default_team).is_empty() {
                            let team = Team::get(i32::from(rules.default_team));
                            Some(self.ui.bundle.format(
                                "map.nospawn",
                                &[&team.colored_name(team.localized(&self.ui.bundle))],
                            ))
                        } else if rules.pvp {
                            let active = self
                                .logic
                                .state
                                .teams
                                .get_active(&self.logic.state.rules)
                                .to_vec();
                            (active
                                .into_iter()
                                .filter(|team| !self.logic.state.teams.cores(*team).is_empty())
                                .count()
                                < 2)
                            .then(|| "@map.nospawn.pvp".to_owned())
                        } else if rules.attack_mode
                            && self.logic.state.teams.cores(self.logic.state.rules.wave_team).is_empty()
                        {
                            let team = Team::get(i32::from(rules.wave_team));
                            Some(self.ui.bundle.format(
                                "map.nospawn.attack",
                                &[&team.colored_name(team.localized(&self.ui.bundle))],
                            ))
                        } else {
                            None
                        };
                    if let Some(message) = message {
                        self.logic.world.set_invalid_map(true);
                        self.ui.show_error_message(message);
                    }
                }
                Err(error) => {
                    crate::native_log::error!("{error}");
                    self.ui.show_error_message("@map.invalid");
                    self.logic.world.set_invalid_map(true);
                    self.logic.world.set_generating(false);
                }
            }
            if self.logic.world.is_invalid_map() {
                self.logic.world.app_tasks.post(
                    mindustry::entities::application_tasks::ApplicationTask::SetState(State::Menu),
                );
            }
        }
        let old_rules = std::mem::replace(&mut self.logic.state.rules, Rules::default());
        rules.retain_content_fields(old_rules, |content| {
            self.logic.state.data.borrow().is_patched(content)
        });
        self.logic.state.rules = rules;
        if let Some(map) = playtest {
            self.logic.state.playtesting_map = Some(map);
            self.logic.state.rules.playtesting = true;
        }
        self.logic.state.rules.sector = None;
        self.logic.state.rules.editor = false;
        self.logic.world.default_team = self.logic.state.rules.default_team;
        self.with_save_runtime(|runtime| runtime.fire_rules_load(false))
    }

    /// Saves.update: playtime first, then autosave using scalar settings snapshots.
    /// No Settings/World/Logic owner is copied to get around the backend borrow.
    pub(super) fn update_save_controller(&mut self, delta_ticks: f32) -> io::Result<()> {
        self.poll_native_files()?;
        self.ui.update_saves(self.logic.state.is_menu());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let frame = SaveFrame::from(&self.logic.state);
        let change = self.saves.update_playtime(now, frame, self.ui.has_dialog());
        if frame.is_campaign {
            let planet = self.logic.state.rules.sector.unwrap().planet;
            let stats_owner = self.planets.all[planet as usize]
                .stat_parent
                .unwrap_or(planet);
            let stats = &mut self.planets.all[stats_owner as usize].campaign_stats;
            stats.playtime = stats.playtime.wrapping_add(change);
        }
        let autosave = self
            .saves
            .get_current()
            .is_some_and(|slot| slot.is_autosave(&self.ui.settings.settings));
        let interval = self.ui.settings.settings.get_int("saveinterval");
        let disable = self.ui.paused_dialog.disable_save;
        if let Some(request) =
            self.saves
                .begin_autosave(delta_ticks, frame, autosave, interval, disable)
        {
            let result = self
                .with_save_runtime(|runtime| runtime.save(&request.file, &SaveOptions::default()));
            if let Some(error) = self.saves.finish_autosave(
                request,
                result,
                self.logic.state.is_game(),
                &self.logic.world.app_tasks,
            ) {
                crate::native_log::error!("{error}");
            }
        }
        // Preview tasks log their exception independently of the completed save.
        if let Err(error) = self.flush_save_previews() {
            crate::native_log::error!("{error}");
        }
        Ok(())
    }

    fn with_save_previews<R>(
        &mut self,
        action: impl FnOnce(&mut Saves, &mut NativeSavePreviews<'_>) -> io::Result<R>,
    ) -> io::Result<R> {
        let mut previews = NativeSavePreviews {
            renderer: &mut self.native.as_mut().unwrap().renderer,
        };
        action(&mut self.saves, &mut previews)
    }

    pub(super) fn flush_save_previews(&mut self) -> io::Result<()> {
        self.with_save_previews(|saves, previews| saves.flush_previews(previews))
    }

    pub(super) fn save_preview_regions(
        &mut self,
    ) -> io::Result<HashMap<i32, mindustry::graphics::draw::TextureRegion>> {
        self.with_save_previews(|saves, previews| {
            let directory = saves.preview_directory.clone();
            let ids = saves
                .get_save_slots()
                .iter()
                .filter(|slot| !slot.is_hidden())
                .map(|slot| slot.id)
                .collect::<Vec<_>>();
            let mut regions = HashMap::new();
            for id in ids {
                if let Some(region) = saves.slot_mut(id).preview_texture(&directory, previews) {
                    regions.insert(id, region.clone());
                }
            }
            Ok(regions)
        })
    }

    pub(super) fn queue_native_ui_file(
        &mut self,
        request: FileChooserRequest,
        purpose: NativeUiFileRequest,
    ) -> io::Result<()> {
        self.queue_native_file(request, NativeFilePurpose::Ui(purpose))
    }

    pub(super) fn queue_native_canvas_file(
        &mut self,
        request: FileChooserRequest,
        purpose: crate::native_building_config::CanvasFileRequest,
    ) -> io::Result<()> {
        self.queue_native_file(request, NativeFilePurpose::Canvas(purpose))
    }

    fn queue_native_file(
        &mut self,
        request: FileChooserRequest,
        purpose: NativeFilePurpose,
    ) -> io::Result<()> {
        self.native_files.requests.push_back((request, purpose));
        self.start_next_native_file()
    }

    fn start_next_native_file(&mut self) -> io::Result<()> {
        if self.native_files.active.is_some() {
            return Ok(());
        }
        let Some((request, purpose)) = self.native_files.requests.pop_front() else {
            return Ok(());
        };
        self.native_files.active = Some((request.clone(), purpose));

        #[cfg(target_os = "ios")]
        if let Some(name) = &request.export_name {
            let path = FileChooser::ios_export_path(
                &self.ui.settings.settings.get_data_directory(),
                name,
                &request.extensions[0],
            );
            return self.platform_file_result(Ok(vec![path]));
        }
        #[cfg(target_os = "android")]
        {
            self.native_files.legacy = false;
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.platform.request(PlatformRequest::Choose(request));

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let home = std::env::home_dir().expect("Desktop user home directory");
            let last = FileChooserDialog::last_directory(&self.ui.settings.settings, &home);
            match NativeFileDialog::launch(request.clone(), last) {
                Ok(worker) => self.native_files.worker = Some(worker),
                Err(error) => {
                    crate::native_log::error!("Failed to execute native file chooser: {error}");
                    self.show_legacy_file_chooser(&request, home)?;
                }
            }
        }
        Ok(())
    }

    /// Android's pre-SAF launcher calls this after permission is granted.
    /// DesktopLauncher uses the same dialog if the native chooser failed to run.
    pub fn show_legacy_file_chooser(
        &mut self,
        request: &FileChooserRequest,
        home: PathBuf,
    ) -> io::Result<()> {
        #[cfg(target_os = "android")]
        {
            self.native_files.legacy = true;
        }
        self.ui.show_file_chooser(request.clone(), home);
        Ok(())
    }

    pub(super) fn poll_native_files(&mut self) -> io::Result<()> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if self.native_files.worker.as_ref().is_some_and(NativeFileDialog::is_finished) {
            let dialog = self.native_files.worker.take().unwrap();
            match dialog.finish() {
                Ok(Some(selection)) => {
                    FileChooserDialog::set_last_directory(
                        &mut self.ui.settings.settings,
                        &selection.last_directory,
                    );
                    self.platform_file_result(Ok(selection.files))?;
                }
                Ok(None) => self.platform_file_result(Ok(Vec::new()))?,
                Err(error) => {
                    crate::native_log::error!("Failed to execute native file chooser: {error:?}");
                    let request = self.native_files.active.as_ref().unwrap().0.clone();
                    let home = std::env::home_dir().expect("Desktop user home directory");
                    self.show_legacy_file_chooser(&request, home)?;
                }
            }
        }
        self.start_next_native_file()
    }

    /// A cancelled native picker has no files. No chooser is reopened on cancellation.
    pub fn platform_file_result(&mut self, result: io::Result<Vec<PathBuf>>) -> io::Result<()> {
        let files = match result {
            Ok(files) => files,
            Err(error) => {
                crate::native_log::error!("{error}");
                self.ui.show_exception("", &error);
                Vec::new()
            }
        };
        if files.is_empty() {
            let (_, purpose) = self.native_files.active.take().unwrap();
            match purpose {
                NativeFilePurpose::Ui(purpose) => self.native_ui_file_cancelled(purpose),
                NativeFilePurpose::Save { kind, .. } => self.ui.save_command_failed(kind),
                NativeFilePurpose::Canvas(_) => {}
            }
            return self.start_next_native_file();
        }

        let (request, _) = self.native_files.active.as_ref().unwrap();
        let files = request.handle_choose_result(files);
        if request.export_name.is_some() {
            // Keep the request active until the scheduled writer has actually run.
            self.load_and("@loading", move |app| {
                app.complete_native_file(files);
                Ok(())
            });
            Ok(())
        } else {
            self.complete_native_file(files);
            self.start_next_native_file()
        }
    }

    fn complete_native_file(&mut self, files: Vec<PathBuf>) {
        let (request, purpose) = self.native_files.active.take().unwrap();
        #[cfg(target_os = "android")]
        let output = (!request.open && !self.native_files.legacy).then(|| files[0].clone());
        #[cfg(target_os = "ios")]
        let output = (!request.open).then(|| files[0].clone());
        let result = match purpose {
            NativeFilePurpose::Ui(purpose) => self.complete_native_ui_file(purpose, files),
            NativeFilePurpose::Save { kind, command } => self
                .complete_native_save_file(kind, command, files)
                .map_err(Box::<dyn std::error::Error>::from),
            NativeFilePurpose::Canvas(purpose) => self.complete_native_canvas_file(purpose, files),
        };
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if let Some(path) = output {
            self.platform.request(PlatformRequest::FileWritten {
                path,
                success: result.is_ok(),
            });
        }
        if let Err(error) = result {
            crate::native_log::error!("{error}");
            if request.export_name.is_some() {
                self.ui.show_exception("", error.as_ref());
            } else {
                self.ui.show_error_message(error.to_string());
            }
        }
    }

    fn complete_native_save_file(
        &mut self,
        kind: SaveDialogKind,
        command: SaveDialogCommand,
        files: Vec<PathBuf>,
    ) -> io::Result<()> {
        match command {
            SaveDialogCommand::Import => {
                for file in files {
                    if !save_io::is_save_valid(
                        &file,
                        &self.content,
                        Some(&self.ui.custom.list.maps),
                    ) {
                        self.ui.show_error_message("@save.import.invalid");
                        continue;
                    }
                    let result = (|| {
                        let meta = save_io::get_meta_file(
                            &file,
                            &self.content,
                            Some(&self.ui.custom.list.maps),
                        )?;
                        if meta.rules.sector.is_some() {
                            self.ui.show_error_message("@save.nocampaign");
                        } else {
                            self.saves.import_save(
                                &file,
                                &mut self.ui.settings.settings,
                                &self.content,
                                Some(&self.ui.custom.list.maps),
                            )?;
                        }
                        Ok::<_, io::Error>(())
                    })();
                    if let Err(error) = result {
                        crate::native_log::error!("{error}");
                        self.ui.show_exception("@save.import.fail", &error);
                    }
                }
                self.ui.save_command_completed(kind, &command);
            }
            SaveDialogCommand::Export(id) => {
                let result = match self.saves.prepare_export(id, &files[0]) {
                    SaveExportRequest::Copy { source, target } => {
                        fs::copy(source, target).map(|_| ())
                    }
                    SaveExportRequest::Write { target, options } => {
                        self.with_save_runtime(|runtime| runtime.write(&target, &options))
                    }
                };
                if result.is_err() {
                    self.ui.save_command_failed(kind);
                }
                result?;
                self.ui.save_command_completed(kind, &command);
            }
            _ => unreachable!("Only import/export commands launch a save chooser"),
        }
        Ok(())
    }

    pub(super) fn clear_game_saves(&mut self) -> io::Result<()> {
        self.with_save_previews(|saves, previews| saves.delete_all(previews))
    }

    pub(super) fn delete_game_save(&mut self, id: i32) -> io::Result<()> {
        self.with_save_previews(|saves, previews| saves.delete(id, previews))
    }

    pub(super) fn clear_game_campaign(&mut self, planet_name: Option<&str>) -> io::Result<()> {
        let planets = self
            .planets
            .all
            .iter()
            .filter(|planet| planet_name.is_none_or(|name| planet.name == name))
            .map(|planet| planet.id)
            .collect::<Vec<_>>();
        for planet_id in planets {
            Planet::clear_stats(
                planet_id,
                &mut self.planets.all,
                &mut self.ui.settings.settings,
                &self.content,
                &self.logic.world.blocks,
            )?;
            let mut any = false;
            let count = self.planets.all[planet_id as usize].sectors.len();
            for index in 0..count {
                let planet = &mut self.planets.all[planet_id as usize];
                let planet_name = &planet.unlockable.mappable.name;
                let sector = &mut planet.sectors[index];
                sector.clear_info(
                    planet_name,
                    self.logic.world.items.len(),
                    &mut self.ui.settings.settings,
                    self.content
                        .block_reference(mindustry::content::Blocks::CORE_SHARD),
                );
                let slot = sector.save;
                if let Some(id) = slot {
                    any = true;
                    self.delete_game_save(id)?;
                    self.planets.all[planet_id as usize].sectors[index].save = None;
                }
            }
            if any {
                self.planet_renderer.reload_mesh_async(
                    &self.planets.all[planet_id as usize],
                    &self.logic.state,
                    &self.sector_presets.all,
                    &self.logic.world,
                    self.logic.network_client,
                )?;
            }
        }
        let ids = self
            .saves
            .get_save_slots()
            .iter()
            .filter(|slot| {
                slot.sector().is_some_and(|key| {
                    planet_name
                        .is_none_or(|name| self.planets.all[key.planet as usize].name == name)
                })
            })
            .map(|slot| slot.id)
            .collect::<Vec<_>>();
        for id in ids {
            self.delete_game_save(id)?;
        }
        Ok(())
    }

    pub(super) fn clear_all_game_data(&mut self) -> io::Result<()> {
        let settings = &mut self.ui.settings.settings;
        let retained = settings
            .keys()
            .filter(|key| key.contains("usid") || key.contains("uuid"))
            .map(|key| (key.clone(), settings.get(key).unwrap().clone()))
            .collect::<Vec<_>>();
        settings.clear();
        settings.put_all(retained);
        // SettingsMenuDialog deletes each child, not the data directory itself.
        let directory = fs::canonicalize(settings.get_data_directory())?;
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            let path = entry.path();
            let metadata = entry.file_type()?;
            if metadata.is_dir() && !metadata.is_symlink() {
                let target = fs::canonicalize(&path)?;
                assert!(target.starts_with(&directory) && target != directory);
                fs::remove_dir_all(target)?;
            } else {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}
