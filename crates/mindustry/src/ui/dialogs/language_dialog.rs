// Source: core/src/mindustry/ui/dialogs/LanguageDialog.java
use super::{
    base_dialog::{BaseDialogLayout, DialogFade, draw_dialog_button},
    network_widgets::DialogFrame,
    settings_menu_dialog::SettingsChange,
};
use crate::{
    arc::{
        scene::ui::scroll_pane::ScrollPane,
        settings::{SettingValue, Settings},
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::Cursor,
        menu_builder::MenuAssetSource,
    },
};

#[derive(Default)]
pub struct LanguageDialog {
    pub shown: bool,
    pub locales: Vec<String>,
    pub selected: String,
    pub(super) frame: DialogFrame,
    layout: BaseDialogLayout,
    scene: Bounds,
    table: Bounds,
    scroll: ScrollPane,
    fade: DialogFade,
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
        self.scroll = ScrollPane::default();
        self.scroll.set_scrolling_disabled(true, false);
    }
    fn locale_code(locale: &str) -> &str {
        match locale {
            "in_ID" => "id_ID",
            _ => locale,
        }
    }
    pub fn get_display_name(locale: &str) -> String {
        let code = Self::locale_code(locale);
        DISPLAY_NAMES
            .iter()
            .find(|(name, _)| *name == code)
            .map_or(code, |(_, name)| *name)
            .to_owned()
    }
    fn exact_locale(&self, code: &str) -> Option<&String> {
        self.locales
            .iter()
            .find(|locale| Self::locale_code(locale) == Self::locale_code(code))
    }
    pub fn find_closest_locale(&self, system_locale: &str) -> String {
        if let Some(locale) = self.exact_locale(system_locale) {
            return locale.clone();
        }
        let language = system_locale.split('_').next().unwrap();
        self.locales
            .iter()
            .find(|locale| Self::locale_code(locale).split('_').next() == Some(language))
            .cloned()
            .unwrap_or_else(|| "en".into())
    }
    pub fn show(&mut self, settings: &mut Settings, default_locale: &str) {
        self.shown = true;
        self.frame.pressed = None;
        self.fade = DialogFade::Queued;
        self.update_locale(settings, default_locale);
    }

    // The toggle group reads getLocale() on each update. Resolving "default"
    // writes only Core.settings, unlike a click which also changes player.locale.
    fn update_locale(&mut self, settings: &mut Settings, default_locale: &str) {
        let code = settings.get_string("locale").unwrap();
        if code == "default" {
            self.selected = self.find_closest_locale(default_locale);
            settings.put("locale", SettingValue::String(self.selected.clone()));
        } else if self.selected != code {
            self.selected = Self::locale_code(code).to_owned();
        }
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
        self.scroll.cancel();
        self.fade.hide();
    }

    pub(crate) fn visible(&self) -> bool {
        self.fade.visible()
    }

    pub(super) fn act(&mut self, delta: f32, settings: &mut Settings, default_locale: &str) {
        self.fade.act(delta);
        if self.visible() {
            self.scroll.act(delta);
        }
        if self.shown {
            self.update_locale(settings, default_locale);
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scroll.cancel();
    }

    pub(crate) fn prepare(
        &mut self,
        scene: Bounds,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.scene = scene;
        let s = self.frame.scale;
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|v| v * s);
        let inner = Bounds::new(
            scene.x + left,
            scene.y + bottom,
            scene.width - left - right,
            scene.height - top - bottom,
        );
        let title = bundle.resolve("@settings.language");
        let line = metrics.wrapped_height(title, FontKind::Default, s, f32::INFINITY);
        self.layout = BaseDialogLayout::new(inner, Some(line), s);
        let cont = self.layout.cont;
        let content = [448.0 * s, self.locales.len() as f32 * 50.0 * s];
        self.scroll.set_style(styles.get("defaultPane"), assets, s);
        // cont.add(pane) centers its preferred size; it does not grow.
        let available = Bounds::new(
            cont.x + 3.0 * s, cont.y + 3.0 * s, cont.width - 6.0 * s, cont.height - 6.0 * s,
        );
        self.scroll.layout(available, content);
        let [w, h] = self.scroll.preferred_size(content);
        let w = w.min(available.width);
        let h = h.min(available.height);
        let pane = Bounds::new(
            cont.x + (cont.width - w) / 2.0,
            cont.y + (cont.height - h) / 2.0,
            w,
            h,
        );
        self.table = self.scroll.layout(pane, content);
    }

    fn button(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.table.x + (self.table.width - 400.0 * s) / 2.0,
            self.table.y + self.table.height - (index + 1) as f32 * 50.0 * s,
            400.0 * s,
            50.0 * s,
        )
    }

    fn hit(&self) -> Option<usize> {
        let [x, y] = self.frame.pointer;
        if self.layout.close.contains(x, y) {
            return Some(usize::MAX);
        }
        if self.scroll.area.contains(x, y) {
            return (0..self.locales.len()).find(|index| self.button(*index).contains(x, y));
        }
        None
    }

    pub fn input(&mut self, input: UiInput, settings: &mut Settings) -> Vec<UiAction> {
        match input {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.scroll.drag(self.frame.pointer) {
                    self.frame.pressed = None;
                }
            }
            UiInput::KeyEscape => self.hide(),
            UiInput::Scroll { amount } => self.scroll.wheel(0.0, amount),
            UiInput::PointerDown => {
                self.frame.pressed = if self.scroll.press(self.frame.pointer, true) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                if self.scroll.release(self.frame.pointer) {
                    self.frame.pressed = None;
                }
                if let Some(index) = self.frame.pressed.take()
                    && Some(index) == self.hit()
                {
                    if index == usize::MAX {
                        self.hide();
                    } else if self.selected != self.locales[index] {
                        self.selected = self.locales[index].clone();
                        let value = SettingValue::String(self.selected.clone());
                        settings.put("locale", value.clone());
                        crate::arc::util::log::info!("Setting locale: {}", self.selected);
                        return vec![UiAction::SettingsChanged(SettingsChange {
                            name: "locale".into(),
                            value: Some(value),
                        })];
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }

    pub(crate) fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let start = list.commands.len();
        let f = &self.frame;
        let s = f.scale;
        let style = styles.get("defaultDialog");
        let stage = Bounds::new(0.0, 0.0, f.width, f.height);
        style.drawable("stageBackground").unwrap().draw(list, stage, s, 1.0);
        style.drawable("background").unwrap().draw(list, self.scene, s, 1.0);
        self.layout.draw_title(list, styles, bundle.resolve("@settings.language"), metrics);
        list.push_clip(self.scroll.area.rect());
        let hover = self.hit();
        for (index, locale) in self.locales.iter().enumerate() {
            let button = self.button(index);
            list.cursor_hit(button.rect(), Cursor::Hand);
            let state = if f.pressed == Some(index) && hover == Some(index) {
                "down"
            } else if self.selected == *locale {
                "checked"
            } else if hover == Some(index) {
                "over"
            } else {
                "up"
            };
            styles.get("flatTogglet").drawable(state).unwrap().draw(list, button, s, 1.0);
            list.color = WHITE;
            list.text_wrapped(
                Self::get_display_name(locale),
                [button.x + button.width / 2.0, button.y + button.height / 2.0],
                button.width,
                s,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.scroll.draw_bars(list, styles.get("defaultPane"), s, WHITE);
        draw_dialog_button(
            f, list, styles, bundle, metrics, assets, usize::MAX, self.layout.close,
            "@back", Some("left"),
        );
        self.fade.apply(list, start);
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
