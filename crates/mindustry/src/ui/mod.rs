//! Native UI components translated from `mindustry.ui`; game actions are dispatched by core/desktop.
pub mod announcements;
mod base_dialog;
pub mod unlock_notification;
pub mod unlock_runtime;
pub mod bar;
pub(crate) mod border_image;
pub mod bundle;
pub mod core_items_display;
pub mod dialogs;
pub mod element;
pub mod file_chooser;
pub mod fonts;
pub mod format;
pub mod fragments;
pub mod grid_image;
pub mod icon_draw;
pub mod int_format;
pub mod item_selection;
pub mod items_display;
pub mod layout;
pub mod links;
pub mod logic;
pub mod menu_builder;
pub mod menus;
pub mod minimap;
pub mod multi_req_image;
pub mod notifications;
pub mod req_image;
pub mod styles;
pub mod warning_bar;

use crate::graphics::draw::DrawList;
pub use bundle::Bundle;
use fragments::menu_fragment::MenuDialog;
pub use fragments::menu_fragment::MenuFragment;
pub use styles::Styles;

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    Campaign,
    JoinGame,
    CustomGame,
    LoadGame,
    Schematics,
    SaveCapturedSchematic,
    Database,
    About,
    Editor,
    Workshop,
    Mods,
    Settings,
    Quit,
    Discord,
    ModContentError,
    Custom(u64),
    OpenUri(String),
    OpenWiki(String),
    CopyToClipboard(String),
    RulesClipboard(dialogs::custom_rules_dialog::RulesClipboardCommand),
    RulesPlanet(crate::ContentId),
    RulesReset,
    ApplyGameRules,
    EditorCommand(dialogs::map_editor_dialog::EditorCommand),
    EditorMapsCommand(dialogs::editor_maps_dialog::EditorMapsCommand),
    MapAssetsCommand(crate::editor::map_assets_dialog::MapAssetsCommand),
    MapObjectivesCommand(crate::editor::map_objectives_dialog::MapObjectivesCommand),
    MapResizeCommand(crate::editor::map_resize_dialog::MapResizeCommand),
    MapProcessorsCommand(crate::editor::map_processors_dialog::MapProcessorsCommand),
    SectorGenerateCommand(crate::editor::sector_generate_dialog::SectorGenerateCommand),
    MapInfoCommand(crate::editor::map_info_dialog::MapInfoCommand),
    WaveInfo(crate::editor::wave_info_dialog::WaveInfoCommand),
    LogicDialog(dialogs::logic_dialog::LogicDialogAction),
    PlanetCommand(dialogs::planet_dialog::PlanetCommand),
    ResearchCommand(dialogs::research_dialog::ResearchCommand),
    LaunchLoadoutCommand(dialogs::launch_loadout_dialog::LaunchLoadoutCommand),
    SchematicCommand(dialogs::schematics_dialog::SchematicCommand),
    JoinCommand(dialogs::join_dialog::JoinCommand),
    HostCommand(dialogs::host_dialog::HostCommand),
    AdministrationCommand(dialogs::admins_dialog::AdministrationCommand),
    ModsCommand(dialogs::mods_dialog::ModsCommand),
    ModBrowserCommand(dialogs::mod_browser_dialog::ModBrowserCommand),
    PlayerListCommand(fragments::player_list_fragment::PlayerListCommand),
    ChatCommand(fragments::chat_fragment::ChatCommand),
    CanvasCommand(dialogs::canvas_edit_dialog::CanvasEditAction),
    PlayerColor(crate::arc::graphics::Color),
    GameDataCommand(dialogs::game_data_dialog::GameDataCommand),
    ControlsCommand(dialogs::controls_dialog::ControlsCommand),
    BuildingConfig(fragments::block_config_fragment::BuildingConfigCommand),
    MenuCommand(menus::MenuCommand),
    TextFieldCommand(crate::arc::scene::ui::text_field::TextFieldCommand),
    RestartCommand(dialogs::restart_dialog::RestartCommand),
    CampaignCompleteCommand(dialogs::campaign_complete_dialog::CampaignCompleteCommand),
    SettingsChanged(dialogs::settings_menu_dialog::SettingsChange),
    SettingsCommand(dialogs::settings_menu_dialog::SettingsCommand),
    PlayMap {
        path: std::path::PathBuf,
        mode: crate::game::Gamemode,
    },
    TogglePause,
    SetPaused(bool),
    PauseCommand(dialogs::paused_dialog::PauseCommand),
    SkipWave,
    SetPlayerTeamEditor(crate::TeamId),
    SkipHint,
    RequestAdminWave,
    PanToCore(crate::world::building_ref::BuildingRef),
    ShowBlockInfo(crate::ctype::ContentRef),
    ShowContentInfo(crate::ctype::ContentValue),
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiInput {
    PointerMoved { x: f32, y: f32 },
    PointerDown,
    PointerUp,
    KeyEscape,
    KeyEnter,
    KeyShiftEnter,
    KeyUp,
    KeyDown,
    KeyLeft,
    KeyRight,
    KeyHome,
    KeyEnd,
    KeyDelete,
    SelectAll,
    KeyBindingEvent(crate::input::Key),
    KeyTab,
    KeyF5,
    PointerRightDown,
    PointerRightUp,
    PointerMiddleDown,
    PointerMiddleUp,
    /// Arc scene wheel amount: negative scrolls up, positive scrolls down.
    Scroll { amount: f32 },
    Text(String),
    KeyBackspace,
    TextField(crate::arc::scene::ui::text_field::TextFieldInput),
}

// Source: core/src/mindustry/ui/dialogs/BaseDialog.java (shown/hidden pause lifecycle)
#[derive(Clone, Copy, Default)]
struct DialogPause {
    shown: bool,
    was_paused: bool,
}

/// Canonical pause bookkeeping, separately borrowed from UI Settings.
#[derive(Default)]
pub struct ModalPauseState {
    dialogs: [DialogPause; 9],
    logic_variables_shown: bool,
}

/// Presentation inputs at the actual show/hide synchronization point.
pub struct ModalPauseInput {
    shown: [bool; 9],
    variables: bool,
}

impl ModalPauseState {
    /// BaseDialog.shown runs in the timer callback that opens this dialog.
    pub fn campaign_complete_shown(
        &mut self,
        logic: &mut crate::core::Logic,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) -> std::io::Result<()> {
        if logic.state.is_game() && !services.net.active() {
            self.dialogs[5].was_paused = logic.state.is_paused();
            logic.set_state(crate::game::State::Paused, services)?;
        }
        self.dialogs[5].shown = true;
        Ok(())
    }
    pub fn sync(
        &mut self,
        input: ModalPauseInput,
        logic: &mut crate::core::Logic,
        network_active: bool,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) -> std::io::Result<()> {
        use crate::game::State;
        let ModalPauseInput { shown, variables } = input;
        if variables != self.logic_variables_shown
            && self.dialogs[0].shown
            && !self.dialogs[0].was_paused
            && !network_active
            && logic.state.is_game()
        {
            logic.set_state(
                if variables { State::Playing } else { State::Paused },
                services,
            )?;
        }
        self.logic_variables_shown = variables;
        for index in (0..shown.len()).rev() {
            if self.dialogs[index].shown && !shown[index] {
                if logic.state.is_game() && !network_active && !self.dialogs[index].was_paused {
                    logic.set_state(State::Playing, services)?;
                }
                self.dialogs[index].shown = false;
            }
        }
        for (index, shown) in shown.into_iter().enumerate() {
            if shown && !self.dialogs[index].shown {
                if logic.state.is_game() && !network_active {
                    self.dialogs[index].was_paused = logic.state.is_paused();
                    logic.set_state(State::Paused, services)?;
                }
                self.dialogs[index].shown = true;
            }
        }
        Ok(())
    }
}

pub struct LaunchUiContext<'a> {
    pub logic: &'a crate::core::Logic,
    pub planets: &'a crate::content::Planets,
    pub presets: &'a crate::content::SectorPresets,
    pub tree: &'a crate::content::tech_tree::TechTree,
    pub registry: &'a crate::content::ContentRegistry,
    pub schematics: &'a crate::game::SchematicsLibrary,
    pub loadouts: &'a crate::content::Loadouts,
}
pub struct WorldUiReset<'a> {
    pub announcements: announcements::Announcements,
    pub placement: fragments::placement_fragment::PlacementCategories,
    pub labels: &'a mut crate::entities::world_labels::WorldLabelUi,
    pub config: &'a mut fragments::block_config_fragment::BlockConfigFragment,
    pub research_dialog: &'a mut dialogs::research_dialog::ResearchDialog,
    pub planet_dialog: &'a mut dialogs::planet_dialog::PlanetDialog,
    pub restart: &'a mut dialogs::restart_dialog::RestartDialog,
    pub hud: &'a mut fragments::hud_fragment::HudFragment,
}
impl WorldUiReset<'_> {
    pub fn reset(&mut self) {
        self.labels.clear();
        self.config.force_hide();
        self.research_dialog.shown = false;
        self.planet_dialog.shown = false;
        self.restart.hide(&mut self.hud.shown);
    }
}

