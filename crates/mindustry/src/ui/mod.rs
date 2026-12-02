//! Native UI components translated from `mindustry.ui`; game actions are dispatched by core/desktop.
pub mod bar;
pub mod bundle;
pub mod core_items_display;
pub mod dialogs;
pub mod element;
pub mod fonts;
pub mod format;
pub mod fragments;
pub mod grid_image;
pub mod int_format;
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
    pub fn set_game_state(&mut self, menu: bool, paused: bool) {
        self.menu.visible = menu;
        self.paused = paused;
    }
    pub fn sync_game(&mut self, state: &crate::game::GameState) {
        self.set_game_state(state.is_menu(), state.is_paused());
        self.paused_dialog.sync(state);
    }
    pub fn has_dialog(&self) -> bool {
        self.error_message.text.is_some()
            || self.discord.shown
            || self.language.shown
            || self.settings.shown
            || self.paused_dialog.shown
            || self.about.shown
            || self.custom.shown()
    }
    pub fn input_game(&mut self, event: UiInput, logic: &crate::core::Logic) -> Vec<UiAction> {
        if !self.has_dialog() {
            let actions = self.hud.input(&event, logic);
            if !actions.is_empty() {
                return actions;
            }
        }
        self.input(event)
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
            return self.custom.input(event);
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
