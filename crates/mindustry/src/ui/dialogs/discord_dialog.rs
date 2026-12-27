// Source: core/src/mindustry/ui/dialogs/DiscordDialog.java
use crate::graphics::draw::{DrawList, FontKind, align};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};

pub const DISCORD_URL: &str = "https://discord.gg/mindustry";
#[derive(Default)]
pub struct DiscordDialog {
    pub shown: bool,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
}
impl DiscordDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.pressed = None;
    }
    fn button(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 85.0 * self.scale + (index as f32 - 1.0) * 176.0 * self.scale,
            self.height / 2.0 - 77.0 * self.scale,
            170.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<usize> {
        (0..3).find(|index| {
            self.button(*index)
                .contains(self.pointer[0], self.pointer[1])
        })
    }
    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(0) => self.shown = false,
                        Some(1) => return vec![UiAction::CopyToClipboard(DISCORD_URL.into())],
                        Some(2) => return vec![UiAction::OpenUri(DISCORD_URL.into())],
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let style = styles.get("defaultDialog");
        style.drawable("stageBackground").unwrap().draw(
            list,
            Bounds::new(0.0, 0.0, self.width, self.height),
            self.scale,
            1.0,
        );
        let panel = Bounds::new(
            self.width / 2.0 - 282.0 * self.scale,
            self.height / 2.0 - 92.0 * self.scale,
            564.0 * self.scale,
            196.0 * self.scale,
        );
        style
            .drawable("background")
            .unwrap()
            .draw(list, panel, self.scale, 1.0);
        let card = Bounds::new(
            self.width / 2.0 - 260.0 * self.scale,
            self.height / 2.0 + 5.0 * self.scale,
            520.0 * self.scale,
            70.0 * self.scale,
        );
        list.nine_patch("button", card.rect(), self.scale);
        list.color = rgba(0x7289daff);
        list.rect(
            card.x,
            card.y + 5.0 * self.scale,
            40.0 * self.scale,
            65.0 * self.scale,
        );
        list.color.r *= 0.8;
        list.color.g *= 0.8;
        list.color.b *= 0.8;
        list.rect(card.x, card.y, 40.0 * self.scale, 5.0 * self.scale);
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("discord").unwrap(),
            [card.x + 75.0 * self.scale, card.y + 35.0 * self.scale],
        );
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve("@discord"),
            [card.x + 120.0 * self.scale, card.y + 35.0 * self.scale],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        for (index, (text, icon)) in [
            ("@back", "left"),
            ("@copylink", "copy"),
            ("@openlink", "discord"),
        ]
        .into_iter()
        .enumerate()
        {
            let bounds = self.button(index);
            let state = if self.pressed == Some(index) {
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
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 24.0 * self.scale, bounds.y + 25.0 * self.scale],
            );
            list.text_wrapped(
                bundle.resolve(text),
                [
                    bounds.x + bounds.width / 2.0 + 15.0 * self.scale,
                    bounds.y + bounds.height / 2.0,
                ],
                bounds.width - 48.0 * self.scale,
                self.scale,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