pub struct Ui {
    pub tooltips: crate::arc::scene::ui::tooltip_manager::TooltipManager,
    pub hand_cursor: crate::arc::scene::event::HandCursorListener,
    pub announcements: announcements::Announcements,
    pub bundle: Bundle,
    pub styles: Styles,
    pub menu: MenuFragment,
    pub menus: menus::Menus,
    pub labels: crate::entities::world_labels::WorldLabelUi,
    pub load_dialog: dialogs::load_dialog::LoadDialog,
    pub save_dialog: dialogs::save_dialog::SaveDialog,
    pub loading: fragments::loading_fragment::LoadingFragment,
    pub fade_in: fragments::fade_in_fragment::FadeInFragment,
    pub performance: fragments::performance_fragment::PerformanceFragment,
    pub hud: fragments::hud_fragment::HudFragment,
    pub hud_unit_info: fragments::hud_unit_info::HudUnitInfo,
    pub minimap: minimap::Minimap,
    pub minimapfrag: fragments::minimap_fragment::MinimapFragment,
    pub hints: fragments::hints_fragment::HintsFragment,
    pub placement: fragments::placement_fragment::PlacementFragment,
    pub content_info: dialogs::content_info_dialog::ContentInfoDialog,
    pub database: dialogs::database_dialog::DatabaseDialog,
    pub config: fragments::block_config_fragment::BlockConfigFragment,
    pub inventory: fragments::block_inventory_fragment::BlockInventoryFragment,
    pub about: dialogs::about_dialog::AboutDialog,
    pub custom: dialogs::custom_game_dialog::CustomGameDialog,
    pub editor: dialogs::map_editor_dialog::MapEditorDialog,
    pub editor_maps: dialogs::editor_maps_dialog::EditorMapsDialog,
    pub wave_info: crate::editor::wave_info_dialog::WaveInfoDialog,
    pub logic_dialog: dialogs::logic_dialog::LogicDialog,
    pub effects: dialogs::effects_dialog::EffectsDialog,
    pub effects_statement: Option<logic::StatementId>,
    pub planet_dialog: dialogs::planet_dialog::PlanetDialog,
    pub research_dialog: dialogs::research_dialog::ResearchDialog,
    pub schematics: dialogs::schematics_dialog::SchematicsDialog,
    pub join: dialogs::join_dialog::JoinDialog,
    pub host: dialogs::host_dialog::HostDialog,
    pub admins: dialogs::admins_dialog::AdminsDialog,
    pub bans: dialogs::bans_dialog::BansDialog,
    pub traces: dialogs::trace_dialog::TraceDialog,
    pub mods: dialogs::mods_dialog::ModsDialog,
    pub mod_content: dialogs::mod_content_dialog::ModContentDialog,
    pub mod_browser: dialogs::mod_browser_dialog::ModBrowserDialog,
    pub players: fragments::player_list_fragment::PlayerListFragment,
    pub chat: fragments::chat_fragment::ChatFragment,
    pub console: fragments::console_fragment::ConsoleFragment,
    pub canvas: dialogs::canvas_edit_dialog::CanvasEditDialog,
    pub restart: dialogs::restart_dialog::RestartDialog,
    pub campaign_complete: dialogs::campaign_complete_dialog::CampaignCompleteDialog,
    pub full_text: dialogs::full_text_dialog::FullTextDialog,
    pub difficulty_guide: dialogs::restart_dialog::DifficultyGuideDialog,
    pub player_palette: dialogs::palette_dialog::PaletteDialog,
    pub game_data: dialogs::game_data_dialog::GameDataDialog,
    pub controls: dialogs::controls_dialog::ControlsDialog,
    pub building_color: dialogs::color_picker::ColorPicker,
    pub message_config: dialogs::message_config_dialog::MessageConfigDialog,
    building_color_target: Option<crate::world::BuildingRef>,
    pending_actions: Vec<UiAction>,
    /// One accepted ClickListener release, independent of the number of commands it produces.
    pub button_clicked: bool,
    pub modal_pause: ModalPauseState,
    base_dialogs: base_dialog::BaseDialogState,
    active_stat_planet: Option<crate::ContentId>,
    pub game_rules: dialogs::custom_rules_dialog::CustomRulesDialog,
    game_rules_value: Option<crate::game::Rules>,
    pub paused: bool,
    pub paused_dialog: dialogs::paused_dialog::PausedDialog,
    pub discord: dialogs::discord_dialog::DiscordDialog,
    pub settings: dialogs::settings_menu_dialog::SettingsMenuDialog,
    pub language: dialogs::language_dialog::LanguageDialog,
    pub system_locale: String,
    pub error_message: notifications::ErrorMessage,
    pub info_fades: Vec<notifications::InfoFade>,
    viewport: [f32; 2],
    scale: f32,
}

