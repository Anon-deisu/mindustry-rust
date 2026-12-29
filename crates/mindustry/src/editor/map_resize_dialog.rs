// Source: core/src/mindustry/editor/MapResizeDialog.java
use crate::{
    arc::{
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
        util::strings,
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE},
        menu_builder::MenuAssetSource,
    },
};
use std::rc::Rc;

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
    pub mobile: bool,
    frame: DialogFrame,
    fields: [TextField; 4],
    values: MapResizeValues,
    focused: Option<usize>,
}

impl Default for MapResizeDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            frame: DialogFrame::default(),
            fields: std::array::from_fn(|_| TextField::default()),
            values: MapResizeValues {
                width: 0,
                height: 0,
                shift_x: 0,
                shift_y: 0,
            },
            focused: None,
        }
    }
}

impl MapResizeDialog {
    pub const MIN_SIZE: i32 = 50;
    pub const MAX_SIZE: i32 = 800;
    pub const INCREMENT: i32 = 50;

    pub fn show(&mut self, width: i32, height: i32, metrics: &impl TextMetrics) {
        self.values.width = width;
        self.values.height = height;
        // shiftX/Y belong to the dialog, unlike width/height they survive shown().
        let values = [width, height, self.values.shift_x, self.values.shift_y];
        self.fields = std::array::from_fn(|i| {
            let mut field = TextField::new(&values[i].to_string(), metrics);
            field.mobile = self.mobile;
            field.max_length = if i < 2 { 3 } else { 4 };
            if i < 2 {
                field.filter = Some(TextFieldFilter::DigitsOnly);
            }
            field.set_validator(Some(Rc::new(move |text| {
                let Ok(text) = String::from_utf16(text) else {
                    return false;
                };
                let value = strings::parse_int(&text, i32::MIN);
                if i < 2 {
                    (Self::MIN_SIZE..=Self::MAX_SIZE).contains(&value)
                } else {
                    value != i32::MIN
                }
            })));
            field
        });
        self.focused = None;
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

    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.focused.map(|index| self.fields[index].instance_id())
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        for field in &mut self.fields {
            field.cancel_native_repeat(id);
        }
    }

    fn focus(&mut self, next: Option<usize>) {
        if let Some(old) = self.focused {
            self.fields[old].set_focused(false);
        }
        self.focused = next;
        if let Some(next) = next {
            self.fields[next].set_focused(true);
        }
    }

    fn field_bounds(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width / 2.0 - 28.0 * s,
            self.frame.height / 2.0 + (76.0 - index as f32 * 68.0) * s,
            150.0 * s,
            60.0 * s,
        )
    }

    fn button(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width / 2.0 + (index as f32 - 1.0) * 200.0 * s,
            8.0 * s,
            200.0 * s,
            50.0 * s,
        )
    }

    fn button_at_pointer(&self) -> Option<usize> {
        (0..2).find(|&index| {
            self.button(index)
                .contains(self.frame.pointer[0], self.frame.pointer[1])
        })
    }

    pub fn input(&mut self, event: UiInput, metrics: &impl TextMetrics) -> Vec<MapResizeCommand> {
        let mut commands = Vec::new();
        for index in 0..4 {
            let bounds = self.field_bounds(index);
            self.fields[index].set_bounds(bounds, metrics);
        }
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
            for field in &mut self.fields {
                field.input(&event, metrics);
            }
        }
        if matches!(event, UiInput::PointerDown) {
            self.focus((0..4).find(|&index| {
                self.field_bounds(index)
                    .contains(self.frame.pointer[0], self.frame.pointer[1])
            }));
            self.frame.pressed = self.button_at_pointer();
        }
        if let Some(index) = self.focused {
            let response = self.fields[index].input(&event, metrics);
            if response.changed && self.fields[index].is_valid() {
                let value = strings::parse_int(&self.fields[index].text().unwrap(), i32::MIN);
                match index {
                    0 => self.values.width = value,
                    1 => self.values.height = value,
                    2 => self.values.shift_x = value,
                    3 => self.values.shift_y = value,
                    _ => unreachable!(),
                }
            }
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { backwards } => {
                        let next = (index + if backwards { 3 } else { 1 }) % 4;
                        self.focus(Some(next));
                        self.fields[next].select_all();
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
                    if pressed == Some(1) {
                        commands.push(MapResizeCommand::Resize(self.values));
                    }
                    self.hide();
                }
            }
            _ => {}
        }
        commands
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if !self.shown {
            return;
        }
        let s = self.frame.scale;
        self.frame
            .background(list, bundle, styles, "@editor.resizemap");
        for (index, key) in ["@width", "@height", "@editor.shiftx", "@editor.shifty"]
            .into_iter()
            .enumerate()
        {
            let bounds = self.field_bounds(index);
            list.color = WHITE;
            list.text(
                bundle.resolve(key),
                [bounds.x - 8.0 * s, bounds.y + bounds.height / 2.0],
                s,
                0.0,
                align::RIGHT,
                FontKind::Default,
            );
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
            self.frame
                .button(list, bundle, styles, index, self.button(index), key, true);
        }
        list.reset();
    }
}
