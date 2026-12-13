// Source: core/src/mindustry/ui/dialogs/ColorPicker.java
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, TextMetrics, WHITE},
};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldStyle},
    },
    graphics::draw::{DrawList, FontKind, align},
};

pub const HUE_REGION: &str = "ui-color-picker-hue";
/// Arc Pixmaps.huePixmap(128, 1). The desktop registers this RGBA image with linear filtering.
pub fn hue_rgba() -> [u8; 512] {
    let mut bytes = [0; 512];
    for x in 0..128 {
        bytes[x * 4..x * 4 + 4].copy_from_slice(
            &Color::from_hsv(x as f32 / 128.0 * 360.0, 1.0, 1.0, 1.0)
                .rgba()
                .to_be_bytes(),
        );
    }
    bytes
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Accept,
    Hex,
    Slider(usize),
}
pub struct ColorPicker {
    pub shown: bool,
    pub current: Color,
    alpha: bool,
    hsv_alpha: [f32; 4],
    slider_values: [f32; 4],
    hex: String,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    hex_focused: bool,
    hex_editor: Option<TextField>,
}
impl Default for ColorPicker {
    fn default() -> Self {
        Self {
            shown: false,
            current: Color::WHITE,
            alpha: true,
            hsv_alpha: [0.0; 4],
            slider_values: [0.0; 4],
            hex: String::new(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            hex_focused: false,
            hex_editor: None,
        }
    }
}
impl ColorPicker {
    pub fn show(&mut self, color: Color, alpha: bool) {
        self.shown = true;
        self.current = color;
        self.alpha = alpha;
        let hsv = color.to_hsv();
        self.hsv_alpha = [hsv[0], hsv[1], hsv[2], color.a];
        for index in 0..4 {
            self.slider_values[index] = Self::rounded(index, self.hsv_alpha[index]);
        }
        self.hex = color.to_string();
        self.pressed = None;
        self.hex_focused = false;
        self.hex_editor = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn count(&self) -> usize {
        if self.alpha { 4 } else { 3 }
    }
    fn preview(&self) -> Bounds {
        let top = self.height / 2.0 + (self.count() as f32 * 50.0 + 253.0) * self.scale / 2.0;
        Bounds::new(
            self.width / 2.0 - 100.0 * self.scale,
            top - 200.0 * self.scale,
            200.0 * self.scale,
            200.0 * self.scale,
        )
    }
    fn slider(&self, index: usize) -> Bounds {
        let p = self.preview();
        Bounds::new(
            self.width / 2.0 - 185.0 * self.scale,
            p.y - 49.0 * self.scale - index as f32 * 50.0 * self.scale,
            370.0 * self.scale,
            44.0 * self.scale,
        )
    }
    fn field(&self) -> Bounds {
        let b = self.slider(self.count() - 1);
        Bounds::new(
            self.width / 2.0 - 65.0 * self.scale,
            b.y - 46.0 * self.scale,
            130.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn button(&self, accept: bool) -> Bounds {
        let field = self.field();
        Bounds::new(
            self.width / 2.0
                + if accept {
                    5.0 * self.scale
                } else {
                    -185.0 * self.scale
                },
            field.y - 74.0 * self.scale,
            180.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<Hit> {
        let has = |b: Bounds| b.contains(self.pointer[0], self.pointer[1]);
        if has(self.button(false)) {
            return Some(Hit::Back);
        }
        if has(self.button(true)) {
            return Some(Hit::Accept);
        }
        if has(self.field()) {
            return Some(Hit::Hex);
        }
        for index in 0..self.count() {
            if has(self.slider(index)) {
                return Some(Hit::Slider(index));
            }
        }
        None
    }
    fn rounded(index: usize, value: f32) -> f32 {
        ((value / 0.0001 + 0.5).floor() * 0.0001).clamp(0.0, if index == 0 { 360.0 } else { 1.0 })
    }
    fn update_color(&mut self, field: bool) {
        self.current = Color::from_hsv(
            self.hsv_alpha[0],
            self.hsv_alpha[1],
            self.hsv_alpha[2],
            self.hsv_alpha[3],
        );
        if field {
            self.hex = self.current.to_string();
            if self.current.a >= 0.9999 {
                self.hex.truncate(6);
            }
        }
    }
    fn slider_changed(&mut self, index: usize, value: f32) {
        let value = Self::rounded(index, value);
        if value != self.slider_values[index] {
            self.slider_values[index] = value;
            self.hsv_alpha[index] = value;
            self.update_color(true);
        }
    }
    fn drag(&mut self, index: usize) {
        let bounds = self.slider(index); // Original slider-back left/right=4px, slider-knob=29px.
        let position =
            (self.pointer[0] - bounds.x - 18.5 * self.scale) / (bounds.width - 37.0 * self.scale);
        self.slider_changed(index, position * if index == 0 { 360.0 } else { 1.0 });
    }
    fn edit_hex(&mut self) {
        if let Ok(color) = Color::value_of(&self.hex) {
            self.current = color;
            let hsv = color.to_hsv();
            self.hsv_alpha = [hsv[0], hsv[1], hsv[2], color.a];
            for index in 0..self.count() {
                self.slider_changed(index, self.hsv_alpha[index]);
            }
            self.update_color(false);
        }
    }
    /// Only OK commits to the caller's color. Escape/Back discards the local edit.
    pub fn input(&mut self, event: UiInput) -> Option<Color> {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(Hit::Slider(index)) = self.pressed {
                    self.drag(index);
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                self.hex_focused = self.pressed == Some(Hit::Hex);
                if let Some(Hit::Slider(index)) = self.pressed {
                    self.drag(index);
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if let Some(Hit::Slider(index)) = pressed {
                    self.drag(index);
                } else if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Accept) => {
                            self.shown = false;
                            return Some(self.current);
                        }
                        Some(Hit::Back) => self.shown = false,
                        _ => {}
                    }
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::Text(text) if self.hex_focused => {
                self.hex.extend(text.chars().filter(|c| !c.is_control()));
                self.edit_hex();
            }
            UiInput::KeyBackspace if self.hex_focused => {
                self.hex.pop();
                self.edit_hex();
            }
            _ => {}
        }
        None
    }

    pub(crate) fn focused_text_field_id(&self) -> Option<u64> {
        self.hex_editor
            .as_ref()
            .filter(|field| self.shown && field.focused())
            .map(TextField::instance_id)
    }

    pub(crate) fn cancel_native_repeat(&mut self, field_id: u64) {
        if let Some(field) = &mut self.hex_editor {
            field.cancel_native_repeat(field_id);
        }
    }

    fn prepare_hex(&mut self, style: &TextFieldStyle, metrics: &impl TextMetrics) -> &mut TextField {
        let bounds = self.field();
        let field = self.hex_editor.get_or_insert_with(|| {
            let mut field = TextField::new(&self.hex, metrics);
            field.set_validator(Some(std::rc::Rc::new(|text| {
                String::from_utf16(text).is_ok_and(|value| Color::value_of(&value).is_ok())
            })));
            field
        });
        field.style = style.clone();
        field.scale = self.scale;
        field.set_bounds(bounds, metrics);
        field
    }

    /// The rules and logic dialogs own native keyboard focus and clipboard dispatch.
    pub(crate) fn input_with_text(
        &mut self,
        event: UiInput,
        style: &TextFieldStyle,
        metrics: &impl TextMetrics,
    ) -> (Option<Color>, Vec<TextFieldCommand>) {
        let field = self.prepare_hex(style, metrics);
        let response = field.input(&event, metrics);
        let mut result = None;
        if response.changed && let Ok(hex) = field.text() {
            self.hex = hex;
            self.edit_hex();
            // A changed slider can rewrite the hex string. Arc's setText keeps
            // the current cursor and selection when the string is unchanged.
            self.hex_editor.as_mut().unwrap().set_text(&self.hex, metrics);
        } else if matches!(
            event,
            UiInput::PointerMoved { .. } | UiInput::PointerDown | UiInput::PointerUp | UiInput::KeyEscape
        ) {
            let dragging = matches!(self.pressed, Some(Hit::Slider(_)));
            result = self.input(event);
            let field = self.hex_editor.as_mut().unwrap();
            field.set_focused(self.shown && self.hex_focused);
            if dragging || matches!(self.pressed, Some(Hit::Slider(_))) {
                field.set_text(&self.hex, metrics);
            }
        }
        let commands = response
            .commands
            .into_iter()
            .filter_map(|command| match command {
                TextFieldCommand::Typed(_) => None,
                TextFieldCommand::TraverseFocus { .. } => {
                    Some(TextFieldCommand::OnscreenKeyboard(false))
                }
                command => Some(command),
            })
            .collect();
        (result, commands)
    }

    fn gradient(list: &mut DrawList, b: Bounds, left: Color, right: Color) {
        list.textured_quad(
            "whiteui",
            [
                [b.x, b.y],
                [b.x + b.width, b.y],
                [b.x + b.width, b.y + b.height],
                [b.x, b.y + b.height],
            ],
            [left, right, right, left],
        );
    }
    fn draw_controls(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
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
        let preview = self.preview();
        list.color = crate::graphics::Pal::ACCENT;
        list.text(
            bundle.resolve("@pickcolor"),
            [
                self.width / 2.0,
                preview.y + preview.height + 32.0 * self.scale,
            ],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.color = WHITE;
        list.nine_patch(
            "pane",
            Bounds::new(
                preview.x - 4.0 * self.scale,
                preview.y - 4.0 * self.scale,
                preview.width + 8.0 * self.scale,
                preview.height + 8.0 * self.scale,
            )
            .rect(),
            self.scale,
        );
        list.sprite(
            "alpha-bg",
            self.width / 2.0,
            preview.y + preview.height / 2.0,
            preview.width,
            preview.height,
            0.0,
        );
        list.color = self.current;
        list.rect(preview.x, preview.y, preview.width, preview.height);
        for index in 0..self.count() {
            let b = self.slider(index);
            list.color = WHITE;
            match index {
                0 => list.sprite(
                    HUE_REGION,
                    b.x + b.width / 2.0,
                    b.y + b.height / 2.0,
                    b.width,
                    b.height,
                    0.0,
                ),
                1 => {
                    let mut left = self.current;
                    left.set_saturation(0.0).a(1.0);
                    let mut right = self.current;
                    right.set_saturation(1.0).a(1.0);
                    Self::gradient(list, b, left, right);
                }
                2 => {
                    let mut left = self.current;
                    left.set_value(0.0).a(1.0);
                    Self::gradient(
                        list,
                        b,
                        left,
                        Color::from_hsv(self.hsv_alpha[0], self.hsv_alpha[1], 1.0, 1.0),
                    );
                }
                3 => {
                    list.sprite(
                        "alpha-bg-line",
                        b.x + b.width / 2.0,
                        b.y + b.height / 2.0,
                        b.width,
                        b.height,
                        0.0,
                    );
                    Self::gradient(
                        list,
                        b,
                        Color {
                            a: 0.0,
                            ..self.current
                        },
                        Color {
                            a: 1.0,
                            ..self.current
                        },
                    );
                }
                _ => unreachable!(),
            }
            let background = Bounds::new(
                b.x,
                (b.y + (b.height - 27.0 * self.scale) / 2.0).round(),
                b.width,
                (27.0 * self.scale).round(),
            );
            styles
                .get("defaultSlider")
                .drawable("background")
                .unwrap()
                .draw(list, background, self.scale, 1.0);
            let value = self.slider_values[index] / if index == 0 { 360.0 } else { 1.0 };
            let knob = Bounds::new(
                (b.x + 4.0 * self.scale + value * (b.width - 37.0 * self.scale)).round(),
                (b.y + (b.height - 42.0 * self.scale) / 2.0).round(),
                (29.0 * self.scale).round(),
                (42.0 * self.scale).round(),
            );
            styles
                .get("defaultSlider")
                .drawable(if self.pressed == Some(Hit::Slider(index)) {
                    "knobDown"
                } else if b.contains(self.pointer[0], self.pointer[1]) {
                    "knobOver"
                } else {
                    "knob"
                })
                .unwrap()
                .draw(list, knob, self.scale, 1.0);
        }
    }

    pub(crate) fn draw_with_text(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        style: &TextFieldStyle,
        metrics: &impl TextMetrics,
    ) {
        self.draw_controls(list, bundle, styles);
        self.prepare_hex(style, metrics).draw(list, metrics, 1.0);
        self.draw_buttons(list, bundle, styles);
    }

    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        self.draw_controls(list, bundle, styles);
        let field = self.field();
        styles
            .get("defaultField")
            .drawable(if Color::value_of(&self.hex).is_ok() {
                "background"
            } else {
                "invalidBackground"
            })
            .unwrap()
            .draw(list, field, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            &self.hex,
            [field.x + 4.0 * self.scale, field.y + 20.0 * self.scale],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        self.draw_buttons(list, bundle, styles);
    }

    fn draw_buttons(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        for accept in [false, true] {
            let b = self.button(accept);
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                bundle.resolve(if accept { "@ok" } else { "@back" }),
                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
