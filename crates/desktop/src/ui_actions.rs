// Source: core/src/mindustry/editor/MapEditorDialog.java
// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java
// Source: core/src/mindustry/ui/dialogs/JoinDialog.java
// Source: core/src/mindustry/ui/dialogs/HostDialog.java
// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: core/src/mindustry/ui/dialogs/ModsDialog.java
// Source: core/src/mindustry/ui/fragments/PlayerListFragment.java
// Source: core/src/mindustry/ui/fragments/ChatFragment.java
// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/ui/dialogs/GameOverDialog.java
// Source: core/src/mindustry/ui/dialogs/CampaignCompleteDialog.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
//! Application-thread consumers of UI commands. Mutable game state remains in Application.
use mindustry::{
    arc::settings::SettingValue,
    core::Version,
    game::{Schematic, SchematicBlockKind, SchematicHandle, SchematicLibraryContext, Schematics},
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
            game_data_dialog::GameDataCommand, host_dialog::HostCommand, join_dialog::JoinCommand,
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
    time::{Duration, Instant},
};

pub enum NativeUiFileRequest {
    EditorMapsImport,
    MapAssets(crate::map_assets_editor::MapAssetsFileRequest),
    EditorImport,
    EditorImageImport,
    EditorExport,
    EditorImageExport,
    SchematicImport,
    SchematicExport {
        schematic: SchematicHandle,
        index: usize,
    },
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
    generation: u64,
    result: Receiver<Result<Vec<ServerGroup>, String>>,
}

pub(super) enum EditorLoadTask {
    EditInGame,
    Resize(mindustry::editor::map_resize_dialog::MapResizeValues),
    SectorGenerateStart { sector: mindustry::type_::SectorId, seed: i32 },
    GenerateSector { sector: mindustry::type_::SectorId, seed: i32 },
    NewMap(String),
    OpenMap(PathBuf),
    ImportMaps(Vec<PathBuf>),
    Catalog(usize),
    File(PathBuf),
    Image(PathBuf),
    Export {
        dialog: Box<dyn crate::client_services::PendingFileDialog>,
        request: NativeUiFileRequest,
        files: Vec<PathBuf>,
    },
}

#[derive(Default)]
pub struct NativeUiState {
    pub editor_audio: crate::map_asset_audio::MapAssetAudioState,
    pub map_processors: crate::map_processors_editor::MapProcessorsNative,
    discovery: Option<(u64, Receiver<DiscoveryEvent>)>,
    pings: Vec<ServerPing>,
    community: Option<CommunityFetch>,
    difficulty_guides: Vec<(Instant, mindustry::ContentId)>,
    editor_loads: Vec<(Instant, EditorLoadTask)>,
    pub editor_playtest: Option<PathBuf>,
    pub exit_requested: bool,
}

