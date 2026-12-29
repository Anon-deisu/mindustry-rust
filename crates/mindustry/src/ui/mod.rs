//! Native UI components translated from `mindustry.ui`; game actions are dispatched by core/desktop.
pub mod announcements;
pub mod bar;
pub mod border_image;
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
pub use fragments::menu_fragment::MenuFragment;
pub use styles::Styles;

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    Campaign,
    JoinGame,
    CustomGame,
    LoadGame,
    Schematics,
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
    Trigger(crate::game::event_type::Trigger),
    OpenUri(String),
    CopyToClipboard(String),
    RulesClipboard(dialogs::custom_rules_dialog::RulesClipboardCommand),
    RulesPlanet(crate::ContentId),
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
    RequestAdminWave,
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
    /// Raw editor shortcut key with the modifier state captured by the desktop
    /// input bridge.  MapEditorDialog's Java counterpart samples Core.input
    /// directly during its update tick; carrying the state here keeps that
    /// behavior available to the native scene input path.
    EditorKey {
        key: crate::input::Key,
        control: bool,
        shift: bool,
    },
    KeyTab,
    KeyF5,
    PointerRightDown,
    PointerRightUp,
    PointerMiddleDown,
    PointerMiddleUp,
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
                if variables {
                    State::Playing
                } else {
                    State::Paused
                },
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
    pub labels: &'a mut crate::entities::world_labels::WorldLabelUi,
    pub config: &'a mut fragments::block_config_fragment::BlockConfigFragment,
    pub inventory: &'a mut fragments::block_inventory_fragment::BlockInventoryFragment,
    pub placement: &'a mut fragments::placement_fragment::PlacementFragment,
    pub research_dialog: &'a mut dialogs::research_dialog::ResearchDialog,
    pub planet_dialog: &'a mut dialogs::planet_dialog::PlanetDialog,
    pub restart: &'a mut dialogs::restart_dialog::RestartDialog,
    pub hud: &'a mut fragments::hud_fragment::HudFragment,
}
impl WorldUiReset<'_> {
    pub fn reset(&mut self) {
        self.labels.clear();
        self.config.force_hide();
        // ResetEvent clears the per-category choices. The active category
        // and block change in PlacementFragment's posted WorldLoad callback.
        self.placement.reset();
        self.research_dialog.shown = false;
        self.planet_dialog.shown = false;
        self.restart.hide(&mut self.hud.shown);
        self.hud.reset_world();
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
    pub minimap: minimap::Minimap,
    pub labels: crate::entities::world_labels::WorldLabelUi,
    pub load_dialog: dialogs::load_dialog::LoadDialog,
    pub save_dialog: dialogs::save_dialog::SaveDialog,
    pub file_chooser: Option<dialogs::file_chooser_dialog::FileChooserDialog>,
    pub loading: fragments::loading_fragment::LoadingFragment,
    pub minimapfrag: fragments::minimap_fragment::MinimapFragment,
    pub hud: fragments::hud_fragment::HudFragment,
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
    pub modal_pause: ModalPauseState,
    active_stat_planet: Option<crate::ContentId>,
    pub game_rules: dialogs::custom_rules_dialog::CustomRulesDialog,
    game_rules_value: Option<crate::game::Rules>,
    pub paused: bool,
    pub paused_dialog: dialogs::paused_dialog::PausedDialog,
    pub discord: dialogs::discord_dialog::DiscordDialog,
    pub settings: dialogs::settings_menu_dialog::SettingsMenuDialog,
    pub language: dialogs::language_dialog::LanguageDialog,
    pub error_message: notifications::MessageDialogs,
    fade_in: notifications::FadeInFragment,
    pub info_fades: notifications::InfoFades,
    /// Graphics.getSafeInsets: left, right, top, bottom in physical pixels, before UI padding.
    pub safe_insets: [i32; 4],
    viewport: [f32; 2],
    scale: f32,
}

