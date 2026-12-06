// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java
use crate::{
    arc::scene::ui::text_field::{TextField, TextFieldCommand, TextFieldStyle},
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        menu_builder::MenuAssetSource,
    },
};

pub const MESSAGES_SHOWN: usize = 30;

#[derive(Clone, Debug, PartialEq)]
pub enum ConsoleCommand {
    Opened,
    Run(String),
    TextField(TextFieldCommand),
}

#[derive(Default)]
pub struct ConsoleInput {
    pub handled: bool,
    pub commands: Vec<ConsoleCommand>,
}

pub struct ConsoleFragment {
    shown: bool,
    open: bool,
    field: TextField,
    messages: Vec<String>,
    history: Vec<Vec<u16>>,
    history_pos: usize,
    scroll_pos: usize,
    viewport: [f32; 2],
    scale: f32,
    margin_bottom: f32,
}

impl Default for ConsoleFragment {
    fn default() -> Self {
        let mut field = TextField::default();
        field.focus_traversal = false;
        Self {
            shown: false,
            open: false,
            field,
            messages: Vec::new(),
            history: vec![Vec::new()],
            history_pos: 0,
            scroll_pos: 0,
            viewport: [0.0; 2],
            scale: 1.0,
            margin_bottom: 0.0,
        }
    }
}