impl super::Application {
    /// Called once after the canonical mod/content startup sequence.
    pub(super) fn initialize_native_ui(
        &mut self,
        workshop_schematics: &[PathBuf],
    ) -> io::Result<()> {
        self.bindings.load(&self.ui.settings.settings)?;
        if let Err(error) = mindustry::ui::dialogs::join_dialog::SavedServer::import_legacy(
            &mut self.ui.settings.settings,
        ) {
            eprintln!("Error importing server-list: {error}");
        }
        self.ui
            .join
            .load(&self.ui.settings.settings, &Version::current());
        self.ui.host.load(&self.ui.settings.settings);
        self.ui.mods.capabilities.github = true;
        self.ui.mods.capabilities.browser = true;
        self.ui.mods.capabilities.reload = true;
        self.ui.mods.capabilities.view_content = true;
        self.ui.set_rule_planets(&self.planets);
        self.ui.game_data.set_planets(&self.planets);
        let mut mod_files = Vec::new();
        for loaded in self.mods.ordered_mods() {
            let directory = loaded.root.join("schematics");
            if directory.exists() {
                for entry in std::fs::read_dir(directory)? {
                    let entry = entry?;
                    if !entry.file_type()?.is_dir() {
                        mod_files.push((loaded.name.clone(), entry.path()));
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
            researched: &self.logic.state.rules.borrow().researched,
            tech_node: &|key| mindustry::content::runtime_context::read_tech_node(
                &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                &self.planets.all, &self.sector_presets.all, key,
            ),
        };
        let report = self.schematics.load(
            &self.loadouts,
            workshop_schematics,
            &mod_files,
            &context,
            |reference| SchematicBlockKind::for_block(blocks.resolve(reference)),
        )?;
        for (path, error) in report.failures {
            eprintln!("[Schematics] {}: {error}", path.display());
        }
        for schematic in self.schematics.all() {
            for tag in schematic.borrow().labels.borrow().iter() {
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
            UiAction::OpenWiki(uri) => {
                self.with_simulation(|logic, services| {
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                        event_owners: mindustry::core::simulation_events::EventOwners::default(),
                        detached_turrets: Vec::new(),
                        weather: &mut logic.weather,
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    frame.fire_trigger(
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        mindustry::game::event_type::Trigger::OpenWiki,
                    )
                })?;
                return Ok(Some(UiAction::OpenUri(uri)));
            }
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
                                &text, &self.content, &self.logic.units,
                                self.native.as_ref().unwrap().renderer.font_metrics(),
                            ) {
                                eprintln!("[Waves] {error}");
                                self.ui.show_error_message("@waves.invalid");
                            }
                        }
                    }
                    WaveInfoCommand::Info(text) => self.ui.show_info_fade(text),
                    WaveInfoCommand::Error(text) => self.ui.show_error_message(text),
                    WaveInfoCommand::TextField(_) => unreachable!("WaveInfo text commands route through the native field dispatcher"),
                }
            }
            UiAction::Database => {
                let visibility = super::visibility(&self.logic);
                self.ui.database.show(&mindustry::ui::dialogs::database_context::DatabaseContext {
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
                    .load(&self.ui.settings.settings, &Version::current());
                self.ui.join.network_active = self.net.active();
                self.ui.join.show();
                self.ui.join.show_info_once(&mut self.ui.settings.settings);
                for command in self.ui.join.refresh() {
                    if let Err(error) = self.join_command(command) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
            }
            UiAction::PauseCommand(PauseCommand::HostServer) => {
                self.ui.host.load(&self.ui.settings.settings);
                self.ui.host.show();
                self.ui.host.show_info_once(&mut self.ui.settings.settings);
            }
            UiAction::PauseCommand(PauseCommand::DisconnectQuietly) => {
                self.cancel_native_connect()?
            }
            UiAction::PauseCommand(PauseCommand::SetFriendsOnly(value)) => {
                self.ui
                    .settings
                    .settings
                    .put("steampublichost2", SettingValue::Bool(!value));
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
                    mindustry::ui::dialogs::mod_content_dialog::ModContentDialog::content_counts(&context),
                );
                self.ui
                    .mods
                    .sync(&self.mods, &self.ui.settings.settings, &Version::current());
                self.ui.mods.show();
                self.refresh_mod_updates()?;
            }
            UiAction::Schematics => self.ui.schematics.show(),
            UiAction::SaveCapturedSchematic => self.ui.schematics.show_capture_save(
                self.input_controller.last_schematic().unwrap().clone(),
            ),
            UiAction::Editor => {
                self.show_editor_maps()?;
            }
            UiAction::PlayMap { path, mode }
                if self.ui.editor.shown
                    && self.ui_actions.editor_playtest.as_ref() == Some(&path) =>
            {
                let testing = self.ui.custom.play.last_map.as_ref().unwrap().clone();
                self.play_map(&path, mode)?;
                self.logic.state.playtesting_map = Some(testing);
                self.ui.editor.hide_completed();
            }
            UiAction::PauseCommand(PauseCommand::CustomizeRules) => {
                self.ui.show_game_rules(
                    &self.logic.state,
                    &self.content,
                    &self.logic.world.blocks,
                    &|reference| {
                        self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile
                    },
                    &mindustry::io::json_io::JsonReadContext {
                        building: &|position| self.logic.world.current_build_ref(position),
                        marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(
                            &self.native.as_ref().unwrap().renderer,
                        ),
                        unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
                    },
                )?;
            }
            UiAction::PauseCommand(PauseCommand::ResumeEditing) => {
                self.run_exit_save(true)?;
            }
            UiAction::PauseCommand(PauseCommand::ResumeAfterPlaytest) => {
                self.resume_editor_playtest()?;
            }
            UiAction::MapAssetsCommand(mindustry::editor::map_assets_dialog::MapAssetsCommand::Guide) => {
                return Ok(Some(UiAction::OpenUri("https://mindustrygame.github.io/wiki/datapatches/".into())));
            }
            UiAction::MapAssetsCommand(command) => self.map_assets_command(command)?,
            UiAction::MapObjectivesCommand(command) => return self.handle_map_objectives(command),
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
            UiAction::AdministrationCommand(command) => self.administration_command(command)?,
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
            UiAction::RulesPlanet(id) => self.ui.apply_rules_planet(
                id,
                &self.planets,
                &self.content,
                &mindustry::io::json_io::JsonReadContext {
                    building: &|position| self.logic.world.current_build_ref(position),
                    marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(
                        &self.native.as_ref().unwrap().renderer,
                    ),
                    unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
                },
            ),
            UiAction::RulesReset => self.ui.reset_rules(
                &self.logic.state, &self.content, &self.logic.world.blocks, &mut self.waves,
                &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
                &mindustry::io::json_io::JsonReadContext {
                    building: &|position| self.logic.world.current_build_ref(position),
                    marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer),
                    unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
                },
            )?,
            UiAction::ControlsCommand(command) => self.controls_command(command)?,
            UiAction::SettingsCommand(command) => match command {
                SettingsCommand::Controls => self.ui.controls.show(
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                ),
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
                self.ui.settings.settings.force_save()?;
            }
            UiAction::SetPlayerTeamEditor(team) => self.submit_editor_team(team)?,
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
            EditorCommand::ToggleGrid => self.ui.editor.grid = !self.ui.editor.grid,
            EditorCommand::EditInGame => self.schedule_editor_in_game(),
            EditorCommand::SectorGenerate => self.show_sector_generate(),
            EditorCommand::Assets => self.show_editor_assets()?,
            EditorCommand::Resize => self.show_map_resize(),
            EditorCommand::Info => self.show_editor_map_info()?,
            EditorCommand::Locales => {
                let text = self.ui.editor.editor.tags.get("locales").map(String::as_str).unwrap_or("{}");
                let parsed = mindustry::editor::map_locales_model::MapLocalesModel::read_json(text);
                let (locales, error) = match parsed {
                    Ok(locales) => (locales, None),
                    Err(error) => (mindustry::type_::MapLocales::default(), Some(error)),
                };
                let configured = self.ui.settings.settings.get_string("locale").unwrap();
                let system_language = self.ui.system_locale.split('_').next().unwrap();
                let selected = mindustry::type_::MapLocales::current_locale(configured, system_language).to_owned();
                let names = self.ui.language.locales.iter().map(|name| (
                    name.clone(), mindustry::ui::dialogs::language_dialog::LanguageDialog::get_display_name(name),
                )).collect();
                let raw_locale = configured.to_owned();
                let renderer = &self.native.as_ref().unwrap().renderer;
                let visibility = super::visibility(&self.logic);
                let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                    logic: &self.logic, planets: &self.planets, presets: &self.sector_presets,
                    registry: &self.content, visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                };
                let mut icons: Vec<(String,String)> = mindustry::editor::map_locale_icons::CODES.iter()
                    .map(|(name, code)| ((*name).to_owned(),code.to_string())).collect();
                let mut regions = std::collections::HashMap::new();
                for kind in [mindustry::ctype::ContentType::Item,mindustry::ctype::ContentType::Block,
                    mindustry::ctype::ContentType::Liquid,mindustry::ctype::ContentType::Status,mindustry::ctype::ContentType::Unit] {
                    for key in context.keys().into_iter().filter(|key| key.content_type==kind) {
                        let content = context.content(key);
                        if let Some(region) = &content.ui_icon {
                            if mindustry::graphics::draw::RegionSource::is_found(renderer,region) {
                                let value = renderer.content_icons().unicode(&content.name).map_or('\0',|c|c).to_string();
                                regions.insert(value.clone(),region.clone());
                                icons.push((content.localized_name.clone(),value));
                            }
                        }
                    }
                }
                for team in mindustry::game::Team::base_teams() {
                    let name=format!("team-{}",team.name);
                    if mindustry::graphics::draw::RegionSource::has_region(renderer,&name) {
                        let value=team.emoji().to_string();
                        regions.insert(value.clone(),mindustry::graphics::draw::RegionSource::region(renderer,&name));
                        icons.push((team.localized(&self.ui.bundle).to_owned(),value));
                    }
                }
                self.ui.editor.locales.show(locales, selected, names);
                self.ui.editor.locales.set_configured_locale(raw_locale);
                self.ui.editor.locales.set_icons(icons);
                self.ui.editor.locales.set_icon_regions(regions);
                self.ui.editor.menu_shown = false;
                if let Some(error) = error { self.ui.show_error_message(error); }
            }
            EditorCommand::Waves => {
                let clipboard = self.clipboard_text()?;
                self.ui.wave_info.set_clipboard_available(clipboard.as_deref());
                self.ui.wave_info.show(
                    &self.logic.state.rules.borrow(), &mut self.waves, &self.content,
                    &self.logic.units, self.input.pointer, self.native.as_ref().unwrap().renderer.font_metrics(),
                ).map_err(io::Error::other)?;
                self.ui.editor.menu_shown = false;
                self.sync_native_modal_pause()?;
            }
            EditorCommand::Save => {
                self.save_editor_map()?;
            }
            EditorCommand::Import => self.ui.editor.map_load.show_import(),
            EditorCommand::ImportMap => {
                self.prepare_editor_map_previews()?;
                self.ui.editor.map_load.show();
                self.ui.editor.map_load.import_shown = false;
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::ImportFile => {
                let request = FileChooser::open(["msav"]).submit(&self.ui.bundle)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::EditorImport)?;
                self.ui.editor.map_load.import_shown = false;
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::ImportImage => {
                let request = FileChooser::open(["png"]).submit(&self.ui.bundle)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::EditorImageImport)?;
                self.ui.editor.map_load.import_shown = false;
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::LoadMap(index) => {
                self.schedule_editor_load(EditorLoadTask::Catalog(index));
                self.ui.editor.map_load.hide();
            }
            EditorCommand::Export => self.ui.editor.map_load.show_export(),
            command @ (EditorCommand::ExportFile | EditorCommand::ExportImage) => {
                let image = matches!(command, EditorCommand::ExportImage);
                let name = self
                    .ui
                    .editor
                    .editor
                    .tags
                    .get("name")
                    .map_or("unknown", String::as_str);
                let request = FileChooser::export_request(
                    name, if image { "png" } else { "msav" }, &self.ui.bundle,
                )?;
                self.queue_native_ui_file(request, if image {
                    NativeUiFileRequest::EditorImageExport
                } else {
                    NativeUiFileRequest::EditorExport
                })?;
                self.ui.editor.map_load.export_shown = false;
                self.ui.editor.menu_shown = false;
            }
            EditorCommand::Playtest => {
                self.ui.editor.menu_shown = false;
                let map = self.save_editor_map()?;
                self.ui_actions.editor_playtest = Some(map.file.clone());
                if self.input.pressed(mindustry::input::Key::ShiftLeft)
                    || self.input.pressed(mindustry::input::Key::ShiftRight)
                {
                    use mindustry::game::Gamemode;
                    let mode = if Gamemode::Survival.valid(map.spawns, map.teams.len()) {
                        Gamemode::Survival
                    } else if Gamemode::Attack.valid(map.spawns, map.teams.len()) {
                        Gamemode::Attack
                    } else {
                        Gamemode::Sandbox
                    };
                    let path = map.file.clone();
                    self.ui.editor.hide_completed();
                    self.play_map_with_rules(&path, mode, None, Some(map))?;
                    if self.logic.world.is_invalid_map() {
                        self.resume_editor_playtest()?;
                    }
                } else {
                    self.ui.custom.play.show(map, None);
                }
            }
            EditorCommand::Exit => {
                self.reset_logic()?;
                self.ui.editor.hide_completed();
                self.ui_actions.editor_playtest = None;
                self.map_render_dirty = true;
            }
            EditorCommand::CopyFilters => {
                let text = self.ui.editor.generate.copy_text(&self.content, &self.logic.world.blocks)?;
                self.copy_text(&text)?;
                self.ui.show_info_fade("@copied");
            }
            EditorCommand::PasteFilters => {
                let text = self.clipboard_text()?.ok_or("@filters.invalid")?;
                self.ui
                    .editor
                    .generate
                    .paste_text(&text, &self.content, &self.logic.world)?;
            }
        }
        Ok(())
    }

