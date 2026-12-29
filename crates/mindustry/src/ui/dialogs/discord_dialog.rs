// Source: core/src/mindustry/ui/dialogs/DiscordDialog.java
// Source: Arc/arc-core/src/arc/scene/ui/Dialog.java
use crate::arc::scene::event::ButtonPress;
use crate::graphics::draw::{DrawList, FontKind, align};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
    fragments::menu_fragment::draw_button_label,
    menu_builder::MenuAssetSource,
};

pub const DISCORD_URL: &str = "https://discord.gg/mindustry";
#[derive(Default)]
pub struct DiscordDialog {
    pub shown: bool,
    stage: Bounds,
    panel: Bounds,
    card: Bounds,
    scale: f32,
    pub(super) pointer: [f32; 2],
    pressed: ButtonPress<usize>,
}
impl DiscordDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.pressed.reset();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.stage = Bounds::new(0.0, 0.0, width, height);
        self.scale = scale;
        self.pressed.reset();
    }
    pub fn prepare(
        &mut self,
        scene: Bounds,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
    ) {
        let s = self.scale;
        let [left, right, top, bottom] = atlas.drawable_padding("window-empty").map(|p| p * s);
        // Even the empty title takes one line. Dialog adds 3 on either side
        // of each row; the content has margin 12 and the card has pad 10.
        let width = 570.0 * s + left + right;
        let height = 182.0 * s + metrics.line_height(FontKind::Default, s) + top + bottom;
        self.panel = Bounds::new(
            scene.x + ((scene.width - width) / 2.0).round(),
            scene.y + ((scene.height - height) / 2.0).round(),
            width,
            height,
        );
        self.card = Bounds::new(
            self.panel.x + left + 25.0 * s,
            self.panel.y + bottom + 87.0 * s,
            520.0 * s,
            70.0 * s,
        );
    }
    fn button(&self, index: usize) -> Bounds {
        Bounds::new(
            self.card.x + (index as f32 * 176.0 - 1.0) * self.scale,
            self.card.y - 81.0 * self.scale,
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
            UiInput::PointerDown => {
                let target = self.hit();
                self.pressed.touch_down(target);
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.release();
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
    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
    ) {
        let style = styles.get("defaultDialog");
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, self.stage, self.scale, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, self.panel, self.scale, 1.0);
        let card = self.card;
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
            let over = bounds.contains(self.pointer[0], self.pointer[1]);
            let state = if self.pressed.is_visual_pressed(index, over) {
                "down"
            } else if over {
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
            draw_button_label(
                list,
                bounds,
                icon_code(icon),
                bundle.resolve(text),
                false,
                true,
                self.scale,
                metrics,
                atlas,
            );
        }
        list.reset();
    }
}
