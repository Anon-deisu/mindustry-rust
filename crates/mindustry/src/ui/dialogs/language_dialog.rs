// Source: core/src/mindustry/ui/dialogs/LanguageDialog.java
use super::settings_menu_dialog::SettingsChange;
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, WHITE, rgba},
};
use crate::{
    arc::settings::{SettingValue, Settings},
    graphics::draw::{DrawList, FontKind, align},
};

#[derive(Default)]
pub struct LanguageDialog {
    pub shown: bool,
    pub locales: Vec<String>,
    pub selected: String,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
}
impl LanguageDialog {
    pub fn new() -> Self {
        let mut result = Self::default();
        result.set_locales(
            DISPLAY_NAMES
                .iter()
                .filter(|(code, _)| *code != "router")
                .map(|(code, _)| (*code).to_owned())
                .collect(),
        );
        result
    }
    pub fn set_locales(&mut self, mut locales: Vec<String>) {
        locales.retain(|locale| locale != "router");
        locales.sort_by_key(|locale| Self::get_display_name(locale).to_lowercase());
        locales.push("router".into());
        self.locales = locales;
    }
    pub fn get_display_name(locale: &str) -> String {
        let code = locale.replace("in_ID", "id_ID");
        DISPLAY_NAMES
            .iter()
            .find(|(name, _)| *name == code)
            .map(|(_, name)| (*name).to_owned())
            .unwrap_or(code)
    }
    pub fn find_closest_locale(&self, system_locale: &str) -> String {
        if let Some(locale) = self
            .locales
            .iter()
            .find(|locale| locale.as_str() == system_locale)
        {
            return locale.clone();
        }
        let language = system_locale.split('_').next().unwrap();
        self.locales
            .iter()
            .find(|locale| locale.split('_').next() == Some(language))
            .cloned()
            .unwrap_or_else(|| "en".into())
    }
    pub fn show(&mut self, settings: &mut Settings, system_locale: &str) -> Vec<UiAction> {
        self.shown = true;
        self.scroll = 0.0;
        self.selected = settings
            .get_string("locale")
            .expect("Client locale default is registered")
            .to_owned();
        if self.selected == "default" {
            self.selected = self.find_closest_locale(system_locale);
            let value = SettingValue::String(self.selected.clone());
            settings.put("locale", value.clone());
            return vec![UiAction::SettingsChanged(SettingsChange {
                name: "locale".into(),
                value: Some(value),
            })];
        }
        Vec::new()
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 224.0 * self.scale,
            82.0 * self.scale,
            448.0 * self.scale,
            self.height - 154.0 * self.scale,
        )
    }
    fn button(&self, index: usize) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + 24.0 * self.scale,
            pane.y + pane.height + self.scroll - (index + 1) as f32 * 50.0 * self.scale,
            400.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 105.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<usize> {
        if self.back().contains(self.pointer[0], self.pointer[1]) {
            return Some(usize::MAX);
        }
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            return (0..self.locales.len()).find(|index| {
                self.button(*index)
                    .contains(self.pointer[0], self.pointer[1])
            });
        }
        None
    }
    pub fn input(&mut self, input: UiInput, settings: &mut Settings) -> Vec<UiAction> {
        match input {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.shown = false,
            UiInput::Scroll { amount } => {
                self.scroll = (self.scroll + amount * 40.0 * self.scale).clamp(
                    0.0,
                    (self.locales.len() as f32 * 50.0 * self.scale - self.pane().height).max(0.0),
                )
            }
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(usize::MAX) => self.shown = false,
                        Some(index) if self.selected != self.locales[index] => {
                            self.selected = self.locales[index].clone();
                            let value = SettingValue::String(self.selected.clone());
                            settings.put("locale", value.clone());
                            return vec![UiAction::SettingsChanged(SettingsChange {
                                name: "locale".into(),
                                value: Some(value),
                            })];
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.width, self.height),
                self.scale,
                1.0,
            );
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve("@settings.language"),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            self.width / 2.0 - 224.0 * self.scale,
            self.height - 54.0 * self.scale,
            448.0 * self.scale,
            3.0 * self.scale,
        );
        list.push_clip(self.pane().rect());
        for (index, locale) in self.locales.iter().enumerate() {
            let button = self.button(index);
            let state = if self.pressed == Some(index) {
                "down"
            } else if self.selected == *locale {
                "checked"
            } else if button.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("flatTogglet")
                .drawable(state)
                .unwrap()
                .draw(list, button, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                Self::get_display_name(locale),
                [self.width / 2.0, button.y + button.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        let back = self.back();
        let state = if self.pressed == Some(usize::MAX) {
            "down"
        } else if back.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, back, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@back"),
            [self.width / 2.0, back.y + back.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.reset();
    }
}

pub const DISPLAY_NAMES: &[(&str, &str)] = &[
    ("ca", "Català"),
    ("id_ID", "Bahasa Indonesia"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("et", "Eesti"),
    ("en", "English"),
    ("es", "Español"),
    ("eu", "Euskara"),
    ("fil", "Filipino"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("lt", "Lietuvių"),
    ("hu", "Magyar"),
    ("nl", "Nederlands"),
    ("nl_BE", "Nederlands (België)"),
    ("pl", "Polski"),
    ("pt_BR", "Português (Brasil)"),
    ("pt_PT", "Português (Portugal)"),
    ("ro", "Română"),
    ("fi", "Suomi"),
    ("sv", "Svenska"),
    ("vi", "Tiếng Việt"),
    ("tk", "Türkmen dili"),
    ("tr", "Türkçe"),
    ("cs", "Čeština"),
    ("be", "Беларуская"),
    ("bg", "Български"),
    ("ru", "Русский"),
    ("sr", "Српски"),
    ("uk_UA", "Українська"),
    ("th", "ไทย"),
    ("zh_CN", "简体中文"),
    ("zh_TW", "正體中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("router", "router"),
];