impl Ui {
    pub fn show_restart(
        &mut self,
        winner: crate::TeamId,
        player_team: crate::TeamId,
        view: dialogs::restart_dialog::RestartView<'_>,
    ) -> dialogs::restart_dialog::RestartCommand {
        self.restart
            .show(winner, player_team, view, &self.bundle, &mut self.hud.shown)
    }
    pub fn input_restart(
        &mut self,
        event: UiInput,
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        self.restart
            .input(event, metrics)
            .into_iter()
            .map(UiAction::RestartCommand)
            .collect()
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
    pub fn draw_text_dialogs(
        &self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        if self.campaign_complete.shown {
            self.campaign_complete
                .draw(list, &self.bundle, &self.styles, metrics);
        }
        if self.full_text.visible() {
            self.full_text
                .draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.difficulty_guide.shown {
            self.difficulty_guide
                .draw(list, &self.bundle, &self.styles, metrics);
        }
    }
    pub fn input_difficulty_guide(
        &mut self,
        event: UiInput,
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        self.difficulty_guide.input(event, &self.bundle, metrics)
    }
    pub fn prepare(
        &mut self,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        self.logic_dialog.prepare(&self.bundle, metrics);
        if self.full_text.visible() {
            self.full_text.prepare(self.scene_bounds(), &self.bundle, metrics, assets);
        }
        if self.chat.shown {
            self.chat.prepare(&self.styles, assets);
        }
        if self.paused_dialog.shown {
            self.paused_dialog.prepare(metrics, assets);
        }
        if self.restart.shown {
            self.restart.prepare(assets);
        }
        if self.discord.shown {
            self.discord.prepare(self.scene_bounds(), metrics, assets);
        }
        if self.about.shown {
            self.about.prepare(self.scene_bounds(), &self.bundle, &self.styles, metrics, assets);
        }
        if self.loading.shown() {
            self.loading.prepare(self.scene_bounds(), &self.bundle, metrics);
        }
    }
    pub fn input_editor_maps(
        &mut self,
        event: UiInput,
        metrics: &impl element::TextMetrics,
    ) -> Result<Vec<UiAction>, Box<dyn std::error::Error>> {
        use dialogs::editor_maps_dialog::EditorMapsCommand;
        let mut actions: Vec<_> = self
            .editor_maps
            .input(event, &self.bundle, metrics)?
            .into_iter()
            .map(|command| match command {
                EditorMapsCommand::TextField(command) => UiAction::TextFieldCommand(command),
                command => UiAction::EditorMapsCommand(command),
            })
            .collect();
        if self.editor_maps.list.filters.save_requested {
            self.editor_maps.list.filters.save_requested = false;
            actions.push(self.save_map_view_settings()?);
        }
        Ok(actions)
    }
    fn save_map_view_settings(&mut self) -> std::io::Result<UiAction> {
        let key = "editormapviewsettings";
        self.settings.settings.put_json(key, &*self.custom.list.settings.borrow())?;
        Ok(UiAction::SettingsChanged(dialogs::settings_menu_dialog::SettingsChange {
            name: key.into(),
            value: self.settings.settings.get(key).cloned(),
        }))
    }
    pub fn draw_editor_maps(
        &mut self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        if self.editor_maps.shown() {
            self.editor_maps
                .draw(list, &self.bundle, &self.styles, metrics, assets, self.menu.platform);
        }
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
                .draw(list, &self.bundle, &self.styles, metrics, assets);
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
            labels: &mut self.labels,
            config: &mut self.config,
            inventory: &mut self.inventory,
            placement: &mut self.placement,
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
            debug_select: self.planet_dialog.debug_select,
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
            debug_select: self.planet_dialog.debug_select,
        };
        Ok(self
            .planet_dialog
            .loadouts
            .input(event, &view, &mut services)?
            .map(UiAction::LaunchLoadoutCommand)
            .into_iter()
            .collect())
    }
    pub fn draw_launch_loadout(
        &mut self,
        list: &mut DrawList,
        context: &LaunchUiContext<'_>,
        metrics: &impl element::TextMetrics,
        atlas: &impl crate::ui::menu_builder::MenuAssetSource,
        render_preview: &mut impl FnMut(&crate::game::SchematicHandle, &mut DrawList, element::Bounds),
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
                atlas,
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
        self.modal_pause
            .sync(input, logic, network_active, services)
    }
    pub fn wants_key_capture(&self) -> bool {
        self.controls.shown
            && self.controls.is_capturing()
            && !self.menus.shown()
            && !self.loading.captures_input()
            && !self.error_message.shown()
    }
    pub fn input_controls(
        &mut self,
        event: UiInput,
        bindings: &crate::input::binding::KeyBindings,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
        scroll_x: f32,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay_axes(&event, scroll_x) {
            return actions;
        }
        self.controls.prepare(
            self.scene_bounds(), &self.bundle, &self.styles, assets,
            self.menu.platform.mobile, metrics, bindings,
        );
        self.controls.input(event, bindings, metrics, scroll_x)
    }
    pub fn draw_controls(
        &mut self,
        list: &mut DrawList,
        bindings: &crate::input::binding::KeyBindings,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        if self.controls.visible() {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.controls.prepare(
                self.scene_bounds(), &self.bundle, &self.styles, assets,
                self.menu.platform.mobile, metrics, bindings,
            );
            self.controls
                .draw(list, &self.bundle, &self.styles, bindings, metrics, assets);
        }
    }
    fn input_overlay(&mut self, event: &UiInput) -> Option<Vec<UiAction>> {
        self.input_overlay_axes(event, 0.0)
    }
    fn input_overlay_axes(&mut self, event: &UiInput, scroll_x: f32) -> Option<Vec<UiAction>> {
        if self.loading.captures_input() {
            self.loading.input(event.clone());
            Some(Vec::new())
        } else if self.error_message.shown() {
            self.error_message.input(event.clone(), scroll_x);
            Some(Vec::new())
        } else if self.settings.confirming_scale() {
            Some(self.settings.scale_confirmation_input(event))
        } else {
            None
        }
    }
    pub fn input_overlays(
        &mut self,
        event: &UiInput,
        metrics: &impl element::TextMetrics,
        scroll_x: f32,
    ) -> std::io::Result<Option<Vec<UiAction>>> {
        if let Some(actions) = self.input_overlay_axes(event, scroll_x) {
            return Ok(Some(actions));
        }
        if self.file_chooser.is_some() || !self.menus.visible() {
            return Ok(None);
        }
        let mut text_commands = Vec::new();
        let choices = self.menus.input(event.clone(), metrics, &mut text_commands, scroll_x)?;
        Ok(Some(
            text_commands.into_iter()
                .map(UiAction::TextFieldCommand)
                .chain(choices.into_iter().map(UiAction::MenuCommand))
                .collect(),
        ))
    }
    pub fn input_editor_selection(
        &mut self,
        event: &UiInput,
        world: &mut crate::core::World,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) -> std::io::Result<Option<Vec<UiAction>>> {
        Ok(self
            .editor
            .input_selection(event, world, &self.styles, metrics, assets)?
            .map(|commands| commands.into_iter().map(UiAction::TextFieldCommand).collect()))
    }
    pub fn input_editor(
        &mut self,
        event: UiInput,
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) -> std::io::Result<Vec<UiAction>> {
        if let Some(actions) = self.input_overlay(&event) {
            return Ok(actions);
        }
        if let Some(actions) = self.input_editor_selection(&event, world, metrics, assets)? {
            return Ok(actions);
        }
        Ok(self
            .editor
            .input(event, world, combat, access, frame)?
            .into_iter()
            .map(UiAction::EditorCommand)
            .collect())
    }
    pub fn draw_editor(
        &mut self,
        list: &mut DrawList,
        world: &crate::core::World,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        if self.editor.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.editor.draw(list, world, &self.bundle, &self.styles, metrics, assets);
        }
    }
    pub fn input_schematics(
        &mut self,
        event: UiInput,
        catalog: &dialogs::schematics_dialog::SchematicCatalog<'_>,
        context: dialogs::schematics_dialog::SchematicContext,
        metrics: &impl element::TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if let Some(actions) = self.input_overlay(&event) {
            return Ok(actions);
        }
        self.schematics
            .input(event, catalog, context, metrics, &self.bundle, &mut self.menus)
    }
    pub fn draw_schematics(
        &mut self,
        list: &mut DrawList,
        catalog: &dialogs::schematics_dialog::SchematicCatalog<'_>,
        context: dialogs::schematics_dialog::SchematicContext,
        details: &dialogs::schematics_dialog::SchematicDetails<'_>,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
        render_preview: &mut impl FnMut(&crate::game::SchematicHandle, &mut DrawList, element::Bounds),
    ) {
        if self.schematics.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            let scene = self.scene_bounds();
            self.schematics.draw(
                list,
                scene,
                catalog,
                context,
                details,
                &self.bundle,
                &self.styles,
                metrics,
                assets,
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
        metrics: &impl element::TextMetrics,
        shift: bool,
    ) -> std::io::Result<Vec<UiAction>> {
        if let Some(actions) = self.input_overlay(&event) {
            return Ok(actions);
        }
        if self.planet_dialog.select_dialog.shown {
            return self.planet_dialog.select_dialog.input(event, planets, presets, metrics);
        }
        if self.planet_dialog.campaign_rules.shown {
            let id = self.planet_dialog.campaign_rules.planet.unwrap();
            return Ok(self
                .planet_dialog
                .campaign_rules
                .input(event, &mut planets.all[id as usize])
                .map(|id| {
                    UiAction::PlanetCommand(
                        dialogs::planet_dialog::PlanetCommand::SaveCampaignRules(id),
                    )
                })
                .into_iter()
                .collect());
        }
        let view = dialogs::research_dialog::CampaignView {
            logic,
            planets,
            presets,
            tree,
            bundle: &self.bundle,
        };
        if self.research_dialog.shown {
            return Ok(self
                .research_dialog
                .input(event, &view)
                .map(UiAction::ResearchCommand)
                .into_iter()
                .collect());
        }
        if event == UiInput::PointerRightDown
            && let Some(target) = self.planet_dialog.editor_target(&view)
        {
            if shift {
                let sector = &mut planets.all[target.planet as usize].sectors[target.id as usize];
                sector.generate_enemy_base = !sector.generate_enemy_base;
            } else {
                self.planet_dialog.select_dialog.show(target);
            }
            return Ok(Vec::new());
        }
        let mut actions = self.planet_dialog.input_search(&event, &view, metrics)?;
        if let Some(command) = self.planet_dialog.input(event, &view, &mut self.menus) {
            actions.push(UiAction::PlanetCommand(command));
        }
        Ok(actions)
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
        atlas: &impl crate::ui::menu_builder::MenuAssetSource,
        icons: &fonts::ContentIcons,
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
            self.planet_dialog
                .draw(list, &view, saves, &self.styles, atlas, icons, metrics);
        }
        if self.research_dialog.shown {
            self.research_dialog
                .draw(list, &view, &self.styles, metrics, icons, atlas);
        }
        if self.planet_dialog.campaign_rules.shown {
            let id = self.planet_dialog.campaign_rules.planet.unwrap();
            self.planet_dialog.campaign_rules.draw(
                list,
                &planets.all[id as usize],
                &self.bundle,
                &self.styles,
                metrics,
                atlas,
            );
        }
        if self.planet_dialog.select_dialog.shown {
            self.planet_dialog.select_dialog.draw(
                list,
                &self.bundle,
                &self.styles,
                presets,
                metrics,
                atlas,
                self.menu.platform.mobile,
            );
        }
    }
    pub fn update_logic_dialog(&mut self, logic: &crate::core::Logic, delta_ticks: f32) {
        self.message_config.update(&logic.world, &logic.units);
        if self.logic_dialog.shown {
            self.logic_dialog.in_menu = logic.state.is_menu();
            self.logic_dialog.logic_unit_control = logic.state.rules.logic_unit_control;
            self.logic_dialog.canvas.localized = self.settings.settings.get_bool_or("logiclocalization", true);
            self.logic_dialog.canvas.refresh_pickers(logic);
            self.logic_dialog
                .refresh_world_variables(&logic.world, &logic.units, delta_ticks);
        }
    }
    pub fn settings_active(&self) -> bool {
        self.settings.shown
            && !self.settings.confirming_scale()
            && !self.game_data.shown
            && !self.language.shown
            && !self.controls.shown
            && self.file_chooser.is_none()
            && !self.loading.captures_input()
            && !self.error_message.shown()
            && !self.menus.shown()
    }
    pub fn input_settings(
        &mut self,
        event: UiInput,
        metrics: &impl element::TextMetrics,
    ) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        {
            let actions = match self.settings.input(event, metrics) {
                Ok(actions) => actions,
                Err(error) => {
                    self.show_error_message(error.to_string());
                    return Vec::new();
                }
            };
            if actions.iter().any(|action| {
                matches!(action, UiAction::SettingsChanged(change)
                    if matches!(change.name.as_str(), "uiEdgePadding" | "macnotch"))
            }) {
                self.update_margins();
            }
            if actions.contains(&UiAction::SettingsCommand(
                dialogs::settings_menu_dialog::SettingsCommand::Language,
            )) {
                let mut output = actions
                    .into_iter()
                    .filter(|action| {
                        *action
                            != UiAction::SettingsCommand(
                                dialogs::settings_menu_dialog::SettingsCommand::Language,
                            )
                    })
                    .collect::<Vec<_>>();
                output.extend(
                    self.language
                        .show(&mut self.settings.settings, self.bundle.default_locale()),
                );
                return output;
            }
            return actions;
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
        Self {
            tooltips,
            hand_cursor: Default::default(),
            menu: MenuFragment::new(version, &bundle, settings.settings.get_int("uiscale")),
            bundle,
            styles,
            announcements: announcements::Announcements::default(),
            menus: menus::Menus::default(),
            minimap: minimap::Minimap::default(),
            labels: crate::entities::world_labels::WorldLabelUi::default(),
            load_dialog: dialogs::load_dialog::LoadDialog::default(),
            save_dialog: dialogs::save_dialog::SaveDialog::default(),
            file_chooser: None,
            loading: fragments::loading_fragment::LoadingFragment::default(),
            minimapfrag: fragments::minimap_fragment::MinimapFragment::default(),
            hud: fragments::hud_fragment::HudFragment::default(),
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
            active_stat_planet: None,
            game_rules: dialogs::custom_rules_dialog::CustomRulesDialog::new(false),
            game_rules_value: None,
            paused: false,
            paused_dialog: dialogs::paused_dialog::PausedDialog::default(),
            discord: dialogs::discord_dialog::DiscordDialog::default(),
            settings,
            language: dialogs::language_dialog::LanguageDialog::new(),
            error_message: notifications::MessageDialogs::default(),
            fade_in: notifications::FadeInFragment::default(),
            info_fades: notifications::InfoFades::default(),
            safe_insets: [0; 4],
            viewport: [0.0, 0.0],
            scale: 1.0,
        }
    }
    /// UI.updateMargins. The settings slider updates the scene without firing ResizeEvent.
    pub fn update_margins(&mut self) {
        let [width, height] = self.viewport;
        let [left, right, top, bottom] = self.safe_insets;
        let padding = (self.settings.settings.get_int("uiEdgePadding") as f32 * self.scale) as i32;
        let (horizontal, vertical) = if height > width {
            (0, padding)
        } else {
            (padding, 0)
        };
        let platform = &mut self.menu.platform;
        platform.margin_left = (left + horizontal) as f32;
        platform.margin_right = (right + horizontal) as f32;
        platform.margin_top = (top + vertical) as f32;
        platform.margin_bottom = (bottom + vertical) as f32;
        // Vars.macNotchHeight is in unscaled scene units, unlike the safe insets.
        platform.mac_notch_height = if self.settings.settings.get_bool("macnotch") {
            32.0
        } else {
            0.0
        };
        self.hud.set_mobile_platform(*platform);
        self.placement.set_margins(*platform);
        self.chat.mobile = platform.mobile;
        self.paused_dialog.resize(width, height, self.scale, *platform);
    }
    pub fn show_file_chooser(
        &mut self,
        request: file_chooser::FileChooserRequest,
        home: std::path::PathBuf,
    ) {
        let mut chooser = dialogs::file_chooser_dialog::FileChooserDialog::new(
            request, home, &self.settings.settings,
        );
        chooser.resize(self.viewport[0], self.viewport[1], self.scale);
        chooser.show();
        self.file_chooser = Some(chooser);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
        self.settings.resize(width, height, scale);
        if self.settings_active() {
            self.pending_actions.extend(self.settings.on_resize());
        }
        self.update_margins();
        self.tooltips.resize([width, height], scale);
        self.tooltips.offset_y = 19.0
            + if self.menu.platform.mobile {
                60.0 * scale
            } else {
                0.0
            };
        self.menu.resize(width, height, scale);
        self.menus.resize(width, height, scale);
        self.hud.resize(width, height, scale);
        self.placement.resize(width, height, scale);
        self.content_info.resize(width, height, scale);
        self.database.resize(width, height, scale);
        self.about.resize(width, height, scale);
        self.custom.play.mobile = self.menu.platform.mobile;
        self.custom.list.mobile = self.menu.platform.mobile;
        self.editor_maps.list.mobile = self.menu.platform.mobile;
        self.custom.play.mobile = self.menu.platform.mobile;
        self.custom.resize(width, height, scale);
        self.editor.mobile = self.menu.platform.mobile;
        self.editor.resize(width, height, scale);
        self.editor_maps.resize(width, height, scale);
        self.wave_info.resize(width, height, scale);
        self.logic_dialog.resize(width, height, scale);
        self.effects.resize(width, height, scale);
        self.planet_dialog.mobile = self.menu.platform.mobile;
        self.planet_dialog.resize(width, height, scale);
        self.research_dialog.resize(width, height, scale);
        self.schematics.mobile = self.menu.platform.mobile;
        self.schematics.resize(width, height, scale);
        self.join.mobile = self.menu.platform.mobile;
        self.host.mobile = self.menu.platform.mobile;
        self.host.steam = self.menu.platform.steam;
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
        self.language.resize(width, height, scale);
        self.load_dialog.resize(width, height, scale);
        self.save_dialog.resize(width, height, scale);
        if let Some(chooser) = &mut self.file_chooser {
            chooser.resize(width, height, scale);
        }
        self.loading.resize(width, height, scale);
    }
    pub fn set_contributors(&mut self, text: &str) {
        self.about.set_contributors(text);
    }
    pub fn set_maps(&mut self, maps: Vec<crate::maps::Map>) {
        self.custom.set_maps(maps);
    }
    pub fn prepare_map_rules(
        &mut self,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        waves: &mut crate::game::Waves,
        live_teams: &mut crate::game::TeamRules,
    ) -> Result<(), String> {
        self.custom.play.prepare_rules(registry, blocks, waves, live_teams)
    }
    pub fn set_rule_planets(&mut self, planets: &crate::content::Planets) {
        self.custom.list.set_planets(planets);
        self.editor_maps.list.set_planets(planets);
        self.custom.play.custom_rules.set_planets(planets);
        self.game_rules.set_planets(planets);
    }
    pub fn apply_rules_planet(
        &mut self,
        id: crate::ContentId,
        planets: &crate::content::Planets,
        registry: &crate::content::ContentRegistry,
    ) -> Result<(), String> {
        let planet = &planets.all[id as usize];
        if self.game_rules.shown {
            self.game_rules
                .apply_planet(self.game_rules_value.as_mut().unwrap(), planet, registry)
        } else {
            self.custom.play.apply_rules_planet(planet, registry)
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
    ) -> Result<String, String> {
        if self.game_rules.shown {
            let mut rules = self.game_rules_value.as_ref().unwrap().clone();
            rules.spawns.clear();
            crate::io::json_io::write(&rules, registry, blocks)
        } else {
            self.custom.play.copy_rules_text(registry, blocks)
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
    ) -> Result<(), String> {
        if self.game_rules.shown {
            self.game_rules.clipboard_completed();
            let mut rules: crate::game::Rules = crate::io::json_io::read(text, registry)?;
            let previous = self.game_rules_value.as_ref().unwrap();
            rules.spawns = previous.spawns.clone();
            rules.objectives = previous.objectives.clone();
            let rules = rules.copy(registry, blocks)?;
            self.game_rules.show(&rules);
            self.game_rules.changed = true;
            self.game_rules_value = Some(rules);
            Ok(())
        } else {
            self.custom.play.paste_rules_text(text, registry, blocks)
        }
    }
    /// PausedDialog edits a JsonIO copy and only applies it after the child dialog closes.
    pub fn show_game_rules(
        &mut self,
        state: &crate::game::GameState,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
    ) -> Result<(), String> {
        let rules = state.rules.copy(registry, blocks)?;
        self.game_rules.in_game = state.is_game();
        self.game_rules.changed = false;
        self.game_rules.show(&rules);
        self.game_rules_value = Some(rules);
        Ok(())
    }
    pub fn take_game_rules(&mut self) -> crate::game::Rules {
        self.game_rules_value.take().unwrap()
    }
    pub fn load_persistent_ui(&mut self) {
        self.hud.editor_blocks.load_favorites(&self.settings.settings);
        *self.custom.list.settings.borrow_mut() = self.settings.settings.get_json(
            "editormapviewsettings",
            dialogs::map_list_dialog::MapViewSettings::default,
        );
        self.editor_maps.list.settings = self.custom.list.settings.clone();
    }
    pub fn set_game_state(&mut self, menu: bool, paused: bool) {
        self.menu.visible = menu && !self.editor.shown;
        self.paused = paused;
    }
    pub fn sync_game(&mut self, state: &crate::game::GameState) {
        self.active_stat_planet = state.is_game().then(|| state.get_planet());
        self.set_game_state(state.is_menu(), state.is_paused());
        self.paused_dialog.sync(state);
    }
    pub fn sync_world_size(&mut self, world: &crate::core::World) {
        // ChatFragment.checkPing uses the same tile bounds as World.tiles.in.
        // Keep the bounds tied to the live world so they follow map loads and
        // map/editor resizes instead of retaining the initial empty grid.
        self.chat
            .set_world_size(world.width(), world.height());
    }
    pub fn has_dialog(&self) -> bool {
        self.editor.shown || self.paused_dialog.shown || self.has_other_dialog()
    }
    pub fn editor_selection_active(&self) -> bool {
        self.editor.selection_active() && !self.paused_dialog.shown && !self.has_other_dialog()
    }
    pub fn pause_active(&self) -> bool {
        self.paused_dialog.shown && !self.editor.shown && !self.has_other_dialog()
    }
    fn has_other_dialog(&self) -> bool {
        self.content_info.shown
            || self.database.shown
            || self.loading.captures_input()
            || self.menus.shown()
            || self.load_dialog.shown
            || self.save_dialog.shown
            || self.file_chooser.is_some()
            || self.error_message.shown()
            || self.discord.shown
            || self.language.shown
            || self.settings.shown
            || self.settings.confirming_scale()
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
            || self.players.shown
            || self.canvas.shown
            || self.restart.shown
            || self.campaign_complete.shown
            || self.full_text.shown
            || self.difficulty_guide.shown
            || self.player_palette.shown
            || self.game_data.shown
            || self.controls.shown
            || self.building_color.shown
            || self.hud.editor_blocks.color_picker.shown
            || self.message_config.shown
            || self.planet_dialog.campaign_rules.shown
            || self.planet_dialog.loadouts.shown
    }
    pub fn input_game(
        &mut self,
        event: UiInput,
        logic: &mut crate::core::Logic,
        metrics: &impl element::TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        // Input can arrive in the same frame as a map load or resize. Sync the
        // dimensions here as well as in the per-frame world sync so a ping submitted by this
        // event is checked against the current World immediately.
        self.chat
            .set_world_size(logic.world.width(), logic.world.height());
        if let Some(actions) = self.input_overlay(&event) {
            return Ok(actions);
        }
        if self.game_rules.shown {
            let rules = self.game_rules_value.as_mut().unwrap();
            if self.game_rules.has_content_child() {
                let response = self.game_rules.input_content(
                    event, rules, logic, &self.bundle, metrics,
                )?;
                if let Some(message) = response.message {
                    self.show_info(message);
                }
                return Ok(response.actions);
            }
            self.game_rules
                .input(event, rules, &logic.state.rules, &self.bundle);
            self.game_rules.open_content_child(rules, logic);
            if let Some(id) = self.game_rules.take_planet_choice() {
                return Ok(vec![UiAction::RulesPlanet(id)]);
            }
            if !self.game_rules.shown {
                return Ok(vec![UiAction::ApplyGameRules]);
            }
            return Ok(self
                .game_rules
                .take_clipboard_command()
                .map(UiAction::RulesClipboard)
                .into_iter()
                .collect());
        }
        if self.custom.play.custom_rules.has_content_child() {
            let response = self
                .custom
                .play
                .input_rules_content(event, logic, &self.bundle, metrics)?;
            if let Some(message) = response.message {
                self.show_info(message);
            }
            return Ok(response.actions);
        }
        if !self.has_dialog() {
            let actions = self.hud.input(&event, logic);
            if !actions.is_empty() {
                return Ok(actions);
            }
        }
        let actions = self.input(event, metrics);
        self.custom.play.open_rules_content(logic);
        Ok(actions)
    }
    /// Save UI borrows the application's single Saves instance. The caller executes every
    /// returned command with that same instance and the real SaveRuntime backend.
    pub fn input_game_with_saves(
        &mut self,
        event: UiInput,
        logic: &mut crate::core::Logic,
        saves: &crate::game::Saves,
        metrics: &impl element::TextMetrics,
    ) -> std::io::Result<(
        Vec<UiAction>,
        Vec<(
            dialogs::load_dialog::SaveDialogKind,
            dialogs::load_dialog::SaveDialogCommand,
        )>,
    )> {
        use dialogs::paused_dialog::PauseCommand;
        if let Some(actions) = self.input_overlay(&event) {
            return Ok((actions, Vec::new()));
        }
        if self.save_dialog.shown || self.load_dialog.shown {
            let dialog = if self.save_dialog.shown {
                &mut self.save_dialog.dialog
            } else {
                &mut self.load_dialog
            };
            let (actions, command) = dialog.input(
                event,
                saves,
                &mut self.settings.settings,
                &mut self.menus,
                &mut self.error_message,
                metrics,
            )?;
            return Ok((actions, command.into_iter().map(|c| (dialog.kind, c)).collect()));
        }
        let mut actions = self.input_game(event, logic, metrics)?;
        actions.retain(|action| match action {
            UiAction::LoadGame | UiAction::PauseCommand(PauseCommand::LoadGame) => {
                self.load_dialog.show(self.menu.platform.mobile);
                false
            }
            UiAction::PauseCommand(PauseCommand::SaveGame) => {
                self.save_dialog.show(self.menu.platform.mobile);
                false
            }
            _ => true,
        });
        Ok((actions, Vec::new()))
    }
    pub fn begin_save_command(
        &mut self,
        kind: dialogs::load_dialog::SaveDialogKind,
        command: &dialogs::load_dialog::SaveDialogCommand,
    ) {
        use dialogs::load_dialog::{SaveDialogCommand, SaveDialogKind};
        match kind {
            SaveDialogKind::Save => self.save_dialog.begin(command),
            SaveDialogKind::Load => self.load_dialog.begin(command),
        }
        self.loading.show(if matches!(command, SaveDialogCommand::Load(_)) {
            "@loading"
        } else {
            "@saving"
        });
    }
    pub fn update_saves(&mut self, is_menu: bool) {
        self.save_dialog.update(is_menu);
        self.load_dialog.update(is_menu);
    }
    pub fn save_command_completed(
        &mut self,
        kind: dialogs::load_dialog::SaveDialogKind,
        command: &dialogs::load_dialog::SaveDialogCommand,
    ) {
        match kind {
            dialogs::load_dialog::SaveDialogKind::Load => self.load_dialog.completed(),
            dialogs::load_dialog::SaveDialogKind::Save => self.save_dialog.completed(),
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
            self.load_dialog.draw(
                list,
                saves,
                &self.settings.settings,
                &self.bundle,
                &self.styles,
                metrics,
                assets,
                self.menu.platform,
                &mut preview,
                &mut date,
            );
        }
        if self.save_dialog.shown {
            self.save_dialog.draw(
                list,
                saves,
                &self.settings.settings,
                &self.bundle,
                &self.styles,
                metrics,
                assets,
                self.menu.platform,
                &mut preview,
                &mut date,
            );
        }
    }
    pub fn draw_loading(
        &mut self,
        list: &mut DrawList,
        atlas: &impl menu_builder::MenuAssetSource,
        metrics: &impl element::TextMetrics,
    ) {
        if self.loading.shown() {
            self.loading.prepare(self.scene_bounds(), &self.bundle, metrics);
        }
        self.loading.draw(list, &self.bundle, &self.styles, atlas);
    }
    pub fn draw_hud(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        objective_texts: &[String],
        player: &fragments::hud_fragment::HudPlayerDisplay<'_>,
        metrics: &impl element::TextMetrics,
        atlas: &impl crate::graphics::draw::RegionSource,
    ) {
        self.hud
            .draw(list, logic, &self.bundle, objective_texts, player, metrics, atlas);
    }
    pub fn input(&mut self, event: UiInput, metrics: &impl element::TextMetrics) -> Vec<UiAction> {
        if let Some(actions) = self.input_overlay(&event) {
            return actions;
        }
        if self.full_text.visible() {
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
                .input(event, &self.bundle, &mut self.menus)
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
        if self.mods.shown {
            return self
                .mods
                .input(event, &self.bundle)
                .into_iter()
                .map(UiAction::ModsCommand)
                .collect();
        }
        if self.traces.shown {
            return self.traces.input(event, &self.bundle);
        }
        if self.players.shown {
            return self
                .players
                .input(event, &self.bundle)
                .into_iter()
                .map(UiAction::PlayerListCommand)
                .collect();
        }
        if self.chat.shown && !self.menu.visible && !self.has_dialog() {
            return Vec::new();
        }
        if self.admins.shown {
            self.admins.input(event, &self.bundle, &mut self.menus);
            return Vec::new();
        }
        if self.bans.shown {
            self.bans.input(event, &self.bundle, &mut self.menus);
            return Vec::new();
        }
        if self.host.shown {
            return self
                .host
                .input(event, &self.bundle)
                .into_iter()
                .map(UiAction::HostCommand)
                .collect();
        }
        if self.join.shown {
            return self
                .join
                .input(event, &self.bundle, &mut self.menus)
                .into_iter()
                .map(UiAction::JoinCommand)
                .collect();
        }
        if self.discord.shown {
            return self.discord.input(event);
        }
        if self.language.shown {
            let actions = self.language.input(event, &mut self.settings.settings);
            if !actions.is_empty() {
                self.show_info("@language.restart");
            }
            return actions;
        }
        if self.paused_dialog.shown {
            let actions = self.paused_dialog.input(event, &mut self.menus);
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
            return self.about.input(event);
        }
        if self.custom.shown() {
            let mut actions = match self.custom.input(event, &self.bundle, &self.settings.settings, metrics) {
                Ok(actions) => actions,
                Err(error) => {
                    self.show_exception("", &error);
                    return Vec::new();
                }
            };
            if self.custom.list.filters.save_requested {
                self.custom.list.filters.save_requested = false;
                match self.save_map_view_settings() {
                    Ok(action) => actions.push(action),
                    Err(error) => self.show_exception("", &error),
                }
            }
            return actions;
        }
        if !self.menu.visible && event == UiInput::KeyEscape {
            return self.paused_dialog.show();
        }
        let mut actions = self.menu.input(event);
        actions.retain(|action| {
            if *action == UiAction::About {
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
    pub fn update(&mut self, delta_seconds: f32, delta_ticks: f32) {
        self.update_settings_scrolls(delta_seconds);
        self.fade_in.act();
        self.menus.act(delta_seconds);
        if let Some(chooser) = &mut self.file_chooser {
            chooser.act(delta_seconds);
        }
        if self.load_dialog.shown {
            self.load_dialog.act(delta_seconds);
        }
        if self.save_dialog.shown {
            self.save_dialog.act(delta_seconds);
        }
        if self.custom.list.shown {
            self.custom.list.act(delta_seconds);
        }
        if self.editor_maps.list.shown {
            self.editor_maps.list.act(delta_seconds);
        }
        self.game_rules.loadout.act(delta_seconds);
        self.custom.play.custom_rules.loadout.act(delta_seconds);
        self.editor.info_rules.loadout.act(delta_seconds);
        self.full_text.update(delta_seconds);
        self.tooltips.update(delta_seconds);
        if self.schematics.shown {
            self.schematics.act(delta_seconds);
        }
        self.announcements.update_hud_toasts(delta_seconds);
        if self.about.shown {
            self.about.update(delta_seconds);
        }
        self.restart.update(delta_seconds, delta_ticks);
        self.campaign_complete.update(delta_seconds);
        self.research_dialog.update(delta_seconds);
        self.loading.update(delta_seconds);
        self.logic_dialog.update(delta_seconds * 60.0);
        self.chat.update(delta_seconds * 60.0);
        self.pending_actions.extend(
            self.join
                .update(delta_seconds * 60.0)
                .into_iter()
                .map(UiAction::JoinCommand),
        );
        if self.menu.visible {
            self.menu.update(delta_seconds);
        }
        self.hud.update(delta_seconds);
    }
    /// UI.update fires uiDrawBegin before Scene.act advances newly added actors.
    pub fn act_notifications(&mut self, delta_seconds: f32, in_menu: bool) {
        self.error_message.update(delta_seconds);
        self.info_fades.update(delta_seconds);
        if in_menu {
            self.announcements.clear_messages();
        } else {
            self.announcements.update(delta_seconds, self.hud.shown);
        }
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
    pub fn draw_chat(&mut self, list: &mut DrawList, metrics: &impl element::TextMetrics) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.chat
            .draw(list, &self.settings.settings, self.menu.platform, metrics);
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
        self.menus.draw(
            list,
            &self.bundle,
            &self.styles,
            atlas,
            metrics,
            self.menu.platform,
        );
    }
    pub fn show_player_color(&mut self, color: crate::arc::graphics::Color) {
        self.player_palette.show(color);
    }
    pub fn show_light_color(&mut self, building: crate::world::BuildingRef, color: i32) {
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
        self.error_message.show_error_message(text.into());
    }
    pub fn show_info(&mut self, text: impl Into<String>) {
        self.error_message.show_info(text.into());
    }
    pub fn show_startup_info(&mut self, text: impl Into<String>) {
        self.error_message.show_info_text(String::new(), text.into());
    }
    pub fn show_info_text(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.error_message.show_info_text(title.into(), text.into());
    }
    pub fn show_small(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.error_message.show_small(title.into(), text.into());
    }
    pub fn show_text(&mut self, title: impl Into<String>, text: impl Into<String>, align: i32) {
        self.error_message.show_text(title.into(), text.into(), align);
    }
    pub fn show_exception(&mut self, text: &str, error: &dyn std::error::Error) {
        self.loading.hide();
        self.error_message.show_exception(self.bundle.resolve(text), error);
    }
    pub fn show_info_fade(&mut self, text: impl Into<String>) {
        self.show_info_fade_duration(text, 7.0);
    }
    pub fn show_info_fade_duration(&mut self, text: impl Into<String>, duration: f32) {
        let margin_top = if self.menu.visible {
            0.0
        } else {
            self.hud.core_info_preferred_height() / 2.0
        };
        self.info_fades.show(text, duration, margin_top);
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
                world,
                reference,
                self.menu.visible,
                |key| {
                    self.bundle
                        .get(key)
                        .expect("Block stat bundle key exists")
                        .to_owned()
                },
            ) {
            stats
        } else if let Some(stats) =
            crate::world::blocks::payloads::PayloadRuntime::compute_stats(world, reference, |key| {
                self.bundle
                    .get(key)
                    .expect("Block stat bundle key exists")
                    .to_owned()
            })
        {
            stats
        } else {
            let period = world
                .logistics
                .stats_time_period(reference)
                .or_else(|| world.defense.stats_time_period(reference));
            let block = world.blocks.resolve_mut(reference);
            if let Some(period) = period {
                block.stats.time_period = period;
            }
            block.set_stats(
                |key| {
                    self.bundle
                        .get(key)
                        .expect("Block stat bundle key exists")
                        .to_owned()
                },
                crate::world::consumers::ConsumerContext {
                    items: &world.items,
                    liquids: &world.liquids,
                },
            );
            block.stats.clone()
        };
        let block = world.resolve_block(reference);
        world.logistics.append_stats(reference, block, &mut stats);
        world.processors.append_stats(block, &mut stats);
        let stat_planet = if self.planet_dialog.shown {
            Some(self.planet_dialog.state.planet)
        } else {
            self.active_stat_planet
        };
        world.logistics.append_localized_stats(
            reference,
            block,
            &mut stats,
            &self.bundle,
            stat_planet == Some(crate::content::Planets::EREKIR),
        );
        self.content_info.show(
            &block.content,
            &stats,
            unlocked,
            patched,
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
            );
        }
    }
    pub fn draw_rules_content(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.custom.play.draw_rules_content(
            list,
            logic,
            &self.bundle,
            &self.styles,
            metrics,
            assets,
            self.menu.platform.mobile,
        );
        if self.game_rules.shown {
            self.game_rules.draw_content(
                list,
                self.game_rules_value.as_ref().unwrap(),
                logic,
                &self.bundle,
                &self.styles,
                metrics,
                assets,
                self.menu.platform.mobile,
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
    ) {
        self.show_block_info(world, reference, unlocked, patched);
        world.defense.append_stats(
            &mut self.content_info.stats,
            world.resolve_block(reference),
            bullets,
            &world.liquids,
            &self.bundle,
        );
        world.blocks.resolve_mut(reference).stats = self.content_info.stats.clone();
    }
    pub fn show_unit_info(
        &mut self,
        logic: &crate::core::Logic,
        id: crate::ContentId,
        network_client: bool,
        patched: bool,
    ) {
        let unit = logic.units.unit_type(id);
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
            unit.unlocked_rules(network_client, &logic.state.rules.researched),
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
        let key = match value {
            ContentValue::Block(reference) => {
                let unlocked = logic
                    .world
                    .resolve_block(reference)
                    .unlocked_rules(logic.network_client, &logic.state.rules.researched);
                self.show_block_info_with_bullets(
                    &mut logic.world,
                    reference,
                    unlocked,
                    patched,
                    &mut logic.combat.bullet_types,
                );
                return Ok(());
            }
            ContentValue::Other(key) => key,
        };
        if key.content_type == ContentType::Unit {
            self.show_unit_info(logic, key.id, logic.network_client, patched);
            return Ok(());
        }
        let (content, stats, class) = match key.content_type {
            ContentType::Item => {
                let item = &mut logic.world.items[key.id as usize];
                let stats = item.compute_stats().clone();
                (&item.unlockable, stats, "Item")
            }
            ContentType::Liquid => {
                let liquid = &mut logic.world.liquids[key.id as usize];
                let stats = liquid.compute_stats().clone();
                (&liquid.unlockable, stats, "Liquid")
            }
            ContentType::Status => {
                let status = &logic.units.status_effects[key.id as usize];
                let stats = status.compute_stats(
                    &logic.units.status_effects,
                    |id| {
                        icons
                            .unicode_str(&logic.units.status_effects[id as usize].name)
                            .to_owned()
                    },
                    self.bundle.get("stat.damage").unwrap(),
                );
                (&status.unlockable, stats, "StatusEffect")
            }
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
        };
        // Weather/Planet/SectorPreset inherit UnlockableContent.setStats, whose source body is empty.
        self.content_info.show(
            content,
            &stats,
            content.unlocked_rules(logic.network_client, &logic.state.rules.researched),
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
        self.content_info.set_extra_text(
            self.bundle
                .resolve(&format!("@{}", entry.lore_key()))
                .to_owned(),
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
        self.draw_menu(list, metrics, assets);
        self.draw_paused(list, metrics, assets);
        self.draw_dialogs(list, metrics, assets);
    }
    pub fn draw_menu(
        &self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        self.menu.draw(
            list, &self.bundle, &self.styles, metrics, assets, !self.has_dialog(),
        );
    }
    pub fn draw_paused(
        &self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        if self.paused_dialog.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.paused_dialog.draw(
                list, &self.bundle, &self.styles, metrics, assets, self.pause_active(),
            );
        }
    }
    pub fn draw_dialogs(
        &mut self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        assets: &impl menu_builder::MenuAssetSource,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        if self.about.shown {
            self.about.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.custom.shown() {
            self.custom.draw(list, &self.bundle, &self.styles, metrics, assets, self.menu.platform);
        }
        if self.game_rules.shown {
            self.game_rules.draw(
                list,
                self.game_rules_value.as_ref().unwrap(),
                &self.bundle,
                &self.styles,
            );
        }
        if self.settings.shown {
            self.settings
                .draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.language.shown {
            self.language.draw(list, &self.bundle, &self.styles);
        }
        if self.discord.shown {
            self.discord.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.join.shown {
            self.join.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.host.shown {
            self.host.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.admins.shown {
            self.admins.draw(list, &self.bundle, &self.styles);
        }
        if self.bans.shown {
            self.bans.draw(list, &self.bundle, &self.styles);
        }
        if self.players.shown {
            self.players.draw(list, &self.bundle, &self.styles);
        }
        if self.traces.shown {
            self.traces.draw(list, &self.bundle, &self.styles);
        }
        if self.mods.shown {
            self.mods.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.mod_browser.shown {
            self.mod_browser
                .draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.canvas.shown {
            self.canvas.draw(list, &self.bundle, &self.styles, assets);
        }
        if self.player_palette.shown {
            self.player_palette.draw(list, &self.styles);
        }
        if self.game_data.shown {
            self.game_data.draw(list, &self.bundle, &self.styles, metrics, assets);
        }
        if self.building_color.shown {
            self.building_color.draw(list, &self.bundle, &self.styles);
        }
    }
    /// Draw exactly once, after all context-backed dialogs, so global modal overlays are not
    /// composited repeatedly or covered by an editor/campaign child.
    fn scene_bounds(&self) -> element::Bounds {
        let p = self.menu.platform;
        element::Bounds::new(
            p.margin_left,
            p.margin_bottom,
            self.viewport[0] - p.margin_left - p.margin_right,
            self.viewport[1] - p.margin_bottom - p.margin_top,
        )
    }
    pub fn draw_announcements(
        &self,
        list: &mut DrawList,
        metrics: &impl element::TextMetrics,
        in_menu: bool,
    ) {
        if !in_menu {
            self.announcements
                .set_core_info_margin(self.hud.core_info_preferred_height() / 2.0);
            if self.hud.shown {
                self.announcements.draw(
                    list,
                    metrics,
                    &self.bundle,
                    self.viewport,
                    self.scene_bounds(),
                    self.scale,
                    false,
                );
            }
        }
    }
    pub fn draw_overlays(
        &mut self,
        list: &mut DrawList,
        atlas: &impl menu_builder::MenuAssetSource,
        metrics: &impl element::TextMetrics,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.fade_in.draw(list, self.viewport);
        if let Some(chooser) = &mut self.file_chooser {
            chooser.draw(
                list, &self.bundle, &self.styles, metrics, atlas, self.menu.platform.mobile,
            );
        }
        self.settings.draw_scale_confirmation(list, &self.bundle, &self.styles);
        self.loading.draw(list, &self.bundle, &self.styles, atlas);
        self.error_message.draw(
            list, &self.bundle, &self.styles, atlas, metrics,
            self.viewport, self.scale, self.menu.platform,
        );
        self.info_fades.draw(list, &self.bundle, metrics, self.scene_bounds(), self.scale);
        if self.hud.shown {
            self.announcements.draw(
                list,
                metrics,
                &self.bundle,
                self.viewport,
                self.scene_bounds(),
                self.scale,
                true,
            );
        }
    }
}
