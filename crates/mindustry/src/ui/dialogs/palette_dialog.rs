// Source: core/src/mindustry/ui/dialogs/PaletteDialog.java
// Source: core/src/mindustry/Vars.java (playerColors)
use crate::ui::{
    Styles, UiInput,
    element::{Bounds, WHITE},
};
use crate::{arc::graphics::Color, graphics::draw::DrawList};
pub const PLAYER_COLORS: [Color; 16] = [
    Color::rgba8888(0x82759aff),
    Color::rgba8888(0xc0c1c5ff),
    Color::rgba8888(0xffffffff),
    Color::rgba8888(0x7d2953ff),
    Color::rgba8888(0xff074eff),
    Color::rgba8888(0xff072aff),
    Color::rgba8888(0xff76a6ff),
    Color::rgba8888(0xa95238ff),
    Color::rgba8888(0xffa108ff),
    Color::rgba8888(0xfeeb2cff),
    Color::rgba8888(0xffcaa8ff),
    Color::rgba8888(0x008551ff),
    Color::rgba8888(0x00e339ff),
    Color::rgba8888(0x423c7bff),
    Color::rgba8888(0x4b5ef1ff),
    Color::rgba8888(0x2cabfeff),
];
pub struct PaletteDialog {
    pub shown: bool,
    current: Color,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
}
impl Default for PaletteDialog {
    fn default() -> Self {
        Self {
            shown: false,
            current: WHITE,
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
        }
    }
}
impl PaletteDialog {
    pub fn show(&mut self, current: Color) {
        self.current = current;
        self.shown = true;
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
    }
    fn cell(&self, index: usize) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 96.0 * self.scale + (index % 4) as f32 * 48.0 * self.scale,
            self.viewport[1] / 2.0 + 96.0 * self.scale - (index / 4 + 1) as f32 * 48.0 * self.scale,
            48.0 * self.scale,
            48.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<usize> {
        (0..PLAYER_COLORS.len())
            .find(|&index| self.cell(index).contains(self.pointer[0], self.pointer[1]))
    }
    pub fn input(&mut self, event: UiInput) -> Option<Color> {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    if let Some(index) = pressed {
                        self.shown = false;
                        return Some(PLAYER_COLORS[index]);
                    }
                }
            }
            UiInput::KeyEscape => self.shown = false,
            _ => {}
        }
        None
    }
    pub fn draw(&self, list: &mut DrawList, styles: &Styles) {
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
                self.scale,
                1.0,
            );
        list.color = WHITE;
        list.nine_patch(
            "window-empty",
            Bounds::new(
                self.viewport[0] / 2.0 - 100.0 * self.scale,
                self.viewport[1] / 2.0 - 100.0 * self.scale,
                200.0 * self.scale,
                200.0 * self.scale,
            )
            .rect(),
            self.scale,
        );
        for (index, color) in PLAYER_COLORS.iter().copied().enumerate() {
            let b = self.cell(index);
            styles
                .get("squareTogglei")
                .drawable(if self.pressed == Some(index) {
                    "down"
                } else if color == self.current {
                    "checked"
                } else if b.contains(self.pointer[0], self.pointer[1]) {
                    "over"
                } else {
                    "up"
                })
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = color;
            list.rect(
                b.x + 7.0 * self.scale,
                b.y + 7.0 * self.scale,
                34.0 * self.scale,
                34.0 * self.scale,
            );
        }
        list.reset();
    }
}
