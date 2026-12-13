// Source: core/src/mindustry/core/UI.java (showErrorMessage, showInfo, showInfoFade)
use super::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE, rgba},
};
use crate::graphics::draw::{DrawList, FontKind, align};

pub struct InfoFade {
    pub text: String,
    pub duration: f32,
    pub elapsed: f32,
}
impl InfoFade {
    pub fn new(text: impl Into<String>, duration: f32) -> Self {
        Self {
            text: text.into(),
            duration,
            elapsed: 0.0,
        }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, viewport: [f32; 2], scale: f32) {
        let p = (self.elapsed / self.duration).clamp(0.0, 1.0);
        let fade = p * p * p * (p * (p * 6.0 - 15.0) + 10.0);
        list.color = crate::arc::graphics::Color {
            a: 1.0 - fade,
            ..WHITE
        };
        list.text(
            bundle.resolve(&self.text),
            [viewport[0] / 2.0, viewport[1] - 10.0 * scale],
            scale,
            0.0,
            align::CENTER | align::TOP,
            FontKind::Outline,
        );
        list.reset();
    }
}

#[derive(Default)]
pub struct ErrorMessage {
    pub text: Option<String>,
    pub info: bool,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: bool,
}
impl ErrorMessage {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn button(&self) -> Bounds {
        let width = if self.info { 110.0 } else { 120.0 };
        Bounds::new(
            self.width / 2.0 - width / 2.0 * self.scale,
            self.height / 2.0 - 95.0 * self.scale,
            width * self.scale,
            50.0 * self.scale,
        )
    }
    pub fn input(&mut self, input: UiInput) {
        match input {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.text = None,
            UiInput::PointerDown => {
                self.pressed = self.button().contains(self.pointer[0], self.pointer[1])
            }
            UiInput::PointerUp => {
                if self.pressed && self.button().contains(self.pointer[0], self.pointer[1]) {
                    self.text = None;
                }
                self.pressed = false;
            }
            _ => {}
        }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let Some(text) = &self.text else {
            return;
        };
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
        if self.info {
            list.color = WHITE;
            list.nine_patch(
                "window-empty",
                [
                    self.width / 2.0 - 215.0 * self.scale,
                    self.height / 2.0 - 110.0 * self.scale,
                    430.0 * self.scale,
                    200.0 * self.scale,
                ],
                self.scale,
            );
        }
        if !self.info {
            list.color = WHITE;
            list.text(
                bundle.resolve("@error.title"),
                [self.width / 2.0, self.height / 2.0 + 65.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.color = rgba(0xff341cff);
            list.rect(
                self.width / 2.0 - 150.0 * self.scale,
                self.height / 2.0 + 43.0 * self.scale,
                300.0 * self.scale,
                4.0 * self.scale,
            );
        }
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve(text),
            [self.width / 2.0, self.height / 2.0 + 15.0 * self.scale],
            if self.info {
                400.0 * self.scale
            } else {
                self.width - 30.0 * self.scale
            },
            self.scale,
            align::CENTER | align::TOP,
            FontKind::Default,
        );
        let button = self.button();
        let state = if self.pressed {
            "down"
        } else if button.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, button, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@ok"),
            [self.width / 2.0, button.y + button.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.reset();
    }
}