    fn save_editor_map(&mut self) -> Result<mindustry::maps::Map, Box<dyn Error>> {
        let is_editor = self.logic.state.rules.borrow().editor;
        let mut validation_failed = false;
        let result = (|| -> Result<mindustry::maps::Map, Box<dyn Error>> {
            {
                let mut rules = self.logic.state.rules.borrow_mut();
                rules.editor = false;
                rules.allow_edit_rules = false;
                rules.objective_flags.clear();
                for index in 0..rules.objectives.all().len() {
                    rules.objectives.get_ref(index as i32).unwrap().borrow_mut().kind.reset();
                }
            }
            self.logic.state.stats = mindustry::game::GameStats::default();
            self.ui.editor.editor.tags.insert(
                "rules".into(),
                mindustry::io::json_io::write(
                    &*self.logic.state.rules.borrow(),
                    &self.content,
                    &self.logic.world.blocks,
                    &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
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
                    &self.logic.state.rules.borrow(),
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
                self.with_simulation(|logic, services| {
                    logic.units.remove_ref(
                        &mut logic.world,
                        &mut logic.combat,
                        services,
                        &unit,
                        None,
                    );
                    Ok(())
                })?;
            }
            if let Err(message) = self.ui.editor.validate_save(&self.ui.custom.list.maps) {
                validation_failed = true;
                self.ui.editor.menu_shown = false;
                self.ui.editor.saved = true;
                return Err(message.into());
            }
            let name = self.ui.editor.editor.tags["name"].trim();
            let workshop = self
                .ui
                .custom
                .list
                .maps
                .iter()
                .find(|map| map.name().eq_ignore_ascii_case(name))
                .and_then(|map| map.tags.get("steamid"))
                .cloned();
            if let Some(id) = &workshop {
                self.ui
                    .editor
                    .editor
                    .tags
                    .insert("steamid".into(), id.clone());
            }
            let mut map = mindustry::maps::maps::prepare_save(
                &self.ui.custom.list.maps,
                &self.ui.editor.editor.tags,
                &self.logic.world,
                &self.ui.settings.settings.get_data_directory().join("maps"),
            )?;
            self.with_save_runtime(|runtime| {
                mindustry::maps::maps::write_map(runtime, &mut map, false)
            })?;
            map.workshop = workshop.is_some();
            let previous = self.ui.custom.list.maps.iter()
                .find(|previous| previous.name() == map.name()).map(|map| map.reference());
            if let Some(previous) = &previous {
                self.dispose_editor_map_preview(previous);
            }
            self.publish_editor_saved_map_preview(&map, previous.as_ref())?;
            mindustry::maps::maps::finish_save(&mut self.ui.custom.list.maps, map.clone());
            self.ui.editor.saved_map(&map);
            self.ui.show_info_fade("@editor.saved");
            Ok(map)
        })();
        if result.is_ok() || validation_failed {
            self.logic.state.rules.borrow_mut().editor = is_editor;
        }
        result
    }

    pub(super) fn resume_editor_playtest(&mut self) -> Result<bool, Box<dyn Error>> {
        let Some(map) = self.logic.state.playtesting_map.clone() else {
            return Ok(false);
        };
        self.reset_logic()?;
        self.import_editor_map(&map.file)?;
        self.ui_actions.editor_playtest = None;
        Ok(true)
    }

    pub(super) fn schedule_editor_load(&mut self, task: EditorLoadTask) {
        self.ui.loading.show("@loading");
        // UI.loadAnd -> Time.runTask(7f), using the existing native Timer wall clock.
        self.ui_actions.editor_loads.push((Instant::now() +
            Duration::from_millis((7.0_f32 / 60.0 * 1000.0) as u64), task));
    }

    pub(super) fn editor_export_pending(&self) -> bool {
        self.ui_actions.editor_loads.iter()
            .any(|(_, task)| matches!(task, EditorLoadTask::Export { .. }))
    }

    fn load_editor_catalog_map(&mut self, index: usize) -> io::Result<()> {
        self.with_ui_maps_simulation(|editor, _, maps, logic, services| {
            let map = &maps[index];
            let registry = services.registry;
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                players: &mut logic.players, effects: &mut logic.effects,
                spawner: &mut logic.spawner, unit_physics: &mut logic.physics, services,
            };
            let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
            let stone = logic.world.block_ref(mindustry::content::Blocks::STONE);
            editor.editor.begin_edit_map(&mut logic.world, registry, map, stone,
                &mut logic.combat, &mut access, &mut frame)
        })?;
        self.map_render_dirty = true;
        Ok(())
    }

