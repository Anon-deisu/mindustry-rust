// Source: core/src/mindustry/ui/dialogs/LanguageDialog.java
use super::settings_menu_dialog::SettingsChange;
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
};
use crate::{
    arc::{
        scene::ui::scroll_pane::{DrawableMetrics, ScrollPane},
        settings::{SettingValue, Settings},
    },
    graphics::draw::{DrawList, FontKind, align},
};
use std::time::Instant;

#[derive(Default)]
pub struct LanguageDialog {
    pub shown: bool,
    pub locales: Vec<String>,
    pub selected: String,
    width: f32,
    height: f32,
    scale: f32,
    title: Bounds,
    pane: Bounds,
    scroll: ScrollPane,
    gesture: Option<PaneGesture>,
    pub(in crate::ui) pointer: [f32; 2],
    pressed: Option<usize>,
}
impl LanguageDialog {
    pub fn new() -> Self {
        let mut result = Self::default();
        result.scroll.disable[0] = true;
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
        let code = Self::locale_code(locale);
        DISPLAY_NAMES
            .iter()
            .find(|(name, _)| *name == code)
            .map_or(code, |(_, name)| *name)
            .to_owned()
    }
    pub fn find_closest_locale(&self, system_locale: &str) -> String {
        let system_locale = Self::locale_code(system_locale);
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
    fn locale_code(code: &str) -> &str {
        match code {
            "in_ID" => "id_ID",
            "in" => "id",
            _ => code,
        }
    }
    pub fn show(&mut self, settings: &mut Settings, system_locale: &str, pointer: [f32; 2]) {
        self.shown = true;
        self.pointer = pointer;
        self.sync_selection(settings, system_locale);
    }
    fn sync_selection(&mut self, settings: &mut Settings, system_locale: &str) {
        let locale = Self::locale_code(settings.get_string("locale").unwrap());
        if locale == "default" {
            self.selected = self.find_closest_locale(system_locale);
            settings.put("locale", SettingValue::String(self.selected.clone()));
        } else if self.selected != locale {
            locale.clone_into(&mut self.selected);
        }
    }
    fn hide(&mut self) {
        self.shown = false;
        self.pressed = None;
        self.gesture = None;
        self.scroll.cancel();
        self.scroll.panning = false;
    }
    pub fn update(&mut self, delta: f32, settings: &mut Settings, system_locale: &str) {
        if self.shown {
            self.sync_selection(settings, system_locale);
            self.scroll.act(delta);
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub fn layout(&mut self, metrics: &impl TextMetrics, assets: &impl MenuAssetSource) {
        let s = self.scale;
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * s,
                min_height: region.height * s,
                ..Default::default()
            }
        };
        let track = metric("scroll");
        let knob = metric("scroll-knob-vertical-black");
        self.scroll.style.v_scroll = Some(track);
        self.scroll.style.v_knob = Some(knob);
        // Dialog pads both cont and its pane by 3. BaseDialog adds the title
        // separator (3 + 2 * 4) and the padded 64-high close button.
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|v| v * s);
        let title = metrics.line_height(FontKind::Default, s);
        self.title = Bounds::new(left, self.height - top - title, self.width - left - right, title);
        let available = self.height - top - bottom - title - (11.0 + 76.0 + 12.0) * s;
        let preferred = [448.0 * s, self.locales.len() as f32 * 50.0 * s];
        let height = available.max(0.0).min(preferred[1]);
        let bar = if preferred[1] > height {
            track.min_width.max(knob.min_width)
        } else {
            0.0
        };
        let width = (self.title.width - 12.0 * s).max(0.0).min(preferred[0] + bar);
        self.pane = Bounds::new(
            (self.width + left - right - width) / 2.0,
            bottom + 82.0 * s + (available - height).max(0.0) / 2.0,
            width, height,
        );
        self.scroll.layout(width, height, preferred);
        self.scroll.prepare_draw();
    }
    fn button(&self, index: usize) -> Bounds {
        let [dx, dy] = self.scroll.widget_position();
        Bounds::new(
            self.pane.x + dx + (self.scroll.widget_size[0] - 400.0 * self.scale) / 2.0,
            self.pane.y + dy + self.scroll.widget_size[1] - (index + 1) as f32 * 50.0 * self.scale,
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
        if pane_bounds(self.pane, self.scroll.widget_area).contains(self.pointer[0], self.pointer[1]) {
            return (0..self.locales.len()).find(|index| {
                self.button(*index)
                    .contains(self.pointer[0], self.pointer[1])
            });
        }
        None
    }
    pub fn input(&mut self, input: UiInput, settings: &mut Settings, clicked: &mut bool) -> Vec<UiAction> {
        match input {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(gesture) = &mut self.gesture {
                    if let Some([dx, dy]) = gesture.dragged(
                        self.pointer, 0, Instant::now(), self.scroll.half_tap_square_size,
                    ) {
                        self.scroll.panning = true;
                        if self.scroll.pan(dx, dy) {
                            self.pressed = None;
                        }
                    }
                } else {
                    self.scroll.pointer_dragged(x - self.pane.x, y - self.pane.y, 0);
                }
            }
            UiInput::KeyEscape => self.hide(),
            UiInput::Scroll { amount } => {
                self.scroll.wheel(0.0, amount);
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                let [x, y] = self.pointer;
                if self.pane.contains(x, y) {
                    if self.scroll.pointer_down(x - self.pane.x, y - self.pane.y, 0, true) {
                        self.pressed = None;
                    } else if self.scroll.scroll[1] {
                        self.scroll.gesture_touch_down();
                        self.gesture = Some(PaneGesture::new(0, self.pointer, 0, Instant::now()));
                    }
                }
            }
            UiInput::PointerUp => {
                self.scroll.pointer_up(0);
                if let Some(mut gesture) = self.gesture.take() {
                    if gesture.up(self.pointer, 0, Instant::now(), &mut self.scroll) {
                        self.pressed = None;
                    }
                }
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    *clicked |= pressed.is_some();
                    match pressed {
                        Some(usize::MAX) => self.hide(),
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
            [self.width / 2.0, self.title.y + self.title.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            self.title.x + 4.0 * self.scale,
            self.title.y - 7.0 * self.scale,
            self.title.width - 8.0 * self.scale,
            3.0 * self.scale,
        );
        let viewport = pane_bounds(self.pane, self.scroll.widget_area);
        let hover = self.hit();
        list.push_clip(viewport.rect());
        for (index, locale) in self.locales.iter().enumerate() {
            let button = self.button(index);
            if button.y + button.height <= viewport.y || button.y >= viewport.y + viewport.height {
                continue;
            }
            let state = if self.pressed == Some(index) {
                "down"
            } else if self.selected == *locale {
                "checked"
            } else if hover == Some(index) {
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
                [button.x + button.width / 2.0, button.y + button.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        if self.scroll.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, rect) in [
                ("vScroll", self.scroll.v_scroll_bounds),
                ("vScrollKnob", self.scroll.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, pane_bounds(self.pane, rect), self.scale, self.scroll.draw_alpha(),
                );
            }
        }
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