impl ConsoleFragment {
    pub fn shown(&self) -> bool {
        self.shown
    }
    pub fn open(&self) -> bool {
        self.shown && self.open
    }
    pub fn messages(&self) -> &[String] {
        &self.messages
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.open() && self.field.focused()).then(|| self.field.instance_id())
    }
    pub fn captures_pointer(&self, pointer: [f32; 2]) -> bool {
        self.open() && self.field.bounds.contains(pointer[0], pointer[1])
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.field.cancel_native_repeat(field_id);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
    }
    pub fn set_margin_bottom(&mut self, margin: f32) {
        self.margin_bottom = margin;
    }
    pub fn prepare(&mut self, metrics: &impl TextMetrics) {
        let s = self.scale;
        self.field.scale = s;
        self.field.set_bounds(
            Bounds::new(
                24.0 * s,
                8.0 * s + self.margin_bottom,
                self.viewport[0] - 28.0 * s,
                28.0 * s,
            ),
            metrics,
        );
    }
    pub fn add_message(&mut self, message: String) {
        self.messages.insert(0, message);
    }
    pub fn add_result(&mut self, result: &str) {
        self.add_message(result.replace('[', "[["));
    }
    pub fn clear_messages(&mut self) {
        self.messages.clear();
        self.history.clear();
        self.history.push(Vec::new());
        self.history_pos = 0;
        self.scroll_pos = 0;
    }
    pub fn clear_input(&mut self, metrics: &impl TextMetrics) {
        self.history_pos = 0;
        self.history[0].clear();
        self.field.clear_text(metrics);
    }
    pub fn close(&mut self) {
        self.shown = false;
        self.open = false;
        self.field.set_focused(false);
    }
    pub fn hide(&mut self, metrics: &impl TextMetrics) {
        self.open = false;
        self.field.set_focused(false);
        self.clear_input(metrics);
    }
    pub fn toggle_shown(
        &mut self,
        enabled: bool,
        metrics: &impl TextMetrics,
    ) -> Vec<ConsoleCommand> {
        if !enabled && !self.shown {
            return Vec::new();
        }
        self.shown = !self.shown;
        let mut commands = Vec::new();
        if self.shown && !self.open && enabled {
            commands = self.toggle(metrics);
        }
        self.field.set_focused(self.shown);
        self.clear_input(metrics);
        commands
    }
    pub fn toggle(&mut self, metrics: &impl TextMetrics) -> Vec<ConsoleCommand> {
        self.open = !self.open;
        self.field.set_focused(self.open);
        if self.open {
            vec![ConsoleCommand::Opened]
        } else {
            self.scroll_pos = 0;
            self.send_message(metrics)
        }
    }
    pub fn history_previous(&mut self, metrics: &impl TextMetrics) {
        if self.history_pos + 1 < self.history.len() {
            if self.history_pos == 0 {
                self.history[0] = self.field.text_utf16().to_vec();
            }
            self.history_pos += 1;
            self.update_history(metrics);
        }
    }
    pub fn history_next(&mut self, metrics: &impl TextMetrics) {
        if self.history_pos > 0 {
            self.history_pos -= 1;
            self.update_history(metrics);
        }
    }
    fn update_history(&mut self, metrics: &impl TextMetrics) {
        self.field
            .set_text_utf16(&self.history[self.history_pos], metrics);
        self.field
            .set_cursor_position(self.field.text_utf16().len());
    }
    pub fn scroll(&mut self, amount: f32) {
        self.scroll_pos =
            (self.scroll_pos as f32 + amount).clamp(0.0, self.messages.len() as f32) as usize;
    }
    pub fn send_message(&mut self, metrics: &impl TextMetrics) -> Vec<ConsoleCommand> {
        let message = self.field.text();
        self.clear_input(metrics);
        let message = match message {
            Ok(message) => message,
            Err(error) => {
                self.add_result(&error.to_string());
                return Vec::new();
            }
        };
        if message.replace(' ', "").is_empty() {
            return Vec::new();
        }
        if message == "clear" {
            self.clear_messages();
            return Vec::new();
        }
        let utf16: Vec<u16> = message.encode_utf16().collect();
        if self.history.get(1) != Some(&utf16) {
            self.history.insert(1, utf16);
        }
        self.add_message(format!("[lightgray]> {}", message.replace('[', "[[")));
        vec![ConsoleCommand::Run(message)]
    }
    pub fn input(&mut self, event: &UiInput, pointer: [f32; 2], metrics: &impl TextMetrics) -> ConsoleInput {
        if !self.shown {
            return ConsoleInput::default();
        }
        if self.open && matches!(event, UiInput::PointerDown)
            && !self.field.bounds.contains(pointer[0], pointer[1])
        {
            self.field.set_focused(false);
            return ConsoleInput::default();
        }
        let mut result = ConsoleInput::default();
        match event {
            UiInput::Scroll { amount } => {
                self.scroll(-*amount);
                result.handled = true;
            }
            UiInput::KeyEscape if self.open => {
                self.hide(metrics);
                result.handled = true;
            }
            _ if self.open => {
                self.prepare(metrics);
                let response = self.field.input(event, metrics);
                result.handled = response.handled;
                result
                    .commands
                    .extend(
                        response
                            .commands
                            .into_iter()
                            .filter_map(|command| match command {
                                TextFieldCommand::Typed(_)
                                | TextFieldCommand::TraverseFocus { .. } => None,
                                command => Some(ConsoleCommand::TextField(command)),
                            }),
                    );
            }
            _ => {}
        }
        result
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if !self.shown {
            return;
        }
        let s = self.scale;
        let text_width = self.viewport[0] - 8.0 * s;
        self.prepare(metrics);
        if self.open {
            list.color = rgba(0x000000b3);
            list.rect(
                4.0 * s,
                self.field.bounds.y,
                self.field.bounds.width + 15.0 * s,
                self.field.bounds.height - 1.0,
            );
            list.color = WHITE;
            list.text(
                ">",
                [8.0 * s, 18.0 * s + self.margin_bottom],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            self.field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
            self.field.style.background = None;
            self.field.style.focused_background = None;
            self.field.style.font_color = WHITE;
            self.field.draw(list, metrics, 1.0);
        }
        let mut y = 58.0 * s + self.margin_bottom;
        for (index, message) in self
            .messages
            .iter()
            .skip(self.scroll_pos)
            .take(MESSAGES_SHOWN)
            .enumerate()
        {
            let height = metrics.wrapped_height(message, FontKind::Default, s, text_width);
            y += height + 10.0 * s;
            if index == 0 {
                y -= 10.0 * s + 1.0;
            }
            list.color = rgba(0x000000b3);
            list.rect(
                4.0 * s,
                y - height - 2.0,
                text_width + 4.0 * s,
                height + 10.0 * s,
            );
            list.color = WHITE;
            list.text_wrapped(
                message,
                [6.0 * s, y + 4.0 * s],
                text_width,
                s,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
