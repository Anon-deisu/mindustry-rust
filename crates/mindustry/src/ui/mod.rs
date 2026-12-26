//! Native UI components translated from `mindustry.ui`; game actions are dispatched by core/desktop.
pub mod bar;
pub mod bundle;
pub mod core_items_display;
pub mod dialogs;
pub mod element;
pub mod file_chooser;
pub mod fonts;
pub mod format;
pub mod fragments;
pub mod grid_image;
pub mod int_format;
pub mod item_selection;
pub mod items_display;
pub mod layout;
pub mod links;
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
    OpenUri(String),
    CopyToClipboard(String),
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
    ShowBlockInfo(crate::ContentId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiInput {
    PointerMoved { x: f32, y: f32 },
    PointerDown,
    PointerUp,
    KeyEscape,
    Scroll { amount: f32 },
    Text(String),
    KeyBackspace,
}

pub struct Ui {
    pub bundle: Bundle,
    pub styles: Styles,
    pub menu: MenuFragment,
    pub hud: fragments::hud_fragment::HudFragment,
    pub placement: fragments::placement_fragment::PlacementFragment,
    pub content_info: dialogs::content_info_dialog::ContentInfoDialog,
    pub config: fragments::block_config_fragment::BlockConfigFragment,
    pub inventory: fragments::block_inventory_fragment::BlockInventoryFragment,
    pub about: dialogs::about_dialog::AboutDialog,
    pub custom: dialogs::custom_game_dialog::CustomGameDialog,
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
    pub fn new(bundle: Bundle, version: String) -> Self {
        let about = dialogs::about_dialog::AboutDialog::new(&bundle);
        let mut settings = dialogs::settings_menu_dialog::SettingsMenuDialog::new(&bundle);
        settings.settings.defaults(
            "locale",
            crate::arc::settings::SettingValue::String("default".into()),
        );
        Self {
            bundle,
            styles: Styles::load(),
            menu: MenuFragment::new(version),
            hud: fragments::hud_fragment::HudFragment::default(),
            placement: fragments::placement_fragment::PlacementFragment::default(),
            content_info: dialogs::content_info_dialog::ContentInfoDialog::default(),
            config: fragments::block_config_fragment::BlockConfigFragment::default(),
            inventory: fragments::block_inventory_fragment::BlockInventoryFragment::default(),
            about,
            custom: dialogs::custom_game_dialog::CustomGameDialog::default(),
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
        self.menu.resize(width, height, scale);
        self.hud.resize(width, height, scale);
        self.placement.resize(width, height, scale);
        self.content_info.resize(width, height, scale);
        self.about.resize(width, height, scale);
        self.custom.resize(width, height, scale);
        self.discord.resize(width, height, scale);
        self.settings.resize(width, height, scale);
        self.language.resize(width, height, scale);
        self.error_message.resize(width, height, scale);
        self.paused_dialog.resize(width, height, scale);
        self.viewport = [width, height];
        self.scale = scale;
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
        waves: &mut crate::game::Waves,
    ) -> Result<(), String> {
        self.custom.play.prepare_rules(registry, waves)
    }
    pub fn load_persistent_ui(&mut self) {
        self.custom.list.settings = self.settings.settings.get_json(
            "editormapviewsettings",
            dialogs::map_list_dialog::MapViewSettings::default,
        );
    }
    pub fn set_game_state(&mut self, menu: bool, paused: bool) {
        self.menu.visible = menu;
        self.paused = paused;
    }
    pub fn sync_game(&mut self, state: &crate::game::GameState) {
        self.set_game_state(state.is_menu(), state.is_paused());
        self.paused_dialog.sync(state);
    }
    pub fn has_dialog(&self) -> bool {
        self.content_info.shown
            || self.error_message.text.is_some()
            || self.discord.shown
            || self.language.shown
            || self.settings.shown
            || self.paused_dialog.shown
            || self.about.shown
            || self.custom.shown()
    }
    pub fn input_game(&mut self, event: UiInput, logic: &mut crate::core::Logic) -> Vec<UiAction> {
        if self.error_message.text.is_none() && self.custom.play.custom_rules.has_content_child() {
            if let Some(message) = self
                .custom
                .play
                .input_rules_content(event, logic, &self.bundle)
            {
                self.show_info(message);
            }
            return Vec::new();
        }
        if !self.has_dialog() {
            let actions = self.hud.input(&event, logic);
            if !actions.is_empty() {
                return actions;
            }
        }
        let actions = self.input(event);
        self.custom.play.open_rules_content(logic);
        actions
    }
    pub fn draw_hud(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        objective_texts: &[String],
        player: Option<&fragments::hud_fragment::HudPlayerDisplay<'_>>,
    ) {
        self.hud
            .draw(list, logic, &self.bundle, objective_texts, player);
    }
    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        if self.error_message.text.is_some() {
            self.error_message.input(event);
            return Vec::new();
        }
        if self.content_info.shown {
            return self.content_info.input(event);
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
        if self.settings.shown {
            let actions = self.settings.input(event);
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
                        .show(&mut self.settings.settings, &self.system_locale),
                );
                return output;
            }
            return actions;
        }
        if self.paused_dialog.shown {
            let actions = self.paused_dialog.input(event);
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
            let mut actions = self.custom.input(event, &self.bundle);
            if self.custom.list.filters.save_requested {
                self.custom.list.filters.save_requested = false;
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
    pub fn update(&mut self, delta_seconds: f32) {
        self.menu.update(delta_seconds);
        self.hud.update(delta_seconds);
        for info in &mut self.info_fades {
            info.elapsed += delta_seconds;
        }
        self.info_fades.retain(|info| info.elapsed < info.duration);
    }
    pub fn show_error_message(&mut self, text: impl Into<String>) {
        self.error_message.info = false;
        self.error_message.text = Some(text.into());
    }
    pub fn show_info(&mut self, text: impl Into<String>) {
        self.error_message.info = true;
        self.error_message.text = Some(text.into());
    }
    pub fn show_info_fade(&mut self, text: impl Into<String>) {
        self.info_fades
            .push(notifications::InfoFade::new(text, 7.0));
    }
    /// Recomputes canonical production/logistics stats on every show, as ContentInfoDialog requires.
    pub fn show_block_info(
        &mut self,
        world: &crate::core::World,
        id: crate::ContentId,
        unlocked: bool,
        patched: bool,
    ) {
        let block = &world.blocks[id as usize];
        let mut stats = if let Some(stats) =
            world
                .production
                .compute_stats(world, id, self.menu.visible, |key| {
                    self.bundle
                        .get(key)
                        .expect("Block stat bundle key exists")
                        .to_owned()
                }) {
            stats
        } else {
            let mut base = block.clone();
            base.stats = crate::world::meta::Stats::default();
            if let Some(period) = world.logistics.stats_time_period(id) {
                base.stats.time_period = period;
            }
            base.set_stats(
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
            base.content.stats
        };
        world.logistics.append_stats(id, block, &mut stats);
        self.content_info.show(
            &block.content,
            &stats,
            unlocked,
            patched,
            self.settings.settings.get_bool("console"),
            block.subclass.as_deref().unwrap_or("Block"),
        );
    }
    pub fn draw_content_dialog(
        &mut self,
        list: &mut DrawList,
        world: &crate::core::World,
        in_game: bool,
        metrics: &impl element::TextMetrics,
    ) {
        if self.content_info.shown {
            list.z = crate::graphics::Layer::MAX + 1.0;
            self.content_info
                .draw(list, world, in_game, &self.bundle, &self.styles, metrics);
        }
    }
    pub fn draw_rules_content(&self, list: &mut DrawList, logic: &crate::core::Logic) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        self.custom
            .play
            .draw_rules_content(list, logic, &self.bundle, &self.styles);
        if self.custom.play.custom_rules.has_content_child() {
            self.error_message.draw(list, &self.bundle, &self.styles);
        }
    }
    pub fn show_block_info_with_bullets(
        &mut self,
        world: &crate::core::World,
        id: crate::ContentId,
        unlocked: bool,
        patched: bool,
        bullets: &[crate::entities::bullet::BulletDefinition],
    ) {
        self.show_block_info(world, id, unlocked, patched);
        world
            .defense
            .append_stats(&mut self.content_info.stats, id, bullets);
    }
    pub fn draw(&self, list: &mut DrawList) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        self.menu.draw(list, &self.bundle, &self.styles);
        if self.about.shown {
            self.about.draw(list, &self.bundle, &self.styles);
        }
        if self.custom.shown() {
            self.custom.draw(list, &self.bundle, &self.styles);
        }
        if self.paused_dialog.shown {
            self.paused_dialog.draw(list, &self.bundle, &self.styles);
        }
        if self.settings.shown {
            self.settings.draw(list, &self.bundle, &self.styles);
        }
        if self.language.shown {
            self.language.draw(list, &self.bundle, &self.styles);
        }
        if self.discord.shown {
            self.discord.draw(list, &self.bundle, &self.styles);
        }
        self.error_message.draw(list, &self.bundle, &self.styles);
        for info in &self.info_fades {
            info.draw(list, &self.bundle, self.viewport, self.scale);
        }
    }
}
