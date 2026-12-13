// Source: core/src/mindustry/ui/fragments/ChatFragment.java
use crate::{
    arc::scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
    graphics::draw::{DrawList, FontKind, align},
    input::{Binding, BindingValue, InputState, Key, KeyBindings},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        menu_builder::MenuAssetSource,
        fonts::{ContentIcons, icon_code},
        format::format_icons,
    },
};

use std::time::{Duration, Instant};

pub const MESSAGES_SHOWN: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub enum ChatCommand {
    SendMessage(String),
    PingLocation { x: f32, y: f32, text: String },
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatMode {
    #[default]
    Normal,
    Team,
    Admin,
}
impl ChatMode {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Normal => "",
            Self::Team => "/t",
            Self::Admin => "/a",
        }
    }
    pub fn normalized_prefix(self) -> &'static str {
        match self {
            Self::Normal => "",
            Self::Team => "/t ",
            Self::Admin => "/a ",
        }
    }
}

pub struct ChatFragment {
    pub shown: bool,
    pub network_active: bool,
    pub hud_shown: bool,
    pub mobile: bool,
    pub admin: bool,
    pub opacity: f32,
    /// UTF-8 view for existing chat consumers; editing state lives in the field.
    pub input_text: String,
    field: TextField,
    replace_field_text: bool,
    text_commands: Vec<TextFieldCommand>,
    pub mode: ChatMode,
    pub error: Option<String>,
    messages: Vec<String>,
    history: Vec<String>,
    history_pos: usize,
    last_frame_had_focus: bool,
    scroll_pos: usize,
    wheel_remainder: f32,
    fade_time: f32,
    send_at: Option<Instant>,
    field_pressed: bool,
    prompt: [f32; 2],
    viewport: [f32; 2],
    world_size: [i32; 2],
    scale: f32,
    icons: ContentIcons,
}
impl Default for ChatFragment {
    fn default() -> Self {
        Self {
            shown: false,
            network_active: false,
            hud_shown: true,
            mobile: false,
            admin: false,
            opacity: 1.0,
            input_text: String::new(),
            field: TextField::default(),
            replace_field_text: true,
            text_commands: Vec::new(),
            mode: ChatMode::Normal,
            error: None,
            messages: Vec::new(),
            history: vec![String::new()],
            history_pos: 0,
            last_frame_had_focus: false,
            scroll_pos: 0,
            wheel_remainder: 0.0,
            fade_time: 0.0,
            send_at: None,
            field_pressed: false,
            prompt: [0.0; 2],
            viewport: [0.0; 2],
            world_size: [0; 2],
            scale: 1.0,
            icons: ContentIcons::default(),
        }
    }
}
impl ChatFragment {
    pub fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.shown && self.network_active && self.hud_shown && self.field.focused())
            .then(|| self.field.instance_id())
    }
    // The chat TextField is above the full minimap. Only a drag that began
    // inside the field keeps touch focus after leaving it.
    pub fn captures_pointer(&self, event: &UiInput, [x, y]: [f32; 2]) -> bool {
        match event {
            UiInput::PointerDown => self.field.bounds.contains(x, y),
            UiInput::PointerMoved { .. } | UiInput::PointerUp => self.field_pressed,
            _ => false,
        }
    }
    pub fn clear_focus(&mut self, metrics: &impl TextMetrics) {
        if self.field.focused() {
            self.field.input(&UiInput::TextField(TextFieldInput::NativeFocusLost), metrics);
            self.field.set_focused(false);
        }
    }
    pub fn clear_focus_if_outside(&mut self, point: [f32; 2], metrics: &impl TextMetrics) {
        if !self.field.bounds.contains(point[0], point[1]) {
            self.clear_focus(metrics);
        }
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.field.cancel_native_repeat(field_id);
    }
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
        self.field.style.background = None;
        self.field.style.font_color = WHITE;
    }
    fn margin_bottom(&self) -> f32 {
        if self.mobile { 105.0 * self.scale } else { 4.0 * self.scale * self.scale }
    }
    pub fn prepare(&mut self, metrics: &impl TextMetrics) {
        self.field.scale = self.scale;
        self.field.mobile = self.mobile;
        self.field.max_length = 150;
        self.field.focus_traversal = false;
        self.apply_field_text(metrics);
        let s = self.scale;
        // Table.margin and Cell.pad each apply Scl to the already scaled offsets.
        let pad = 4.0 * s * s;
        let bottom = self.margin_bottom();
        let field_height = 28.0 * s;
        let prompt_height = metrics.line_height(FontKind::Default, s);
        let row_height = (field_height + pad).max(prompt_height + 6.0 * s);
        let left = 3.0 * pad + metrics.width(">", FontKind::Default, s);
        let right = self.viewport[0] - pad - if self.mobile { 240.0 * s } else { 0.0 };
        let top = bottom + (row_height + field_height + pad) / 2.0;
        let prompt_top = bottom + (row_height + prompt_height + 6.0 * s) / 2.0;
        let round_top = |y: f32| self.viewport[1] - (self.viewport[1] - y).round();
        self.prompt = [(2.0 * pad).round(), round_top(prompt_top) - prompt_height.round() / 2.0];
        self.field.set_bounds(Bounds::new(
            left.round(), round_top(top) - field_height.round(), (right - left).round(), field_height.round(),
        ), metrics);
    }
    fn reset_field_text(&mut self) {
        // SdlInput invalidates a candidate after an external text change.
        self.field.composition = None;
        self.replace_field_text = true;
    }
    fn apply_field_text(&mut self, metrics: &impl TextMetrics) {
        if self.replace_field_text {
            self.field.set_text(&self.input_text, metrics);
            self.field.set_cursor_position(self.field.text_utf16().len());
            // A prefix plus a history entry can exceed the field's UTF-16 limit.
            self.input_text = String::from_utf16_lossy(self.field.text_utf16());
            self.replace_field_text = false;
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
    }
    pub fn set_icons(&mut self, icons: &ContentIcons) {
        self.icons = icons.clone();
    }
    pub fn set_world_size(&mut self, width: i32, height: i32) {
        self.world_size = [width, height];
    }
    pub fn sync(&mut self, network_active: bool, hud_shown: bool, admin: bool) {
        self.network_active = network_active;
        self.hud_shown = hud_shown;
        self.admin = admin;
        if !network_active && !self.messages.is_empty() {
            self.clear_messages();
            if self.shown {
                self.hide();
            }
        }
    }
    pub fn messages(&self) -> &[String] {
        &self.messages
    }
    pub fn clear_messages(&mut self) {
        self.messages.clear();
        self.history.clear();
        self.history.push(String::new());
        self.history_pos = 0;
    }
    /// Call for a received server chat RPC, never as an optimistic send receipt.
    pub fn add_message(&mut self, message: String) {
        self.messages.insert(0, message);
        self.fade_time = (self.fade_time + 1.0).min(MESSAGES_SHOWN as f32) + 1.0;
        if self.scroll_pos > 0 {
            self.scroll_pos += 1;
        }
    }
    pub fn show(&mut self) {
        if !self.network_active {
            return;
        }
        self.shown = true;
        self.field.set_focused(true);
        self.error = None;
    }
    pub fn toggle(&mut self) {
        if !self.shown {
            self.show();
        } else if self.send_at.is_none() {
            // Arc Time.runTask(2f) measures from the tap and truncates to milliseconds.
            let delay = Duration::from_millis((2.0_f32 / 60.0 * 1000.0) as u64);
            self.send_at = Some(Instant::now() + delay);
        }
    }
    fn release_input(&mut self) {
        self.shown = false;
        self.field.set_focused(false);
        self.field_pressed = false;
        self.wheel_remainder = 0.0;
        self.send_at = None;
    }
    pub fn hide(&mut self) {
        self.release_input();
        self.clear_input();
    }
    pub fn clear_input(&mut self) {
        self.history_pos = 0;
        self.history[0].clear();
        self.input_text = self.mode.normalized_prefix().into();
        self.reset_field_text();
    }
    pub fn next_mode(&mut self) {
        let previous = self.mode;
        self.mode = match self.mode {
            ChatMode::Normal => ChatMode::Team,
            ChatMode::Team if self.admin => ChatMode::Admin,
            _ => ChatMode::Normal,
        };
        self.input_text = match self.input_text.strip_prefix(previous.normalized_prefix()) {
            Some(rest) => format!("{}{rest}", self.mode.normalized_prefix()),
            None => self.mode.normalized_prefix().into(),
        };
        self.reset_field_text();
    }
    pub fn history_previous(&mut self) {
        if self.history_pos + 1 < self.history.len() {
            if self.history_pos == 0 {
                self.history[0] = self.input_text.clone();
            }
            self.history_pos += 1;
            self.input_text = format!(
                "{}{}",
                self.mode.normalized_prefix(),
                self.history[self.history_pos]
            );
            self.reset_field_text();
        }
    }
    pub fn history_next(&mut self) {
        if self.history_pos > 0 {
            self.history_pos -= 1;
            self.input_text = format!(
                "{}{}",
                self.mode.normalized_prefix(),
                self.history[self.history_pos]
            );
            self.reset_field_text();
        }
    }
    fn handle_type(&mut self, character: u16, metrics: &impl TextMetrics) {
        if character != b':' as u16 {
            return;
        }
        let cursor = self.field.cursor_position();
        // Match String.lastIndexOf(':', cursor - 2), using Java UTF-16 offsets.
        if cursor < 2 {
            return;
        }
        let text = self.field.text_utf16();
        if let Some(start) = text[..cursor - 1].iter().rposition(|&c| c == b':' as u16) {
            let name = String::from_utf16_lossy(&text[start + 1..cursor - 1]);
            let icon = self.icons.unicode_str(&name).chars().next().or_else(|| icon_code(&name));
            if let Some(icon) = icon {
                let mut replacement = text[..start].to_vec();
                let mut code = [0; 2];
                let icon = icon.encode_utf16(&mut code);
                replacement.extend_from_slice(icon);
                replacement.extend_from_slice(&text[cursor..]);
                let cursor = start + icon.len();
                self.field.set_text_utf16(&replacement, metrics);
                self.field.set_cursor_position(cursor);
            }
        }
    }
    fn edit_field(&mut self, event: &UiInput, metrics: &impl TextMetrics) {
        let response = self.field.input(event, metrics);
        match event {
            UiInput::PointerDown => {
                self.field_pressed = response.handled;
                if !response.handled {
                    self.field.set_focused(false);
                }
            }
            UiInput::PointerUp => {
                self.field_pressed = false;
            }
            UiInput::TextField(TextFieldInput::NativeFocusLost) => {
                self.field_pressed = false;
                self.field.set_focused(false);
            }
            _ => {}
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(character) => self.handle_type(character, metrics),
                TextFieldCommand::TraverseFocus { .. } => self.next_mode(),
                command => self.text_commands.push(command),
            }
        }
        self.input_text = String::from_utf16_lossy(self.field.text_utf16());
    }
    fn ping(&self, message: &str) -> Option<ChatCommand> {
        let (x, rest) = message.split_once(',')?;
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        let (y, text) = rest.split_once(' ')?;
        let x = crate::arc::util::strings::parse_int(x, -1);
        let y = crate::arc::util::strings::parse_int(y, -1);
        if x < 0 || y < 0 || x >= self.world_size[0] || y >= self.world_size[1] {
            return None;
        }
        Some(ChatCommand::PingLocation {
            x: (x * 8) as f32,
            y: (y * 8) as f32,
            text: text.trim_matches(|c: char| c <= ' ').into(),
        })
    }
    pub fn send_message(&mut self) -> Vec<ChatCommand> {
        let message = self.input_text.trim_matches(|c: char| c <= ' ').to_owned();
        self.clear_input();
        if message.is_empty() || message == self.mode.prefix() {
            return Vec::new();
        }
        if self.history.get(1) != Some(&message) {
            self.history.insert(1, message.clone());
        }
        let message = format_icons(&message, &self.icons);
        let mut commands = Vec::new();
        if let Some(ping) = self.ping(&message) {
            commands.push(ping);
        }
        commands.push(ChatCommand::SendMessage(message));
        commands
    }
    pub fn send_failed(&mut self, error: String) {
        self.error = Some(error);
    }
    fn scroll_delta(&mut self, input: &InputState, bindings: &KeyBindings) -> f32 {
        let delta = input.axis(bindings, Binding::ChatScroll);
        if self.mobile || bindings.get(Binding::ChatScroll) != BindingValue::Key(Key::Scroll) {
            return delta;
        }
        // SdlInput receives integer wheel lines. Quantize the winit delta before
        // adding it to the position so partial downward steps don't round up.
        if delta * self.wheel_remainder < 0.0 {
            self.wheel_remainder = 0.0;
        }
        let lines = self.wheel_remainder + delta;
        self.wheel_remainder = lines.fract();
        lines.trunc()
    }
    /// ChatFragment.update polls each binding once, separately from TextField events.
    pub fn update_bindings(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        other_focus: bool,
        minimap_shown: bool,
        console_shown: bool,
        metrics: &impl TextMetrics,
    ) {
        if !self.network_active || !self.hud_shown {
            return;
        }
        // Control.update leaves the first Menu tap to the full minimap.
        if self.shown && !other_focus && !minimap_shown && input.tap(bindings, Binding::Menu) {
            self.hide();
        }
        if input.tap(bindings, Binding::Chat)
            && !other_focus && !self.last_frame_had_focus && !console_shown
        {
            self.toggle();
            if self.send_at.is_none() {
                // The mouse may already be over the field when chat opens.
                let [x, y] = input.pointer;
                self.field.input(&UiInput::PointerMoved { x, y }, metrics);
            }
        }
        self.last_frame_had_focus = other_focus;
        if self.shown {
            if input.tap(bindings, Binding::ChatHistoryPrev) {
                self.history_previous();
            }
            if input.tap(bindings, Binding::ChatHistoryNext) {
                self.history_next();
            }
            if input.tap(bindings, Binding::ChatMode) {
                // updateChat applies the field limit before nextMode reads the
                // text, including when both bindings were tapped in one frame.
                self.apply_field_text(metrics);
                self.next_mode();
            }
            self.scroll_pos = (self.scroll_pos as f32 + self.scroll_delta(input, bindings))
                .clamp(0.0, self.messages.len().saturating_sub(MESSAGES_SHOWN) as f32) as usize;
            if self.replace_field_text {
                self.prepare(metrics);
            }
        }
    }
    pub fn update(&mut self) -> Vec<ChatCommand> {
        if self.send_at.is_some_and(|deadline| Instant::now() >= deadline) {
            self.release_input();
            self.scroll_pos = 0;
            return self.send_message();
        }
        Vec::new()
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle, metrics: &impl TextMetrics) -> Vec<ChatCommand> {
        self.prepare(metrics);
        match event {
            // The scene's Enter/Tab events can repeat independently of Binding taps.
            UiInput::KeyEnter | UiInput::KeyShiftEnter | UiInput::KeyTab
            | UiInput::TextField(TextFieldInput::KeyDown {
                key: TextFieldKey::Enter | TextFieldKey::Tab, ..
            }) => {}
            UiInput::Text(text) if self.shown => {
                // typed listeners run after each inserted character, not after
                // a batch: closing :icon: must not consume following text.
                for character in text.chars() {
                    self.edit_field(&UiInput::Text(character.to_string()), metrics);
                }
            }
            UiInput::TextField(TextFieldInput::ImeCommit(text)) if self.shown => {
                for character in text.chars() {
                    self.edit_field(&UiInput::Text(character.to_string()), metrics);
                }
                self.edit_field(&UiInput::TextField(TextFieldInput::ImeCancel), metrics);
            }
            event if self.shown => self.edit_field(&event, metrics),
            _ => {}
        }
        self.prepare(metrics);
        Vec::new()
    }
    /// GlyphLayout heights must come from the same fonts that render DrawList.
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        _bundle: &Bundle,
        _styles: &Styles,
        metrics: &impl TextMetrics,
        delta_ticks: f32,
    ) {
        if !self.network_active || !self.hud_shown {
            return;
        }
        self.prepare(metrics);
        let s = self.scale;
        let width = (self.viewport[0] / 1.5).min(700.0 * s);
        if self.shown {
            list.color = rgba(0x000000ff);
            list.color.a = 0.5;
            list.rect(
                4.0 * s,
                self.field.bounds.y,
                self.field.bounds.width + 15.0,
                self.field.bounds.height - 1.0,
            );
            list.color = WHITE;
            list.text(
                ">",
                self.prompt,
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            self.field.draw(list, metrics, 1.0);
        }
        let mut y = 4.0 * s + 50.0 * s + self.margin_bottom();
        // Chat uses GlyphLayout.height directly. wrapped_height includes the
        // extra descent on both sides that Arc Label.getPrefHeight adds.
        let descent = metrics.text_field_layout(&[], FontKind::Default, s).descent;
        for (position, message) in self
            .messages
            .iter()
            .enumerate()
            .skip(self.scroll_pos)
            .take(MESSAGES_SHOWN)
        {
            if !self.shown && position as f32 >= self.fade_time {
                break;
            }
            let height = metrics.wrapped_height(message, FontKind::Default, s, width) + 2.0 * descent;
            y += height + 10.0 * s;
            if position == self.scroll_pos {
                y -= 10.0 * s + 1.0;
            }
            let fade = if !self.shown && self.fade_time - (position as f32) < 1.0 {
                self.fade_time - position as f32
            } else {
                1.0
            };
            list.color = rgba(0x000000ff);
            list.color.a = 0.5 * fade * self.opacity;
            list.rect(
                4.0 * s,
                y - height - 2.0,
                width + 4.0 * s,
                height + 10.0 * s,
            );
            list.color = WHITE;
            list.color.a = fade * self.opacity;
            list.text_wrapped(
                message,
                [6.0 * s, y + 4.0 * s],
                width,
                s,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        }
        if let Some(error) = &self.error {
            list.color = rgba(0xff5555ff);
            list.text_wrapped(
                error,
                [6.0 * s, y + 40.0 * s],
                width,
                s,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        }
        list.reset();
        if self.fade_time > 0.0 && !self.shown {
            self.fade_time -= delta_ticks / 180.0;
        }
    }
}
