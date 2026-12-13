// Source: core/src/mindustry/editor/MapResizeDialog.java
use super::map_info_dialog::EditorFieldIme;
use crate::{
    arc::{scene::ui::text_field::{
        TextField, TextFieldCommand, TextFieldFilter, TextFieldFocusTarget, TextFieldStyle,
        next_focus,
    }, util::strings},
    graphics::draw::{DrawList, FontKind, align},
    ui::{Bundle, Styles, UiInput, dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE}, menu_builder::MenuAssetSource},
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapResizeValues {
    pub width: i32,
    pub height: i32,
    pub shift_x: i32,
    pub shift_y: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MapResizeCommand {
    Resize(MapResizeValues),
    Text(TextFieldCommand),
}

pub struct MapResizeDialog {
    pub shown: bool,
    frame: DialogFrame,
    fields: [TextField; 4],
    values: Rc<Cell<MapResizeValues>>,
    focused: Option<usize>,
    ime: EditorFieldIme,
    label_width: f32,
    title_height: f32,
    window_padding: [f32; 4],
}

impl Default for MapResizeDialog {
    fn default() -> Self {
        Self {
            shown: false,
            frame: DialogFrame::default(),
            fields: std::array::from_fn(|_| TextField::default()),
            values: Rc::new(Cell::new(MapResizeValues { width: 0, height: 0, shift_x: 0, shift_y: 0 })),
            focused: None,
            ime: EditorFieldIme::default(),
            label_width: 0.0,
            title_height: 0.0,
            window_padding: [0.0; 4],
        }
    }
}

impl MapResizeDialog {
    pub const MIN_SIZE: i32 = 50;
    pub const MAX_SIZE: i32 = 800;
    pub const INCREMENT: i32 = 50;
    const LABELS: [&'static str; 4] = ["@width", "@height", "@editor.shiftx", "@editor.shifty"];

    fn parse_value(index: usize, text: &[u16]) -> Option<i32> {
        let value = strings::parse_int(&String::from_utf16(text).ok()?, i32::MIN);
        if index < 2 {
            (Self::MIN_SIZE..=Self::MAX_SIZE).contains(&value).then_some(value)
        } else {
            (value != i32::MIN).then_some(value)
        }
    }

    pub fn show(&mut self, width: i32, height: i32, pointer: [f32; 2], metrics: &impl TextMetrics) {
        // shiftX/Y belong to the dialog, unlike width/height they survive shown().
        let size = MapResizeValues { width, height, ..self.values.get() };
        self.values.set(size);
        let values = [width, height, size.shift_x, size.shift_y];
        self.fields = std::array::from_fn(|i| {
            let mut field = TextField::new(&values[i].to_string(), metrics);
            field.max_length = if i < 2 { 3 } else { 4 };
            if i < 2 { field.filter = Some(TextFieldFilter::DigitsOnly); }
            field.set_validator(Some(Rc::new(move |text| Self::parse_value(i, text).is_some())));
            // Elem.newField observes every valid change within a native text event.
            let accepted = Rc::clone(&self.values);
            field.set_change_listener(Some(Rc::new(move |_, text| {
                if let Some(value) = Self::parse_value(i, text) {
                    let mut size = accepted.get();
                    match i {
                        0 => size.width = value,
                        1 => size.height = value,
                        2 => size.shift_x = value,
                        3 => size.shift_y = value,
                        _ => unreachable!(),
                    }
                    accepted.set(size);
                }
                true
            })));
            field
        });
        self.title_height = metrics.line_height(FontKind::Default, 1.0);
        self.focused = None;
        self.ime = EditorFieldIme::default();
        self.move_pointer(pointer, metrics);
        self.frame.pressed = None;
        self.shown = true;
    }

    pub fn hide(&mut self) {
        self.focus(None);
        self.shown = false;
        self.frame.pressed = None;
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }

    pub fn layout(&mut self, bundle: &Bundle, metrics: &impl TextMetrics, assets: &impl MenuAssetSource) {
        self.window_padding = assets.drawable_padding("window-empty");
        self.label_width = Self::LABELS.into_iter()
            .map(|key| metrics.width(bundle.resolve(key), FontKind::Default, self.frame.scale))
            .fold(0.0, f32::max);
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.focused.map(|index| self.fields[index].instance_id())
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        for field in &mut self.fields { field.cancel_native_repeat(id); }
    }

    fn focus(&mut self, next: Option<usize>) {
        if let Some(old) = self.focused { self.fields[old].set_focused(false); }
        self.focused = next;
        if let Some(next) = next { self.fields[next].set_focused(true); }
    }

    fn field_bounds(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        let [left, right, top, bottom] = self.window_padding;
        let center_x = (self.frame.width + (left - right) * s) / 2.0;
        let center_y = (self.frame.height + (bottom + 62.0 - top - self.title_height - 11.0) * s) / 2.0;
        let width = self.fields[index].pref_width();
        Bounds::new(center_x + (self.label_width + 8.0 * s - width) / 2.0,
            center_y + (1.0 - index as f32) * 68.0 * s, width, 60.0 * s)
    }

    fn button(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        let [left, right, _, bottom] = self.window_padding;
        let center = (self.frame.width + (left - right) * s) / 2.0;
        Bounds::new(center + (index as f32 * 206.0 - 203.0) * s,
            (bottom + 6.0) * s, 200.0 * s, 50.0 * s)
    }

    fn button_at_pointer(&self) -> Option<usize> {
        (0..2).find(|&index| self.button(index).contains(self.frame.pointer[0], self.frame.pointer[1]))
    }

    fn move_pointer(&mut self, [x, y]: [f32; 2], metrics: &impl TextMetrics) {
        self.frame.pointer = [x, y];
        for field in &mut self.fields {
            field.input(&UiInput::PointerMoved { x, y }, metrics);
        }
    }

    pub fn input(&mut self, event: UiInput, metrics: &impl TextMetrics) -> Vec<MapResizeCommand> {
        let mut commands = Vec::new();
        for index in 0..4 {
            let bounds = self.field_bounds(index);
            self.fields[index].set_bounds(bounds, metrics);
        }
        if let UiInput::PointerMoved { x, y } = &event {
            self.move_pointer([*x, *y], metrics);
            return commands;
        }
        if matches!(event, UiInput::PointerDown) {
            let [x, y] = self.frame.pointer;
            let next = (0..4).find(|&index| self.field_bounds(index).contains(x, y));
            if next != self.focused {
                if let Some(old) = self.focused {
                    self.ime.cancel(&mut self.fields[old], metrics);
                }
                self.focus(next);
            }
            self.frame.pressed = self.button_at_pointer();
        }
        if let Some(index) = self.focused {
            let response = self.ime.input(&mut self.fields[index], &event, metrics);
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {},
                    TextFieldCommand::TraverseFocus { backwards } => {
                        let targets = [0, 1, 2, 3].map(|id| {
                            let field = &self.fields[id];
                            TextFieldFocusTarget {
                                id,
                                position: [field.bounds.x, field.bounds.y],
                                visible: self.shown,
                                disabled: field.disabled,
                                focus_traversal: field.focus_traversal,
                            }
                        });
                        if let Some(next) = next_focus(index, targets[index].position, &targets, backwards) {
                            self.focus(Some(next));
                        } else {
                            commands.push(MapResizeCommand::Text(TextFieldCommand::OnscreenKeyboard(false)));
                        }
                    }
                    command => commands.push(MapResizeCommand::Text(command)),
                }
            }
        }
        match event {
            UiInput::KeyEscape => self.hide(),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if pressed.is_some() && pressed == self.button_at_pointer() {
                    if pressed == Some(1) { commands.push(MapResizeCommand::Resize(self.values.get())); }
                    self.hide();
                }
            }
            _ => {},
        }
        commands
    }

    pub fn draw(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles,
        metrics: &impl TextMetrics, assets: &impl MenuAssetSource) {
        if !self.shown { return; }
        let s = self.frame.scale;
        self.layout(bundle, metrics, assets);
        self.frame.background(list, bundle, styles, "@editor.resizemap");
        for (index, key) in Self::LABELS.into_iter().enumerate() {
            let bounds = self.field_bounds(index);
            list.color = WHITE;
            let label_x = bounds.x - 8.0 * s - self.label_width / 2.0;
            let label_y = bounds.y + bounds.height / 2.0 + if index == 0 { 4.0 * s } else { 0.0 };
            list.text(bundle.resolve(key), [label_x, label_y], s, 0.0, align::CENTER, FontKind::Default);
            let field = &mut self.fields[index];
            field.scale = s;
            field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
            field.set_bounds(bounds, metrics);
            field.prepare(metrics);
            field.draw(list, metrics, 1.0);
        }
        // The original OK button is not disabled by invalid text: invalid fields
        // leave their last accepted integer value unchanged.
        for (index, key) in ["@cancel", "@ok"].into_iter().enumerate() {
            self.frame.button(list, bundle, styles, index, self.button(index), key, true);
        }
        list.reset();
    }
}
