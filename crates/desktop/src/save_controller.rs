// Source: core/src/mindustry/game/Saves.java
// Source: core/src/mindustry/core/Control.java (assets.update)
// Source: Arc/arc-core/src/arc/assets/AssetLoadingTask.java (handleAsyncLoader)
// Source: core/src/mindustry/ui/dialogs/LoadDialog.java
// Source: core/src/mindustry/ui/dialogs/SaveDialog.java
// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: core/src/mindustry/core/UI.java (loadAnd)
// Source: core/src/mindustry/core/World.java (loadMap)
// Source: core/src/mindustry/core/Logic.java (dispose)
// Source: core/src/mindustry/core/Control.java (playMap, dispose)
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
//! Application-thread save commands. SaveRuntime alone borrows the canonical Logic.
use crate::{
    asset_runtime::NativeAssetRuntime, campaign_context::DesktopCampaignHooks,
    client_services::PendingFileDialog, ui_actions::NativeUiFileRequest,
};
use mindustry::{
    arc::math::Vec2,
    core::{State, Version},
    game::{
        Rules, SaveExportRequest, Saves, Team,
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
            game_data_dialog::GameDataCommand,
            load_dialog::{SaveDialogCommand, SaveDialogKind},
        },
        file_chooser::{FileChooser, FileChooserRequest},
    },
};

type DesktopSaveRuntime<'a, 'audio, 'hooks> = SaveRuntime<'a, DesktopCampaignHooks<'audio, 'hooks>>;
use std::{
    collections::{HashMap, VecDeque},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
    task::Poll,
};

pub(super) enum SaveControlTask {
    SaveAndReset,
}

pub(super) enum NativeFilePurpose {
    Save {
        kind: SaveDialogKind,
        command: SaveDialogCommand,
    },
    Ui(NativeUiFileRequest),
    Canvas(crate::native_building_config::CanvasFileRequest),
}

impl NativeFilePurpose {
    fn is_desktop_data_export(&self, mobile: bool) -> bool {
        !mobile && matches!(
            self,
            Self::Ui(NativeUiFileRequest::DataExport)
                | Self::Save { command: SaveDialogCommand::Export(_), .. }
        )
    }
}

#[derive(Default)]
pub(super) struct NativeFileQueue {
    requests: VecDeque<(FileChooserRequest, NativeFilePurpose)>,
    active: Option<(Box<dyn PendingFileDialog>, NativeFilePurpose)>,
    previews: SavePreviewQueue,
}

type PreviewRead = std::thread::JoinHandle<image::ImageResult<image::RgbaImage>>;

#[derive(Default)]
struct SavePreviewQueue {
    pending: VecDeque<PathBuf>,
    reading: Option<(PathBuf, PreviewRead)>,
}

struct NativeSavePreviews<'a> {
    renderer: &'a mut crate::renderer::Renderer,
    loads: &'a mut SavePreviewQueue,
}

impl NativeSavePreviews<'_> {
    // Arc advances the front asset once per Control.update. A worker can only
    // decode pixels. Texture creation and PNG deletion belong to the owner.
    fn update_load(&mut self) {
        if let Some((_, read)) = &self.loads.reading {
            if !read.is_finished() {
                return;
            }
            let (asset, read) = self.loads.reading.take().unwrap();
            if let Err(error) = self.renderer.finish_save_preview(&asset, read.join().unwrap()) {
                eprintln!("{}: {error}", asset.display());
            }
        } else if let Some(asset) = self.loads.pending.pop_front() {
            // SavePreviewLoader strips only the virtual .spreview suffix.
            let png = asset.with_extension("");
            let read = std::thread::spawn(move || image::open(png).map(|image| image.into_rgba8()));
            self.loads.reading = Some((asset, read));
        }
    }
}

