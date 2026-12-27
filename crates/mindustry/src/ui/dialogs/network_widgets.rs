// Source: core/src/mindustry/ui/dialogs/BaseDialog.java
//! Shared native drawing/layout of the network and mod dialog leaves.
use crate::{
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles,
        element::{Bounds, WHITE, rgba},
        fonts::{icon_code, icon_font},
    },
};

pub(crate) struct DialogFrame {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub pointer: [f32; 2],
    pub pressed: Option<usize>,
}
impl Default for DialogFrame {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
        }
    }
}
impl DialogFrame {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub fn center(&self, width: f32, height: f32) -> Bounds {
        let w = (width * self.scale).min(self.width - 24.0 * self.scale);
        let h = (height * self.scale).min(self.height - 100.0 * self.scale);
        Bounds::new((self.width - w) / 2.0, (self.height - h) / 2.0, w, h)
    }
    pub fn footer(&self, index: usize, count: usize) -> Bounds {
        let w = (210.0 * self.scale).min((self.width - 24.0 * self.scale) / count as f32);
        Bounds::new(
            (self.width - w * count as f32) / 2.0 + index as f32 * w,
            8.0 * self.scale,
            w - 8.0 * self.scale,
            64.0 * self.scale,
        )
    }
    pub fn background(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, title: &str) {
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
            bundle.resolve(title),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
    }
    pub fn button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        text: &str,
        enabled: bool,
    ) {
        let state = if !enabled {
            "disabled"
        } else if self.pressed == Some(id) {
            "down"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        list.color = if enabled { WHITE } else { rgba(0x808080ff) };
        list.text(
            bundle.resolve(text),
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn field(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        text: &str,
        focused: bool,
        valid: bool,
    ) {
        list.color = rgba(0x00000099);
        list.rect(bounds.x, bounds.y, bounds.width, bounds.height);
        list.color = if !valid {
            rgba(0xf25555ff)
        } else if focused {
            rgba(0xffd37fff)
        } else {
            rgba(0x707070ff)
        };
        list.rect(bounds.x, bounds.y, bounds.width, 2.0 * self.scale);
        list.push_clip(bounds.rect());
        list.color = WHITE;
        list.text(
            text,
            [bounds.x + 8.0 * self.scale, bounds.y + bounds.height / 2.0],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.pop_clip();
    }
    pub fn player_color(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        color: crate::arc::graphics::Color,
    ) {
        let state = if self.pressed == Some(id) {
            "down"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("squarei")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        let side = 40.0 * self.scale;
        list.color = color;
        list.rect(
            bounds.x + (bounds.width - side) / 2.0,
            bounds.y + (bounds.height - side) / 2.0,
            side,
            side,
        );
    }
    pub fn icon_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        icon: &str,
        style: &str,
        enabled: bool,
        checked: bool,
    ) {
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        let state = if !enabled {
            "disabled"
        } else if self.pressed == Some(id) {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        };
        // emptyi intentionally has no background drawables.
        if let Some(background) = styles.get(style).drawable(state) {
            background.draw(list, bounds, self.scale, 1.0);
        }
        list.color = if !enabled {
            rgba(0x808080ff)
        } else if style == "grayi" {
            if self.pressed == Some(id) {
                WHITE
            } else {
                rgba(0xbfbfbfff)
            }
        } else if checked || self.pressed == Some(id) {
            rgba(0xffd37fff)
        } else if over {
            rgba(0xbfbfbfff)
        } else {
            WHITE
        };
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(icon).unwrap(),
            icon_font(icon),
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
        );
    }
    pub fn checkbox(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bounds: Bounds,
        label: &str,
        checked: bool,
        enabled: bool,
    ) {
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        let image = match (checked, enabled, over) {
            (true, false, _) => "checkboxOnDisabled",
            (false, false, _) => "checkboxOffDisabled",
            (true, true, true) => "checkboxOnOver",
            (false, true, true) => "checkboxOver",
            (true, true, false) => "checkboxOn",
            (false, true, false) => "checkboxOff",
        };
        styles.get("defaultCheck").drawable(image).unwrap().draw(
            list,
            Bounds::new(
                bounds.x,
                bounds.y + (bounds.height - 32.0 * self.scale) / 2.0,
                32.0 * self.scale,
                32.0 * self.scale,
            ),
            self.scale,
            1.0,
        );
        list.color = if enabled { WHITE } else { rgba(0x808080ff) };
        list.text(
            bundle.resolve(label),
            [bounds.x + 38.0 * self.scale, bounds.y + bounds.height / 2.0],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
    }
    pub fn label(&self, list: &mut DrawList, bundle: &Bundle, text: &str, bounds: Bounds) {
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve(text),
            [bounds.x, bounds.y + bounds.height],
            bounds.width,
            self.scale,
            align::TOP | align::LEFT,
            FontKind::Default,
        );
    }
    pub fn message(&self, list: &mut DrawList, text: &str, bounds: Bounds) {
        list.color = WHITE;
        list.text_wrapped(
            text,
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
            bounds.width,
            self.scale,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn hits(&self, buttons: impl IntoIterator<Item = (usize, Bounds, bool)>) -> Option<usize> {
        buttons
            .into_iter()
            .find(|(_, b, enabled)| *enabled && b.contains(self.pointer[0], self.pointer[1]))
            .map(|(id, _, _)| id)
    }
}

pub(crate) fn append_text(value: &mut String, text: &str, max_length: usize) {
    let mut length = value.encode_utf16().count();
    for ch in text.chars().filter(|ch| !ch.is_control()) {
        if length + ch.len_utf16() > max_length {
            break;
        }
        length += ch.len_utf16();
        value.push(ch);
    }
}