    fn import_editor_file_source(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        if mindustry::io::map_io::is_image(path) {
            self.ui.show_info("@editor.errorimage");
            return Ok(());
        }
        let map = mindustry::io::map_io::create_map(path, true, Version::current().build)?;
        self.with_editor_simulation(|editor, logic, services| {
            let registry = services.registry;
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                players: &mut logic.players, effects: &mut logic.effects,
                spawner: &mut logic.spawner, unit_physics: &mut logic.physics, services,
            };
            let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
            let stone = logic.world.block_ref(mindustry::content::Blocks::STONE);
            editor.editor.begin_edit_map(&mut logic.world, registry, &map,
                stone, &mut logic.combat, &mut access, &mut frame)
        })?;
        self.map_render_dirty = true;
        Ok(())
    }

    fn import_editor_map(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        if mindustry::io::map_io::is_image(path) {
            return Err("@editor.errorimage".into());
        }
        let map = mindustry::io::map_io::read_map_info(path, &self.logic.world, &self.content)?;
        self.logic.state.rules = mindustry::game::RulesRef::new(map.rules(&self.content, &mut self.waves, &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal })?);
        self.logic.units.rules = self.logic.state.rules.clone();
        self.logic.world.processors.rules = self.logic.state.rules.clone();
        self.with_editor_simulation(|editor, logic, services| {
            let registry = services.registry;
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
            let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
            editor.begin_edit_map(
                &mut logic.world,
                registry,
                &map,
                &mut logic.combat,
                &mut access,
                &mut frame,
            )
        })?;
        self.map_render_dirty = true;
        Ok(())
    }

    fn schematic_command(&mut self, command: SchematicCommand) -> Result<(), Box<dyn Error>> {
        match &command {
            SchematicCommand::CreateCaptured { name } => {
                if let Some(index) = self.schematics.all().iter().position(|entry| entry.borrow().name() == name.as_str()) {
                    self.ui.schematics.confirm_capture_replace(self.schematics.all()[index].clone());
                    return Ok(());
                }
                let schematic = self.ui.schematics.captured_schematic().clone();
                {
                    let mut value = schematic.borrow_mut();
                    value.tags.insert("name".into(), name.clone());
                    value.tags.insert("description".into(), String::new());
                }
                let result = {
                    let rules = self.logic.state.rules.borrow();
                    let context = SchematicLibraryContext {
                        registry: &self.content,
                        blocks: &self.logic.world.blocks,
                        world: &self.logic.world,
                        units: &self.logic.units,
                        network_client: self.logic.network_client,
                        researched: &rules.researched,
                        tech_node: &|key| mindustry::content::runtime_context::read_tech_node(
                            &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                            &self.planets.all, &self.sector_presets.all, key,
                        ),
                    };
                    self.schematics.add(schematic.clone(), &context)
                };
                if let Err(error) = result {
                    self.ui.show_error_message(error.to_string());
                }
                self.ui.show_info_fade("@schematic.saved");
                let index = self.schematics.all().iter().position(|entry| Rc::ptr_eq(entry, &schematic)).unwrap();
                self.ui.schematics.capture_saved(index);
                // InputHandler.showSchematicSave fires after add and showInfo. Every
                // listener receives the same object retained by input and the library.
                self.fire_native_ui_event(&mut mindustry::game::event_type::SchematicCreateEvent::new(schematic))?;
                return Ok(());
            }
            SchematicCommand::ReplaceCaptured => {
                let target = self.ui.schematics.capture_replacement().clone();
                let schematic = self.ui.schematics.captured_schematic().clone();
                let result = {
                    let rules = self.logic.state.rules.borrow();
                    let context = SchematicLibraryContext {
                        registry: &self.content,
                        blocks: &self.logic.world.blocks,
                        world: &self.logic.world,
                        units: &self.logic.units,
                        network_client: self.logic.network_client,
                        researched: &rules.researched,
                        tech_node: &|key| mindustry::content::runtime_context::read_tech_node(
                            &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                            &self.planets.all, &self.sector_presets.all, key,
                        ),
                    };
                    let renderer = &mut self.native.as_mut().unwrap().renderer;
                    self.schematics.overwrite(&target, &schematic, &context,
                        |schematic| renderer.dispose_schematic_preview(schematic))
                };
                if let Err(error) = result {
                    self.ui.show_error_message(error.to_string());
                }
                self.ui.show_info_fade("@schematic.saved");
                let index = self.schematics.all().iter().position(|entry| Rc::ptr_eq(entry, &target)).unwrap();
                self.ui.schematics.capture_saved(index);
                return Ok(());
            }
            SchematicCommand::Use(index) => {
                let visibility = super::visibility(&self.logic);
                let environment = mindustry::world::build::BuildEnvironment {
                    state: &self.logic.state,
                    fog: &self.logic.fog,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                    sun_id: mindustry::content::Planets::SUN,
                };
                self.input_controller.use_schematic(
                    self.schematics.all()[*index].clone(),
                    mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y),
                    &self.logic.world,
                    &environment,
                    self.logic.network_client,
                    true,
                );
            }
            SchematicCommand::ImportClipboard => {
                let text = self.clipboard_text()?.ok_or("@schematic.invalid")?;
                let blocks = &self.logic.world.blocks;
                let schematic = Schematics::read_base64(
                    &text, &self.content, blocks,
                    |reference| SchematicBlockKind::for_block(blocks.resolve(reference)),
                    &|position| self.logic.world.build_at(position).map(mindustry::world::Building::object_ref),
                    &|id| self.logic.units.unit_ref(id),
                    &self.logic.world.team_entries,
                    &|key| mindustry::content::runtime_context::read_tech_node(
                        &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                        &self.planets.all, &self.sector_presets.all, key,
                    ),
                )?;
                let schematic = self.add_imported_schematic(schematic);
                self.schematic_imported(&schematic);
                return Ok(());
            }
            SchematicCommand::ImportFiles => {
                let request = FileChooser::open(["msch"]).submit_multi(&self.ui.bundle)?;
                self.queue_native_ui_file(request, NativeUiFileRequest::SchematicImport)?;
                return Ok(());
            }
            SchematicCommand::ExportClipboard(index) => {
                let text = self
                    .schematics
                    .export_base64(
                        &self.schematics.all()[*index],
                        &self.content,
                        &self.logic.world.blocks,
                        &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
                    )?;
                self.copy_text(&text)?;
                self.ui.show_info_fade("@copied");
            }
            SchematicCommand::ExportFile(index) => {
                let schematic = Rc::clone(&self.schematics.all()[*index]);
                let request = FileChooser::export_request(
                    &schematic.borrow().name(),
                    "msch",
                    &self.ui.bundle,
                )?;
                self.queue_native_ui_file(
                    request,
                    NativeUiFileRequest::SchematicExport {
                        schematic,
                        index: *index,
                    },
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
                let index = self.schematics.all().iter()
                    .position(|entry| Rc::ptr_eq(entry, &schematic)).unwrap();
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
                    let mut labels = value.labels.borrow_mut();
                    if *present {
                        labels.push(tag.clone());
                    } else if let Some(index) = labels.iter().position(|label| label == tag) {
                        labels.remove(index);
                    }
                }
                self.save_schematic_changes(&schematic);
                self.save_schematic_tags()?;
            }
            SchematicCommand::Tags(command) => self.schematic_tag_command(command)?,
            SchematicCommand::Info(text) => self.ui.show_info(text),
            SchematicCommand::Hidden => return Ok(()),
            SchematicCommand::ViewListing(index) => {
                let schematic = self.schematics.all()[*index].borrow();
                let tags = schematic.tags.borrow();
                let id = &tags["steamid"];
                self.services.open_uri(&format!(
                    "https://steamcommunity.com/sharedfiles/filedetails/?id={id}"
                ))?;
            }
            SchematicCommand::OpenWorkshop => {
                self.services.open_uri("https://steamcommunity.com/app/1127400/workshop/")?;
            }
            SchematicCommand::Publish(_) => {
                return Err(
                    "Steam Workshop publishing requires the Steam platform provider".into(),
                );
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

    fn save_schematic_changes(&mut self, schematic: &SchematicHandle) {
        if let Err(error) = self.schematics.save_changes(
            schematic,
            &self.content,
            &self.logic.world.blocks,
            &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
        ) {
            self.ui.show_error_message(error.to_string());
        }
    }

    fn add_imported_schematic(&mut self, schematic: Schematic) -> SchematicHandle {
        let schematic = Rc::new(RefCell::new(schematic));
        schematic.borrow_mut().tags.remove("steamid");
        // Schematic.removeSteamID calls save before Schematics.add. Both source
        // writers report their own exception and retain the same in-memory object.
        self.save_schematic_changes(&schematic);
        let context = SchematicLibraryContext {
            registry: &self.content,
            blocks: &self.logic.world.blocks,
            world: &self.logic.world,
            units: &self.logic.units,
            network_client: self.logic.network_client,
            researched: &self.logic.state.rules.borrow().researched,
            tech_node: &|key| mindustry::content::runtime_context::read_tech_node(
                &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                &self.planets.all, &self.sector_presets.all, key,
            ),
        };
        if let Err(error) = self.schematics.add(Rc::clone(&schematic), &context) {
            self.ui.show_error_message(error.to_string());
        }
        schematic
    }

    fn schematic_imported(&mut self, schematic: &SchematicHandle) {
        for tag in schematic.borrow().labels.borrow().iter() {
            if !self.schematic_tags.contains(tag) {
                self.schematic_tags.push(tag.clone());
            }
        }
        let index = self
            .schematics
            .all()
            .iter()
            .position(|entry| Rc::ptr_eq(entry, schematic))
            .unwrap();
        self.ui.schematics.imported(index);
    }

    fn schematic_tag_command(&mut self, command: &SchematicTagCommand) -> io::Result<()> {
        match command {
            SchematicTagCommand::Create { tag, schematic } => {
                self.schematic_tags.push(tag.clone());
                self.save_schematic_tags()?;
                if let Some(index) = schematic {
                    let value = Rc::clone(&self.schematics.all()[*index]);
                    value.borrow_mut().labels.push(tag.clone());
                    self.save_schematic_changes(&value);
                    self.save_schematic_tags()?;
                }
                return Ok(());
            }
            SchematicTagCommand::Rename { from, to } => {
                let values = self.schematics.all().to_vec();
                for value in values {
                    if !value.borrow().labels.is_empty() {
                        {
                            let value = value.borrow();
                            let mut labels = value.labels.borrow_mut();
                            if let Some(index) = labels.iter().position(|label| label == from)
                            {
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
                    if !value.borrow().labels.is_empty() {
                        {
                            let value = value.borrow();
                            let mut labels = value.labels.borrow_mut();
                            if let Some(index) = labels.iter().position(|label| label == tag)
                            {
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
                NativeUiFileRequest::EditorMapsImport => self.schedule_editor_load(EditorLoadTask::ImportMaps(files)),
                NativeUiFileRequest::MapAssets(request) => self.complete_map_assets_file(request, files)?,
                NativeUiFileRequest::EditorImport => self.schedule_editor_load(EditorLoadTask::File(files[0].clone())),
                NativeUiFileRequest::EditorImageImport => self.schedule_editor_load(EditorLoadTask::Image(files[0].clone())),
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
                    use image::ImageEncoder;
                    let image = mindustry::io::map_io::write_image(&self.logic.world);
                    let mut file = std::io::BufWriter::new(std::fs::File::create(&files[0])?);
                    image::codecs::png::PngEncoder::new(&mut file).write_image(
                        &image.pixels, image.width, image.height,
                        image::ExtendedColorType::Rgba8,
                    )?;
                    std::io::Write::flush(&mut file)?;
                }
                NativeUiFileRequest::SchematicImport => {
                    for file in files {
                        let blocks = &self.logic.world.blocks;
                        let schematic = Schematics::read_file(
                            &file, &self.content, blocks,
                            |reference| SchematicBlockKind::for_block(blocks.resolve(reference)),
                            &|position| self.logic.world.build_at(position).map(mindustry::world::Building::object_ref),
                            &|id| self.logic.units.unit_ref(id),
                            &self.logic.world.team_entries,
                            &|key| mindustry::content::runtime_context::read_tech_node(
                                &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                                &self.planets.all, &self.sector_presets.all, key,
                            ),
                        );
                        match schematic {
                            Ok(schematic) => {
                                let schematic = self.add_imported_schematic(schematic);
                                self.schematic_imported(&schematic);
                            }
                            Err(error) => self.ui.show_error_message(error.to_string()),
                        }
                    }
                }
                NativeUiFileRequest::SchematicExport { schematic, .. } => {
                    self.schematics
                        .export_file(
                            &schematic, &files[0], &self.content, &self.logic.world.blocks,
                            &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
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
        // Success belongs to the file queue after PendingFileDialog::complete
        // commits the staged output; writing a local file is not that commit.
        if data_command.is_some() && let Err(error) = &result {
            self.ui.game_data.operation_failed(error.to_string());
        }
        result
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

    pub(super) fn join_command(&mut self, command: JoinCommand) -> Result<(), Box<dyn Error>> {
        match command {
            JoinCommand::Name(name) => self.set_player_name(name)?,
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
                match arc_net_provider::discover_servers(6567, Duration::from_secs(3)) {
                    Ok(receiver) => self.ui_actions.discovery = Some((generation, receiver)),
                    Err(error) => {
                        self.ui
                            .join
                            .finish_discovery(generation, Err(error.to_string()));
                        return Err(error.into());
                    }
                }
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
            JoinCommand::PingReconnect {
                generation,
                ip,
                port,
            } => {
                self.start_server_ping(generation, PingTarget::Reconnect, ip, port)?;
            }
            JoinCommand::RefreshCommunity { generation } => {
                self.refresh_community_servers(generation)?
            }
            JoinCommand::PreConnect { host } => {
                self.fire_native_ui_event(
                    &mut mindustry::game::event_type::ClientPreConnectEvent::new(host.clone()),
                )?;
                let commands = self.ui.join.connect_host(&host, &self.ui.bundle);
                for command in commands {
                    self.join_command(command)?;
                }
            }
            JoinCommand::Connect { ip, port } => {
                let result = u16::try_from(port)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))
                    .and_then(|port| self.begin_native_connect(ip, port));
                if let Err(error) = result {
                    self.native_connect_failed(error);
                }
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
            HostCommand::Name(name) => self.set_player_name(name)?,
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
            HostCommand::Host { port } => {
                let player = self.logic.players.player_mut(self.local_player_id);
                player.name = Some(self.ui.host.name.clone());
                player.color = self.ui.host.color;
                self.begin_native_host(port)?;
            }
        }
        self.ui.settings.settings.autosave()?;
        Ok(())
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

    fn refresh_community_servers(&mut self, generation: u64) -> io::Result<()> {
        self.ui_actions
            .pings
            .retain(|ping| !matches!(ping.target, PingTarget::Community(_)));
        let (sender, result) = mpsc::channel();
        let bleeding_edge = Version::current().kind == "bleeding-edge";
        thread::Builder::new()
            .name("Mindustry community servers".into())
            .spawn(move || {
                let result =
                    fetch_community_servers(bleeding_edge).map_err(|error| error.to_string());
                let _ = sender.send(result);
            })?;
        self.ui.join.community_status.clear();
        self.ui_actions.community = Some(CommunityFetch { generation, result });
        Ok(())
    }

    fn administration_command(&mut self, command: AdministrationCommand) -> io::Result<()> {
        command.apply(&mut self.net_server.admins);
        if let AdministrationCommand::Unadmin(uuid) = &command {
            for connection in self.net.connections.values() {
                if connection.uuid == *uuid {
                    if let Some(player) = connection.player {
                        self.logic.players.player_mut(player).admin = false;
                    }
                }
            }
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
                self.mods
                    .import_mod(file, false, &mut self.ui.settings.settings)?;
            }
            self.ui.settings.settings.force_save()?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.ui.mods.operation_completed(
                    &self.mods,
                    &self.ui.settings.settings,
                    &Version::current(),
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
                        self.ui.game_data.operation_information("@crash.none");
                    } else {
                        let request = FileChooser::export_request("logs", "txt", &self.ui.bundle)?;
                        self.queue_native_ui_file(request, NativeUiFileRequest::LogsExport(logs))?;
                    }
                    return Ok(false);
                }
                GameDataCommand::OpenFolder => {
                    self.services.open_uri(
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
                self.ui.game_data.operation_failed(error.to_string());
                return Err(error);
            }
        }
        Ok(())
    }

    fn controls_command(&mut self, command: ControlsCommand) -> io::Result<()> {
        match command {
            ControlsCommand::SaveBinding(binding) => self.bindings.queue_save(binding),
            ControlsCommand::SetBinding { binding, value } => self.bindings.set(binding, value),
            ControlsCommand::ResetBinding(binding) => self.bindings.reset(binding),
            ControlsCommand::ResetBindings => self.bindings.reset_all(),
        }
        match self.bindings.save(&mut self.ui.settings.settings) {
            Ok(()) => {
                self.ui.controls.operation_completed(&command);
                Ok(())
            }
            Err(error) => {
                self.ui.controls.operation_failed(error.to_string());
                Err(error)
            }
        }
    }

    fn clear_game_research(&mut self, planet_name: Option<&str>) -> io::Result<()> {
        use mindustry::{
            content::runtime_context::{RuntimeTechContext, unlockable_content},
            ctype::{ContentKey, ContentType, RuntimeUnlockContext},
        };
        let planet = planet_name.map(|name| {
            self.planets
                .all
                .iter()
                .find(|planet| planet.name == name)
                .expect("Game-data planet selection names canonical content")
                .id()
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
                self.tech_tree.original_ref(node).reset(&mut context);
            }
        }
        let mut context = RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.logic.network_client,
            settings: &mut self.ui.settings.settings,
            unlocked_event: |content| self.unlock_events.push(content),
        };
        for kind in [
            ContentType::Item,
            ContentType::Block,
            ContentType::Liquid,
            ContentType::Status,
            ContentType::Unit,
            ContentType::Weather,
            ContentType::Sector,
            ContentType::Planet,
            ContentType::Team,
        ] {
            for id in 0..self.content.count(kind) {
                let content = unlockable_content(
                    &self.logic.world,
                    &self.logic.units,
                    &self.logic.weather.definitions,
                    &self.planets,
                    &self.sector_presets,
                    ContentKey {
                        content_type: kind,
                        id: id as mindustry::ContentId,
                    },
                );
                if planet.is_none_or(|id| {
                    content.database_tabs.contains(&mindustry::ctype::ContentValue::Other(ContentKey {
                        content_type: ContentType::Planet,
                        id,
                    }))
                }) {
                    content.clear_unlock(&mut context);
                }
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
                ModsCommand::Remove { name } => self.mods.remove_mod(&name)?,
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
                ModsCommand::OpenFolder(path) => self.services.open_uri(&path.to_string_lossy())?,
                ModsCommand::OpenUri(uri) => self.services.open_uri(&uri)?,
                ModsCommand::ViewWorkshop(id) => {
                    self.services.open_uri(&format!(
                        "https://steamcommunity.com/sharedfiles/filedetails/?id={id}"
                    ))?;
                }
                ModsCommand::Browse => {
                    let commands = self.ui.mod_browser.show(&self.mods, &self.ui.settings.settings, &Version::current());
                    for command in commands { self.mod_browser_command(command)?; }
                    return Ok(false);
                }
                ModsCommand::ImportGithub(repo) => {
                    self.import_github_mod(repo)?;
                    return Ok(false);
                }
                ModsCommand::Reinstall { repo, is_java } => {
                    self.mod_browser_command(mindustry::ui::dialogs::mod_browser_dialog::ModBrowserCommand::ViewReleases {
                        repo, is_java, reinstall: true,
                    })?;
                    return Ok(false);
                }
                ModsCommand::Update { repo, is_java } => {
                    self.mod_browser_command(mindustry::ui::dialogs::mod_browser_dialog::ModBrowserCommand::Install {
                        repo, is_java, release: None, force_enable: false,
                    })?;
                    return Ok(false);
                }
                ModsCommand::UpdateAll(queue) => {
                    self.update_all_mods(queue);
                    return Ok(false);
                }
                ModsCommand::ViewContent(name) => {
                    let loaded = self.mods.mods.iter().find(|loaded| loaded.name == name).unwrap();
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
                ModsCommand::Publish(_) => {
                    return Err(
                        "Steam Workshop publishing requires the Steam platform provider".into(),
                    );
                }
            }
            self.ui.settings.settings.force_save()?;
            Ok(true)
        })();
        match result {
            Ok(true) => self.ui.mods.operation_completed(
                &self.mods,
                &self.ui.settings.settings,
                &Version::current(),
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
                        let text = self.ui.bundle.format("viewplayer", &[player.name.as_deref().unwrap()]);
                        self.ui.info_fades.push(mindustry::ui::notifications::InfoFade::new(text, 1.0));
                        let position = self.input_controller.spectate(reference, &self.logic.world, &self.logic.units);
                        self.camera.x = position.x;
                        self.camera.y = position.y;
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
                    let connection = self
                        .net
                        .connections
                        .values()
                        .find(|connection| connection.player == Some(player))
                        .ok_or("Player is no longer connected")?;
                    if admin {
                        self.net_server
                            .admins
                            .admin_player(&connection.uuid, &connection.usid);
                    } else {
                        self.net_server.admins.unadmin_player(&connection.uuid);
                    }
                    self.logic.players.player_mut(player).admin = admin;
                    self.net_server
                        .admins
                        .force_save(&mut self.ui.settings.settings)?;
                }
                PlayerListCommand::VoteKick { player, reason } => {
                    self.submit_chat_message(&format!("/votekick #{player} {reason}"))?;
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
            ChatCommand::SendMessage(message) => {
                self.fire_native_ui_event(
                    &mut mindustry::game::event_type::ClientChatEvent::new(message.clone()),
                )?;
                self.submit_chat_message(&message)
            }
            ChatCommand::PingLocation { x, y, text } => self.submit_location_ping(x, y, &text),
        };
        if let Err(error) = &result {
            self.ui.chat.send_failed(error.to_string());
        }
        result.map_err(Into::into)
    }

    pub(super) fn menu_command(&mut self, command: MenuCommand) -> Result<(), Box<dyn Error>> {
        match command {
            MenuCommand::MinimapPing { position, text } => {
                let text = mindustry::ui::format::format_icons(&text, self.native.as_ref().unwrap().renderer.content_icons());
                self.submit_location_ping_optional(position[0], position[1], Some(&text))?;
            }
            MenuCommand::MenuChoose { menu_id, option } => {
                self.submit_menu_choice(menu_id, option)?
            }
            MenuCommand::TextInputResult {
                text_input_id,
                text,
            } => {
                self.submit_text_input_result(text_input_id, text.as_deref())?;
            }
            MenuCommand::MenuBuilderChoose {
                menu_id,
                mut result,
            } => {
                self.submit_menu_builder_choice(menu_id, &mut result)?;
            }
            MenuCommand::OpenUri(uri) => self.services.open_uri(&uri)?,
            MenuCommand::CopyToClipboard(text) => self.copy_text(&text)?,
        }
        Ok(())
    }

    /// Also called synchronously by the one game-over task immediately after show().
    pub(super) fn restart_command(&mut self, command: RestartCommand) -> io::Result<()> {
        match command {
            RestartCommand::Won => {
                self.fire_native_ui_event(&mut mindustry::game::event_type::WinEvent::new())?
            }
            RestartCommand::Lost => {
                self.fire_native_ui_event(&mut mindustry::game::event_type::LoseEvent::new())?
            }
            RestartCommand::ContinueCampaign(previous) => {
                self.ui.restart.hide(&mut self.ui.hud.shown);
                self.show_campaign()?;
                let planet = &self.planets.all[previous.planet as usize];
                let sector_borrow = planet.sectors[previous.id as usize].borrow();
                let sector = &*sector_borrow;
                if planet.allow_campaign_rules
                    && sector.info.borrow().attempts >= 2
                    && planet.campaign_rules.difficulty == mindustry::game::Difficulty::Normal
                    && self.ui.settings.settings.get_bool_once("difficultyguide")
                {
                    let delay = Duration::from_millis((10.0_f32 / 60.0 * 1000.0) as u64);
                    self.ui_actions
                        .difficulty_guides
                        .push((Instant::now() + delay, previous.planet));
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

    pub(super) fn update_native_ui(&mut self) {
        self.poll_native_ui();
        self.update_native_player_list();
        let now = Instant::now();
        let mut index = 0;
        while index < self.ui_actions.editor_loads.len() {
            if self.ui_actions.editor_loads[index].0 > now { index += 1; continue; }
            let (_, task) = self.ui_actions.editor_loads.remove(index);
            let exception_title = match &task {
                EditorLoadTask::Catalog(_) | EditorLoadTask::Image(_) => Some("@editor.errorload"),
                EditorLoadTask::Export { .. } => Some(""),
                _ => None,
            };
            let result: Result<(), Box<dyn Error>> = match task {
                EditorLoadTask::EditInGame => self.edit_in_game().map_err(Into::into),
                EditorLoadTask::SectorGenerateStart { sector, seed } => {
                    // Original button loadAnd calls apply(), which schedules a
                    // second loadAnd, then hides the options dialog.
                    self.schedule_editor_load(EditorLoadTask::GenerateSector { sector, seed });
                    self.ui.editor.sector_generate.hide();
                    Ok(())
                }
                EditorLoadTask::GenerateSector { sector, seed } => self.apply_editor_sector(sector, seed),
                EditorLoadTask::NewMap(name) => self.make_editor_map(name),
                EditorLoadTask::Resize(size) => self.resize_editor_map(size).map_err(Into::into),
                EditorLoadTask::OpenMap(path) => self.open_editor_map_file(&path),
                EditorLoadTask::ImportMaps(files) => {
                    for path in files {
                        if let Err(error) = self.try_import_editor_catalog_map(&path) {
                            self.show_editor_map_error(error.as_ref());
                        }
                    }
                    Ok(())
                }
                EditorLoadTask::Catalog(index) => self.load_editor_catalog_map(index).map_err(Into::into),
                EditorLoadTask::File(path) => {
                    if let Err(error) = self.import_editor_file_source(&path) {
                        self.show_editor_map_error(error.as_ref());
                    }
                    Ok(())
                }
                EditorLoadTask::Image(path) => self.import_editor_image(&path),
                EditorLoadTask::Export { dialog, request, files } => {
                    let write = self.complete_native_ui_file(request, files);
                    let completion = dialog.complete(write.is_ok());
                    write.and(completion.map_err(Into::into))
                }
            };
            if let Err(error) = result {
                eprintln!("[Editor] {error}");
                if let Some(title) = exception_title {
                    self.ui.show_exception(title, error.as_ref());
                } else {
                    self.ui.show_error_message(format!("{}\n{error}", self.ui.bundle.resolve("@editor.errorload")));
                }
            }
            self.ui.loading.hide();
        }
        let mut index = 0;
        while index < self.ui_actions.difficulty_guides.len() {
            if self.ui_actions.difficulty_guides[index].0 > now {
                index += 1;
                continue;
            }
            let (_, planet) = self.ui_actions.difficulty_guides.remove(index);
            self.ui.difficulty_guide.show(planet);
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

    pub(super) fn poll_native_ui(&mut self) {
        // LoadingFragment receives input before this frame's ping replies and timers.
        if let Err(error) = self.poll_network_loading() {
            self.ui.show_error_message(error.to_string());
        }
        self.poll_mod_catalog();
        let community =
            self.ui_actions
                .community
                .as_ref()
                .and_then(|fetch| match fetch.result.try_recv() {
                    Ok(result) => Some((fetch.generation, result)),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => Some((
                        fetch.generation,
                        Err("Community server worker ended before its result".into()),
                    )),
                });
        if let Some((generation, result)) = community {
            self.ui_actions.community = None;
            if generation == self.ui.join.generation {
                match result {
                    Ok(groups) => {
                        let servers = groups
                            .iter()
                            .enumerate()
                            .flat_map(|(index, group)| {
                                group.addresses.iter().map(move |address| {
                                    (
                                        index,
                                        mindustry::ui::dialogs::join_dialog::SavedServer::parse(
                                            address,
                                        ),
                                    )
                                })
                            })
                            .collect::<Vec<_>>();
                        self.ui.join.community_status.clear();
                        self.ui
                            .join
                            .set_community_groups(groups, &self.ui.settings.settings);
                        for (group, server) in servers {
                            if let Err(error) = self.start_server_ping(
                                generation,
                                PingTarget::Community(group),
                                server.ip,
                                server.port,
                            ) {
                                self.ui.join.community_status = error.to_string();
                            }
                        }
                    }
                    Err(error) => self.ui.join.community_status = error,
                }
            }
        }
        let mut discovery_done = false;
        if let Some((generation, receiver)) = &self.ui_actions.discovery {
            for event in receiver.try_iter() {
                match event {
                    DiscoveryEvent::Host(host) => self.ui.join.add_local_host(*generation, host),
                    DiscoveryEvent::Error(error) => {
                        self.ui
                            .join
                            .finish_discovery(*generation, Err(error.to_string()));
                        discovery_done = true;
                    }
                    DiscoveryEvent::Done => {
                        self.ui.join.finish_discovery(*generation, Ok(()));
                        discovery_done = true;
                    }
                }
            }
        }
        if discovery_done {
            self.ui_actions.discovery = None;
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
                            self.ui.show_error_message(error.to_string());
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

fn fetch_community_servers(bleeding_edge: bool) -> Result<Vec<ServerGroup>, Box<dyn Error>> {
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
            Ok(text) => return parse_community_servers(&text),
            Err(error) => failures.push(format!("{url}: {error}")),
        }
    }
    Err(failures.join("\n").into())
}

fn parse_community_servers(text: &str) -> Result<Vec<ServerGroup>, Box<dyn Error>> {
    let value = mindustry::io::json_reader::parse(text)?;
    let mut groups = Vec::new();
    for value in value
        .as_array()
        .ok_or("Community server catalog must be an array")?
    {
        let name = value.get("name").map_or(Ok(""), |name| {
            name.as_str().ok_or("Server group name must be a string")
        })?;
        let prioritized = value.get("prioritized").map_or(Ok(false), |flag| {
            flag.as_bool()
                .ok_or("Server group priority must be a boolean")
        })?;
        let addresses = value
            .get("addresses")
            .or_else(|| value.get("address"))
            .ok_or("Server group has no address")?;
        let addresses = if let Some(addresses) = addresses.as_array() {
            addresses
                .iter()
                .map(|address| {
                    address
                        .as_str()
                        .map(str::to_owned)
                        .ok_or("Server address must be a string")
                })
                .collect::<Result<Vec<_>, _>>()?
        } else {
            vec![
                addresses
                    .as_str()
                    .ok_or("Server address must be a string")?
                    .to_owned(),
            ]
        };
        groups.push(ServerGroup::new(name.into(), addresses, prioritized));
    }
    let mut random = mindustry::arc::math::Rand::default();
    for index in (1..groups.len()).rev() {
        groups.swap(index, random.next_int_bound(index as i32 + 1) as usize);
    }
    Ok(groups)
}