impl Ui {
    pub fn show_restart(
        &mut self,
        winner: crate::TeamId,
        player_team: crate::TeamId,
        view: dialogs::restart_dialog::RestartView<'_>,
    ) -> UiAction {
        UiAction::RestartCommand(
            self.restart
                .show(winner, player_team, view, &self.bundle, &mut self.hud.shown),
        )
    }
    pub fn input_restart(
        &mut self,
        event: UiInput,
        pointer: [f32; 2],
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        let actions = self
            .restart
            .input(event, pointer, metrics)
            .into_iter()
            .map(UiAction::RestartCommand)
            .collect();
        if !self.restart.shown {
            self.restart.restore_hud(&mut self.hud.shown);
        }
        actions
    }
    pub fn draw_restart(
        &self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
    ) {
        if self.restart.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.restart
                .draw(list, &self.bundle, &self.styles, metrics);
        }
    }
    pub fn draw_text_dialogs(&self, list: &mut DrawList, metrics: &impl element::TextMetrics) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        if self.campaign_complete.shown {
            self.campaign_complete
                .draw(list, &self.bundle, &self.styles, metrics);
        }
        if self.full_text.shown {
            self.full_text
                .draw(list, &self.bundle, &self.styles, metrics);
        }
        if self.difficulty_guide.shown {
            self.difficulty_guide
                .draw(list, &self.bundle, &self.styles, metrics);
        }
    }
    pub fn input_difficulty_guide(
        &mut self,
        event: UiInput,
        pointer: [f32; 2],
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        self.difficulty_guide.input(event, pointer, &self.bundle, metrics)
    }
    pub fn prepare(&mut self, metrics: &impl element::TextMetrics) {
        self.console.set_margin_bottom(self.menu.platform.margin_bottom);
        self.console.prepare(metrics);
        self.error_message.prepare(metrics, &self.bundle);
        self.paused_dialog.prepare(&self.bundle, metrics);
        self.logic_dialog.prepare(metrics);
        self.chat.prepare(metrics);
    }
    pub fn input_editor_maps(
        &mut self,
        event: UiInput,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) -> Result<Vec<UiAction>, Box<dyn std::error::Error>> {
        use dialogs::editor_maps_dialog::EditorMapsCommand;
        let style = crate::arc::scene::ui::text_field::TextFieldStyle::from_style(
            self.styles.get("defaultField"), assets, self.scale,
        );
        self.editor_maps.prepare_text_field(style, metrics);
        let mut actions: Vec<_> = self.editor_maps.input(event, &self.bundle, metrics)?
            .into_iter().map(|command| match command {
                EditorMapsCommand::TextField(command) => UiAction::TextFieldCommand(command),
                command => UiAction::EditorMapsCommand(command),
            }).collect();
        if self.editor_maps.list.filters.save_requested {
            self.editor_maps.list.filters.save_requested = false;
            self.custom.list.settings = self.editor_maps.list.settings.clone();
            self.settings.settings.put_json("editormapviewsettings", &self.custom.list.settings)?;
            actions.push(UiAction::SettingsChanged(dialogs::settings_menu_dialog::SettingsChange {
                name: "editormapviewsettings".into(),
                value: self.settings.settings.get("editormapviewsettings").cloned(),
            }));
        }
        Ok(actions)
    }
    pub fn draw_editor_maps(
        &mut self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        let shown = self.editor_maps.shown();
        self.menu.draw_dialog(MenuDialog::EditorMaps, shown, list, |list| {
            if !shown {
                self.editor_maps.draw_list(list, &self.bundle, &self.styles, metrics);
                return;
            }
            let style = crate::arc::scene::ui::text_field::TextFieldStyle::from_style(
                self.styles.get("defaultField"), assets, self.scale,
            );
            self.editor_maps.prepare_text_field(style, metrics);
            self.editor_maps.draw(list, &self.bundle, &self.styles, metrics);
        });
    }
    pub fn input_logic(
        &mut self,
        event: UiInput,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        self.logic_dialog.set_text_styles(&self.styles, assets);
        self.logic_dialog
            .input(event, &self.bundle, metrics)
            .map(UiAction::LogicDialog)
            .into_iter()
            .collect()
    }
    pub fn draw_logic(
        &mut self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        if self.logic_dialog.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.logic_dialog.set_text_styles(&self.styles, assets);
            self.logic_dialog
                .draw(list, &self.bundle, &self.styles, metrics);
        }
    }
    pub fn show_label(
        &mut self,
        world: &mut crate::core::World,
        info: Option<&str>,
        id: i32,
        duration: f32,
        world_x: f32,
        world_y: f32,
        flags: i32,
        context: &mut dyn crate::entities::world_labels::WorldLabelContext,
    ) {
        self.labels
            .show_label(world, info, id, duration, world_x, world_y, flags, context);
    }
    /// ResetEvent UI listeners; these only release references and presentation state.
    pub fn reset_world_ui(&mut self) {
        WorldUiReset {
            announcements: self.announcements.clone(),
            placement: self.placement.categories_handle(),
            labels: &mut self.labels,
            config: &mut self.config,
            research_dialog: &mut self.research_dialog,
            planet_dialog: &mut self.planet_dialog,
            restart: &mut self.restart,
            hud: &mut self.hud,
        }
        .reset();
    }
    /// Source: core/src/mindustry/core/UI.java (loadColors)
    pub fn load_colors() {
        use crate::arc::graphics::{Color, colors::Colors};
        use crate::graphics::Pal;
        Colors::put("accent", Pal::ACCENT);
        Colors::put("unlaunched", Color::rgba8888(0x8982edff));
        let mut highlight = Pal::ACCENT;
        highlight.lerp(Color::WHITE, 0.3);
        Colors::put("highlight", highlight);
        Colors::put("stat", Pal::STAT);
        Colors::put("negstat", Pal::NEGATIVE_STAT);
    }
    pub fn show_launch_loadout(
        &mut self,
        core: crate::ctype::ContentRef,
        from: crate::type_::SectorId,
        to: crate::type_::SectorId,
        context: &LaunchUiContext<'_>,
        universe: &mut crate::game::Universe,
    ) -> std::io::Result<()> {
        let forced = self.planet_dialog.required_launch_resources(to).cloned();
        let view = dialogs::research_dialog::CampaignView {
            logic: context.logic,
            planets: context.planets,
            presets: context.presets,
            tree: context.tree,
            bundle: &self.bundle,
        };
        let mut services = dialogs::launch_loadout_dialog::LaunchLoadoutServices {
            universe,
            settings: &mut self.settings.settings,
            registry: context.registry,
            schematics: context.schematics,
            loadouts: context.loadouts,
        };
        self.planet_dialog
            .loadouts
            .show(core, from, to, &view, &mut services, forced.as_ref())
    }
    pub fn input_launch_loadout(
        &mut self,
        event: UiInput,
        context: &LaunchUiContext<'_>,
        universe: &mut crate::game::Universe,
        metrics: &impl element::TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if let Some(actions) = self.input_overlay(&event) {
            return Ok(actions);
        }
        let view = dialogs::research_dialog::CampaignView {
            logic: context.logic,
            planets: context.planets,
            presets: context.presets,
            tree: context.tree,
            bundle: &self.bundle,
        };
        let mut services = dialogs::launch_loadout_dialog::LaunchLoadoutServices {
            universe,
            settings: &mut self.settings.settings,
            registry: context.registry,
            schematics: context.schematics,
            loadouts: context.loadouts,
        };
        let command = self.planet_dialog.loadouts.input(event, &view, &mut services, metrics)?;
        let mut actions: Vec<_> = self.planet_dialog.loadouts.take_text_commands()
            .into_iter().map(UiAction::TextFieldCommand).collect();
        actions.extend(command.map(UiAction::LaunchLoadoutCommand));
        Ok(actions)
    }
    pub fn draw_launch_loadout(
        &mut self,
        list: &mut DrawList,
        context: &LaunchUiContext<'_>,
        metrics: &impl element::TextMetrics,
        render_preview: &mut impl FnMut(&crate::game::Schematic, &mut DrawList, element::Bounds),
    ) {
        if self.planet_dialog.loadouts.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            let view = dialogs::research_dialog::CampaignView {
                logic: context.logic,
                planets: context.planets,
                presets: context.presets,
                tree: context.tree,
                bundle: &self.bundle,
            };
            self.planet_dialog.loadouts.draw(
                list,
                &view,
                &self.settings.settings,
                &self.styles,
                metrics,
                render_preview,
            );
        }
    }
    pub fn modal_pause_input(&self) -> ModalPauseInput {
        ModalPauseInput {
            shown: [
                self.logic_dialog.shown,
                self.planet_dialog.shown,
                self.research_dialog.shown,
                self.settings.shown,
                self.schematics.shown && self.schematics.should_pause,
                self.campaign_complete.shown,
                self.full_text.shown,
                self.database.shown,
                self.wave_info.shown,
            ],
            variables: self.logic_dialog.shown && self.logic_dialog.showing_variables(),
        }
    }
    /// Called after actual dialog show/hide and before simulation update.
    pub fn sync_modal_pause(
        &mut self,
        logic: &mut crate::core::Logic,
        network_active: bool,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) -> std::io::Result<()> {
        let input = self.modal_pause_input();
        self.modal_pause.sync(input, logic, network_active, services)
    }
    pub fn wants_key_capture(&self) -> bool {
        self.controls.shown
            && self.controls.is_capturing()
            && !self.menus.shown()
            && !self.loading.captures_input()
            && self.error_message.text.is_none()
    }
    pub fn input_controls(
        &mut self,
        event: UiInput,
        bindings: &crate::input::binding::KeyBindings,
        metrics: &impl element::TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if let Some(actions) = self.input_overlay(&event) {
            return Ok(actions);
        }
        if let UiInput::KeyBindingEvent(key) = event {
            Ok(self.controls.capture_key(key)
                .into_iter()
                .map(UiAction::ControlsCommand)
                .collect())
        } else {
            self.controls.input(event, bindings, &self.bundle, metrics)
        }
    }
    pub fn draw_controls(
        &mut self,
        list: &mut DrawList,
        bindings: &crate::input::binding::KeyBindings,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        if self.controls.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.controls
                .draw(list, &self.bundle, &self.styles, bindings, metrics, assets);
        }
    }
    fn input_overlay(&mut self, event: &UiInput) -> Option<Vec<UiAction>> {
        if self.loading.captures_input() {
            self.loading.input(event.clone());
            Some(Vec::new())
        } else if self.error_message.text.is_some() {
            self.error_message.input(event.clone(), &mut self.button_clicked);
            if self.language.shown && self.error_message.text.is_none() {
                self.language.pointer = self.error_message.pointer;
            }
            Some(Vec::new())
        } else if self.menus.shown() {
            Some(
                self.menus
                    .input(event.clone(), &self.bundle)
                    .into_iter()
                    .map(UiAction::MenuCommand)
                    .collect(),
            )
        } else {
            None
        }
    }
    /// Both per-event axes use Arc scene signs before reaching menu widgets.
    pub fn input_menu_scroll(&mut self, amount_x: f32, amount_y: f32) -> Vec<UiAction> {
        if self.loading.captures_input() || self.error_message.text.is_some() {
            return self.input(UiInput::Scroll { amount: amount_y });
        }
        self.menus.input_scroll(amount_x, amount_y, &self.bundle)
            .into_iter().map(UiAction::MenuCommand).collect()
    }
    pub fn input_menu_touch(
        &mut self, id: u64, point: [f32; 2], phase: menu_builder::PaneTouchPhase,
    ) -> Vec<UiAction> {
        if self.loading.captures_input() || self.error_message.text.is_some() {
            self.cancel_menu_pointer();
            return Vec::new();
        }
        self.menus.input_touch(id, point, phase)
            .into_iter().map(UiAction::MenuCommand).collect()
    }
    pub fn cancel_menu_pointer(&mut self) {
        self.menus.cancel_pointer();
    }
    pub fn input_editor(
        &mut self,
        event: UiInput,
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Vec<UiAction>> {
        if let Some(actions) = self.input_overlay(&event) {
            return Ok(actions);
        }
        Ok(self
            .editor
            .input(event, world, combat, access, frame)?
            .into_iter()
            .map(UiAction::EditorCommand)
            .collect())
    }
    pub fn draw_editor(&self, list: &mut DrawList, world: &crate::core::World) {
        if self.editor.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.editor.draw(list, world, &self.bundle, &self.styles, self.menu.platform.mobile);
        }
    }
    pub fn input_schematics(
        &mut self,
        event: UiInput,
        catalog: &dialogs::schematics_dialog::SchematicCatalog<'_>,
        context: dialogs::schematics_dialog::SchematicContext,
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        let command = self.schematics.input(event, catalog, context, metrics, &self.bundle);
        let mut actions: Vec<_> = self.schematics.take_text_commands().into_iter()
            .map(UiAction::TextFieldCommand).collect();
        actions.extend(command.map(UiAction::SchematicCommand));
        actions
    }
    pub fn draw_schematics(
        &mut self,
        list: &mut DrawList,
        catalog: &dialogs::schematics_dialog::SchematicCatalog<'_>,
        context: dialogs::schematics_dialog::SchematicContext,
        details: &dialogs::schematics_dialog::SchematicDetails<'_>,
        metrics: &impl element::TextMetrics,
        render_preview: &mut impl FnMut(&crate::game::Schematic, &mut DrawList, element::Bounds),
    ) {
        if self.schematics.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.schematics.draw(
                list,
                catalog,
                context,
                details,
                &self.bundle,
                &self.styles,
                metrics,
                render_preview,
            );
        }
    }
    pub fn input_campaign(
        &mut self,
        event: UiInput,
        logic: &crate::core::Logic,
        planets: &mut crate::content::Planets,
        presets: &crate::content::SectorPresets,
        tree: &crate::content::tech_tree::TechTree,
        saves: &crate::game::Saves,
        metrics: &impl element::TextMetrics,
        content_icons: &dyn fonts::ContentIconSource,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        if self.planet_dialog.campaign_rules.shown {
            let id = self.planet_dialog.campaign_rules.planet.unwrap();
            return self
                .planet_dialog
                .campaign_rules
                .input(event, &mut planets.all[id as usize])
                .map(|id| {
                    UiAction::PlanetCommand(
                        dialogs::planet_dialog::PlanetCommand::SaveCampaignRules(id),
                    )
                })
                .into_iter()
                .collect();
        }
        let view = dialogs::research_dialog::CampaignView {
            logic,
            planets,
            presets,
            tree,
            bundle: &self.bundle,
        };
        if self.research_dialog.shown {
            return self
                .research_dialog
                .input(event, &view)
                .map(UiAction::ResearchCommand)
                .into_iter()
                .collect();
        }
        let command = self.planet_dialog.input(event, &view, saves, metrics, content_icons);
        let mut actions: Vec<_> = self.planet_dialog.take_text_commands().into_iter()
            .map(UiAction::TextFieldCommand).collect();
        actions.extend(command.map(UiAction::PlanetCommand));
        actions
    }
    pub fn draw_campaign(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        planets: &crate::content::Planets,
        presets: &crate::content::SectorPresets,
        tree: &crate::content::tech_tree::TechTree,
        saves: &crate::game::Saves,
        metrics: &impl element::TextMetrics,
        content_icons: &dyn fonts::ContentIconSource,
        atlas: &impl crate::ui::menu_builder::MenuAssetSource,
    ) {
        let view = dialogs::research_dialog::CampaignView {
            logic,
            planets,
            presets,
            tree,
            bundle: &self.bundle,
        };
        list.z = crate::graphics::Layer::MAX + 1.0;
        if self.planet_dialog.shown {
            self.planet_dialog.draw(
                list, &view, saves, &self.styles, metrics, content_icons, atlas,
            );
        }
        if self.research_dialog.shown {
            self.research_dialog
                .draw(list, &view, &self.styles, metrics, content_icons, atlas);
        }
        if self.planet_dialog.campaign_rules.shown {
            let id = self.planet_dialog.campaign_rules.planet.unwrap();
            self.planet_dialog.campaign_rules.draw(
                list,
                &planets.all[id as usize],
                &self.bundle,
                &self.styles,
            );
        }
    }
    pub fn update_logic_dialog(&mut self, logic: &crate::core::Logic, delta_ticks: f32) {
        self.message_config.update(&logic.world, &logic.units);
        if self.logic_dialog.shown {
            self.logic_dialog.mobile = self.menu.platform.mobile;
            self.logic_dialog.in_menu = logic.state.is_menu();
            self.logic_dialog
                .refresh_world_variables(&logic.world, &logic.units, delta_ticks);
        }
    }
    pub fn input_settings(
        &mut self,
        event: UiInput,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        match self.settings.input(event, &self.bundle, metrics, assets, &mut self.button_clicked) {
            Ok(actions) => actions,
            Err(error) => {
                self.show_error_message(error.to_string());
                Vec::new()
            }
        }
    }
    pub fn input_message(
        &mut self,
        event: UiInput,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        self.message_config.input(event, world, units, metrics)
    }
    pub fn draw_message(
        &mut self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        if self.message_config.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.message_config
                .draw(list, &self.bundle, &self.styles, metrics, assets);
        }
    }
    pub fn new(
        bundle: Bundle,
        version: String,
        stone: crate::ctype::ContentRef,
        mut settings: dialogs::settings_menu_dialog::SettingsMenuDialog,
    ) -> Self {
        Self::load_colors();
        let about = dialogs::about_dialog::AboutDialog::new(&bundle);
        settings.settings.defaults(
            "locale",
            crate::arc::settings::SettingValue::String("default".into()),
        );
        let styles = Styles::load();
        let mut tooltips = crate::arc::scene::ui::tooltip_manager::TooltipManager::default();
        tooltips.text_background = Some(styles.drawables["black8"].clone());
        tooltips.text_margin = 4.0;
        let hud = fragments::hud_fragment::HudFragment::default();
        let announcements = announcements::Announcements::default();
        announcements.set_core_info(hud.core_info_view());
        Self {
            tooltips,
            hand_cursor: Default::default(),
            bundle,
            styles,
            announcements,
            menu: MenuFragment::new(version),
            menus: menus::Menus::default(),
            labels: crate::entities::world_labels::WorldLabelUi::default(),
            load_dialog: dialogs::load_dialog::LoadDialog::default(),
            save_dialog: dialogs::save_dialog::SaveDialog::default(),
            loading: fragments::loading_fragment::LoadingFragment::default(),
            fade_in: fragments::fade_in_fragment::FadeInFragment::default(),
            performance: fragments::performance_fragment::PerformanceFragment,
            hud,
            hud_unit_info: Default::default(),
            minimap: Default::default(),
            minimapfrag: Default::default(),
            hints: fragments::hints_fragment::HintsFragment::default(),
            placement: fragments::placement_fragment::PlacementFragment::default(),
            content_info: dialogs::content_info_dialog::ContentInfoDialog::default(),
            database: dialogs::database_dialog::DatabaseDialog::default(),
            config: fragments::block_config_fragment::BlockConfigFragment::default(),
            inventory: fragments::block_inventory_fragment::BlockInventoryFragment::default(),
            about,
            custom: dialogs::custom_game_dialog::CustomGameDialog::default(),
            editor: dialogs::map_editor_dialog::MapEditorDialog::new(stone),
            editor_maps: dialogs::editor_maps_dialog::EditorMapsDialog::default(),
            wave_info: crate::editor::wave_info_dialog::WaveInfoDialog::default(),
            logic_dialog: dialogs::logic_dialog::LogicDialog::default(),
            effects: dialogs::effects_dialog::EffectsDialog::default(),
            effects_statement: None,
            planet_dialog: dialogs::planet_dialog::PlanetDialog::default(),
            research_dialog: dialogs::research_dialog::ResearchDialog::default(),
            schematics: dialogs::schematics_dialog::SchematicsDialog::default(),
            join: dialogs::join_dialog::JoinDialog::default(),
            host: dialogs::host_dialog::HostDialog::default(),
            admins: dialogs::admins_dialog::AdminsDialog::default(),
            bans: dialogs::bans_dialog::BansDialog::default(),
            traces: dialogs::trace_dialog::TraceDialog::default(),
            mods: dialogs::mods_dialog::ModsDialog::default(),
            mod_content: dialogs::mod_content_dialog::ModContentDialog::default(),
            mod_browser: dialogs::mod_browser_dialog::ModBrowserDialog::default(),
            players: fragments::player_list_fragment::PlayerListFragment::default(),
            chat: fragments::chat_fragment::ChatFragment::default(),
            console: fragments::console_fragment::ConsoleFragment::default(),
            canvas: dialogs::canvas_edit_dialog::CanvasEditDialog::default(),
            restart: dialogs::restart_dialog::RestartDialog::default(),
            campaign_complete: dialogs::campaign_complete_dialog::CampaignCompleteDialog::default(),
            full_text: dialogs::full_text_dialog::FullTextDialog::default(),
            difficulty_guide: dialogs::restart_dialog::DifficultyGuideDialog::default(),
            player_palette: dialogs::palette_dialog::PaletteDialog::default(),
            game_data: dialogs::game_data_dialog::GameDataDialog::default(),
            controls: dialogs::controls_dialog::ControlsDialog::default(),
            building_color: dialogs::color_picker::ColorPicker::default(),
            message_config: dialogs::message_config_dialog::MessageConfigDialog::default(),
            building_color_target: None,
            pending_actions: Vec::new(),
            modal_pause: ModalPauseState::default(),
            base_dialogs: base_dialog::BaseDialogState::default(),
            button_clicked: false,
            active_stat_planet: None,
            game_rules: dialogs::custom_rules_dialog::CustomRulesDialog::new(false),
            game_rules_value: None,
            paused: false,
            paused_dialog: dialogs::paused_dialog::PausedDialog::default(),
            discord: dialogs::discord_dialog::DiscordDialog::default(),
            settings,
            language: dialogs::language_dialog::LanguageDialog::new(),
            system_locale: "en".into(),
            error_message: notifications::ErrorMessage::default(),
            info_fades: Vec::new(),
            viewport: [0.0, 0.0],
            scale: 1.0,
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.tooltips.resize([width, height], scale);
        self.tooltips.offset_y = 19.0 + if self.menu.platform.mobile { 60.0 * scale } else { 0.0 };
        self.menu.resize(width, height, scale);
        self.menus.resize(width, height, scale);
        self.hud.resize(width, height, scale);
        self.hints.resize(width, height, scale);
        self.placement.resize(width, height, scale);
        self.content_info.resize(width, height, scale);
        self.database.resize(width, height, scale);
        self.about.resize(width, height, scale);
        self.custom.resize(width, height, scale);
        self.editor.resize(width, height, scale, self.menu.platform.mobile);
        self.editor_maps.resize(width, height, scale);
        self.wave_info.resize(width, height, scale);
        self.logic_dialog.resize(width, height, scale);
        self.effects.resize(width, height, scale);
        self.planet_dialog.resize(width, height, scale);
        self.research_dialog.resize(width, height, scale);
        self.schematics.resize(width, height, scale);
        self.join.resize(width, height, scale);
        self.host.resize(width, height, scale);
        self.admins.resize(width, height, scale);
        self.bans.resize(width, height, scale);
        self.traces.resize(width, height, scale);
        self.mods.resize(width, height, scale);
        self.mod_content.resize(width, height, scale);
        self.mod_browser.resize(width, height, scale);
        self.players.resize(width, height, scale);
        self.chat.resize(width, height, scale);
        self.console.resize(width, height, scale);
        self.restart.resize(width, height, scale);
        self.campaign_complete.resize(width, height, scale);
        self.full_text.resize(width, height, scale);
        self.difficulty_guide.resize(width, height, scale);
        self.player_palette.resize(width, height, scale);
        self.game_data.resize(width, height, scale);
        self.controls.resize(width, height, scale);
        self.building_color.resize(width, height, scale);
        self.message_config.resize(width, height, scale);
        if let Some(action) = self.canvas.resize(width, height, scale) {
            self.pending_actions.push(UiAction::CanvasCommand(action));
        }
        self.game_rules.resize(width, height, scale);
        self.discord.resize(width, height, scale);
        self.settings.resize(width, height, scale);
        self.language.resize(width, height, scale);
        self.error_message.resize(width, height, scale);
        self.paused_dialog.resize(width, height, scale);
        self.load_dialog.mobile = self.menu.platform.mobile;
        self.load_dialog.resize(width, height, scale);
        self.save_dialog.mobile = self.menu.platform.mobile;
        self.save_dialog.resize(width, height, scale);
        self.loading.resize(width, height, scale);
        self.viewport = [width, height];
        self.scale = scale;
        self.announcements.set_scale(scale);
    }
    pub fn set_contributors(&mut self, text: &str) {
        self.about.set_contributors(text);
    }
    pub fn set_maps(&mut self, maps: Vec<crate::maps::Map>) {
        self.custom.set_maps(maps);
    }
    pub fn prepare_map_rules(
        &mut self,
        current: &crate::game::RulesRef,
        registry: &crate::content::ContentRegistry,
        waves: &mut crate::game::Waves,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
        self.custom.list.prepare_planets(registry, waves, read)?;
        self.custom.play.prepare_rules(current, registry, waves, read)
    }
    pub fn set_rule_planets(&mut self, planets: &crate::content::Planets) {
        if !self.menu.platform.mobile {
            self.custom.list.enable_desktop(planets, &self.bundle);
        }
        self.custom.play.custom_rules.set_planets(planets);
        self.game_rules.set_planets(planets);
    }
    pub fn apply_rules_planet(
        &mut self,
        id: crate::ContentId,
        planets: &crate::content::Planets,
        registry: &crate::content::ContentRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) {
        let planet = &planets.all[id as usize];
        if self.game_rules.shown {
            self.game_rules
                .apply_planet(self.game_rules_value.as_mut().unwrap(), planet, registry, read);
        } else {
            self.custom.play.apply_rules_planet(planet, registry, read);
        }
    }
    pub fn set_rules_clipboard_available(&mut self, text: Option<&str>) {
        if self.game_rules.shown {
            self.game_rules.set_clipboard_available(text);
        } else {
            self.custom.play.custom_rules.set_clipboard_available(text);
        }
    }
    pub fn copy_rules_clipboard(
        &self,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
    ) -> Result<String, String> {
        if self.game_rules.shown {
            let mut rules = self.game_rules_value.as_ref().unwrap().clone();
            rules.spawns = crate::game::SpawnGroups::new();
            crate::io::json_io::write(&rules, registry, blocks, position)
        } else {
            self.custom.play.copy_rules_text(registry, blocks, position)
        }
    }
    pub fn rules_clipboard_copied(&mut self) {
        if self.game_rules.shown {
            self.game_rules.clipboard_completed();
        } else {
            self.custom.play.custom_rules.clipboard_completed();
        }
        self.show_info_fade("@copied");
    }
    pub fn paste_rules_clipboard(
        &mut self,
        text: &str,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition, read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
        if self.game_rules.shown {
            self.game_rules.clipboard_completed();
            let mut rules: crate::game::Rules = crate::io::json_io::read(text, registry, read)?;
            let previous = self.game_rules_value.as_ref().unwrap();
            rules.spawns = previous.spawns.clone();
            rules.objectives = previous.objectives.clone();
            self.game_rules.show(&rules);
            self.game_rules.changed = true;
            self.game_rules_value = Some(rules);
            Ok(())
        } else {
            self.custom.play.paste_rules_text(text, registry, blocks, position, read)
        }
    }
    /// PausedDialog edits a JsonIO copy and only applies it after the child dialog closes.
    pub fn show_game_rules(
        &mut self,
        state: &crate::game::GameState,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition, read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
        let rules = state.rules.borrow().copy(registry, blocks, position, read)?;
        self.game_rules.in_game = state.is_game();
        self.game_rules.changed = false;
        self.game_rules.show(&rules);
        self.game_rules_value = Some(rules);
        Ok(())
    }
    /// Invoke the source provider at the reset click, not when the dialog opens.
    pub fn reset_rules(
        &mut self,
        state: &crate::game::GameState,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        waves: &mut crate::game::Waves,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
        if self.game_rules.shown {
            let rules = state.rules.borrow().copy(registry, blocks, position, read)?;
            self.game_rules.reset_completed(&rules);
            self.game_rules_value = Some(rules);
            Ok(())
        } else {
            self.custom.play.reset_rules(&state.rules, registry, waves, read)
        }
    }
    pub fn take_game_rules(&mut self) -> crate::game::Rules {
        self.game_rules_value.take().unwrap()
    }
    pub fn load_persistent_ui(&mut self) {
        self.custom.list.settings = self.settings.settings.get_json(
            "editormapviewsettings",
            dialogs::map_list_dialog::MapViewSettings::default,
        );
        self.editor_maps.list.settings = self.custom.list.settings.clone();
    }
    pub fn set_game_state(&mut self, menu: bool, paused: bool) {
        self.menu.visible = menu;
        self.paused = paused;
    }
    pub fn sync_game(&mut self, state: &crate::game::GameState) {
        self.active_stat_planet = state.is_game().then(|| state.get_planet());
        self.set_game_state(state.is_menu(), state.is_paused());
        self.paused_dialog.sync(state);
    }
    fn has_dialog_outside_editor_and_players(&self) -> bool {
        self.content_info.shown
            || self.database.shown
            || self.loading.captures_input()
            || self.menus.shown()
            || self.load_dialog.shown
            || self.save_dialog.shown
            || self.error_message.text.is_some()
            || self.discord.shown
            || self.language.shown
            || self.settings.shown
            || self.paused_dialog.shown
            || self.about.shown
            || self.custom.shown()
            || self.game_rules.shown
            || self.editor_maps.shown()
            || self.wave_info.shown
            || self.editor.processors.shown
            || self.logic_dialog.shown
            || self.effects.shown
            || self.planet_dialog.shown
            || self.research_dialog.shown
            || self.schematics.shown
            || self.join.shown
            || self.host.shown
            || self.admins.shown
            || self.bans.shown
            || self.traces.shown
            || self.mods.shown
            || self.mod_content.shown
            || self.mod_browser.shown
            || self.canvas.shown
            || self.restart.shown
            || self.campaign_complete.shown
            || self.full_text.shown
            || self.difficulty_guide.shown
            || self.player_palette.shown
            || self.game_data.shown
            || self.controls.shown
            || self.building_color.shown
            || self.message_config.shown
            || self.planet_dialog.campaign_rules.shown
            || self.planet_dialog.loadouts.shown
    }
    fn has_dialog_outside_editor(&self) -> bool {
        self.players.shown || self.has_dialog_outside_editor_and_players()
    }
    pub fn player_list_input_available(&self) -> bool {
        self.players.shown && !self.editor.shown && !self.has_dialog_outside_editor_and_players()
    }
    pub fn player_list_binding_available(&self) -> bool {
        self.player_list_input_available() && !self.players.has_popup()
    }
    pub fn has_dialog(&self) -> bool {
        self.editor.shown || self.has_dialog_outside_editor()
    }
    /// Track the root, not its child popups. Esc/back inside a category or a
    /// map preview must not start a return to the desktop menu.
    pub fn sync_desktop_menu(&mut self, pointer: [f32; 2]) {
        if self.menu.platform.mobile {
            return;
        }
        if !self.menu.visible || self.editor.shown {
            self.menu.sync_scene(pointer, true, None);
            return;
        }
        let root = if self.settings.shown {
            Some(MenuDialog::Settings)
        } else if self.join.shown {
            Some(MenuDialog::Join)
        } else if self.custom.list.shown {
            Some(MenuDialog::Custom)
        } else if self.editor_maps.list.shown {
            Some(MenuDialog::EditorMaps)
        } else {
            None
        };
        let covered = self.has_dialog();
        self.menu.sync_scene(pointer, covered, root);
    }
    pub fn editor_scene_active(&self) -> bool {
        self.editor.shown && !self.has_dialog_outside_editor() && !self.editor.has_child_dialog()
    }
    /// CustomRules uses the live text metrics and the scene-owned native text host.
    pub fn input_rules(
        &mut self, event: UiInput, logic: &mut crate::core::Logic,
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        if self.game_rules.shown {
            let rules = self.game_rules_value.as_mut().unwrap();
            if self.game_rules.has_content_child() {
                if let Some(message) =
                    self.game_rules
                        .input_content(event, rules, logic, &self.bundle, metrics)
                {
                    self.show_info(message);
                }
                return self.game_rules.take_text_commands().into_iter()
                    .map(UiAction::TextFieldCommand).collect();
            }
            let reset = self.game_rules.input(event, rules, &self.bundle, metrics);
            let mut actions: Vec<_> = self.game_rules.take_text_commands()
                .into_iter().map(UiAction::TextFieldCommand).collect();
            if reset {
                actions.push(UiAction::RulesReset);
                return actions;
            }
            self.game_rules.open_content_child(rules, logic);
            if let Some(id) = self.game_rules.take_planet_choice() {
                actions.push(UiAction::RulesPlanet(id));
                return actions;
            }
            if !self.game_rules.shown {
                actions.push(UiAction::ApplyGameRules);
                return actions;
            }
            actions.extend(self.game_rules.take_clipboard_command().map(UiAction::RulesClipboard));
            return actions;
        }
        if self.custom.play.custom_rules.has_content_child() {
            if let Some(message) = self
                .custom
                .play
                .input_rules_content(event, logic, &self.bundle, metrics)
            {
                self.show_info(message);
            }
            return self.custom.play.custom_rules.take_text_commands().into_iter()
                .map(UiAction::TextFieldCommand).collect();
        }
        let actions = self.custom.play.input_rules(event, &self.bundle, metrics);
        self.custom.play.open_rules_content(logic);
        actions
    }
    pub fn input_game(&mut self, event: UiInput, logic: &mut crate::core::Logic) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        if !self.has_dialog() {
            let actions = self.hud.input(&event, logic);
            if !actions.is_empty() {
                return actions;
            }
            if let Some(actions) = self.hints.input(&event) {
                return actions;
            }
        }
        let actions = self.input(event);
        self.custom.play.open_rules_content(logic);
        actions
    }
    /// An active save dialog edits through the same native text host as other
    /// context-backed dialogs and borrows the application's single Saves store.
    pub fn input_saves(
        &mut self,
        event: UiInput,
        saves: &crate::game::Saves,
        metrics: &impl element::TextMetrics,
    ) -> (
        Vec<UiAction>,
        Vec<(
            dialogs::load_dialog::SaveDialogKind,
            dialogs::load_dialog::SaveDialogCommand,
        )>,
    ) {
        use dialogs::load_dialog::SaveDialogKind;
        if let Some(actions) = self.input_overlay(&event) {
            return (actions, Vec::new());
        }
        let (kind, dialog) = if self.save_dialog.shown {
            (SaveDialogKind::Save, &mut self.save_dialog.dialog)
        } else {
            (SaveDialogKind::Load, &mut self.load_dialog)
        };
        let commands = dialog.input(
            event, saves, &mut self.settings.settings, &self.bundle, metrics, &mut self.button_clicked,
        )
            .into_iter().map(|command| (kind, command)).collect();
        let actions = dialog.take_text_commands().into_iter()
            .map(UiAction::TextFieldCommand).collect();
        if let Some(label) = dialog.loading_label() {
            self.loading.show(label);
        }
        (actions, commands)
    }
    /// Non-dialog actions retain the normal game path that opens Load/Save.
    /// Active dialogs have already consumed their event in input_saves.
    pub fn input_game_with_saves(
        &mut self,
        event: UiInput,
        logic: &mut crate::core::Logic,
        _saves: &crate::game::Saves,
    ) -> (
        Vec<UiAction>,
        Vec<(
            dialogs::load_dialog::SaveDialogKind,
            dialogs::load_dialog::SaveDialogCommand,
        )>,
    ) {
        use dialogs::paused_dialog::PauseCommand;
        if let Some(actions) = self.input_overlay(&event) {
            return (actions, Vec::new());
        }
        let mut actions = self.input_game(event, logic);
        actions.retain(|action| match action {
            UiAction::LoadGame | UiAction::PauseCommand(PauseCommand::LoadGame) => {
                self.load_dialog.show();
                false
            }
            UiAction::PauseCommand(PauseCommand::SaveGame) => {
                self.save_dialog.show();
                false
            }
            _ => true,
        });
        (actions, Vec::new())
    }
    pub fn enter_saves(
        &mut self,
        saves: &crate::game::Saves,
    ) -> Vec<(
        dialogs::load_dialog::SaveDialogKind,
        dialogs::load_dialog::SaveDialogCommand,
    )> {
        use dialogs::load_dialog::SaveDialogKind;
        if self.error_message.text.is_some() || self.loading.captures_input() {
            return Vec::new();
        }
        let commands = if self.save_dialog.shown {
            self.save_dialog
                .enter(saves, &mut self.settings.settings)
                .into_iter()
                .map(|command| (SaveDialogKind::Save, command))
                .collect()
        } else if self.load_dialog.shown {
            self.load_dialog
                .enter(saves, &mut self.settings.settings)
                .into_iter()
                .map(|command| (SaveDialogKind::Load, command))
                .collect()
        } else {
            Vec::new()
        };
        if let Some(label) = self
            .save_dialog
            .loading_label()
            .or_else(|| self.load_dialog.loading_label())
        {
            self.loading.show(label);
        }
        commands
    }
    pub fn update_saves(
        &mut self,
        is_menu: bool,
    ) -> Vec<(
        dialogs::load_dialog::SaveDialogKind,
        dialogs::load_dialog::SaveDialogCommand,
    )> {
        use dialogs::load_dialog::SaveDialogKind;
        self.save_dialog
            .update(is_menu)
            .into_iter()
            .map(|command| (SaveDialogKind::Save, command))
            .chain(
                self.load_dialog
                    .update(is_menu)
                    .into_iter()
                    .map(|command| (SaveDialogKind::Load, command)),
            )
            .collect()
    }
    pub fn save_command_completed(
        &mut self,
        kind: dialogs::load_dialog::SaveDialogKind,
        command: &dialogs::load_dialog::SaveDialogCommand,
    ) {
        match kind {
            dialogs::load_dialog::SaveDialogKind::Load => self.load_dialog.completed(command),
            dialogs::load_dialog::SaveDialogKind::Save => self.save_dialog.completed(command),
        }
        if matches!(
            command,
            dialogs::load_dialog::SaveDialogCommand::Load(_)
                | dialogs::load_dialog::SaveDialogCommand::Add(_)
        ) {
            self.loading.hide();
        }
    }
    pub fn save_command_started(
        &mut self,
        kind: dialogs::load_dialog::SaveDialogKind,
        command: &dialogs::load_dialog::SaveDialogCommand,
    ) {
        match kind {
            dialogs::load_dialog::SaveDialogKind::Load => self.load_dialog.started(command),
            dialogs::load_dialog::SaveDialogKind::Save => self.save_dialog.started(command),
        }
        if matches!(command, dialogs::load_dialog::SaveDialogCommand::Save(_)) {
            self.loading.hide();
        }
    }
    pub fn save_command_failed(&mut self, kind: dialogs::load_dialog::SaveDialogKind) {
        match kind {
            dialogs::load_dialog::SaveDialogKind::Load => self.load_dialog.failed(),
            dialogs::load_dialog::SaveDialogKind::Save => self.save_dialog.failed(),
        }
        self.loading.hide();
    }
    pub fn draw_saves(
        &mut self,
        list: &mut DrawList,
        saves: &crate::game::Saves,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
        mut preview: impl FnMut(&crate::game::SaveSlot) -> Option<crate::graphics::draw::TextureRegion>,
        mut date: impl FnMut(i64) -> String,
    ) {
        if self.load_dialog.shown {
            self.load_dialog.set_text_styles(&self.styles, assets);
            self.load_dialog.draw(
                list,
                saves,
                &self.settings.settings,
                &self.bundle,
                &self.styles,
                metrics,
                &mut preview,
                &mut date,
            );
        }
        if self.save_dialog.shown {
            self.save_dialog.set_text_styles(&self.styles, assets);
            self.save_dialog.draw(
                list,
                saves,
                &self.settings.settings,
                &self.bundle,
                &self.styles,
                metrics,
                &mut preview,
                &mut date,
            );
        }
    }
    pub fn draw_loading(
        &mut self,
        list: &mut DrawList,
        atlas: &impl crate::graphics::draw::RegionSource,
        metrics: &impl element::TextMetrics,
    ) {
        self.loading
            .draw(list, &self.bundle, &self.styles, atlas, metrics);
    }
    pub fn draw_hud(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        objective_texts: &[String],
        player: Option<&fragments::hud_fragment::HudPlayerDisplay<'_>>,
        metrics: &impl element::TextMetrics,
        icons: &fonts::ContentIcons,
        bar_top_width: f32,
    ) {
        self.hud
            .draw(list, logic, &self.bundle, &self.styles, objective_texts, player, metrics, icons, bar_top_width);
        self.hud_unit_info.layout(self.hud.wave_bottom(), self.scale);
        self.hud_unit_info.draw(list);
        self.hud.draw_spawn_warning(list, logic, &self.bundle, &self.styles, metrics,
            player.is_some_and(|player| player.near_spawn));
    }
    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        if self.full_text.shown {
            return self.full_text.input(event);
        }
        if self.campaign_complete.shown {
            return self
                .campaign_complete
                .input(event)
                .into_iter()
                .map(UiAction::CampaignCompleteCommand)
                .collect();
        }
        if self.player_palette.shown {
            return self
                .player_palette
                .input(event)
                .map(UiAction::PlayerColor)
                .into_iter()
                .collect();
        }
        if self.building_color.shown {
            if let Some(color) = self.building_color.input(event) {
                return vec![UiAction::BuildingConfig(
                    fragments::block_config_fragment::BuildingConfigCommand::ConfigureRef {
                        building: self.building_color_target.take().unwrap(),
                        value: fragments::block_config_fragment::BuildingConfigValue::Integer(
                            color.rgba() as i32,
                        ),
                    },
                )];
            }
            return Vec::new();
        }
        if self.game_data.shown {
            return self
                .game_data
                .input(event, &mut self.button_clicked)
                .into_iter()
                .map(UiAction::GameDataCommand)
                .collect();
        }
        if self.canvas.shown {
            return self
                .canvas
                .input(event)
                .map(UiAction::CanvasCommand)
                .into_iter()
                .collect();
        }
        if self.content_info.shown {
            return self.content_info.input(event);
        }
        if self.mod_content.shown {
            return self.mod_content.input(event);
        }
        if self.traces.shown {
            return self.traces.input(event, &self.bundle);
        }
        if self.admins.shown {
            return self
                .admins
                .input(event, &self.bundle)
                .into_iter()
                .map(UiAction::AdministrationCommand)
                .collect();
        }
        if self.bans.shown {
            return self
                .bans
                .input(event, &self.bundle)
                .into_iter()
                .map(UiAction::AdministrationCommand)
                .collect();
        }
        if self.discord.shown {
            return self.discord.input(event, &mut self.button_clicked);
        }
        if self.language.shown {
            let actions = self.language.input(event, &mut self.settings.settings, &mut self.button_clicked);
            if !actions.is_empty() {
                self.error_message.show_language_restart(self.language.pointer);
            } else if !self.language.shown {
                self.settings.pointer = self.language.pointer;
            }
            return actions;
        }
        if self.paused_dialog.shown {
            let actions = self.paused_dialog.input(event, &mut self.button_clicked);
            if actions.contains(&UiAction::Settings) {
                self.settings.show();
                return actions
                    .into_iter()
                    .filter(|action| *action != UiAction::Settings)
                    .collect();
            }
            return actions;
        }
        if self.about.shown {
            return self.about.input(event, &mut self.button_clicked);
        }
        if self.custom.shown() {
            let mut actions = self.custom.input(event, &self.bundle);
            if self.custom.list.filters.save_requested {
                self.custom.list.filters.save_requested = false;
                self.editor_maps.list.settings = self.custom.list.settings.clone();
                match self
                    .settings
                    .settings
                    .put_json("editormapviewsettings", &self.custom.list.settings)
                {
                    Ok(()) => actions.push(UiAction::SettingsChanged(
                        dialogs::settings_menu_dialog::SettingsChange {
                            name: "editormapviewsettings".into(),
                            value: self.settings.settings.get("editormapviewsettings").cloned(),
                        },
                    )),
                    Err(error) => self.show_error_message(error.to_string()),
                }
            }
            return actions;
        }
        // Desktop opening follows Binding.menu. Escape remains the fixed
        // BaseDialog close key on a shown pause menu or its top child.
        if self.paused_dialog.mobile && !self.menu.visible && event == UiInput::KeyEscape {
            return self.paused_dialog.show();
        }
        let mut actions = self.menu.input(event, &mut self.button_clicked);
        actions.retain(|action| {
            if *action == UiAction::ModContentError {
                self.show_info("@mod.noerrorplay");
                false
            } else if *action == UiAction::About {
                self.about.ios = self.menu.platform.ios;
                self.about.steam = self.menu.platform.steam;
                self.about.show();
                false
            } else if *action == UiAction::Discord {
                self.discord.show();
                false
            } else if *action == UiAction::Settings {
                self.settings.show();
                false
            } else if *action == UiAction::CustomGame {
                self.custom.show();
                false
            } else {
                true
            }
        });
        actions
    }
    pub fn update(&mut self, delta_seconds: f32, in_menu: bool) {
        self.menus.act(delta_seconds);
        self.fade_in.act();
        self.tooltips.update(delta_seconds);
        self.announcements.update(delta_seconds, in_menu, self.hud.shown, self.hud.shown());
        self.restart.update(delta_seconds);
        self.campaign_complete.update(delta_seconds);
        self.research_dialog.update(delta_seconds);
        self.language.update(delta_seconds, &mut self.settings.settings, &self.system_locale);
        self.load_dialog.act(delta_seconds);
        self.save_dialog.act(delta_seconds);
        self.loading.update(delta_seconds);
        self.logic_dialog.update(delta_seconds * 60.0);
        self.pending_actions.extend(self.chat.update().into_iter().map(UiAction::ChatCommand));
        self.pending_actions.extend(
            self.join
                .update(delta_seconds * 60.0)
                .into_iter()
                .map(UiAction::JoinCommand),
        );
        self.menu.update(delta_seconds);
        self.settings.act(delta_seconds);
        self.database.act(delta_seconds);
        for info in &mut self.info_fades {
            info.elapsed += delta_seconds;
        }
        self.info_fades.retain(|info| info.elapsed < info.duration);
    }
    pub fn take_button_click(&mut self) -> bool {
        std::mem::take(&mut self.button_clicked) | self.menus.take_button_click() | self.custom.take_button_click()
    }
    pub fn take_actions(&mut self) -> Vec<UiAction> {
        std::mem::take(&mut self.pending_actions)
    }
    pub fn update_canvas(&mut self, logic: &crate::core::Logic, delta_ticks: f32) {
        if self.canvas.shown {
            let valid = self.canvas.valid(&logic.world, &logic.units);
            if let Some(action) = self.canvas.update(delta_ticks, valid) {
                self.pending_actions.push(UiAction::CanvasCommand(action));
            }
        }
    }
    /// Installed-mod text fields retain the original command consumer while
    /// their native text commands use the application's single text host.
    pub fn input_mods(&mut self, event: UiInput, metrics: &impl element::TextMetrics) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        let commands = self.mods.input(event, &self.bundle, metrics);
        let mut actions: Vec<_> = self.mods.take_text_commands().into_iter()
            .map(UiAction::TextFieldCommand).collect();
        actions.extend(commands.into_iter().map(UiAction::ModsCommand));
        actions
    }
    pub fn input_host(&mut self, event: UiInput, metrics: &impl element::TextMetrics) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        let commands = self.host.input(event, &self.bundle, metrics);
        let mut actions: Vec<_> = self.host.take_text_commands().into_iter()
            .map(UiAction::TextFieldCommand).collect();
        actions.extend(commands.into_iter().map(UiAction::HostCommand));
        actions
    }
    pub fn input_join(&mut self, event: UiInput, metrics: &impl element::TextMetrics) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        let commands = self.join.input(event, &self.bundle, metrics);
        let mut actions: Vec<_> = self.join.take_text_commands().into_iter()
            .map(UiAction::TextFieldCommand).collect();
        actions.extend(commands.into_iter().map(UiAction::JoinCommand));
        actions
    }
    /// Chat editing uses the same live font metrics and native command path as dialog fields.
    pub fn input_chat(&mut self, event: UiInput, metrics: &impl element::TextMetrics) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        let commands = self.chat.input(event, &self.bundle, metrics);
        let mut actions: Vec<_> = self.chat.take_text_commands().into_iter()
            .map(UiAction::TextFieldCommand).collect();
        actions.extend(commands.into_iter().map(UiAction::ChatCommand));
        actions
    }
    pub fn draw_chat(&mut self, list: &mut DrawList, metrics: &impl element::TextMetrics, delta_ticks: f32) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        if self.hud.shown() {
            self.chat.opacity = self.settings.settings.get_int("chatopacity") as f32 / 100.0;
            self.chat.draw(list, &self.bundle, &self.styles, metrics, delta_ticks);
        }
    }
    pub fn update_menus(&mut self, network_active: bool, client: bool, in_game: bool) {
        self.pending_actions.extend(
            self.menus
                .update(network_active, client, in_game)
                .into_iter()
                .map(UiAction::MenuCommand),
        );
    }
    pub fn draw_menus(
        &mut self,
        list: &mut DrawList,
        atlas: &impl menu_builder::MenuAssetSource,
        metrics: &impl element::TextMetrics,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.menus
            .draw(list, &self.bundle, &self.styles, atlas, metrics);
    }
    pub fn show_player_color(&mut self, color: crate::arc::graphics::Color) {
        self.player_palette.show(color);
    }
    pub fn show_light_color(
        &mut self,
        building: crate::world::BuildingRef,
        color: i32,
    ) {
        self.building_color_target = Some(building);
        self.building_color.show(
            crate::arc::graphics::Color {
                a: 0.5,
                ..crate::arc::graphics::Color::rgba8888(color as u32)
            },
            false,
        );
    }
    pub fn show_error_message(&mut self, text: impl Into<String>) {
        self.error_message.show(text.into(), false);
    }
    pub fn show_exception(&mut self, text: &str, error: &(dyn std::error::Error + 'static)) {
        self.loading.hide();
        self.error_message.show_exception(self.bundle.resolve(text), error);
    }
    pub fn show_info(&mut self, text: impl Into<String>) {
        self.error_message.show(text.into(), true);
    }
    pub fn show_info_fade(&mut self, text: impl Into<String>) {
        self.info_fades
            .push(notifications::InfoFade::new(text, 7.0));
    }
    /// Recomputes canonical production/logistics stats on every show, as ContentInfoDialog requires.
    pub fn show_block_info(
        &mut self,
        world: &mut crate::core::World,
        reference: &crate::ctype::ContentRef,
        unlocked: bool,
        patched: bool,
    ) {
        world.blocks.resolve_mut(reference).stats = crate::world::meta::Stats::default();
        let mut stats = if let Some(stats) =
            crate::world::blocks::production::runtime::ProductionRuntime::compute_stats(
                world, reference, self.menu.visible,
                |key| self.bundle.get(key).expect("Block stat bundle key exists").to_owned(),
            ) {
            stats
        } else if let Some(stats) = crate::world::blocks::payloads::PayloadRuntime::compute_stats(
            world, reference,
            |key| self.bundle.get(key).expect("Block stat bundle key exists").to_owned(),
        ) {
            stats
        } else {
            let period = world.logistics.stats_time_period(reference);
            let block = world.blocks.resolve_mut(reference);
            if let Some(period) = period { block.stats.time_period = period; }
            block.set_stats(
                |key| self.bundle.get(key).expect("Block stat bundle key exists").to_owned(),
                crate::world::consumers::ConsumerContext { items: &world.items, liquids: &world.liquids },
            );
            block.stats.clone()
        };
        let block = world.resolve_block(reference);
        world.logistics.append_stats(reference, block, &mut stats);
        let stat_planet = if self.planet_dialog.shown {
            Some(self.planet_dialog.state.planet)
        } else { self.active_stat_planet };
        world.logistics.append_localized_stats(
            reference, block, &mut stats, &self.bundle,
            stat_planet == Some(crate::content::Planets::EREKIR),
        );
        self.content_info.show(
            &block.content, &stats, unlocked, patched,
            self.settings.settings.get_bool("console"),
            block.subclass.as_deref().unwrap_or("Block"),
        );
        world.blocks.resolve_mut(reference).stats = stats;
    }
    pub fn draw_content_dialog(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        network_client: bool,
        metrics: &impl element::TextMetrics,
        atlas: &impl crate::ui::menu_builder::MenuAssetSource,
        icons: &fonts::ContentIcons,
        planets: &crate::content::Planets,
        presets: &crate::content::SectorPresets,
    ) {
        if self.content_info.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.content_info.draw(
                list,
                logic,
                network_client,
                &self.bundle,
                &self.styles,
                metrics,
                atlas,
                icons,
                planets,
                presets,
            );
        }
    }
    pub fn draw_rules_content(&mut self, list: &mut DrawList, logic: &crate::core::Logic, metrics: &impl element::TextMetrics) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.custom
            .play
            .draw_rules_content(list, logic, &self.bundle, &self.styles, metrics);
        if self.game_rules.shown {
            self.game_rules.draw_content(
                list,
                self.game_rules_value.as_ref().unwrap(),
                logic,
                &self.bundle,
                &self.styles,
                metrics,
            );
        }
    }
    pub fn show_block_info_with_bullets(
        &mut self,
        world: &mut crate::core::World,
        reference: &crate::ctype::ContentRef,
        unlocked: bool,
        patched: bool,
        bullets: &mut [crate::entities::bullet::BulletDefinition],
        status_none: &crate::type_::StatusEffectRef,
    ) {
        self.show_block_info(world, reference, unlocked, patched);
        world.defense.append_stats(
            &mut self.content_info.stats, world.resolve_block(reference), bullets,
            &world.liquids, self.bundle.get("bar.strength").unwrap(), status_none,
        );
        world.blocks.resolve_mut(reference).stats = self.content_info.stats.clone();
    }
    pub fn show_unit_info(
        &mut self,
        logic: &crate::core::Logic,
        reference: &crate::ctype::ContentRef,
        network_client: bool,
        patched: bool,
    ) {
        let unit = logic.units.resolve_unit_type(reference);
        let requirements = crate::content::runtime_context::RuntimeUnitRequirements {
            world: &logic.world,
            units: &logic.units,
        };
        let stats = unit.compute_stats(
            &logic.world,
            &requirements,
            &self.bundle,
            &self.settings.settings,
        );
        self.content_info.show(
            &unit.unlockable,
            &stats,
            unit.unlocked_rules(network_client, &logic.state.rules.borrow().researched),
            patched,
            self.settings.settings.get_bool("console"),
            match unit.type_class() {
                crate::type_::UnitTypeClass::Unit => "UnitType",
                crate::type_::UnitTypeClass::Erekir => "ErekirUnitType",
                crate::type_::UnitTypeClass::Tank => "TankUnitType",
                crate::type_::UnitTypeClass::Missile => "MissileUnitType",
                crate::type_::UnitTypeClass::Neoplasm => "NeoplasmUnitType",
            },
        );
    }
    pub fn show_content_info(
        &mut self,
        logic: &mut crate::core::Logic,
        planets: &crate::content::Planets,
        presets: &crate::content::SectorPresets,
        value: &crate::ctype::ContentValue,
        icons: &fonts::ContentIcons,
    ) -> Result<(), String> {
        use crate::ctype::{ContentType, ContentValue};
        let patched = logic.state.is_game() && logic.state.data.borrow().is_patched(value);
        let (content, stats, class) = match value {
            ContentValue::Block(reference) => {
                let unlocked = logic.world.resolve_block(reference)
                    .unlocked_rules(logic.network_client, &logic.state.rules.borrow().researched);
                self.show_block_info_with_bullets(
                    &mut logic.world,
                    reference,
                    unlocked,
                    patched,
                    &mut logic.combat.bullet_types,
                    logic.units.status_none(),
                );
                return Ok(());
            }
            ContentValue::Weather(reference) => {
                let weather = crate::type_::Weather::resolve(&logic.weather.definitions, reference);
                self.content_info.show(
                    &weather.unlockable,
                    &crate::world::meta::Stats::default(),
                    weather.unlocked_rules(logic.network_client, &logic.state.rules.borrow().researched),
                    patched,
                    self.settings.settings.get_bool("console"),
                    "Weather",
                );
                return Ok(());
            }
            ContentValue::TeamEntry(reference) => {
                let entry = logic.world.team_entries.resolve(reference);
                self.show_team_info(entry, entry.unlocked_rules(logic.network_client, &logic.state.rules.borrow().researched), patched);
                return Ok(());
            }
            ContentValue::Unit(reference) => {
                self.show_unit_info(logic, reference, logic.network_client, patched);
                return Ok(());
            }
            ContentValue::Item(reference) => {
                let item = logic.world.items.resolve_mut(reference);
                let stats = item.compute_stats().clone();
                (&item.unlockable, stats, "Item")
            }
            ContentValue::Liquid(reference) => {
                let liquid = logic.world.liquids.resolve_mut(reference);
                let stats = liquid.compute_stats().clone();
                (&liquid.unlockable, stats, "Liquid")
            }
            ContentValue::Status(reference) => {
                let status = logic.units.status_effects.resolve(reference);
                let stats = status.compute_stats(
                    &logic.units.status_effects,
                    |status| {
                        icons
                            .unicode_str(&status.name)
                            .to_owned()
                    },
                    self.bundle.get("stat.damage").unwrap(),
                );
                (&status.unlockable, stats, "StatusEffect")
            }
            ContentValue::Other(key) => match key.content_type {
            ContentType::Weather => {
                let weather = &logic.weather.definitions[key.id as usize];
                (
                    &weather.unlockable,
                    crate::world::meta::Stats::default(),
                    "Weather",
                )
            }
            ContentType::Planet => {
                let planet = &planets.all[key.id as usize];
                (
                    &planet.unlockable,
                    crate::world::meta::Stats::default(),
                    "Planet",
                )
            }
            ContentType::Sector => {
                let sector = &presets.all[key.id as usize];
                (
                    &sector.unlockable,
                    crate::world::meta::Stats::default(),
                    "SectorPreset",
                )
            }
            _ => {
                return Err(format!(
                    "ContentInfo requires the canonical unlockable definition for {:?}:{}",
                    key.content_type, key.id
                ));
            }
            },
        };
        // Weather/Planet/SectorPreset inherit UnlockableContent.setStats, whose source body is empty.
        self.content_info.show(
            content,
            &stats,
            content.unlocked_rules(logic.network_client, &logic.state.rules.borrow().researched),
            patched,
            self.settings.settings.get_bool("console"),
            class,
        );
        Ok(())
    }
    pub fn show_team_info(
        &mut self,
        entry: &crate::type_::TeamEntry,
        unlocked: bool,
        patched: bool,
    ) {
        self.content_info.show(
            &entry.unlockable,
            &entry.stats,
            unlocked,
            patched,
            self.settings.settings.get_bool("console"),
            "TeamEntry",
        );
        // Arc Label.setText keeps the original @key when the bundle has no entry.
        let key = entry.lore_key();
        self.content_info.set_extra_text(
            self.bundle.get(&key).map(str::to_owned).unwrap_or_else(|| format!("@{key}")),
        );
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        self.menu.draw(list, &self.bundle, &self.styles, metrics, assets);
        self.draw_dialogs(list, metrics, assets);
    }
    pub fn draw_dialogs(
        &mut self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        if self.about.shown {
            self.about.draw(list, &self.bundle, &self.styles);
        }
        let custom_shown = self.custom.shown();
        if !self.menu.platform.mobile && self.custom.list.shown && self.custom.play.shown {
            let key = self.custom.play.last_map.as_ref().unwrap().high_score_key();
            self.custom.play.high_score = self.settings.settings.get_int_or(&key, 0);
        }
        self.menu.draw_dialog(MenuDialog::Custom, custom_shown, list, |list| {
            if custom_shown {
                self.custom.play.custom_rules.set_text_styles(&self.styles, assets);
                self.custom.draw(list, &self.bundle, &self.styles, metrics, assets);
            } else {
                self.custom.list.draw_custom(list, &self.bundle, &self.styles, false, metrics, assets);
            }
        });
        if self.paused_dialog.shown {
            self.paused_dialog.draw(list, &self.bundle, &self.styles);
        }
        if self.game_rules.shown {
            self.game_rules.set_text_styles(&self.styles, assets);
            self.game_rules.draw(
                list,
                self.game_rules_value.as_ref().unwrap(),
                &self.bundle,
                &self.styles,
                metrics,
            );
        }
        self.menu.draw_dialog(MenuDialog::Settings, self.settings.shown, list, |list| {
            self.settings
                .draw(list, &self.bundle, &self.styles, metrics, assets);
        });
        if self.language.shown {
            self.language.layout(metrics, assets);
            self.language.draw(list, &self.bundle, &self.styles);
        }
        if self.discord.shown {
            self.discord.draw(list, &self.bundle, &self.styles);
        }
        self.menu.draw_dialog(MenuDialog::Join, self.join.shown, list, |list| {
            self.join.set_text_styles(&self.styles, assets);
            self.join.draw(list, &self.bundle, &self.styles, metrics);
        });
        if self.host.shown {
            self.host.set_text_styles(&self.styles, assets);
            self.host.draw(list, &self.bundle, &self.styles, metrics);
        }
        if self.players.shown {
            self.players.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.admins.shown {
            self.admins.draw(list, &self.bundle, &self.styles);
        }
        if self.bans.shown {
            self.bans.draw(list, &self.bundle, &self.styles);
        }
        if self.traces.shown {
            self.traces.draw(list, &self.bundle, &self.styles);
        }
        if self.mods.shown {
            self.mods.set_text_styles(&self.styles, assets);
            self.mods.draw(list, &self.bundle, &self.styles, metrics);
        }
        if self.mod_browser.shown {
            self.mod_browser.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.canvas.shown {
            self.canvas.draw(list, &self.bundle, &self.styles);
        }
        if self.player_palette.shown {
            self.player_palette.draw(list, &self.styles);
        }
        if self.game_data.shown {
            self.game_data.draw(list, &self.bundle, &self.styles);
        }
        if self.building_color.shown {
            self.building_color.draw(list, &self.bundle, &self.styles);
        }
    }
    /// Draw exactly once, after all context-backed dialogs, so global modal overlays are not
    /// composited repeatedly or covered by an editor/campaign child.
    pub fn draw_announcements(
        &self, list: &mut DrawList,
    ) {
        self.announcements.draw(list, self.viewport);
    }
    pub fn draw_overlays(
        &mut self,
        list: &mut DrawList,
        atlas: &impl crate::graphics::draw::RegionSource,
        metrics: &impl element::TextMetrics,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.loading
            .draw(list, &self.bundle, &self.styles, atlas, metrics);
        self.error_message.prepare(metrics, &self.bundle);
        self.error_message.draw(list, &self.bundle, &self.styles);
        self.error_message.draw_details(list, &self.styles, metrics);
        for info in &self.info_fades {
            info.draw(list, &self.bundle, self.viewport, self.scale);
        }
    }
}
