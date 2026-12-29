// Source: core/src/mindustry/editor/MapEditorDialog.java
// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java
// Source: core/src/mindustry/ClientLauncher.java (fileDropped and handleFileImport)
// Source: core/src/mindustry/ui/dialogs/JoinDialog.java
// Source: core/src/mindustry/ui/dialogs/HostDialog.java
// Source: core/src/mindustry/ui/dialogs/PausedDialog.java
// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: core/src/mindustry/ui/dialogs/ModsDialog.java
// Source: core/src/mindustry/ui/fragments/PlayerListFragment.java
// Source: core/src/mindustry/ui/fragments/ChatFragment.java
// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/ui/dialogs/GameOverDialog.java
// Source: core/src/mindustry/ui/dialogs/CampaignCompleteDialog.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
//! Application-thread consumers of UI commands. Mutable game state remains in Application.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod workshop_map;

use mindustry::{
    arc::settings::SettingValue,
    game::{Schematic, SchematicHandle, SchematicLibraryContext, Schematics},
    io::type_io,
    modding::script_host::ScriptUiRequest,
    net::{
        Host,
        arc_net_provider::{self, DiscoveryEvent},
        server_group::ServerGroup,
    },
    ui::{
        UiAction,
        dialogs::{
            admins_dialog::AdministrationCommand,
            campaign_complete_dialog::CampaignCompleteCommand, controls_dialog::ControlsCommand,
            game_data_dialog::GameDataCommand, host_dialog::HostCommand,
            join_dialog::{JoinCommand, JoinDialog},
            loadout_dialog::{LoadoutCommand, LoadoutOwner},
            map_editor_dialog::EditorCommand, mods_dialog::ModsCommand,
            paused_dialog::PauseCommand, restart_dialog::RestartCommand,
            schematic_tags::SchematicTagCommand, schematics_dialog::SchematicCommand,
            settings_menu_dialog::SettingsCommand,
        },
        file_chooser::FileChooser,
        fragments::{chat_fragment::ChatCommand, player_list_fragment::PlayerListCommand},
        menus::MenuCommand,
    },
};
use std::{
    cell::RefCell,
    error::Error,
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

pub enum NativeUiFileRequest {
    EditorMapsImport,
    MapAssets(crate::map_assets_editor::MapAssetsFileRequest),
    EditorImport,
    EditorImageImport,
    EditorExport,
    EditorImageExport,
    SchematicImport,
    ConsoleScript,
    UiPreview,
    SchematicExport(SchematicHandle),
    ModsImport,
    DataExport,
    DataImport,
    LogsExport(String),
}

struct ServerPing {
    generation: u64,
    target: PingTarget,
    result: Receiver<io::Result<Host>>,
}

#[derive(Clone, Copy)]
enum PingTarget {
    Saved(usize),
    Community(usize),
    Reconnect,
}

struct CommunityFetch {
    text: String,
    groups: Vec<ServerGroup>,
}

#[derive(Default)]
struct CommunityCatalog {
    cached: Option<Vec<ServerGroup>>,
    fetched: bool,
    pending: Option<Receiver<Result<CommunityFetch, String>>>,
}

pub(super) enum EditorLoadTask {
    EditInGame,
    Resize(mindustry::editor::map_resize_dialog::MapResizeValues),
    SectorGenerateStart {
        sector: mindustry::type_::SectorId,
        seed: i32,
    },
    GenerateSector {
        sector: mindustry::type_::SectorId,
        seed: i32,
    },
    NewMap(String),
    OpenMap(PathBuf),
    ImportMaps(Vec<PathBuf>),
    Catalog(usize),
    File(PathBuf),
    Image(PathBuf),
}

#[derive(Default)]
pub struct NativeUiState {
    pub editor_audio: crate::map_asset_audio::MapAssetAudioState,
    pub map_processors: crate::map_processors_editor::MapProcessorsNative,
    discovery: Option<(u64, Receiver<DiscoveryEvent>)>,
    pings: Vec<ServerPing>,
    community: CommunityCatalog,
    pub editor_playtest: Option<PathBuf>,
    pub exit_requested: bool,
}

impl super::Application {
    /// Called once after the canonical mod/content startup sequence.
    pub(super) fn initialize_native_ui(&mut self) -> io::Result<()> {
        self.ui.join.steam = self.ui.menu.platform.steam;
        self.ui
            .join
            .load(&mut self.ui.settings.settings, &self.version)?;
        self.fetch_community_catalog()?;
        self.ui.host.load(&self.ui.settings.settings);
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            self.ui.mods.steam = self.steam.active();
        }
        self.ui.set_rule_planets(&self.planets);
        self.ui.game_data.set_planets(&self.planets);
        let mut mod_files = Vec::new();
        for loaded in self.mods.ordered_mods() {
            let directory = loaded.root.join("schematics");
            if directory.exists() {
                for entry in std::fs::read_dir(directory)? {
                    let entry = entry?;
                    if !entry.file_type()?.is_dir() {
                        mod_files.push((loaded.meta.display_name.as_ref().unwrap().clone(), entry.path()));
                    }
                }
            }
        }
        let blocks = &self.logic.world.blocks;
        let context = SchematicLibraryContext {
            registry: &self.content,
            blocks,
            world: &self.logic.world,
            units: &self.logic.units,
            network_client: self.logic.network_client,
            researched: &self.logic.state.rules.researched,
        };
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let workshop_schematics = self.workshop.schematics();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let workshop_schematics: &[PathBuf] = &[];
        let report = self.schematics.load(
            &self.loadouts,
            workshop_schematics,
            &mod_files,
            &context,
            &|key| {
                type_io::tech_node_exists(
                    &self.logic,
                    &self.content,
                    &self.planets.all,
                    &self.sector_presets.all,
                    key,
                )
            },
        )?;
        for (path, error) in report.failures {
            crate::native_log::error!("[Schematics] {}: {error}", path.display());
        }
        for schematic in self.schematics.all() {
            for tag in schematic.borrow().labels().iter() {
                if !self.schematic_tags.contains(tag) {
                    self.schematic_tags.push(tag.clone());
                }
            }
        }
        Ok(())
    }

    /// Returns unowned actions to the main dispatcher without queuing or dropping them.
    pub(super) fn handle_native_ui_action(
        &mut self,
        action: UiAction,
    ) -> Result<Option<UiAction>, Box<dyn Error>> {
        match action {
            UiAction::WaveInfo(command) => {
                use mindustry::editor::wave_info_dialog::WaveInfoCommand;
                match command {
                    WaveInfoCommand::Copy(text) => {
                        self.copy_text(&text)?;
                        self.ui.show_info_fade("@waves.copied");
                    }
                    WaveInfoCommand::Paste => {
                        if let Some(text) = self.clipboard_text()? {
                            if let Err(error) = self.ui.wave_info.accept_clipboard(
                                &text,
                                &self.content,
                                &self.logic.units,
                                self.native.as_ref().unwrap().renderer.font_metrics(),
                            ) {
                                crate::native_log::error!("[Waves] {error}");
                                self.ui.show_error_message("@waves.invalid");
                            }
                        }
                    }
                    WaveInfoCommand::Info(text) => self.ui.show_info_fade(text),
                    WaveInfoCommand::Error(text) => self.ui.show_error_message(text),
                    WaveInfoCommand::TextField(_) => unreachable!(
                        "WaveInfo text commands route through the native field dispatcher"
                    ),
                }
            }
            UiAction::Database => {
                let visibility = super::visibility(&self.logic);
                self.ui
                    .database
                    .show(&mindustry::ui::dialogs::database_context::DatabaseContext {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        registry: &self.content,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                    });
                self.sync_native_modal_pause()?;
            }
            UiAction::JoinGame => {
                self.ui
                    .join
                    .load(&mut self.ui.settings.settings, &self.version)?;
                self.ui.join.network_active = self.net.active();
                self.ui.join.show();
                for command in self.ui.join.refresh() {
                    if let Err(error) = self.join_command(command) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                self.post_network_info_once("joininfo", "@join.info");
            }
            UiAction::ModContentError => self.ui.show_info("@mod.noerrorplay"),
            UiAction::PauseCommand(PauseCommand::HostServer) => {
                self.ui.host.set_color(self.logic.players.player(self.local_player_id).color);
                self.ui.host.show();
                self.post_network_info_once("hostinfo", "@host.info");
            }
            UiAction::PauseCommand(PauseCommand::SavePlanetStats) => {
                let sector = self.logic.state.get_sector().unwrap();
                let planet = &self.planets.all[sector.planet as usize];
                self.ui.paused_dialog.objective_description = planet
                    .get_sector(sector.id)
                    .preset
                    .and_then(|id| self.sector_presets.all[id as usize].description.clone());
                planet.save_stats(
                    &self.planets.all,
                    &mut self.ui.settings.settings,
                    &self.content,
                    &self.logic.world.blocks,
                )?;
            }
            UiAction::PauseCommand(PauseCommand::Objective) => {
                self.ui.full_text.show(
                    "@objective",
                    self.ui.paused_dialog.objective_description.as_deref().unwrap(),
                );
            }
            UiAction::PauseCommand(PauseCommand::PlanetMap) => self.show_campaign()?,
            UiAction::PauseCommand(PauseCommand::Research) => {
                self.ui.research_dialog.show(
                    &mindustry::ui::dialogs::research_dialog::CampaignView {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        bundle: &self.ui.bundle,
                    },
                    None,
                );
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            UiAction::PauseCommand(PauseCommand::InviteFriends) => {
                self.steam_net.as_ref().unwrap().invite_friends();
            }
            UiAction::PauseCommand(PauseCommand::SetFriendsOnly(value)) => {
                self.ui
                    .settings
                    .settings
                    .put("steampublichost2", SettingValue::Bool(!value));
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                self.update_steam_lobby();
                self.ui.settings.settings.autosave()?;
            }
            UiAction::Mods => {
                let visibility = super::visibility(&self.logic);
                let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    registry: &self.content,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                };
                self.ui.mods.set_content_counts(
                    mindustry::ui::dialogs::mod_content_dialog::ModContentDialog::content_counts(
                        &context,
                    ),
                );
                self.ui
                    .mods
                    .sync(&self.mods, &self.ui.settings.settings, &self.version);
                self.ui.mods.show();
                self.refresh_installed_mod_updates()?;
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            UiAction::Workshop => self.workshop.open_workshop()?,
            UiAction::Schematics => self.ui.schematics.show(),
            UiAction::Editor => {
                self.show_editor_maps()?;
            }
            UiAction::PlayMap { path, mode }
                if self.ui.editor.shown
                    && self.ui_actions.editor_playtest.as_ref() == Some(&path) =>
            {
                let testing = self.ui.custom.play.last_map.as_ref().unwrap().clone();
                let edited_rules = self.ui.custom.play.rules().cloned();
                self.start_editor_playtest(testing, mode, edited_rules)?;
            }
            UiAction::PauseCommand(PauseCommand::CustomizeRules) => self.ui.show_game_rules(
                &self.logic.state,
                &self.content,
                &self.logic.world.blocks,
            )?,
            UiAction::MapAssetsCommand(
                mindustry::editor::map_assets_dialog::MapAssetsCommand::Guide,
            ) => {
                return Ok(Some(UiAction::OpenUri(
                    "https://mindustrygame.github.io/wiki/datapatches/".into(),
                )));
            }
            UiAction::MapAssetsCommand(command) => self.map_assets_command(command)?,
            UiAction::MapObjectivesCommand(command) => self.handle_map_objectives(command)?,
            UiAction::MapResizeCommand(command) => self.map_resize_command(command),
            UiAction::MapProcessorsCommand(command) => self.map_processors_command(command)?,
            UiAction::PauseCommand(PauseCommand::WorldProcessors) => self.show_map_processors()?,
            UiAction::SectorGenerateCommand(command) => self.sector_generate_command(command),
            UiAction::MapInfoCommand(command) => self.map_info_command(command)?,
            UiAction::EditorCommand(command) => self.editor_command(command)?,
            UiAction::EditorMapsCommand(command) => self.editor_maps_command(command)?,
            UiAction::SchematicCommand(command) => self.schematic_command(command)?,
            UiAction::JoinCommand(command) => self.join_command(command)?,
            UiAction::HostCommand(command) => self.host_command(command)?,
            UiAction::ModsCommand(command) => self.mods_command(command)?,
            UiAction::ModBrowserCommand(command) => self.mod_browser_command(command)?,
            UiAction::PlayerListCommand(command) => self.player_list_command(command)?,
            UiAction::ChatCommand(command) => self.chat_command(command)?,
            UiAction::MenuCommand(command) => self.menu_command(command)?,
            UiAction::RestartCommand(command) => self.restart_command(command)?,
            UiAction::CampaignCompleteCommand(CampaignCompleteCommand::ExitSave) => {
                self.run_exit_save(true)?
            }
            UiAction::GameDataCommand(command) => self.game_data_command(command)?,
            UiAction::RulesPlanet(id) => self
                .ui
                .apply_rules_planet(id, &self.planets, &self.content)
                .map_err(io::Error::other)?,
            UiAction::ControlsCommand(command) => self.controls_command(command)?,
            UiAction::SettingsCommand(command) => match command {
                SettingsCommand::Controls => {
                    self.ui.controls.show();
                    self.post_native(|app| {
                        app.ui.controls.request_keyboard();
                        Ok(())
                    });
                }
                SettingsCommand::GameData => {
                    self.ui.game_data.set_planets(&self.planets);
                    self.ui.game_data.show();
                }
                SettingsCommand::Language => {
                    let changes = self
                        .ui
                        .language
                        .show(&mut self.ui.settings.settings, &self.ui.system_locale);
                    for action in changes {
                        let UiAction::SettingsChanged(change) = action else {
                            unreachable!()
                        };
                        self.apply_setting(&change.name)?;
                    }
                }
            },
            UiAction::PlayerColor(color) => {
                self.logic.players.player_mut(self.local_player_id).color = color;
                self.ui.join.set_color(color);
                self.ui.host.set_color(color);
                self.ui
                    .settings
                    .settings
                    .put("color-0", SettingValue::Int(color.rgba() as i32));
            }
            UiAction::RequestAdminWave => self.submit_admin_request(
                self.local_player_id,
                mindustry::net::packets::AdminAction::Wave,
                None,
            )?,
            action => return Ok(Some(action)),
        }
        Ok(None)
    }

    pub(super) fn editor_command(&mut self, command: EditorCommand) -> Result<(), Box<dyn Error>> {
        match command {
            EditorCommand::EditInGame => self.schedule_editor_in_game(),
            EditorCommand::SectorGenerate => self.show_sector_generate(),
            EditorCommand::Assets => self.show_editor_assets()?,
            EditorCommand::Resize => self.show_map_resize(),
            EditorCommand::Info => self.show_editor_map_info()?,
            EditorCommand::Locales => {
                let text = self
                    .ui
                    .editor
                    .editor
                    .tags
                    .get("locales")
                    .map(String::as_str)
                    .unwrap_or("{}");
                let parsed = mindustry::editor::map_locales_model::MapLocalesModel::read_json(text);
                let (locales, error) = match parsed {
                    Ok(locales) => (locales, None),
                    Err(error) => (mindustry::type_::MapLocales::default(), Some(error)),
                };
                let configured = self.ui.settings.settings.get_string("locale").unwrap();
                let system_language = self.ui.system_locale.split('_').next().unwrap();
                let selected =
                    mindustry::type_::MapLocales::current_locale(configured, system_language)
                        .to_owned();
                let names = mindustry::editor::map_locales_dialog::MapLocalesDialog::display_names(
                    self.ui.bundle.locale(),
                    &self.ui.language.locales,
                );
                self.ui.editor.locales.mobile = self.ui.menu.platform.mobile;
                let raw_locale = configured.to_owned();
                let renderer = &self.native.as_ref().unwrap().renderer;
                let visibility = super::visibility(&self.logic);
                let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    registry: &self.content,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                };
                self.ui.editor.locales.show(locales, selected, names);
                self.ui.editor.locales.set_configured_locale(raw_locale);
                self.ui.editor.locales.icons.load(
                    &context, renderer, renderer.content_icons(), &self.ui.bundle,
                );
                self.ui.editor.menu_shown = false;
                if let Some(error) = error {
                    self.ui.show_error_message(error);
                }
            }
            EditorCommand::Waves => {
                let clipboard = self.clipboard_text()?;
                self.ui
                    .wave_info
                    .set_clipboard_available(clipboard.as_deref());
                self.ui
                    .wave_info
                    .show(
                        &self.logic.state.rules,
                        &mut self.waves,
                        &self.content,
                        &self.logic.units,
                        self.native.as_ref().unwrap().renderer.font_metrics(),
                    )
                    .map_err(io::Error::other)?;
                self.ui.editor.menu_shown = false;
                self.sync_native_modal_pause()?;
            }
            EditorCommand::Save => {
                self.save_editor_map()?;
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            EditorCommand::PublishWorkshop => self.publish_editor_map()?,
            EditorCommand::Import => self.ui.editor.map_load.show_import(),
            EditorCommand::ImportMap => {
                self.prepare_editor_map_previews()?;
                self.ui.editor.map_load.show();
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::ImportFile => {
                let request = FileChooser::open(["msav"]).submit(&self.ui.bundle)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::EditorImport)?;
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::ImportImage => {
                let request = FileChooser::open(["png"]).submit(&self.ui.bundle)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::EditorImageImport)?;
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::LoadMap(index) => {
                self.schedule_editor_load(EditorLoadTask::Catalog(index));
                self.ui.editor.map_load.hide();
            }
            EditorCommand::Export => self.ui.editor.map_load.show_export(),
            EditorCommand::ExportMap | EditorCommand::ExportImage => {
                let (extension, target) = if matches!(command, EditorCommand::ExportImage) {
                    ("png", NativeUiFileRequest::EditorImageExport)
                } else {
                    ("msav", NativeUiFileRequest::EditorExport)
                };
                let name = self
                    .ui
                    .editor
                    .editor
                    .tags
                    .get("name")
                    .map_or("unknown", String::as_str);
                let request = FileChooser::export_request(name, extension, &self.ui.bundle)?;
                self.queue_native_ui_file(request, target)?;
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::Playtest => {
                use mindustry::{game::Gamemode, input::Key};
                self.ui.editor.menu_shown = false;
                let Some(map) = self.save_editor_map()? else {
                    return Ok(());
                };
                self.ui_actions.editor_playtest = Some(map.file.clone());
                if self.input.pressed(Key::ShiftLeft) || self.input.pressed(Key::ShiftRight) {
                    let mode = if Gamemode::Survival.valid(map.spawns, map.teams.len()) {
                        Gamemode::Survival
                    } else if Gamemode::Attack.valid(map.spawns, map.teams.len()) {
                        Gamemode::Attack
                    } else {
                        Gamemode::Sandbox
                    };
                    return self.start_editor_playtest(map, mode, None);
                }
                let high_score = self
                    .ui
                    .settings
                    .settings
                    .get_int_or(&map.high_score_key(), 0);
                let preview = self.ui.custom.list.previews.get(&map.reference()).cloned();
                self.ui.custom.play.show(map, preview, high_score);
            }
            EditorCommand::Exit => {
                self.reset_logic()?;
                self.hide_editor_dialog();
                self.ui_actions.editor_playtest = None;
                self.map_render_dirty = true;
            }
            EditorCommand::Generate(command) => self.handle_generate_command(command)?,
        }
        Ok(())
    }

    fn save_editor_map(&mut self) -> Result<Option<mindustry::maps::Map>, Box<dyn Error>> {
        let is_editor = self.logic.state.rules.editor;
        let result = (|| -> Result<Option<mindustry::maps::Map>, Box<dyn Error>> {
            let rules = &mut self.logic.state.rules;
            rules.editor = false;
            rules.allow_edit_rules = false;
            rules.objective_flags.clear();
            for index in 0..rules.objectives.all().len() {
                rules
                    .objectives
                    .get_ref(index as i32)
                    .unwrap()
                    .borrow_mut()
                    .kind
                    .reset();
            }
            self.logic.state.stats = mindustry::game::GameStats::default();
            self.ui.editor.editor.tags.insert(
                "rules".into(),
                mindustry::io::json_io::write(
                    &self.logic.state.rules,
                    &self.content,
                    &self.logic.world.blocks,
                )?,
            );
            self.ui.editor.editor.tags.remove("width");
            self.ui.editor.editor.tags.remove("height");
            self.logic
                .players
                .player_mut(self.local_player_id)
                .set_unit(
                    None,
                    &mut self.logic.world,
                    &mut self.logic.units,
                    &self.logic.state.rules,
                )?;
            let player_unit = self
                .logic
                .units
                .unit_group
                .copy()
                .into_iter()
                .find(|reference| {
                    self.logic
                        .units
                        .resolve_ref(&self.logic.world, reference, None)
                        .spawned_by_core
                });
            if let Some(unit) = player_unit {
                self.logic.units.remove_ref(
                    &mut self.logic.world,
                    &mut self.logic.combat,
                    &unit,
                    None,
                );
            }
            let workshop = match self.ui.editor.validate_save(&self.ui.custom.list.maps) {
                Ok(Some(id)) => {
                    self.ui.editor.editor.tags.insert("steamid".into(), id.to_owned());
                    true
                }
                Ok(None) => false,
                Err("@editor.save.noname") => {
                    self.show_editor_map_info()?;
                    self.post_native(|app| {
                        app.ui.show_error_message("@editor.save.noname");
                        Ok(())
                    });
                    return Ok(None);
                }
                Err(message) => {
                    self.ui.show_error_message(message);
                    return Ok(None);
                }
            };
            let (mut map, previous) = mindustry::maps::maps::prepare_save(
                &mut self.ui.custom.list.maps,
                &self.ui.editor.editor.tags,
                &self.logic.world,
                &self.ui.settings.settings.get_data_directory().join("maps"),
            )?;
            if let Some(previous) = &previous {
                self.dispose_editor_map_preview(previous);
            }
            self.with_save_runtime(|runtime| {
                mindustry::maps::maps::write_map(runtime, &mut map, false)
            })?;
            self.publish_editor_saved_map_preview(&map, previous.as_ref())?;
            let list = &mut self.ui.custom.list;
            let saved = mindustry::maps::maps::finish_save(&mut list.maps, map);
            saved.workshop = workshop;
            let map = saved.clone();
            let maps = std::mem::take(&mut list.maps);
            list.set_maps(maps);
            self.ui.editor.saved_map(&map);
            self.ui.show_info_fade("@editor.saved");
            Ok(Some(map))
        })();
        if result.is_ok() {
            self.ui.editor.menu_shown = false;
            self.ui.editor.saved = true;
            self.logic.state.rules.editor = is_editor;
        }
        result
    }

    fn start_editor_playtest(
        &mut self,
        map: mindustry::maps::Map,
        mode: mindustry::game::Gamemode,
        edited_rules: Option<mindustry::game::Rules>,
    ) -> Result<(), Box<dyn Error>> {
        self.hide_editor_dialog();
        // MapEditorDialog.playtest applies rules before Control.playMap's loadAnd.
        let rules = match edited_rules {
            Some(rules) => rules,
            None => map.apply_rules(
                mode,
                &self.content,
                &mut self.waves,
                &mut self.logic.state.rules.teams,
            )?,
        };
        let path = map.file.clone();
        self.load_and("@loading", move |app| {
            if let Err(error) = app.play_map_with_rules(&path, mode, Some(rules), Some(map)) {
                app.ui.show_error_message(error.to_string());
            }
            Ok(())
        });
        Ok(())
    }

    pub(super) fn resume_after_playtest(&mut self, file: PathBuf) {
        self.ui_actions.editor_playtest = None;
        self.schedule_editor_load(EditorLoadTask::OpenMap(file));
    }

    pub(super) fn resume_editor_playtest(&mut self) -> Result<bool, Box<dyn Error>> {
        let Some(map) = self.logic.state.playtesting_map.clone() else {
            return Ok(false);
        };
        self.reset_logic()?;
        self.resume_after_playtest(map.file);
        Ok(true)
    }

    pub(super) fn schedule_editor_load(&mut self, task: EditorLoadTask) {
        self.load_and("@loading", move |app| {
            app.execute_editor_load(task);
            Ok(())
        });
    }

    fn load_editor_catalog_map(&mut self, index: usize) -> io::Result<()> {
        let map = self.ui.custom.list.maps[index].clone();
        self.load_editor_map_document(&map)
    }

    fn import_editor_file_source(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        if mindustry::io::map_io::is_image(path) {
            self.ui.show_info("@editor.errorimage");
            return Ok(());
        }
        let map = mindustry::io::map_io::create_map(path, true, self.version.build)?;
        self.load_editor_map_document(&map)?;
        Ok(())
    }

    pub(super) fn file_dropped(&self, file: PathBuf) {
        if file.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
            ext.eq_ignore_ascii_case("msav") || ext.eq_ignore_ascii_case("msch")
        }) {
            self.post_native(move |app| {
                if let Err(error) = app.handle_file_import(file) {
                    crate::native_log::error!("Failed to import file: {error}");
                    app.ui.show_exception("@save.import.invalid", error.as_ref());
                }
                Ok(())
            });
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn platform_import_file(&mut self, path: &Path) -> io::Result<()> {
        if let Err(error) = self.handle_file_import(path.to_owned()) {
            crate::native_log::error!("Failed to import file: {error}");
            self.ui.show_exception("@save.import.invalid", error.as_ref());
        }
        Ok(())
    }

    fn handle_file_import(&mut self, file: PathBuf) -> Result<(), Box<dyn Error>> {
        // The extension selects files to handle; the header determines the importer.
        if Schematics::is_schematic(&file) {
            self.ui.schematics.show();
            self.import_schematic_files([file]);
            return Ok(());
        }
        let meta = mindustry::io::save_io::get_meta_file(
            &file,
            &self.content,
            Some(&self.ui.custom.list.maps),
        )?;
        if meta.is_map() {
            if !self.ui.editor_maps.shown() {
                self.show_editor_maps()?;
            }
            if let Err(error) = self.try_import_editor_catalog_map(&file, true) {
                self.show_editor_map_error(error.as_ref());
            }
        } else if meta.rules.sector.is_some() {
            self.ui.show_error_message("@save.nocampaign");
        } else {
            self.hide_editor_dialog();
            if self.ui.editor_maps.shown() {
                self.ui.editor_maps.hide();
            }
            let slot = self.saves.import_save(
                &file,
                &mut self.ui.settings.settings,
                &self.content,
                Some(&self.ui.custom.list.maps),
            )?;
            self.run_load_save(slot)?;
        }
        Ok(())
    }

    fn schematic_command(&mut self, command: SchematicCommand) -> Result<(), Box<dyn Error>> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        use crate::steam_workshop::WorkshopItem;
        match &command {
            SchematicCommand::Use(index) => {
                let visibility = super::visibility(&self.logic);
                let environment = mindustry::world::build::BuildEnvironment {
                    state: &self.logic.state,
                    fog: &self.logic.fog,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                    sun_id: mindustry::content::Planets::SUN,
                };
                let schematic = &self.schematics.all()[*index];
                if let Some(mobile) = &mut self.mobile_input {
                    mobile.input.use_schematic(
                        Rc::clone(schematic),
                        mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y),
                        &mut self.desktop_input.handler,
                        &self.logic.world,
                        &environment,
                        self.logic.network_client,
                        true,
                    );
                } else {
                    self.desktop_input.use_schematic(
                        &schematic.borrow(),
                        self.desktop_input.raw_cursor_world,
                        &self.logic.world,
                        &environment,
                        self.logic.network_client,
                        true,
                    );
                }
            }
            SchematicCommand::ImportClipboard => {
                let text = self.clipboard_text()?.ok_or("@schematic.invalid")?;
                let blocks = &self.logic.world.blocks;
                let schematic = Schematics::read_base64(
                    &text,
                    &self.content,
                    blocks,
                    &|key| {
                        type_io::tech_node_exists(
                            &self.logic,
                            &self.content,
                            &self.planets.all,
                            &self.sector_presets.all,
                            key,
                        )
                    },
                    &|position| self.logic.world.current_build_ref(position),
                    &|id| self.logic.units.unit_ref(id),
                );
                match schematic {
                    Ok(schematic) => {
                        let schematic = self.add_imported_schematic(schematic);
                        self.ui.show_info_fade("@schematic.saved");
                        let index = self.schematic_index(&schematic);
                        self.ui.schematics.show_info(index);
                    }
                    Err(error) => self.ui.show_exception("", &error),
                }
                return Ok(());
            }
            SchematicCommand::ImportFiles => {
                let request = FileChooser::open(["msch"]).submit_multi(&self.ui.bundle)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::SchematicImport)?;
                return Ok(());
            }
            SchematicCommand::ExportClipboard(index) => {
                let text = self.schematics.export_base64(
                    &self.schematics.all()[*index],
                    &self.content,
                    &self.logic.world.blocks,
                    &|reference| {
                        self.logic
                            .world
                            .resolve_building_ref(&self.logic.units, reference, None)
                            .tile
                    },
                )?;
                self.copy_text(&text)?;
                self.ui.show_info_fade("@copied");
            }
            SchematicCommand::ExportFile(index) => {
                let schematic = Rc::clone(&self.schematics.all()[*index]);
                let request = FileChooser::export_request(
                    schematic.borrow().name(),
                    "msch",
                    &self.ui.bundle,
                )?;
                self.queue_native_ui_file(
                    request,
                    NativeUiFileRequest::SchematicExport(schematic),
                )?;
                return Ok(());
            }
            SchematicCommand::SaveMetadata {
                index,
                name,
                description,
            } => {
                let schematic = Rc::clone(&self.schematics.all()[*index]);
                {
                    let mut value = schematic.borrow_mut();
                    value.tags.insert("name".into(), name.clone());
                    value.tags.insert("description".into(), description.clone());
                }
                self.save_schematic_changes(&schematic);
                let index = self.schematic_index(&schematic);
                self.ui.schematics.metadata_saved(index);
                return Ok(());
            }
            SchematicCommand::Delete(index) => {
                let schematic = Rc::clone(&self.schematics.all()[*index]);
                let renderer = &mut self
                    .native
                    .as_mut()
                    .expect("Native UI owns a render window")
                    .renderer;
                self.schematics.remove(&schematic, |schematic| {
                    renderer.dispose_schematic_preview(schematic)
                });
            }
            SchematicCommand::SetLabel {
                index,
                tag,
                present,
            } => {
                let schematic = Rc::clone(&self.schematics.all()[*index]);
                {
                    let value = schematic.borrow();
                    let mut labels = value.labels_mut();
                    if *present {
                        labels.push(tag.clone());
                    } else if let Some(index) = labels.iter().position(|label| label == tag) {
                        labels.remove(index);
                    }
                }
                self.save_schematic_changes(&schematic);
                self.save_schematic_tags()?;
            }
            SchematicCommand::Tags(SchematicTagCommand::Rename { from, to }) if from == to => {
                return Ok(());
            }
            SchematicCommand::Tags(
                SchematicTagCommand::Create { tag, .. } | SchematicTagCommand::Rename { to: tag, .. },
            ) if self.schematic_tags.contains(tag) => {
                self.ui.show_info("@schematic.tagexists");
                return Ok(());
            }
            SchematicCommand::Tags(command) => self.schematic_tag_command(command)?,
            SchematicCommand::Info(text) => self.ui.show_info(text),
            SchematicCommand::Hidden => return Ok(()),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            SchematicCommand::ViewListing(index) => {
                let schematic = Rc::clone(&self.schematics.all()[*index]);
                self.view_workshop_listing(WorkshopItem::Schematic(schematic))?;
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            SchematicCommand::OpenWorkshop => self.workshop.open_workshop()?,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            SchematicCommand::Publish(index) => {
                let schematic = Rc::clone(&self.schematics.all()[*index]);
                self.publish_workshop(WorkshopItem::Schematic(schematic))?;
            }
        }
        self.ui.schematics.command_succeeded(&command);
        Ok(())
    }

    fn save_schematic_tags(&mut self) -> io::Result<()> {
        self.ui
            .settings
            .settings
            .put_json("schematic-tags", &self.schematic_tags)
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(super) fn workshop_schematic_data(
        &mut self,
        schematic: &SchematicHandle,
        id: &str,
    ) -> Result<crate::steam_workshop::WorkshopData, Box<dyn Error>> {
        let tmp = std::path::absolute(self.ui.settings.settings.get_data_directory().join("tmp"))?;
        let value = schematic.borrow();
        std::fs::create_dir_all(&tmp)?;
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        let preview = value.create_steam_preview(id, &tmp, |_, path| {
            renderer
                .save_schematic_preview(schematic, &self.logic.world, &self.logic.units, path)
                .map_err(|error| io::Error::other(error.to_string()))
        })?;
        let folder = value.create_steam_folder(id, &tmp)?;
        Ok(crate::steam_workshop::WorkshopData {
            title: value.steam_title().to_owned(),
            description: Some(value.steam_description().to_owned()),
            tags: vec![value.steam_tag().to_owned()],
            preview,
            folder,
        })
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(super) fn workshop_schematic_set_id(
        &mut self,
        schematic: &SchematicHandle,
        id: Option<&str>,
    ) -> Result<(), Box<dyn Error>> {
        match id {
            Some(id) => {
                schematic.borrow_mut().tags.insert("steamid".into(), id.into());
            }
            None => {
                schematic.borrow_mut().tags.remove(&"steamid".into());
            }
        }
        self.save_schematic_changes(schematic);
        Ok(())
    }

    fn save_schematic_changes(&mut self, schematic: &SchematicHandle) {
        if let Err(error) = self.schematics.save_changes(
            schematic,
            &self.content,
            &self.logic.world.blocks,
            &|reference| {
                self.logic
                    .world
                    .resolve_building_ref(&self.logic.units, reference, None)
                    .tile
            },
        ) {
            self.ui.show_exception("", &error);
        }
    }

    fn add_imported_schematic(&mut self, schematic: Schematic) -> SchematicHandle {
        let schematic = Rc::new(RefCell::new(schematic));
        schematic.borrow_mut().tags.remove(&"steamid".into());
        // Schematic.removeSteamID calls save before Schematics.add. Both source
        // writers report their own exception and retain the same in-memory object.
        self.save_schematic_changes(&schematic);
        let context = SchematicLibraryContext {
            registry: &self.content,
            blocks: &self.logic.world.blocks,
            world: &self.logic.world,
            units: &self.logic.units,
            network_client: self.logic.network_client,
            researched: &self.logic.state.rules.researched,
        };
        if let Err(error) = self.schematics.add(Rc::clone(&schematic), &context) {
            self.ui.show_exception("", &error);
        }
        for tag in schematic.borrow().labels().iter() {
            if !self.schematic_tags.contains(tag) {
                self.schematic_tags.push(tag.clone());
            }
        }
        schematic
    }

    pub(super) fn schematic_index(&self, schematic: &SchematicHandle) -> usize {
        self.schematics
            .all()
            .iter()
            .position(|entry| Rc::ptr_eq(entry, schematic))
            .unwrap()
    }

    fn import_schematic_files(&mut self, files: impl IntoIterator<Item = PathBuf>) {
        let mut last = None;
        for file in files {
            let blocks = &self.logic.world.blocks;
            let schematic = Schematics::read_file(
                &file,
                &self.content,
                blocks,
                &|key| {
                    type_io::tech_node_exists(
                        &self.logic,
                        &self.content,
                        &self.planets.all,
                        &self.sector_presets.all,
                        key,
                    )
                },
                &|position| self.logic.world.current_build_ref(position),
                &|id| self.logic.units.unit_ref(id),
            );
            match schematic {
                Ok(schematic) => last = Some(self.add_imported_schematic(schematic)),
                Err(error) => self.ui.show_exception("", &error),
            }
        }
        if let Some(schematic) = last {
            let index = self.schematic_index(&schematic);
            self.ui.schematics.show_info(index);
        }
    }

    fn schematic_tag_command(&mut self, command: &SchematicTagCommand) -> io::Result<()> {
        match command {
            SchematicTagCommand::Create { tag, schematic } => {
                self.schematic_tags.push(tag.clone());
                self.save_schematic_tags()?;
                if let Some(index) = schematic {
                    let value = Rc::clone(&self.schematics.all()[*index]);
                    value.borrow().labels_mut().push(tag.clone());
                    self.save_schematic_changes(&value);
                    self.save_schematic_tags()?;
                }
                return Ok(());
            }
            SchematicTagCommand::Rename { from, to } => {
                let values = self.schematics.all().to_vec();
                for value in values {
                    if !value.borrow().labels().is_empty() {
                        {
                            let value = value.borrow();
                            let mut labels = value.labels_mut();
                            if let Some(index) = labels.iter().position(|label| label == from) {
                                labels[index] = to.clone();
                            }
                        }
                        self.save_schematic_changes(&value);
                    }
                }
                for tag in &mut self.schematic_tags {
                    if tag == from {
                        *tag = to.clone();
                    }
                }
            }
            SchematicTagCommand::Delete(tag) => {
                let values = self.schematics.all().to_vec();
                for value in values {
                    if !value.borrow().labels().is_empty() {
                        {
                            let value = value.borrow();
                            let mut labels = value.labels_mut();
                            if let Some(index) = labels.iter().position(|label| label == tag) {
                                labels.remove(index);
                            }
                        }
                        self.save_schematic_changes(&value);
                    }
                }
                self.schematic_tags.retain(|label| label != tag);
            }
            SchematicTagCommand::Move { index, offset } => {
                self.schematic_tags
                    .swap(*index, (*index as i32 + offset) as usize);
            }
        }
        self.save_schematic_tags()
    }

    pub(super) fn complete_native_ui_file(
        &mut self,
        purpose: NativeUiFileRequest,
        files: Vec<PathBuf>,
    ) -> Result<(), Box<dyn Error>> {
        let data_command = match &purpose {
            NativeUiFileRequest::DataExport => Some(GameDataCommand::ExportData),
            NativeUiFileRequest::DataImport => Some(GameDataCommand::ImportData),
            NativeUiFileRequest::LogsExport(_) => Some(GameDataCommand::ExportLogs),
            _ => None,
        };
        let result = (|| -> Result<(), Box<dyn Error>> {
            match purpose {
                NativeUiFileRequest::EditorMapsImport => {
                    self.schedule_editor_load(EditorLoadTask::ImportMaps(files))
                }
                NativeUiFileRequest::MapAssets(request) => {
                    self.complete_map_assets_file(request, files)?
                }
                NativeUiFileRequest::EditorImport => {
                    self.schedule_editor_load(EditorLoadTask::File(files[0].clone()))
                }
                NativeUiFileRequest::EditorImageImport => {
                    self.schedule_editor_load(EditorLoadTask::Image(files[0].clone()))
                }
                NativeUiFileRequest::EditorExport => {
                    let mut map = self
                        .ui
                        .editor
                        .editor
                        .create_map(&self.logic.world, files[0].clone());
                    self.with_save_runtime(|runtime| {
                        mindustry::maps::maps::write_map(runtime, &mut map, true)
                    })?;
                }
                NativeUiFileRequest::EditorImageExport => {
                    let terrain = mindustry::io::map_io::write_image(&self.logic.world);
                    image::save_buffer_with_format(
                        &files[0],
                        &terrain.pixels,
                        terrain.width,
                        terrain.height,
                        image::ColorType::Rgba8,
                        image::ImageFormat::Png,
                    )?;
                }
                NativeUiFileRequest::SchematicImport => {
                    self.ui.schematics.import_files_selected();
                    self.import_schematic_files(files);
                }
                NativeUiFileRequest::ConsoleScript => {
                    self.run_console_script(&std::fs::read_to_string(&files[0])?)?;
                }
                NativeUiFileRequest::UiPreview => self.ui.menus.open_preview(files[0].clone()),
                NativeUiFileRequest::SchematicExport(schematic) => {
                    self.schematics.export_file(
                        &schematic,
                        &files[0],
                        &self.content,
                        &self.logic.world.blocks,
                        &|reference| {
                            self.logic
                                .world
                                .resolve_building_ref(&self.logic.units, reference, None)
                                .tile
                        },
                    )?;
                }
                NativeUiFileRequest::ModsImport => self.import_mod_files(&files)?,
                NativeUiFileRequest::DataExport => {
                    self.ui.settings.settings.force_save()?;
                    self.ui.settings.export_data(&files[0])?;
                }
                NativeUiFileRequest::DataImport => {
                    self.ui.settings.import_data(&files[0])?;
                    self.ui.settings.clear_map_previews()?;
                    self.saves.reset_save();
                    self.reset_logic()?;
                    self.ui_actions.exit_requested = true;
                }
                NativeUiFileRequest::LogsExport(text) => std::fs::write(&files[0], text)?,
            };
            Ok(())
        })();
        if let Some(command) = data_command {
            match &result {
                Ok(()) => self.ui.game_data.operation_completed(&command),
                Err(error) if matches!(command, GameDataCommand::ImportData) => {
                    self.ui.game_data.operation_cancelled();
                    if error.downcast_ref::<io::Error>().is_some_and(|error| {
                        matches!(
                            error.kind(),
                            io::ErrorKind::InvalidInput
                                | io::ErrorKind::InvalidData
                                | io::ErrorKind::UnexpectedEof
                        )
                    }) {
                        self.ui.show_error_message("@data.invalid");
                    } else {
                        crate::native_log::error!("{error}");
                        self.ui.show_exception("", error.as_ref());
                    }
                    return Ok(());
                }
                Err(error) => {
                    self.ui.game_data.operation_cancelled();
                    self.ui.show_exception("", error.as_ref());
                    return Ok(());
                }
            }
        }
        result
    }

    fn post_network_info_once(&self, key: &'static str, message: &'static str) {
        if !self.ui.menu.platform.steam {
            self.post_native(move |app| {
                if !app.ui.settings.settings.get_bool_or(key, false) {
                    app.ui.show_info(message);
                    app.ui.settings.settings.put(key, SettingValue::Bool(true));
                }
                Ok(())
            });
        }
    }

    fn set_player_name(&mut self, name: String) -> io::Result<()> {
        self.logic.players.player_mut(self.local_player_id).name = Some(name.clone());
        self.ui.join.name = name.clone();
        self.ui.host.name = name.clone();
        self.ui
            .settings
            .settings
            .put("name", SettingValue::String(name));
        self.ui.settings.settings.autosave()
    }

    pub(crate) fn discover_lan(&mut self, generation: u64) -> io::Result<()> {
        match arc_net_provider::discover_servers(6567, Duration::from_secs(3)) {
            Ok(receiver) => {
                self.ui_actions.discovery = Some((generation, receiver));
                Ok(())
            }
            Err(error) => {
                self.ui.join.finish_discovery(generation, Err(error.to_string()));
                Err(error)
            }
        }
    }

    fn join_command(&mut self, command: JoinCommand) -> Result<(), Box<dyn Error>> {
        match command {
            JoinCommand::Name(name) => self.set_player_name(name)?,
            JoinCommand::Info(message) => self.ui.show_info(message),
            JoinCommand::ChooseColor => self
                .ui
                .show_player_color(self.logic.players.player(self.local_player_id).color),
            JoinCommand::AddressDraft(ip) => self
                .ui
                .settings
                .settings
                .put("ip", SettingValue::String(ip)),
            JoinCommand::SaveServers(servers) => {
                self.ui.settings.settings.put_json("servers", &servers)?;
            }
            JoinCommand::Setting { key, value } => self
                .ui
                .settings
                .settings
                .put(key, SettingValue::Bool(value)),
            JoinCommand::Discover { generation } => {
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                if let Some(provider) = &self.steam_net {
                    provider.discover(generation);
                } else {
                    self.discover_lan(generation)?;
                }
                #[cfg(any(target_os = "android", target_os = "ios"))]
                self.discover_lan(generation)?;
            }
            JoinCommand::Ping {
                generation,
                index,
                ip,
                port,
            } => {
                if let Err(error) =
                    self.start_server_ping(generation, PingTarget::Saved(index), ip, port)
                {
                    self.ui
                        .join
                        .ping_result(generation, index, Err(error.to_string()));
                    return Err(error.into());
                }
            }
            JoinCommand::RefreshCommunity { generation } => {
                self.refresh_community_servers(generation)?
            }
            JoinCommand::PreConnect { source, host } => {
                let mut event = mindustry::game::event_type::ClientPreConnectEvent { host };
                self.fire_network_event(&mut event)?;
                for command in self.ui.join.finish_pre_connect(
                    source,
                    event.host,
                    &self.ui.settings.settings,
                    &self.ui.bundle,
                    &mut self.ui.menus,
                ) {
                    self.join_command(command)?;
                }
            }
            JoinCommand::Connect { ip, port } => {
                let player = self.logic.players.player_mut(self.local_player_id);
                player.name = Some(self.ui.join.name.clone());
                player.color = self.ui.join.color;
                let port = u16::try_from(port).map_err(|error| {
                    self.ui.join.connection_failed(error.to_string());
                    io::Error::new(io::ErrorKind::InvalidInput, error)
                })?;
                self.begin_native_connect(ip, port);
            }
            JoinCommand::CancelConnect => {
                self.cancel_native_connect()?;
            }
        }
        self.ui.settings.settings.autosave()?;
        Ok(())
    }

    fn host_command(&mut self, command: HostCommand) -> Result<(), Box<dyn Error>> {
        match command {
            HostCommand::Info(message) => self.ui.show_info(message),
            HostCommand::Name(name) => {
                self.set_player_name(name)?;
                self.sync_native_player_list();
            }
            HostCommand::ChooseColor => self
                .ui
                .show_player_color(self.logic.players.player(self.local_player_id).color),
            HostCommand::Port(port) => self
                .ui
                .settings
                .settings
                .put("port", SettingValue::Int(port)),
            HostCommand::FriendsOnly(value) => self
                .ui
                .settings
                .settings
                .put("steampublichost2", SettingValue::Bool(!value)),
            HostCommand::Host { port } => self.begin_native_host(port),
        }
        self.ui.settings.settings.autosave()?;
        Ok(())
    }

    pub(super) fn start_reconnect_ping(&mut self, generation: u64, ip: String, port: i32) {
        // JoinDialog's exception callback leaves the repeating timer in place.
        let _ = self.start_server_ping(generation, PingTarget::Reconnect, ip, port);
    }

    fn start_server_ping(
        &mut self,
        generation: u64,
        target: PingTarget,
        ip: String,
        port: i32,
    ) -> io::Result<()> {
        let (sender, result) = mpsc::channel();
        thread::Builder::new()
            .name("Mindustry server ping".into())
            .spawn(move || {
                let _ = sender.send(ping_server(&ip, port));
            })?;
        self.ui_actions.pings.push(ServerPing {
            generation,
            target,
            result,
        });
        Ok(())
    }

    fn server_cache_file(&self) -> PathBuf {
        self.ui
            .settings
            .settings
            .get_data_directory()
            .join("server_list.json")
    }

    pub(super) fn set_community_servers_enabled(&mut self, enabled: bool) -> io::Result<()> {
        self.ui.join.community_enabled = enabled;
        self.ui.join.default_servers.clear();
        self.ui_actions.community.fetched = false;
        self.ui_actions.community.pending = None;
        self.fetch_community_catalog()
    }

    fn fetch_community_catalog(&mut self) -> io::Result<()> {
        let catalog = &self.ui_actions.community;
        if !self.ui.join.community_enabled || catalog.fetched || catalog.pending.is_some() {
            return Ok(());
        }
        let path = self.server_cache_file();
        if catalog.cached.is_none() && path.exists() {
            let cache = std::fs::read_to_string(path)
                .map_err(Box::<dyn Error>::from)
                .and_then(|text| JoinDialog::parse_server_string(&text));
            self.ui_actions.community.cached = Some(match cache {
                Ok(groups) => groups,
                Err(error) => {
                    crate::native_log::error!("Failed to load cached server file: {error}");
                    Vec::new()
                }
            });
        }
        let (sender, result) = mpsc::channel();
        let bleeding_edge = self.version.kind == "bleeding-edge" || self.ui.join.force_be_servers;
        thread::Builder::new()
            .name("Mindustry community servers".into())
            .spawn(move || {
                let result =
                    fetch_community_servers(bleeding_edge).map_err(|error| error.to_string());
                let _ = sender.send(result);
            })?;
        self.ui_actions.community.pending = Some(result);
        Ok(())
    }

    fn refresh_community_servers(&mut self, generation: u64) -> io::Result<()> {
        self.ui_actions
            .pings
            .retain(|ping| !matches!(ping.target, PingTarget::Community(_)));
        self.fetch_community_catalog()?;
        let catalog = &self.ui_actions.community;
        // Until a fetch succeeds the original list includes both cache and mod entries.
        let mut groups = Vec::new();
        if !catalog.fetched {
            if let Some(cached) = &catalog.cached {
                groups.extend_from_slice(cached);
            }
        }
        groups.extend_from_slice(&self.ui.join.default_servers);
        let servers = self
            .ui
            .join
            .set_community_groups(groups, &self.ui.settings.settings);
        for (group, server) in servers {
            self.start_server_ping(
                generation,
                PingTarget::Community(group),
                server.ip,
                server.port,
            )?;
        }
        Ok(())
    }

    fn poll_community_catalog(&mut self) {
        let Some(receiver) = &self.ui_actions.community.pending else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Community server worker ended before its result".into())
            }
        };
        self.ui_actions.community.pending = None;
        match result {
            Ok(CommunityFetch { text, groups }) => {
                if let Err(error) = std::fs::write(self.server_cache_file(), text) {
                    crate::native_log::error!("Failed to write server cache: {error}");
                }
                self.ui.join.default_servers.extend(groups);
                self.ui_actions.community.fetched = true;
            }
            Err(error) => crate::native_log::error!("Failed to fetch community servers: {error}"),
        }
    }

    fn administration_command(&mut self, command: AdministrationCommand) -> io::Result<()> {
        let changed = command.apply(&mut self.net_server.admins);
        if let AdministrationCommand::Unadmin(uuid) = &command {
            for handle in self.logic.players.player_group.handles() {
                let player = self.logic.players.resolve_handle_mut(&handle);
                if !player.local && player.uuid() == *uuid {
                    player.admin = false;
                }
            }
        } else if changed {
            self.with_simulation(mindustry::core::net_server::dispatch_administration_events)?;
        }
        match self
            .net_server
            .admins
            .force_save(&mut self.ui.settings.settings)
        {
            Ok(()) => {
                self.ui.admins.operation_completed(&self.net_server.admins);
                self.ui.bans.operation_completed(&self.net_server.admins);
                Ok(())
            }
            Err(error) => {
                self.ui.admins.operation_failed(error.to_string());
                self.ui.bans.operation_failed(error.to_string());
                Err(error)
            }
        }
    }

    fn import_mod_files(&mut self, files: &[PathBuf]) -> Result<(), Box<dyn Error>> {
        let result = (|| -> Result<(), Box<dyn Error>> {
            for file in files {
                if let Err(error) = self.import_installed_mod(file, true) {
                    let message = if error.to_string().to_lowercase().contains("writable dex") {
                        "@error.moddex"
                    } else {
                        ""
                    };
                    self.ui.show_exception(message, error.as_ref());
                    crate::native_log::error!("[Mods] {error}");
                }
            }
            self.ui.settings.settings.force_save()?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.ui.mods.operation_completed(
                    &self.mods,
                    &self.ui.settings.settings,
                    &self.version,
                );
                Ok(())
            }
            Err(error) => {
                self.ui.mods.operation_failed(error.to_string());
                Err(error)
            }
        }
    }

    fn game_data_command(&mut self, command: GameDataCommand) -> Result<(), Box<dyn Error>> {
        self.ui.game_data.pending = Some(command.clone());
        let result = (|| -> Result<bool, Box<dyn Error>> {
            match &command {
                GameDataCommand::ExportData => {
                    let request = FileChooser::export_request(
                        "mindustry-data-export",
                        "zip",
                        &self.ui.bundle,
                    )?;
                    self.queue_native_ui_file(request, NativeUiFileRequest::DataExport)?;
                    return Ok(false);
                }
                GameDataCommand::ImportData => {
                    let request = FileChooser::open(["zip"]).submit(&self.ui.bundle)?;
                    self.queue_native_ui_file(request, NativeUiFileRequest::DataImport)?;
                    return Ok(false);
                }
                GameDataCommand::ExportLogs => {
                    let logs = self.ui.settings.get_logs()?;
                    if logs.is_empty() {
                        self.ui.show_info("@crash.none");
                        return Ok(true);
                    } else {
                        let request = FileChooser::export_request("logs", "txt", &self.ui.bundle)?;
                        self.queue_native_ui_file(request, NativeUiFileRequest::LogsExport(logs))?;
                    }
                    return Ok(false);
                }
                GameDataCommand::OpenFolder => {
                    self.open_url(
                        &self
                            .ui
                            .settings
                            .settings
                            .get_data_directory()
                            .to_string_lossy(),
                    )?;
                }
                GameDataCommand::ClearAll => {
                    self.clear_all_game_data()?;
                    self.ui_actions.exit_requested = true;
                }
                GameDataCommand::ClearSaves => self.clear_game_saves()?,
                GameDataCommand::ClearResearch => self.clear_game_research(None)?,
                GameDataCommand::ClearCampaign => self.clear_game_campaign(None)?,
                GameDataCommand::ClearPlanetResearch { planet } => {
                    self.clear_game_research(Some(planet))?
                }
                GameDataCommand::ClearPlanetCampaign { planet } => {
                    self.clear_game_campaign(Some(planet))?
                }
            }
            if matches!(
                command,
                GameDataCommand::ClearSaves
                    | GameDataCommand::ClearCampaign
                    | GameDataCommand::ClearPlanetCampaign { .. }
            ) {
                self.ui.settings.settings.force_save()?;
            }
            Ok(true)
        })();
        match result {
            Ok(true) => self.ui.game_data.operation_completed(&command),
            Ok(false) => {}
            Err(error) => {
                self.ui.game_data.operation_cancelled();
                self.ui.show_exception("", error.as_ref());
            }
        }
        Ok(())
    }

    fn controls_command(&mut self, command: ControlsCommand) -> io::Result<()> {
        match command {
            ControlsCommand::SetBinding { binding, value } => self.bindings.set(binding, value),
            ControlsCommand::SaveBinding(binding) => {
                self.bindings.all()[binding].save(&mut self.ui.settings.settings);
            }
            ControlsCommand::ResetBinding(binding) => self.bindings.reset(binding),
            ControlsCommand::ResetBindings => self.bindings.reset_all(),
        }
        self.bindings.save(&mut self.ui.settings.settings)
    }

    fn clear_game_research(&mut self, planet_name: Option<&str>) -> io::Result<()> {
        use mindustry::{
            content::runtime_context::RuntimeTechContext,
            ctype::{ContentKey, ContentType, RuntimeUnlockContext},
        };
        let planet = planet_name.map(|name| {
            self.planets
                .all
                .iter()
                .find(|planet| planet.name == name)
                .expect("Game-data planet selection names canonical content")
                .id
        });
        self.universe
            .clear_loadout_info(&mut self.ui.settings.settings, self.logic.world.items.len());
        let nodes = self
            .tech_tree
            .all
            .iter()
            .copied()
            .filter(|&node| {
                planet.is_none_or(|planet| {
                    self.tech_tree.get(node).root_node
                        == self.planets.all[planet as usize].tech_tree
                })
            })
            .collect::<Vec<_>>();
        {
            let mut context = RuntimeTechContext {
                world: &mut self.logic.world,
                units: &mut self.logic.units,
                weathers: &mut self.logic.weather.definitions,
                planets: &mut self.planets,
                presets: &mut self.sector_presets,
                settings: &mut self.ui.settings.settings,
                bundle: Some(&self.ui.bundle),
            };
            for node in nodes {
                self.tech_tree.get_mut(node).reset(&mut context);
            }
        }
        let mut context = RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.logic.network_client,
            settings: &mut self.ui.settings.settings,
            unlocked_event: |content| self.unlock_events.push(content),
        };
        let visibility = super::visibility(&self.logic);
        let database = mindustry::ui::dialogs::database_context::DatabaseContext {
            logic: &self.logic,
            planets: &self.planets,
            presets: &self.sector_presets,
            registry: &self.content,
            visibility: &visibility,
            advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
        };
        let tab = planet.map(|id| mindustry::ctype::ContentValue::Other(ContentKey {
            content_type: ContentType::Planet,
            id,
        }));
        for key in database.keys() {
            let content = database.content(key);
            if tab.as_ref().is_none_or(|tab| content.database_tabs.contains(tab)) {
                content.clear_unlock(&mut context);
            }
        }
        self.ui.settings.settings.remove("unlocks");
        self.ui.settings.settings.force_save()
    }

    fn mods_command(&mut self, command: ModsCommand) -> Result<(), Box<dyn Error>> {
        let result = (|| -> Result<bool, Box<dyn Error>> {
            match command {
                ModsCommand::ImportFiles => {
                    let request =
                        FileChooser::open(["zip", "jar"]).submit_multi(&self.ui.bundle)?;
                    self.queue_native_ui_file(request, NativeUiFileRequest::ModsImport)?;
                    return Ok(false);
                }
                ModsCommand::SetEnabled { name, enabled } => {
                    self.mods
                        .set_enabled(&name, enabled, &mut self.ui.settings.settings)?;
                }
                ModsCommand::Remove { name } => {
                    let removed = self.mods.remove_mod(&name);
                    self.release_java_commands()?;
                    removed?;
                    self.dispose_mod_icon(&name);
                }
                ModsCommand::RestoreFailed => {
                    let names = self
                        .mods
                        .mods
                        .iter()
                        .filter(|loaded| loaded.failed(&self.ui.settings.settings))
                        .map(|loaded| loaded.name.clone())
                        .collect::<Vec<_>>();
                    for name in names {
                        self.mods
                            .set_enabled(&name, true, &mut self.ui.settings.settings)?;
                    }
                }
                ModsCommand::OpenFolder(path) => self.open_url(&path.to_string_lossy())?,
                ModsCommand::OpenUri(uri) => self.open_url(&uri)?,
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                ModsCommand::ViewWorkshop(name) => {
                    self.view_workshop_listing(crate::steam_workshop::WorkshopItem::Mod(name))?;
                    return Ok(false);
                }
                ModsCommand::Browse => {
                    let commands = self.ui.mod_browser.show(
                        &self.mods,
                        &self.ui.settings.settings,
                        &self.version,
                    );
                    for command in commands {
                        self.mod_browser_command(command)?;
                    }
                    return Ok(false);
                }
                ModsCommand::RequestGithub => {
                    let last_repo = self.ui.settings.settings.get_string_or("lastmod", "");
                    self.ui.menus.import_github(last_repo.to_owned());
                    return Ok(false);
                }
                ModsCommand::ImportGithub(text) => {
                    let text = text.trim_matches(|c: char| c <= ' ').replace(' ', "");
                    let repo = text.strip_prefix("https://github.com/").unwrap_or(&text);
                    self.ui.mods.busy = true;
                    self.import_github_mod(repo.to_owned())?;
                    return Ok(false);
                }
                ModsCommand::Reinstall { repo, is_java } => {
                    self.mod_browser_command(mindustry::ui::dialogs::mod_browser_dialog::ModBrowserCommand::ViewReleases {
                        repo, is_java, reinstall: true,
                    })?;
                    return Ok(false);
                }
                ModsCommand::ViewContent(name) => {
                    let loaded = self
                        .mods
                        .mods
                        .iter()
                        .find(|loaded| loaded.name == name)
                        .unwrap();
                    let visibility = super::visibility(&self.logic);
                    let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        registry: &self.content,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                    };
                    self.ui.mod_content.show(loaded, &context);
                    self.ui.mod_content.resume_pointer(self.input.pointer);
                    return Ok(false);
                }
                ModsCommand::Reload => {
                    self.reload_mods();
                    return Ok(false);
                }
                ModsCommand::Update(update) => {
                    self.update_installed_mods(vec![update])?;
                    return Ok(false);
                }
                ModsCommand::UpdateAll(updates) => {
                    self.update_installed_mods(updates)?;
                    return Ok(false);
                }
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                ModsCommand::Publish(name) => {
                    self.publish_workshop(crate::steam_workshop::WorkshopItem::Mod(name))?;
                    return Ok(false);
                }
                #[cfg(any(target_os = "android", target_os = "ios"))]
                ModsCommand::Publish(_) | ModsCommand::ViewWorkshop(_) => {
                    unreachable!("The workshop controls are unavailable on mobile")
                }
            }
            self.ui.settings.settings.force_save()?;
            Ok(true)
        })();
        match result {
            Ok(true) => self.ui.mods.operation_completed(
                &self.mods,
                &self.ui.settings.settings,
                &self.version,
            ),
            Ok(false) => {}
            Err(error) => {
                self.ui.mods.operation_failed(error.to_string());
                return Err(error);
            }
        }
        Ok(())
    }

    fn player_list_command(&mut self, command: PlayerListCommand) -> Result<(), Box<dyn Error>> {
        let result = (|| -> Result<(), Box<dyn Error>> {
            match command {
                PlayerListCommand::ShowAdmins => {
                    self.ui.admins.sync(&self.net_server.admins);
                    self.ui.admins.show();
                }
                PlayerListCommand::ShowBans => {
                    self.ui.bans.sync(&self.net_server.admins);
                    self.ui.bans.show();
                }
                PlayerListCommand::Spectate(id) => {
                    let player = self.logic.players.player(id);
                    if !player.dead(&self.logic.world, &self.logic.units) {
                        let reference = player.unit.as_ref().unwrap().clone();
                        let position = self.desktop_input.spectate(
                            reference,
                            &self.logic.world,
                            &self.logic.units,
                        );
                        self.camera.x = position.x;
                        self.camera.y = position.y;
                        let text = self
                            .ui
                            .bundle
                            .format("viewplayer", &[player.name.as_deref().unwrap()]);
                        self.ui.show_info_fade_duration(text, 1.0);
                    }
                }
                PlayerListCommand::AdminRequest {
                    player,
                    action,
                    team,
                } => {
                    self.submit_admin_request(player, action, team)?;
                }
                PlayerListCommand::SetAdmin { player, admin } => {
                    let player = self.logic.players.player_mut(player);
                    let connection = player.con.as_ref().ok_or("Player is no longer connected")?.borrow();
                    if admin {
                        self.net_server
                            .admins
                            .admin_player(&connection.uuid, &connection.usid);
                    } else {
                        self.net_server.admins.unadmin_player(&connection.uuid);
                    }
                    player.admin = admin;
                    self.net_server
                        .admins
                        .force_save(&mut self.ui.settings.settings)?;
                }
                PlayerListCommand::RequestVoteKick { player, name } => {
                    let message = self.ui.bundle.format("votekick.reason.message", &[&name]);
                    self.ui.menus.vote_kick_reason(player, message);
                }
                PlayerListCommand::VoteKick { player, reason } => {
                    let id = player.id();
                    // A replacement connection with the same network ID is not
                    // the player whose row opened this prompt.
                    if self.logic.players.player_group.get_by_id(id).as_ref() == Some(&player) {
                        self.submit_chat_message(&format!("/votekick #{id} {reason}"))?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(error) = &result {
            self.ui.players.request_failed(error.to_string());
        }
        result
    }

    fn chat_command(&mut self, command: ChatCommand) -> Result<(), Box<dyn Error>> {
        let result = match command {
            ChatCommand::OpenMobile => {
                self.ui.menus.chat_text_input();
                self.sync_native_text_focus();
                Ok(())
            }
            ChatCommand::ScheduleSend => {
                self.run_native_after(2.0, |app| {
                    let renderer = &app.native.as_ref().unwrap().renderer;
                    let commands = app.ui.chat
                        .finish_send(renderer.font_metrics(), renderer.content_icons())
                        .map_err(io::Error::other)?;
                    app.sync_native_text_focus();
                    for command in commands {
                        if let Err(error) = app.chat_command(command) {
                            app.ui.show_error_message(error.to_string());
                        }
                    }
                    Ok(())
                });
                Ok(())
            }
            ChatCommand::SendMessage(message) => self.send_client_chat(&message),
            ChatCommand::PingLocation { x, y, text } => self.submit_location_ping(x, y, Some(&text)),
        };
        if let Err(error) = &result {
            self.ui.chat.send_failed(error.to_string());
        }
        result.map_err(Into::into)
    }

    pub(super) fn loadout_command(&mut self, command: LoadoutCommand) {
        match command {
            LoadoutCommand::PostHide => {
                let owner = self.ui.active_loadout_owner().unwrap();
                // LoadoutDialog's escape/back listener uses Core.app.post(this::hide).
                self.post_native(move |app| {
                    match owner {
                        LoadoutOwner::Game => app.ui.hide_game_loadout(),
                        LoadoutOwner::Custom => app.ui.custom.play.hide_loadout(),
                        LoadoutOwner::Editor => {
                            app.ui.editor.info_rules.hide_loadout(&mut app.logic.state.rules);
                            app.ui.editor.saved = false;
                        }
                        LoadoutOwner::Launch => {
                            let view = mindustry::ui::dialogs::research_dialog::CampaignView {
                                logic: &app.logic,
                                planets: &app.planets,
                                presets: &app.sector_presets,
                                tree: &app.tech_tree,
                                bundle: &app.ui.bundle,
                            };
                            let mut services = mindustry::ui::dialogs::launch_loadout_dialog::LaunchLoadoutServices {
                                universe: &mut app.universe,
                                settings: &mut app.ui.settings.settings,
                                registry: &app.content,
                                schematics: &app.schematics,
                                loadouts: &app.loadouts,
                                debug_select: app.ui.planet_dialog.debug_select,
                            };
                            app.ui.planet_dialog.loadouts.hide_resources(&view, &mut services)?;
                        }
                    }
                    Ok(())
                });
            }
            LoadoutCommand::Edit { index, item, amount } => {
                let owner = self.ui.active_loadout_owner().unwrap();
                let name = self.logic.world.items[item as usize].localized_name.clone();
                self.ui.menus.loadout_amount(owner, index, name, amount);
            }
            LoadoutCommand::SetAmount { owner, index, text } => {
                if let Err(capacity) = self.ui.loadout_mut(owner).set_amount(index, &text) {
                    self.ui.show_info(self.ui.bundle.format("configure.invalid", &[&capacity.to_string()]));
                }
            }
        }
    }

    pub(super) fn menu_command(&mut self, command: MenuCommand) -> Result<(), Box<dyn Error>> {
        match command {
            MenuCommand::CheckBeUpdate => self.check_be_update(true)?,
            MenuCommand::DownloadBeBuild(build) => self.download_be_build(build)?,
            #[cfg(any(target_os = "android", target_os = "ios"))]
            MenuCommand::ConnectServer { host, port } => {
                let player = self.logic.players.player(self.local_player_id);
                let name = player.name.as_deref().unwrap();
                if name.trim().is_empty() {
                    self.ui.show_info("@noname");
                } else {
                    self.ui.join.name = name.to_owned();
                    self.ui.join.color = player.color;
                    for command in self.ui.join.connect_to(host, port, &self.ui.bundle) {
                        self.join_command(command)?;
                    }
                }
            }
            MenuCommand::SaveDialog(kind, command) => self.handle_save_command(kind, command)?,
            MenuCommand::Loadout(command) => self.loadout_command(command),
            MenuCommand::PlayerList(command) => self.player_list_command(command)?,
            MenuCommand::Mods(command) => self.mods_command(command)?,
            MenuCommand::EditorMaps(command) => self.editor_maps_command(command)?,
            MenuCommand::MapAssets(command) => self.map_assets_command(command)?,
            MenuCommand::MapProcessors(command) => self.map_processors_command(command)?,
            MenuCommand::Logic(command) => self.handle_native_logic_dialog(command)?,
            MenuCommand::Join(confirmation) => {
                for command in self.ui.join.confirm(confirmation, &self.ui.bundle) {
                    self.join_command(command)?;
                }
            }
            MenuCommand::Administration(command) => self.administration_command(command)?,
            MenuCommand::GameData(command) => self.game_data_command(command)?,
            MenuCommand::MenuChoose { menu_id, option } => {
                self.submit_menu_choice(menu_id, option)?
            }
            MenuCommand::TextInputResult {
                text_input_id,
                text,
            } => {
                self.submit_text_input_result(text_input_id, text.as_deref())?;
            }
            MenuCommand::SaveSchematic(save) => self.save_selected_schematic(save)?,
            MenuCommand::Schematic(command) => self.schematic_command(command)?,
            MenuCommand::PingLocation { map_position, text } => {
                let icons = self.native.as_ref().unwrap().renderer.content_icons();
                let text = mindustry::ui::format::format_icons(&text, icons);
                self.send_pointer_ping(map_position, Some(&text))?;
            }
            MenuCommand::RunConsole(text) => self.submit_console(&text),
            MenuCommand::Chat(text) => {
                let renderer = &self.native.as_ref().unwrap().renderer;
                let commands = self.ui.chat.finish_mobile(
                    text,
                    renderer.font_metrics(),
                    renderer.content_icons(),
                )?;
                self.sync_native_text_focus();
                for command in commands {
                    self.chat_command(command)?;
                }
            }
            MenuCommand::Pause(confirmation) => {
                use mindustry::ui::dialogs::{
                    paused_dialog::PauseConfirmation, planet_dialog::PlanetCommand,
                };
                // Quit runs the shared exit-save callback before BaseDialog.hidden;
                // abandon hides first, then schedules destruction of the sector cores.
                if confirmation == PauseConfirmation::Quit {
                    self.ui.inventory.force_hide();
                    self.run_exit_save(true)?;
                }
                if self.ui.paused_dialog.close(self.logic.state.is_game(), self.net.active()) {
                    self.with_simulation(|logic, services| {
                        logic.set_state(mindustry::core::State::Playing, services)
                    })?;
                }
                if let PauseConfirmation::Abandon(sector) = confirmation {
                    self.handle_planet_command(PlanetCommand::AbandonSector(sector))?;
                }
            }
            MenuCommand::Planet(command) => self.handle_planet_command(command)?,
            MenuCommand::PreviewResult(result) => self.ui.show_info(result.to_string()),
            MenuCommand::MenuBuilderChoose {
                menu_id,
                mut result,
            } => {
                self.submit_menu_builder_choice(menu_id, &mut result)?;
            }
            MenuCommand::OpenUri(uri) => self.open_url(&uri)?,
            MenuCommand::CopyToClipboard(text) => self.copy_text(&text)?,
        }
        Ok(())
    }

    /// Also called synchronously by the one game-over task immediately after show().
    pub(super) fn restart_command(&mut self, command: RestartCommand) -> io::Result<()> {
        match command {
            RestartCommand::Won => {
                self.fire_native_ui_event(&mut mindustry::game::event_type::WinEvent)?
            }
            RestartCommand::Lost => {
                self.fire_native_ui_event(&mut mindustry::game::event_type::LoseEvent)?
            }
            RestartCommand::ContinueCampaign(previous) => {
                self.ui.restart.hide(&mut self.ui.hud.shown);
                self.show_campaign()?;
                let planet = &self.planets.all[previous.planet as usize];
                let sector = &planet.sectors[previous.id as usize];
                if planet.allow_campaign_rules
                    && sector.info.attempts >= 2
                    && planet.campaign_rules.difficulty == mindustry::game::Difficulty::Normal
                    && self.ui.settings.settings.get_bool_once("difficultyguide")
                {
                    self.run_native_after(10.0, move |app| {
                        app.ui.difficulty_guide.show(previous.planet);
                        Ok(())
                    });
                }
            }
            RestartCommand::Disconnect => {
                self.reset_logic()?;
                self.net.close_server()?;
                self.net_client.disconnect_no_reset(&mut self.net)?;
                self.ui.restart.hide(&mut self.ui.hud.shown);
                self.with_simulation(|logic, services| {
                    logic.set_state(mindustry::core::State::Menu, services)
                })?;
            }
            RestartCommand::Menu => {
                self.ui.restart.hide(&mut self.ui.hud.shown);
                if !self
                    .resume_editor_playtest()
                    .map_err(|error| io::Error::other(error.to_string()))?
                {
                    self.reset_logic()?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn fire_native_ui_event<E: 'static>(&mut self, event: &mut E) -> io::Result<()> {
        self.with_simulation(|logic, services| {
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
            frame.fire_combat_event(
                &mut logic.world,
                &mut logic.units,
                &mut logic.combat,
                event,
                None,
                None,
                None,
            )
        })
    }

    fn execute_editor_load(&mut self, task: EditorLoadTask) {
        let result: Result<(), Box<dyn Error>> = match task {
            EditorLoadTask::EditInGame => self.edit_in_game().map_err(Into::into),
            EditorLoadTask::SectorGenerateStart { sector, seed } => {
                // Original button loadAnd calls apply(), which schedules a
                // second loadAnd, then hides the options dialog.
                self.schedule_editor_load(EditorLoadTask::GenerateSector { sector, seed });
                self.ui.editor.sector_generate.hide();
                Ok(())
            }
            EditorLoadTask::GenerateSector { sector, seed } => {
                self.apply_editor_sector(sector, seed)
            }
            EditorLoadTask::NewMap(name) => self.make_editor_map(name),
            EditorLoadTask::Resize(size) => self.resize_editor_map(size).map_err(Into::into),
            EditorLoadTask::OpenMap(path) => self.open_editor_map_file(&path),
            EditorLoadTask::ImportMaps(files) => {
                for path in files {
                    if let Err(error) = self.try_import_editor_catalog_map(&path, false) {
                        self.show_editor_map_error(error.as_ref());
                    }
                }
                Ok(())
            }
            EditorLoadTask::Catalog(index) => {
                self.load_editor_catalog_map(index).map_err(Into::into)
            }
            EditorLoadTask::File(path) => {
                if let Err(error) = self.import_editor_file_source(&path) {
                    self.show_editor_map_error(error.as_ref());
                }
                Ok(())
            }
            EditorLoadTask::Image(path) => self.import_editor_image(&path),
        };
        if let Err(error) = result {
            crate::native_log::error!("[Editor] {error}");
            self.ui.show_exception("@editor.errorload", error.as_ref());
        }
    }

    pub(super) fn native_ui_file_cancelled(&mut self, purpose: NativeUiFileRequest) {
        match purpose {
            NativeUiFileRequest::ModsImport => self.ui.mods.busy = false,
            NativeUiFileRequest::DataExport
            | NativeUiFileRequest::DataImport
            | NativeUiFileRequest::LogsExport(_) => {
                self.ui.game_data.operation_cancelled();
            }
            _ => {}
        }
    }

    fn handle_script_ui_request(&mut self, request: ScriptUiRequest) -> io::Result<()> {
        match request {
            ScriptUiRequest::ConsoleOpened => {
                self.fire_native_trigger(mindustry::game::event_type::Trigger::OpenConsole)
            }
            ScriptUiRequest::ChatMessage(message) => {
                crate::native_network::present_command(&mut self.ui.chat, self.audio.as_mut(), message);
                Ok(())
            }
            ScriptUiRequest::Settings(request) => {
                request.apply(&mut self.ui.settings);
                Ok(())
            }
            ScriptUiRequest::SettingChanged { callback, value, label } => {
                let mut scripts = self.scripts.take().unwrap();
                let result = scripts.dispatch_setting_callback(
                    &mut self.script_host(scripts.event_hub()),
                    callback,
                    value,
                    label,
                );
                self.scripts = Some(scripts);
                result
            }
            ScriptUiRequest::UiHotReload => {
                let request = FileChooser::open(["msui"])
                    .submit(&self.ui.bundle)
                    .map_err(io::Error::other)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::UiPreview)
            }
        }
    }

    pub(super) fn update_native_ui(&mut self) {
        if let Some(scripts) = &self.scripts {
            let hub = scripts.event_hub();
            hub.set_input_state(&self.input);
            let requests = hub.take_ui_requests();
            for request in requests {
                if let Err(error) = self.handle_script_ui_request(request) {
                    self.ui.show_exception("", &error);
                }
            }
        }
        self.poll_mod_catalog();
        self.poll_be_control();
        self.poll_community_catalog();
        if let Some((generation, receiver)) = &self.ui_actions.discovery {
            loop {
                match receiver.try_recv() {
                    Ok(DiscoveryEvent::Host(host)) => {
                        self.ui.join.add_local_host(*generation, host);
                    }
                    Ok(DiscoveryEvent::Done) => {
                        self.ui.join.finish_discovery(*generation, Ok(()));
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.ui_actions.discovery = None;
                        break;
                    }
                }
            }
        }
        let mut ping_results = Vec::new();
        self.ui_actions
            .pings
            .retain(|ping| match ping.result.try_recv() {
                Ok(result) => {
                    ping_results.push((
                        ping.generation,
                        ping.target,
                        result.map_err(|error| error.to_string()),
                    ));
                    false
                }
                Err(mpsc::TryRecvError::Empty) => true,
                Err(mpsc::TryRecvError::Disconnected) => {
                    ping_results.push((
                        ping.generation,
                        ping.target,
                        Err("Server ping worker ended before its result".into()),
                    ));
                    false
                }
            });
        for (generation, target, result) in ping_results {
            match target {
                PingTarget::Saved(index) => self.ui.join.ping_result(generation, index, result),
                PingTarget::Community(group) => {
                    if let Ok(host) = result {
                        self.ui.join.add_community_host(generation, group, host);
                    }
                }
                PingTarget::Reconnect => {
                    for command in
                        self.ui
                            .join
                            .reconnect_ping_result(generation, result, &self.ui.bundle)
                    {
                        if let Err(error) = self.join_command(command) {
                            self.ui.join.connection_failed(error.to_string());
                        }
                    }
                }
            }
        }
    }
}

fn ping_server(ip: &str, port: i32) -> io::Result<Host> {
    let port =
        u16::try_from(port).map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let resolver = mindustry::net::dns::DnsResolver::system()?;
    mindustry::net::dns::ping_host_name(ip, port, &resolver)
}

fn fetch_community_servers(bleeding_edge: bool) -> Result<CommunityFetch, Box<dyn Error>> {
    let file = if bleeding_edge {
        "servers_be.json"
    } else {
        "servers_v8.json"
    };
    let urls = [
        format!("https://raw.githubusercontent.com/Anuken/MindustryServerList/master/{file}"),
        format!("https://cdn.jsdelivr.net/gh/anuken/mindustryserverlist/{file}"),
    ];
    let mut failures = Vec::new();
    for url in urls {
        match ureq::get(&url)
            .call()
            .and_then(|mut response| response.body_mut().read_to_string())
        {
            Ok(text) => {
                let groups = JoinDialog::parse_server_string(&text)?;
                return Ok(CommunityFetch { text, groups });
            }
            Err(error) => failures.push(format!("{url}: {error}")),
        }
    }
    Err(failures.join("\n").into())
}