impl SavePreviewBackend for NativeSavePreviews<'_> {
    type Texture = mindustry::graphics::draw::TextureRegion;
    fn loaded(&self, asset_path: &Path) -> bool {
        self.renderer.save_preview_loaded(asset_path)
    }
    fn unload(&mut self, asset_path: &Path) {
        self.loads.pending.retain(|path| path != asset_path);
        if self.loads.reading.as_ref().is_some_and(|(path, _)| path == asset_path) {
            // Dropping the handle discards this result even if the slot name is reused.
            self.loads.reading = None;
        }
        if self.loaded(asset_path) {
            self.renderer.unload_save_preview(asset_path);
        }
    }
    fn save_preview(&mut self, png_path: &Path) -> io::Result<()> {
        let pixmap = self
            .renderer
            .minimap_pixmap()
            .ok_or_else(|| io::Error::other("Minimap pixmap is not initialized"))?;
        fs::create_dir_all(png_path.parent().unwrap())?;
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
        self.loads.pending.push_back(asset_path.to_owned());
    }
    fn texture(&self, asset_path: &Path) -> Option<&Self::Texture> {
        self.renderer.save_preview_region(asset_path)
    }
}

impl super::Application {
    pub(super) fn with_save_runtime<R>(
        &mut self,
        action: impl FnOnce(&mut DesktopSaveRuntime<'_, '_, '_>) -> io::Result<R>,
    ) -> io::Result<R> {
        // WorldLoadEvent can replace the minimap inside runtime.load, before it returns.
        // Finish previews queued for the outgoing world while its pixmap is still live.
        self.write_pending_save_previews();
        let script_mouse_world = self.script_mouse_world();
        let mods = self.mods.mod_strings();
        let directory = self.ui.settings.settings.get_data_directory().join("maps");
        let sector_preset_name = self
            .logic
            .state
            .rules.borrow()
            .sector
            .and_then(|key| self.planets.all[key.planet as usize].sectors[key.id as usize].borrow().preset)
            .map(|id| self.sector_presets.all[id as usize].name.clone());
        let linear = self.ui.settings.settings.get_bool("linear");
        let effect_viewport = self.native.as_ref().map(|native| {
            let size = native.surface.inner_size();
            self.camera.view(size.width, size.height)
        });
        let mut camera_position = Vec2::new(self.camera.x, self.camera.y);
        let result = {
            let audio = crate::native_audio_host::NativeAudioAccess::new(&mut self.audio, &self.disabled_music);
            let declared_sounds = self.logic.declared_sounds.clone();
            let tech_tree = std::cell::RefCell::new(&mut self.tech_tree);
            let native = self.native.as_mut().unwrap();
            let mut native_assets = NativeAssetRuntime {
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
                owner: self.logic.state.data.clone(),
                renderer: &mut native.renderer,
                audio: audio.clone(),
                bundle: &mut self.ui.bundle,
                state: &mut self.native_assets,
                linear,
            };
            let mut hooks = DesktopCampaignHooks {
                audio: audio.clone(),
                sound: &mut self.sound,
                declared_sounds: declared_sounds.clone(),
                planets: &mut self.planets,
                presets: &mut self.sector_presets,
                tech_tree: &tech_tree,
                script_events: self.script_events.clone(),
                script_mouse_world,
                settings: &mut self.ui.settings.settings,
                universe: &mut self.universe,
                schematics: &mut self.schematics,
                schematic_errors: &mut self.ui.error_message,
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
                    console_shown: self.ui.console.shown(),
                    username: &self.os_username,
                },
                blocks: &mut self.blocks,
                fog_renderer: &mut self.fog_renderer,
                local_player_id: self.local_player_id,
                command_selection: self.input_controller.handler().command_units.clone(),
                cutscene: self.input_controller.handler().cutscene.clone(),
                effect_viewport,
                world_ui: mindustry::ui::WorldUiReset {
                    announcements: self.ui.announcements.clone(),
                    placement: self.ui.placement.categories_handle(),
                    labels: &mut self.ui.labels,
                    config: &mut self.ui.config,
                    research_dialog: &mut self.ui.research_dialog,
                    planet_dialog: &mut self.ui.planet_dialog,
                    restart: &mut self.ui.restart,
                    hud: &mut self.ui.hud,
                },
                placement: &mut self.ui.placement,
                inventory: &mut self.ui.inventory,
            };
            let mut runtime = SaveRuntime {
                logic: &mut self.logic,
                registry: &mut self.content,
                waves: &mut self.waves,
                asset_runtime: mindustry::io::save_runtime::MapRuntimeAssets::Native(&mut native_assets),
                asset_cache: &mut self.asset_cache,
                maps: &self.ui.custom.list.maps,
                custom_map_directory: &directory,
                client: Some(SaveClient {
                    player_id: self.local_player_id,
                    camera_position: &mut camera_position,
                    input: self.input_controller.handler_mut(),
                }),
                hooks: &mut hooks,
                custom_chunks: &mut self.custom_chunks,
                entity_mapping: &self.entity_mapping,
                build: Version::current().build,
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
                eprintln!("{error}");
                match command {
                    SaveDialogCommand::Load(_) => {
                        self.reset_saved_game()?;
                        self.ui.show_error_message("@save.corrupted");
                    }
                    SaveDialogCommand::Save(_) => {
                        let title = format!("[accent]{}", self.ui.bundle.resolve("@savefail"));
                        self.ui.show_exception(&title, &error);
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
            SaveDialogCommand::Load(id) => self.load_saved_game(*id)?,
            SaveDialogCommand::Save(id) => self.save_game_slot(*id)?,
            SaveDialogCommand::Add(name) => {
                self.add_game_save(name.clone())?;
            }
            SaveDialogCommand::Delete(id) => self.delete_game_save(*id)?,
            SaveDialogCommand::PersistSettings => self.ui.settings.settings.force_save()?,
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
        let sector = self.logic.state.rules.borrow().sector;
        if let Some(sector) = sector {
            let id = self.saves.prepare_sector_save(
                &mut self.planets.all[sector.planet as usize].sectors[sector.id as usize].borrow_mut(),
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

    pub(super) fn load_saved_game(&mut self, id: i32) -> io::Result<()> {
        self.net.close_server()?;
        self.net_client.disconnect_no_reset(&mut self.net)?;
        self.logic.network_client = self.net.client();
        self.logic.units.network_client = self.net.client();
        let request = self.saves.prepare_slot_load(id);
        let meta = self.with_save_runtime(|runtime| runtime.load(&request.file))?;
        self.reset_world_placement();
        self.saves.commit_slot_loaded(request.id, meta);
        self.logic.state.rules.borrow_mut().editor = false;
        self.logic.state.rules.borrow_mut().sector = None;
        self.with_simulation(|logic, services| logic.set_state(State::Playing, services))?;
        self.map_render_dirty = true;
        let missing = self
            .logic
            .state
            .data
            .borrow()
            .get_missing_assets(&self.asset_cache)
            .into_iter()
            .map(|asset| format!("{}: {}", asset.base().asset_type.name(), asset.base().path))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            self.ui.show_info(format!(
                "{}\n{}",
                self.ui.bundle.resolve("@save.assets.missing.info"),
                missing.join("\n")
            ));
        }
        Ok(())
    }

    pub(super) fn reset_saved_game(&mut self) -> io::Result<()> {
        self.with_save_runtime(|runtime| runtime.reset_game())?;
        self.map_render_dirty = true;
        Ok(())
    }

    pub(super) fn dispose_desktop_saves(&mut self) -> io::Result<()> {
        // SDL pauses the application before disposing Logic, then Control.
        self.pause_control_lifecycle()?;
        self.net_server.admins.force_save(&mut self.ui.settings.settings)?;
        self.ui.settings.settings.manual_save()?;

        let Some(slot) = self.saves.get_current() else {
            return Ok(());
        };
        if !slot.is_autosave(&self.ui.settings.settings)
            || self.net.client()
            || self.logic.state.is_menu()
            || self.logic.state.game_over
        {
            return Ok(());
        }

        // Control.dispose calls SaveIO.save directly, leaving the slot preview alone.
        let file = slot.file.clone();
        let result = self.with_save_runtime(|runtime| {
            mindustry::io::save_runtime::save_file_with(&file, || {
                runtime.write(&file, &SaveOptions::default())
            })
        });
        match result.and_then(|()| self.ui.settings.settings.force_save()) {
            Ok(()) => eprintln!("Saved on exit."),
            Err(error) => eprintln!("[SaveIO] {error}"),
        }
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
            return self.with_editor_simulation(|editor, logic, services| {
                let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    weather: &mut logic.weather,
                    detached_turrets: Vec::new(),
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                editor.resume_editing(&mut logic.world, &mut access, &mut logic.combat, &mut frame)
            });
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
            self.ui.loading.show("@saving");
            // Time.runTask(7f) -> Timer.schedule(7f/60f); Timer truncates to milliseconds.
            let delay = Duration::from_millis((7.0_f32 / 60.0 * 1000.0) as u64);
            self.save_tasks
                .push((Instant::now() + delay, SaveControlTask::SaveAndReset));
        }
        Ok(())
    }

    fn update_save_tasks(&mut self) -> io::Result<()> {
        let now = Instant::now();
        let mut index = 0;
        while index < self.save_tasks.len() {
            if self.save_tasks[index].0 > now {
                index += 1;
                continue;
            }
            let (_, task) = self.save_tasks.remove(index);
            match task {
                SaveControlTask::SaveAndReset => {
                    let result = self
                        .saves
                        .get_current()
                        .map(|slot| slot.id)
                        .ok_or_else(|| io::Error::other("Current save is null in runExitSave task"))
                        .and_then(|id| self.save_game_slot(id));
                    if let Err(error) = result {
                        eprintln!("{error}");
                        self.ui.show_error_message(format!(
                            "{}\n{error}",
                            self.ui.bundle.resolve("@savefail")
                        ));
                    }
                    self.reset_saved_game()?;
                    self.ui.loading.hide();
                }
            }
        }
        Ok(())
    }

    /// Control.playMap's load/rule phase. PlayEvent, view changes and auto-save
    /// follow this method in the desktop control flow, including invalid maps.
    pub(super) fn load_custom_map(
        &mut self,
        map: mindustry::maps::Map,
        mut rules: Rules,
        playtesting: bool,
    ) -> io::Result<()> {
        let playtesting_map = playtesting.then(|| map.clone());
        // Control.playMap resets before World.loadMap; SaveIO's stream overload
        // performs a second reset inside World's exception boundary.
        self.with_save_runtime(|runtime| runtime.reset_game())?;
        let result = self.with_save_runtime(|runtime| {
            runtime.is_map = true;
            runtime.load_with_filter(&map.file, &mut |_, logic, registry, hooks, resources| {
                hooks.with_runtime_services(logic, registry, resources, &mut |logic, services| {
                    let default_team = logic.state.rules.borrow().default_team;
                    let wave_team = logic.state.rules.borrow().wave_team;
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                        event_owners: mindustry::core::simulation_events::EventOwners::default(),
                        weather: &mut logic.weather,
                        detached_turrets: Vec::new(),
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
                            .get_active(&self.logic.state.rules.borrow())
                            .to_vec();
                        (active
                            .into_iter()
                            .filter(|team| !self.logic.state.teams.cores(*team).is_empty())
                            .count()
                            < 2)
                        .then(|| "@map.nospawn.pvp".to_owned())
                    } else if rules.attack_mode
                        && self
                            .logic
                            .state
                            .teams
                            .cores(self.logic.state.rules.borrow().wave_team)
                            .is_empty()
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
                eprintln!("{error}");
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
        let old_rules = self.logic.state.rules.clone();
        rules.retain_content_fields(&old_rules.borrow(), |content| match content {
            // Only map-defined items require replacing the selected loadout.
            mindustry::ctype::ContentValue::Item(item) => {
                self.logic.world.items.resolve(item).is_patch_content()
            }
            _ => self.logic.state.data.borrow().is_patched(content),
        });
        rules.sector = None;
        rules.editor = false;
        self.logic.state.rules = mindustry::game::RulesRef::new(rules);
        self.logic.units.rules = self.logic.state.rules.clone();
        self.logic.world.processors.rules = self.logic.state.rules.clone();
        self.logic.world.default_team = self.logic.state.rules.borrow().default_team;
        // Control.playMap retains the original playtest map after loading and
        // before RulesLoadEvent, PlayEvent and the automatic-save decision.
        self.logic.state.playtesting_map = playtesting_map;
        self.with_save_runtime(|runtime| {
            runtime.asset_runtime.with_map_resources(&mut |resources| {
                runtime.hooks.rules_load_event(runtime.logic, runtime.registry, false, resources)
            })
        })
    }

    pub(super) fn update_save_playtime(&mut self, frame: SaveFrame) {
        self.saves.update_playtime(frame, self.ui.has_dialog(), |change| {
            let planet = self.logic.state.rules.borrow().sector.unwrap().planet;
            let stats_owner = self.planets.all[planet as usize]
                .stat_parent
                .unwrap_or(planet);
            let stats = &mut self.planets.all[stats_owner as usize].campaign_stats;
            stats.playtime = stats.playtime.wrapping_add(change);
        });
    }

    fn sync_slot_autosave(&mut self) -> bool {
        let autosave = self
            .saves
            .get_current()
            .is_some_and(|slot| slot.is_autosave(&self.ui.settings.settings));
        // PausedDialog uses this same slot preference for both the label and exit command.
        self.ui.paused_dialog.save_autosave = autosave;
        autosave
    }

    /// SDL runs UI.loadAnd's posted task after Control.update and rendering.
    pub(super) fn run_desktop_load_tasks(&mut self) -> io::Result<()> {
        if self.ui.menu.platform.mobile {
            return Ok(());
        }
        for command in self.ui.load_dialog.update(self.logic.state.is_menu()) {
            self.handle_save_command(SaveDialogKind::Load, command)?;
            // Escape can open the pause menu before the next Control.update.
            self.ui.sync_game(&self.logic.state);
            self.sync_slot_autosave();
            self.write_pending_save_previews();
        }
        Ok(())
    }

    /// Saves.update: playtime first, then autosave using scalar settings snapshots.
    /// No Settings/World/Logic owner is copied to get around the backend borrow.
    pub(super) fn update_save_controller(&mut self, _delta_ticks: f32) -> io::Result<()> {
        self.update_save_tasks()?;
        self.poll_native_files()?;
        let mods = self.mods.mod_strings();
        self.ui.load_dialog.installed_mods.clone_from(&mods);
        self.ui.save_dialog.installed_mods = mods;
        let is_menu = self.logic.state.is_menu();
        if self.ui.menu.platform.mobile {
            for (kind, command) in self.ui.update_saves(is_menu) {
                self.handle_save_command(kind, command)?;
            }
        } else {
            for command in self.ui.save_dialog.update(is_menu) {
                self.handle_save_command(SaveDialogKind::Save, command)?;
            }
        }
        let frame = SaveFrame::from(&self.logic.state);
        self.update_save_playtime(frame);
        let autosave = self.sync_slot_autosave();
        let interval = self.ui.settings.settings.get_int("saveinterval");
        let disable = self.ui.paused_dialog.disable_save;
        if let Some(request) =
            self.saves
                .begin_autosave(self.logic.time.delta, frame, autosave, interval, disable)
        {
            let result = self
                .with_save_runtime(|runtime| runtime.save(&request.file, &SaveOptions::default()));
            self.saves.finish_autosave(
                request,
                result,
                self.logic.state.is_game(),
                &self.logic.world.wall_timers,
            )?;
        }
        self.write_pending_save_previews();
        self.with_save_previews(|_, previews| {
            previews.update_load();
            Ok(())
        })
    }

    fn with_save_previews<R>(
        &mut self,
        action: impl FnOnce(&mut Saves, &mut NativeSavePreviews<'_>) -> io::Result<R>,
    ) -> io::Result<R> {
        let mut previews = NativeSavePreviews {
            renderer: &mut self.native.as_mut().unwrap().renderer,
            loads: &mut self.native_files.previews,
        };
        action(&mut self.saves, &mut previews)
    }

    fn write_pending_save_previews(&mut self) {
        // A preview error is logged independently of the completed save.
        let result = self.with_save_previews(|saves, previews| saves.flush_previews(previews));
        if let Err(error) = result {
            eprintln!("{error}");
        }
    }

    pub(super) fn save_preview_regions(
        &mut self,
    ) -> io::Result<HashMap<i32, mindustry::graphics::draw::TextureRegion>> {
        // LoadDialog.rebuild attaches preview updates only to the cards it creates.
        let mut ids = Vec::new();
        for dialog in [&self.ui.load_dialog, &self.ui.save_dialog.dialog] {
            if dialog.shown {
                ids.extend(dialog.visible_slots(&self.saves, &self.ui.settings.settings));
            }
        }
        self.with_save_previews(|saves, previews| {
            let directory = saves.preview_directory.clone();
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
        if self.native_files.active.is_none() && !self.editor_export_pending() {
            if let Some((request, purpose)) = self.native_files.requests.pop_front() {
                let directory = self.services.file_chooser_directory();
                let last = FileChooserDialog::last_directory(&self.ui.settings.settings, &directory);
                match self.services.choose_file(request, last) {
                    Ok(dialog) => self.native_files.active = Some((dialog, purpose)),
                    Err(error) => {
                        let desktop_export = purpose.is_desktop_data_export(self.ui.menu.platform.mobile);
                        self.cancel_native_file(purpose);
                        if desktop_export {
                            self.ui.show_exception("", &error);
                            return Ok(());
                        }
                        return Err(error);
                    }
                }
            }
        }
        Ok(())
    }

    fn cancel_native_file(&mut self, purpose: NativeFilePurpose) {
        match purpose {
            NativeFilePurpose::Ui(purpose) => self.native_ui_file_cancelled(purpose),
            NativeFilePurpose::Save { kind, .. } => self.ui.save_command_failed(kind),
            NativeFilePurpose::Canvas(_) => {}
        }
    }

    pub(super) fn poll_native_files(&mut self) -> io::Result<()> {
        let selection = match self.native_files.active.as_mut() {
            Some((dialog, _)) => dialog.poll(),
            None => return self.start_next_native_file(),
        };
        let Poll::Ready(selection) = selection else { return Ok(()); };
        let (dialog, purpose) = self.native_files.active.take().unwrap();
        let save_command = match &purpose {
            NativeFilePurpose::Save { kind, command } => Some((*kind, command.clone())),
            _ => None,
        };
        // Retain only completion metadata, not a second copy of the consumer or file state.
        let data_command = match &purpose {
            NativeFilePurpose::Ui(NativeUiFileRequest::DataExport) => Some(GameDataCommand::ExportData),
            NativeFilePurpose::Ui(NativeUiFileRequest::DataImport) => Some(GameDataCommand::ImportData),
            NativeFilePurpose::Ui(NativeUiFileRequest::LogsExport(_)) => Some(GameDataCommand::ExportLogs),
            _ => None,
        };
        let succeeded = match selection {
            Ok(Some(selection)) => {
                FileChooserDialog::set_last_directory(
                    &mut self.ui.settings.settings,
                    &selection.last_directory,
                );
                if matches!(
                    purpose,
                    NativeFilePurpose::Ui(NativeUiFileRequest::EditorExport
                        | NativeUiFileRequest::EditorImageExport
                        | NativeUiFileRequest::SchematicExport(_))
                ) || purpose.is_desktop_data_export(self.ui.menu.platform.mobile) {
                    // FileChooser.export starts UI.loadAnd only after a selection.
                    self.schedule_editor_load(crate::ui_actions::EditorLoadTask::Export {
                        dialog, purpose, files: selection.files,
                    });
                    return Ok(());
                }
                match purpose {
                    NativeFilePurpose::Save { command, .. } => {
                        self.complete_native_save_file(command, selection.files)
                    }
                    purpose => {
                        let result = match purpose {
                            NativeFilePurpose::Ui(purpose) => self.complete_native_ui_file(purpose, selection.files),
                            NativeFilePurpose::Canvas(purpose) => self.complete_native_canvas_file(purpose, selection.files),
                            NativeFilePurpose::Save { .. } => unreachable!(),
                        };
                        match result {
                            Ok(()) => true,
                            Err(error) => {
                                eprintln!("{error}");
                                self.show_native_ui_error(error.as_ref());
                                false
                            }
                        }
                    }
                }
            }
            Ok(None) => {
                self.cancel_native_file(purpose);
                false
            }
            Err(error) => {
                let desktop_export = purpose.is_desktop_data_export(self.ui.menu.platform.mobile);
                self.cancel_native_file(purpose);
                if desktop_export {
                    self.ui.show_exception("", &error);
                } else {
                    eprintln!("{error}");
                    self.ui.show_error_message(error.to_string());
                }
                false
            }
        };
        // Android commits its ContentResolver output and iOS presents sharing
        // only after the canonical consumer has written the local staging file.
        let committed = match dialog.complete(succeeded) {
            Ok(()) => succeeded,
            Err(error) => {
                if data_command.is_some() {
                    self.ui.game_data.operation_failed(error.to_string());
                }
                eprintln!("{error}");
                self.ui.show_error_message(error.to_string());
                false
            }
        };
        if committed {
            if let Some(command) = data_command {
                self.ui.game_data.operation_completed(&command);
            }
        }
        if let Some((kind, command)) = save_command {
            if committed {
                self.ui.save_command_completed(kind, &command);
            } else {
                self.ui.save_command_failed(kind);
            }
        }
        self.start_next_native_file()
    }

    pub(super) fn complete_native_export(
        &mut self,
        dialog: Box<dyn PendingFileDialog>,
        purpose: NativeFilePurpose,
        files: Vec<PathBuf>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let finish = |write: Result<(), Box<dyn std::error::Error>>| {
            let completion = dialog.complete(write.is_ok());
            write.and(completion.map_err(Into::into))
        };
        match purpose {
            NativeFilePurpose::Save { kind, command: SaveDialogCommand::Export(id) } => {
                let result = finish(self.write_save_export(id, &files[0]).map_err(Into::into));
                if result.is_ok() {
                    self.ui.save_command_completed(kind, &SaveDialogCommand::Export(id));
                } else {
                    self.ui.save_command_failed(kind);
                }
                result
            }
            NativeFilePurpose::Ui(NativeUiFileRequest::DataExport) => {
                // SettingsMenuDialog.exportData archives the existing settings file.
                let result = finish(self.ui.settings.export_data(&files[0]).map_err(Into::into));
                if result.is_ok() {
                    self.ui.game_data.operation_completed(&GameDataCommand::ExportData);
                } else {
                    // UI.loadAnd presents the exception. Only release the pending button here.
                    self.ui.game_data.operation_cancelled();
                }
                result
            }
            NativeFilePurpose::Ui(request) => finish(self.complete_native_ui_file(request, files)),
            _ => unreachable!("Only exports run in FileChooser.export"),
        }
    }

    fn write_save_export(&mut self, id: i32, target: &Path) -> io::Result<()> {
        match self.saves.prepare_export(id, target) {
            SaveExportRequest::Copy { source, target } => fs::copy(source, target).map(|_| ()),
            SaveExportRequest::Write { target, options } => {
                self.with_save_runtime(|runtime| runtime.write(&target, &options))
            }
        }
    }

    fn complete_native_save_file(
        &mut self,
        command: SaveDialogCommand,
        files: Vec<PathBuf>,
    ) -> bool {
        match command {
            SaveDialogCommand::Import => {
                let mut succeeded = true;
                for file in files {
                    if !save_io::is_save_valid(
                        &file,
                        &self.content,
                        Some(&self.ui.custom.list.maps),
                        &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal },
                    ) {
                        succeeded = false;
                        self.ui.show_error_message("@save.import.invalid");
                        continue;
                    }
                    let result = (|| {
                        let meta = save_io::get_meta_file(
                            &file,
                            &self.content,
                            Some(&self.ui.custom.list.maps),
                            &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal },
                        )?;
                        if meta.rules.sector.is_some() {
                            succeeded = false;
                            self.ui.show_error_message("@save.nocampaign");
                        } else {
                            self.saves.import_save(
                                &file,
                                &mut self.ui.settings.settings,
                                &self.content,
                                Some(&self.ui.custom.list.maps),
                                &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal },
                            )?;
                        }
                        Ok::<_, io::Error>(())
                    })();
                    if let Err(error) = result {
                        succeeded = false;
                        eprintln!("{error}");
                        self.ui.show_error_message(format!(
                            "{}\n{error}",
                            self.ui.bundle.resolve("@save.import.fail")
                        ));
                    }
                }
                succeeded
            }
            SaveDialogCommand::Export(id) => {
                match self.write_save_export(id, &files[0]) {
                    Ok(()) => true,
                    Err(error) => {
                        eprintln!("{error}");
                        self.ui.show_error_message(error.to_string());
                        false
                    }
                }
            }
            _ => unreachable!("Only import/export commands launch a save chooser"),
        }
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
            .map(|planet| planet.id())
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
                let mut sector_borrow = planet.sectors[index].borrow_mut();
                let sector = &mut *sector_borrow;
                sector.clear_info(
                    planet_name,
                    self.logic.world.items.len(),
                    &mut self.ui.settings.settings,
                    self.content.block_reference(mindustry::content::Blocks::CORE_SHARD),
                );
                let slot = sector.save;
                drop(sector_borrow);
                if let Some(id) = slot {
                    any = true;
                    self.delete_game_save(id)?;
                    self.planets.all[planet_id as usize].sectors[index].borrow_mut().save = None;
                }
            }
            if any {
                self.planet_renderer.reload_mesh_async(
                    &self.planets.all[planet_id as usize],
                    &self.logic.state,
                    &self.sector_presets.all,
                    &self.logic.world,
                    self.logic.network_client,
                    &self.logic.world.app_tasks,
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
