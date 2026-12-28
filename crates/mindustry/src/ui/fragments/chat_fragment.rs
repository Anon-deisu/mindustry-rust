// Source: core/src/mindustry/ui/fragments/ChatFragment.java
use crate::{
    graphics::draw::{DrawList, FontKind, align},
    input::{Binding, InputState, KeyBindings},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::append_text,
        element::{TextMetrics, WHITE, rgba},
        fonts::{ContentIcons, icon_code},
        format::format_icons,
    },
};

pub const MESSAGES_SHOWN: usize = 10;
#[derive(Clone, Debug, PartialEq)]
pub enum ChatCommand {
    ScheduleSend,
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
    pub input_text: String,
    pub mode: ChatMode,
    pub error: Option<String>,
    messages: Vec<String>,
    history: Vec<String>,
    history_pos: usize,
    scroll_pos: usize,
    last_frame_had_focus: bool,
    fade_time: f32,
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
            mode: ChatMode::Normal,
            error: None,
            messages: Vec::new(),
            history: vec![String::new()],
            history_pos: 0,
            scroll_pos: 0,
            last_frame_had_focus: false,
            fade_time: 0.0,
            viewport: [0.0; 2],
            world_size: [0; 2],
            scale: 1.0,
            icons: ContentIcons::default(),
        }
    }
}
impl ChatFragment {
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
        if !network_active {
            self.last_frame_had_focus = false;
            self.clear_messages();
            self.hide();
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
        self.scroll_pos = 0;
        self.fade_time = 0.0;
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
        self.error = None;
    }
    pub fn toggle(&mut self) -> Option<ChatCommand> {
        if self.shown {
            Some(ChatCommand::ScheduleSend)
        } else {
            self.show();
            None
        }
    }
    pub fn finish_send(&mut self) -> Vec<ChatCommand> {
        self.shown = false;
        self.scroll_pos = 0;
        self.send_message()
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.clear_input();
    }
    pub fn clear_input(&mut self) {
        self.history_pos = 0;
        self.history[0].clear();
        self.input_text = self.mode.normalized_prefix().into();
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
        }
    }
    fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            append_text(&mut self.input_text, &ch.to_string(), 150);
            if ch == ':' && self.input_text.ends_with(':') {
                let end = self.input_text.len() - 1;
                if let Some(start) = self.input_text[..end].rfind(':') {
                    let name = &self.input_text[start + 1..end];
                    let icon = self.icons.unicode(name).or_else(|| icon_code(name));
                    if let Some(icon) = icon {
                        self.input_text.replace_range(start.., &icon.to_string());
                    }
                }
            }
        }
    }
    fn ping(&self, message: &str) -> Option<ChatCommand> {
        let (x, rest) = message.split_once(',')?;
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        let (y, text) = rest.split_once(' ')?;
        let x = x.parse::<i32>().ok()?;
        let y = y.parse::<i32>().ok()?;
        if x < 0 || y < 0 || x >= self.world_size[0] || y >= self.world_size[1] {
            return None;
        }
        Some(ChatCommand::PingLocation {
            x: (x * 8) as f32,
            y: (y * 8) as f32,
            text: text.trim().into(),
        })
    }
    pub fn send_message(&mut self) -> Vec<ChatCommand> {
        let message = self.input_text.trim().to_owned();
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
    pub fn update(&mut self, delta_ticks: f32) {
        if self.fade_time > 0.0 && !self.shown {
            self.fade_time -= delta_ticks / 180.0;
        }
    }
    /// ChatFragment.update reads key taps and the held scroll axis once per frame.
    pub fn update_bindings(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        has_other_focus: bool,
        console_shown: bool,
    ) -> Option<ChatCommand> {
        let had_focus = self.last_frame_had_focus;
        self.last_frame_had_focus = has_other_focus;
        if !self.network_active || has_other_focus || console_shown {
            return None;
        }

        let command = if !had_focus && input.tap(bindings, Binding::Chat) {
            self.toggle()
        } else {
            None
        };
        if self.shown {
            if input.tap(bindings, Binding::ChatHistoryPrev) {
                self.history_previous();
            }
            if input.tap(bindings, Binding::ChatHistoryNext) {
                self.history_next();
            }
            if input.tap(bindings, Binding::ChatMode) {
                self.next_mode();
            }
            let amount = input.axis(bindings, Binding::ChatScroll);
            self.scroll_pos = (self.scroll_pos as f32 + amount).clamp(
                0.0,
                self.messages.len().saturating_sub(MESSAGES_SHOWN) as f32,
            ) as usize;
        }
        command
    }
    pub fn input(&mut self, event: UiInput) {
        match event {
            UiInput::KeyEscape if self.shown => self.hide(),
            UiInput::Text(text) if self.shown => self.type_text(&text),
            UiInput::KeyBackspace if self.shown => {
                self.input_text.pop();
            }
            _ => {}
        }
    }
    /// GlyphLayout heights must come from the same fonts that render DrawList.
    pub fn draw(
        &self,
        list: &mut DrawList,
        _bundle: &Bundle,
        _styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        if !self.network_active || !self.hud_shown {
            return;
        }
        let s = self.scale;
        let bottom = if self.mobile { 105.0 * s } else { 4.0 * s };
        let width = (self.viewport[0] / 1.5).min(700.0 * s);
        if self.shown {
            list.color = rgba(0x00000080);
            list.rect(
                4.0 * s,
                bottom,
                self.viewport[0] - if self.mobile { 240.0 * s } else { 8.0 * s },
                27.0 * s,
            );
            list.color = WHITE;
            list.text(
                format!("> {}", self.input_text),
                [8.0 * s, bottom + 14.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        let mut y = 4.0 * s + 50.0 * s + bottom;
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
            let height = metrics.wrapped_height(message, FontKind::Default, s, width);
            y += height + 10.0 * s;
            if position == self.scroll_pos {
                y -= 11.0 * s;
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
                y - height - 2.0 * s,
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{BindingValue, Key};

    #[test]
    fn chat_bindings_use_taps_for_history_mode_and_send() {
        let mut chat = ChatFragment::default();
        chat.sync(true, true, true);
        let mut keys = KeyBindings::default();
        keys.set(Binding::Chat, BindingValue::Key(Key::F2));
        keys.set(Binding::ChatHistoryPrev, BindingValue::Key(Key::Left));
        keys.set(Binding::ChatHistoryNext, BindingValue::Key(Key::Right));
        keys.set(Binding::ChatMode, BindingValue::Key(Key::F3));
        let mut input = InputState::default();
        let mut tap = |chat: &mut ChatFragment, key| {
            input.key_down(key);
            input.key_up(key);
            let command = chat.update_bindings(&input, &keys, false, false);
            input.end_frame();
            command
        };
        assert_eq!(tap(&mut chat, Key::Enter), None);
        assert!(!chat.shown);
        assert_eq!(tap(&mut chat, Key::F2), None);
        assert!(chat.shown);
        chat.input(UiInput::Text("sent".into()));
        chat.input(UiInput::KeyEnter);
        assert_eq!(tap(&mut chat, Key::Enter), None);
        assert_eq!(tap(&mut chat, Key::F2), Some(ChatCommand::ScheduleSend));
        assert!(chat.shown);
        assert_eq!(
            chat.finish_send(),
            [ChatCommand::SendMessage("sent".into())]
        );

        tap(&mut chat, Key::F2);
        chat.input(UiInput::Text("draft".into()));
        chat.input(UiInput::KeyUp);
        tap(&mut chat, Key::Up);
        assert_eq!(chat.input_text, "draft");
        tap(&mut chat, Key::Left);
        chat.input(UiInput::KeyDown);
        tap(&mut chat, Key::Down);
        assert_eq!(chat.input_text, "sent");
        tap(&mut chat, Key::Right);
        chat.input(UiInput::KeyTab);
        tap(&mut chat, Key::Tab);
        assert_eq!(chat.input_text, "draft");
        tap(&mut chat, Key::F3);
        assert_eq!(chat.input_text, "/t draft");
        tap(&mut chat, Key::F3);
        assert_eq!(chat.input_text, "/a draft");
    }

    #[test]
    fn chat_scroll_uses_wheel_once_or_rebound_held_axis() {
        let mut chat = ChatFragment::default();
        chat.sync(true, true, false);
        chat.show();
        for index in 0..MESSAGES_SHOWN + 3 {
            chat.add_message(index.to_string());
        }
        let mut keys = KeyBindings::default();
        let mut input = InputState::default();
        input.scroll = 1.0;
        input.key_down(Key::Tab);
        chat.input(UiInput::Scroll { amount: 1.0 });
        chat.input(UiInput::KeyTab);
        chat.update_bindings(&input, &keys, false, false);
        assert_eq!((chat.scroll_pos, chat.mode), (1, ChatMode::Team));
        input.end_frame();
        keys.set(
            Binding::ChatScroll,
            BindingValue::Axis(Key::PageDown, Key::PageUp),
        );
        input.scroll = -1.0;
        input.key_down(Key::PageUp);
        chat.update_bindings(&input, &keys, false, false);
        assert_eq!((chat.scroll_pos, chat.mode), (2, ChatMode::Team));
        input.end_frame();
        chat.update_bindings(&input, &keys, false, false);
        assert_eq!(chat.scroll_pos, 3);
        input.key_down(Key::PageDown);
        input.key_up(Key::PageUp);
        chat.update_bindings(&input, &keys, false, false);
        assert_eq!(chat.scroll_pos, 2);
    }

    #[test]
    fn chat_toggle_respects_other_focus_console_and_network() {
        let mut chat = ChatFragment::default();
        let keys = KeyBindings::default();
        let mut input = InputState::default();
        let mut enter = |chat: &mut ChatFragment, focused, console| {
            input.key_down(Key::Enter);
            input.key_up(Key::Enter);
            let command = chat.update_bindings(&input, &keys, focused, console);
            input.end_frame();
            command
        };
        enter(&mut chat, false, false);
        assert!(!chat.shown);
        chat.sync(true, true, false);
        enter(&mut chat, false, true);
        assert!(!chat.shown);
        enter(&mut chat, true, false);
        assert!(!chat.shown);
        enter(&mut chat, false, false);
        assert!(!chat.shown);
        assert_eq!(enter(&mut chat, false, false), None);
        assert!(chat.shown);
        assert_eq!(
            enter(&mut chat, false, false),
            Some(ChatCommand::ScheduleSend)
        );
    }
}
