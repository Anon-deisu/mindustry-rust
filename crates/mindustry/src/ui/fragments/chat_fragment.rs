// Source: core/src/mindustry/ui/fragments/ChatFragment.java
use std::string::FromUtf16Error;

use crate::{
    arc::{
        graphics::Color,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldStyle},
        settings::Settings,
        util::strings::parse_int,
    },
    graphics::draw::{DrawList, FontKind, align},
    input::{Binding, BindingValue, InputState, Key, KeyBindings},
    ui::{
        Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, alpha, rgba},
        fonts::{ContentIcons, iconc_code},
        format::format_icons,
        fragments::menu_fragment::MenuPlatform,
        menu_builder::MenuAssetSource,
    },
    world::TILE_SIZE,
};

pub const MESSAGES_SHOWN: usize = 10;
pub const MAX_TEXT_LENGTH: usize = 150;
#[derive(Clone, Debug, PartialEq)]
pub enum ChatCommand {
    OpenMobile,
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
    fn prefixed(self, suffix: &[u16]) -> Vec<u16> {
        self.normalized_prefix()
            .encode_utf16()
            .chain(suffix.iter().copied())
            .collect()
    }
}

pub struct ChatFragment {
    pub shown: bool,
    pub network_active: bool,
    pub hud_shown: bool,
    pub mobile: bool,
    pub admin: bool,
    field: TextField,
    pub mode: ChatMode,
    pub error: Option<String>,
    messages: Vec<String>,
    history: Vec<Vec<u16>>,
    history_pos: usize,
    scroll_pos: usize,
    last_frame_had_focus: bool,
    fade_time: f32,
    viewport: [f32; 2],
    world_size: [i32; 2],
    scale: f32,
}
impl Default for ChatFragment {
    fn default() -> Self {
        let mut field = TextField::default();
        field.max_length = MAX_TEXT_LENGTH;
        Self {
            shown: false,
            network_active: false,
            hud_shown: true,
            mobile: false,
            admin: false,
            field,
            mode: ChatMode::Normal,
            error: None,
            messages: Vec::new(),
            history: vec![Vec::new()],
            history_pos: 0,
            scroll_pos: 0,
            last_frame_had_focus: false,
            fade_time: 0.0,
            viewport: [0.0; 2],
            world_size: [0; 2],
            scale: 1.0,
        }
    }
}
impl ChatFragment {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
        self.field.scale = scale;
    }
    pub fn prepare(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field.style =
            TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
        self.field.style.background = None;
        self.field.style.font_color = WHITE;
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.field.focused().then(|| self.field.instance_id())
    }
    pub fn field_contains(&self, [x, y]: [f32; 2]) -> bool {
        self.shown && self.hud_shown && self.network_active && self.field.bounds.contains(x, y)
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.field.cancel_native_repeat(id);
    }
    pub fn set_world_size(&mut self, width: i32, height: i32) {
        self.world_size = [width, height];
    }
    pub fn sync(
        &mut self,
        network_active: bool,
        hud_shown: bool,
        admin: bool,
        metrics: &impl TextMetrics,
    ) {
        self.network_active = network_active;
        self.hud_shown = hud_shown;
        self.admin = admin;
        if !network_active && !self.messages.is_empty() {
            self.clear_messages();
            if self.shown {
                self.hide(metrics);
            }
        }
    }
    pub fn messages(&self) -> &[String] {
        &self.messages
    }
    pub fn clear_messages(&mut self) {
        self.messages.clear();
        self.history.clear();
        self.history.push(Vec::new());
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
        self.field.set_focused(!self.mobile);
        self.error = None;
    }
    pub fn toggle(&mut self) -> Option<ChatCommand> {
        if self.shown {
            Some(ChatCommand::ScheduleSend)
        } else {
            self.show();
            self.mobile.then_some(ChatCommand::OpenMobile)
        }
    }
    pub fn finish_send(
        &mut self,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
    ) -> Result<Vec<ChatCommand>, FromUtf16Error> {
        self.field.set_focused(false);
        self.shown = false;
        self.scroll_pos = 0;
        self.send_message(metrics, icons)
    }
    pub fn finish_mobile(
        &mut self,
        text: Option<String>,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
    ) -> Result<Vec<ChatCommand>, FromUtf16Error> {
        let commands = if let Some(text) = text {
            self.field.set_text(&text, metrics);
            self.send_message(metrics, icons)?
        } else {
            Vec::new()
        };
        self.hide(metrics);
        Ok(commands)
    }
    pub fn hide(&mut self, metrics: &impl TextMetrics) {
        self.field.text_input(&TextFieldInput::ImeCancel, metrics);
        self.field.set_focused(false);
        self.shown = false;
        self.clear_input(metrics);
    }
    fn clear_input(&mut self, metrics: &impl TextMetrics) {
        self.history_pos = 0;
        self.history[0].clear();
        self.update_chat(metrics);
    }
    fn set_input(&mut self, text: Vec<u16>, metrics: &impl TextMetrics) {
        self.field.set_text_utf16(&text, metrics);
        self.field.set_cursor_position(self.field.text_utf16().len());
    }
    fn update_chat(&mut self, metrics: &impl TextMetrics) {
        self.set_input(self.mode.prefixed(&self.history[self.history_pos]), metrics);
    }
    fn next_mode(&mut self, metrics: &impl TextMetrics) {
        let previous = self.mode;
        self.mode = match self.mode {
            ChatMode::Normal => ChatMode::Team,
            ChatMode::Team if self.admin => ChatMode::Admin,
            _ => ChatMode::Normal,
        };
        let prefix: Vec<_> = previous.normalized_prefix().encode_utf16().collect();
        let rest = self.field.text_utf16().strip_prefix(prefix.as_slice());
        self.set_input(self.mode.prefixed(rest.unwrap_or_default()), metrics);
    }
    fn history_previous(&mut self, metrics: &impl TextMetrics) {
        if self.history_pos + 1 < self.history.len() {
            if self.history_pos == 0 {
                self.history[0] = self.field.text_utf16().to_vec();
            }
            self.history_pos += 1;
            self.update_chat(metrics);
        }
    }
    fn history_next(&mut self, metrics: &impl TextMetrics) {
        if self.history_pos > 0 {
            self.history_pos -= 1;
            self.update_chat(metrics);
        }
    }
    fn handle_colon(&mut self, metrics: &impl TextMetrics, icons: &ContentIcons) {
        let cursor = self.field.cursor_position();
        let text = self.field.text_utf16();
        let Some(prefix) = text[..cursor].strip_suffix(&[b':' as u16]) else {
            return;
        };
        let Some(index) = prefix.iter().rposition(|&c| c == b':' as u16) else {
            return;
        };
        let Ok(name) = String::from_utf16(&prefix[index + 1..]) else {
            return;
        };
        let content = icons.unicode_str(&name);
        let mut replacement = text[..index].to_vec();
        if !content.is_empty() {
            replacement.extend(content.encode_utf16());
        } else if let Some(icon) = iconc_code(&name) {
            replacement.push(icon as u16);
        } else {
            return;
        }
        let end = replacement.len();
        replacement.extend_from_slice(&text[cursor..]);
        self.field.set_text_utf16(&replacement, metrics);
        self.field.set_cursor_position(end);
    }
    fn ping(&self, message: &str) -> Option<ChatCommand> {
        let (x, rest) = message.split_once(',')?;
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        let (y, text) = rest.split_once(' ')?;
        let x = parse_int(x, -1);
        let y = parse_int(y, -1);
        if x < 0 || y < 0 || x >= self.world_size[0] || y >= self.world_size[1] {
            return None;
        }
        Some(ChatCommand::PingLocation {
            x: x as f32 * TILE_SIZE,
            y: y as f32 * TILE_SIZE,
            text: text.trim_matches(|c| c <= ' ').into(),
        })
    }
    fn send_message(
        &mut self,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
    ) -> Result<Vec<ChatCommand>, FromUtf16Error> {
        let text = self.field.text()?;
        let message = text.trim_matches(|c| c <= ' ');
        self.clear_input(metrics);
        if message.is_empty() || message == self.mode.prefix() {
            return Ok(Vec::new());
        }
        let message_utf16: Vec<_> = message.encode_utf16().collect();
        if self.history.get(1) != Some(&message_utf16) {
            self.history.insert(1, message_utf16);
        }
        let message = format_icons(message, icons);
        let mut commands = Vec::new();
        if let Some(ping) = self.ping(&message) {
            commands.push(ping);
        }
        commands.push(ChatCommand::SendMessage(message));
        Ok(commands)
    }
    pub fn send_failed(&mut self, error: String) {
        self.error = Some(error);
    }
    pub fn update(&mut self, delta_ticks: f32) {
        if self.network_active && self.hud_shown && self.fade_time > 0.0 && !self.shown {
            self.fade_time -= delta_ticks / 180.0;
        }
    }
    pub fn action_key(&self, key: Key, bindings: &KeyBindings) -> bool {
        self.field.focused()
            && self.field.composition.is_none()
            && [
                Binding::Chat,
                Binding::ChatHistoryPrev,
                Binding::ChatHistoryNext,
                Binding::ChatMode,
            ]
            .into_iter()
            .any(|binding| bindings.get(binding) == BindingValue::Key(key))
    }
    /// ChatFragment.update reads key taps and the held scroll axis once per frame.
    pub fn update_bindings(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        has_other_focus: bool,
        console_shown: bool,
        metrics: &impl TextMetrics,
    ) -> Option<ChatCommand> {
        let had_focus = self.last_frame_had_focus;
        self.last_frame_had_focus = has_other_focus;
        if !self.network_active
            || has_other_focus
            || console_shown
            || self.field.composition.is_some()
        {
            return None;
        }

        let command = if !had_focus && input.tap(bindings, Binding::Chat) {
            self.toggle()
        } else {
            None
        };
        if self.shown {
            if input.tap(bindings, Binding::ChatHistoryPrev) {
                self.history_previous(metrics);
            }
            if input.tap(bindings, Binding::ChatHistoryNext) {
                self.history_next(metrics);
            }
            if input.tap(bindings, Binding::ChatMode) {
                self.next_mode(metrics);
            }
            let amount = input.axis(bindings, Binding::ChatScroll);
            self.scroll_pos = (self.scroll_pos as f32 + amount).clamp(
                0.0,
                self.messages.len().saturating_sub(MESSAGES_SHOWN) as f32,
            ) as usize;
        }
        command
    }
    pub fn input(
        &mut self,
        event: &UiInput,
        pointer: [f32; 2],
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
    ) -> Option<Vec<TextFieldCommand>> {
        if !self.shown || self.mobile {
            return None;
        }
        match event {
            UiInput::KeyEscape => {
                self.hide(metrics);
                return Some(Vec::new());
            }
            UiInput::Scroll { .. } => return Some(Vec::new()),
            UiInput::PointerDown => {
                if !self.field_contains(pointer) {
                    return None;
                }
                let [x, y] = pointer;
                self.field.input(&UiInput::PointerMoved { x, y }, metrics);
            }
            UiInput::TextField(TextFieldInput::PointerClick { .. })
                if !self.field_contains(pointer) =>
            {
                return None;
            }
            // Arc fires typed listeners synchronously. A single native text or IME
            // event can contain several tokens, each followed by more text.
            UiInput::Text(text) | UiInput::TextField(TextFieldInput::ImeCommit(text))
                if text.contains(':') =>
            {
                for chunk in text.split_inclusive(':') {
                    let input = if matches!(event, UiInput::Text(_)) {
                        UiInput::Text(chunk.to_owned())
                    } else {
                        UiInput::TextField(TextFieldInput::ImeCommit(chunk.to_owned()))
                    };
                    let response = self.field.input(&input, metrics);
                    if response.commands.last() == Some(&TextFieldCommand::Typed(b':' as u16)) {
                        self.handle_colon(metrics, icons);
                    }
                }
                return Some(Vec::new());
            }
            _ => {}
        }
        let mut response = self.field.input(event, metrics);
        if !response.handled && !matches!(event, UiInput::TextField(_) | UiInput::Text(_)) {
            return None;
        }
        response.commands.retain(|command| {
            !matches!(
                command,
                TextFieldCommand::Typed(_) | TextFieldCommand::TraverseFocus { .. }
            )
        });
        Some(response.commands)
    }
    /// GlyphLayout heights must come from the same fonts that render DrawList.
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        settings: &Settings,
        scene: MenuPlatform,
        metrics: &impl TextMetrics,
    ) {
        if !self.network_active || !self.hud_shown {
            return;
        }
        let opacity = settings.get_int("chatopacity") as f32 / 100.0;
        let s = self.scale;
        let offset = 4.0 * s;
        // Table.margin* and Cell.pad* scale the already scaled offsets in setup().
        let pad = offset * s;
        let bottom = scene.margin_bottom + if self.mobile { 105.0 * s } else { pad };
        let width = (self.viewport[0] / 1.5).min(700.0 * s);
        if self.shown {
            let label_width = metrics.width(">", FontKind::Default, s);
            let field_height = 28.0 * s;
            let row_height =
                (field_height + pad).max(metrics.line_height(FontKind::Default, s) + 6.0 * s);
            let scene_width = self.viewport[0] - scene.margin_left - scene.margin_right;
            let right = if self.mobile { 240.0 * s } else { 0.0 };
            let field = &mut self.field;
            field.bounds = Bounds::new(
                scene.margin_left + (3.0 * pad + label_width).round(),
                bottom + (row_height - field_height + pad) / 2.0,
                (scene_width - right - 4.0 * pad - label_width).round(),
                field_height.round(),
            );
            // ChatFragment draws the shadow in screen coordinates, before the table children.
            list.color = alpha(Color::BLACK, 0.5);
            list.rect(
                offset,
                field.bounds.y,
                field.bounds.width + 15.0,
                field.bounds.height - 1.0,
            );
            list.color = WHITE;
            list.text(
                ">",
                [
                    scene.margin_left + (2.0 * pad).round(),
                    bottom + (row_height + 6.0 * s) / 2.0,
                ],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            field.draw(list, metrics, 1.0);
        }
        let spacing = 10.0 * s;
        let mut y = offset + 50.0 * s + bottom;
        // wrapped_height includes Label's descent padding; the chat uses raw GlyphLayout.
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
            let height =
                metrics.wrapped_height(message, FontKind::Default, s, width) + 2.0 * descent;
            y += height + spacing;
            if position == self.scroll_pos {
                y -= spacing + 1.0;
            }
            let fade = if !self.shown && self.fade_time - (position as f32) < 1.0 {
                self.fade_time - position as f32
            } else {
                1.0
            };
            let message_alpha = fade * opacity;
            list.color = alpha(Color::BLACK, 0.5 * message_alpha);
            list.rect(offset, y - height - 2.0, width + offset, height + spacing);
            list.color = alpha(WHITE, message_alpha);
            list.text_wrapped(
                message,
                [offset + 2.0 * s, y + offset],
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
    use crate::{
        arc::settings::SettingValue,
        content::Blocks,
        ctype::{Content, ContentType},
        graphics::draw::Primitive,
        input::{BindingValue, Key},
        ui::{
            Bundle, Ui, dialogs::settings_menu_dialog::SettingsMenuDialog, element::TextFieldLayout,
        },
    };

    struct Font;
    fn field_input(chat: &mut ChatFragment, event: UiInput) {
        chat.input(&event, [0.0; 2], &Font, &ContentIcons::default());
    }
    impl TextMetrics for Font {
        fn width(&self, text: &str, _: FontKind, scale: f32) -> f32 {
            text.len() as f32 * 10.0 * scale
        }
        fn line_height(&self, _: FontKind, scale: f32) -> f32 {
            24.0 * scale
        }
        fn wrapped_height(&self, _: &str, font: FontKind, scale: f32, _: f32) -> f32 {
            self.line_height(font, scale)
        }
        fn has_glyph(&self, _: u16, _: FontKind) -> bool {
            true
        }
        fn text_field_layout(&self, text: &[u16], font: FontKind, scale: f32) -> TextFieldLayout {
            TextFieldLayout {
                positions: (0..=text.len()).map(|i| i as f32 * 10.0 * scale).collect(),
                font_offset: 0.0,
                cursor_x: 0.0,
                cap_height: 16.0 * scale,
                descent: -4.0 * scale,
                line_height: self.line_height(font, scale),
            }
        }
    }

    #[test]
    fn chat_draw_tracks_live_opacity_fade_and_scene_margins() {
        let bundle = Bundle::default();
        let mut settings = SettingsMenuDialog::new(&bundle);
        settings.settings.put("chatopacity", SettingValue::Int(40));
        settings.loaded();
        let stone = Content::new(Blocks::STONE, ContentType::Block).reference();
        let mut ui = Ui::new(bundle, String::new(), stone, settings);
        ui.safe_insets = [10, 30, 5, 7];
        ui.resize(1200.0, 800.0, 1.5);
        ui.chat.sync(true, true, false, &Font);
        ui.chat.add_message("[red]message".into());
        ui.chat.update(270.0);
        let mut list = DrawList::new();
        ui.draw_chat(&mut list, &Font);
        assert_eq!(list.commands[0].color.a, 0.1);
        assert_eq!(list.commands[1].color.a, 0.2);
        assert!(matches!(
            &list.commands[1].primitive,
            Primitive::TextWrapped {
                position: [9.0, 126.0],
                width: 800.0,
                ..
            }
        ));

        ui.menu.platform.mobile = true;
        ui.resize(1200.0, 800.0, 1.0);
        ui.chat.show();
        ui.chat.field.append_text("[red]draft", &Font);
        ui.settings.change("chatopacity", SettingValue::Int(0));
        list.commands.clear();
        ui.draw_chat(&mut list, &Font);
        assert_eq!(list.commands[0].color.a, 0.5);
        assert!(matches!(
            &list.commands[0].primitive,
            Primitive::Quad([[4.0, 116.0], _, [913.0, 143.0], _])
        ));
        assert!(list.commands.iter().any(|command| command.color == WHITE &&
            matches!(&command.primitive, Primitive::Text { text, markup: false, .. } if text == "[red]draft")));
        let messages = &list.commands[list.commands.len() - 2..];
        assert_eq!((messages[0].color.a, messages[1].color.a), (0.0, 0.0));
        assert!(matches!(
            &messages[1].primitive,
            Primitive::TextWrapped {
                position: [6.0, 185.0],
                width: 700.0,
                ..
            }
        ));

        ui.settings.settings.remove("chatopacity");
        list.commands.clear();
        ui.draw_chat(&mut list, &Font);
        let reset = &list.commands[list.commands.len() - 2..];
        assert_eq!((reset[0].color.a, reset[1].color.a), (0.5, 1.0));
    }

    #[test]
    fn chat_bindings_use_taps_for_history_mode_and_send() {
        let mut chat = ChatFragment::default();
        chat.sync(true, true, true, &Font);
        let mut keys = KeyBindings::default();
        keys.set(Binding::Chat, BindingValue::Key(Key::F2));
        keys.set(Binding::ChatHistoryPrev, BindingValue::Key(Key::Left));
        keys.set(Binding::ChatHistoryNext, BindingValue::Key(Key::Right));
        keys.set(Binding::ChatMode, BindingValue::Key(Key::F3));
        let mut input = InputState::default();
        let mut tap = |chat: &mut ChatFragment, key| {
            input.key_down(key);
            input.key_up(key);
            let command = chat.update_bindings(&input, &keys, false, false, &Font);
            input.end_frame();
            command
        };
        assert_eq!(tap(&mut chat, Key::Enter), None);
        assert!(!chat.shown);
        assert_eq!(tap(&mut chat, Key::F2), None);
        assert!(chat.shown);
        field_input(&mut chat, UiInput::Text("sent".into()));
        field_input(&mut chat, UiInput::KeyEnter);
        assert_eq!(tap(&mut chat, Key::Enter), None);
        assert_eq!(tap(&mut chat, Key::F2), Some(ChatCommand::ScheduleSend));
        assert!(chat.shown);
        assert_eq!(
            chat.finish_send(&Font, &ContentIcons::default()).unwrap(),
            [ChatCommand::SendMessage("sent".into())]
        );

        tap(&mut chat, Key::F2);
        field_input(&mut chat, UiInput::Text("draft".into()));
        field_input(&mut chat, UiInput::KeyUp);
        tap(&mut chat, Key::Up);
        assert_eq!(chat.field.text().unwrap(), "draft");
        tap(&mut chat, Key::Left);
        field_input(&mut chat, UiInput::KeyDown);
        tap(&mut chat, Key::Down);
        assert_eq!(chat.field.text().unwrap(), "sent");
        tap(&mut chat, Key::Right);
        field_input(&mut chat, UiInput::KeyTab);
        tap(&mut chat, Key::Tab);
        assert_eq!(chat.field.text().unwrap(), "draft");
        tap(&mut chat, Key::F3);
        assert_eq!(chat.field.text().unwrap(), "/t draft");
        tap(&mut chat, Key::F3);
        assert_eq!(chat.field.text().unwrap(), "/a draft");
    }

    #[test]
    fn chat_scroll_uses_wheel_once_or_rebound_held_axis() {
        let mut chat = ChatFragment::default();
        chat.sync(true, true, false, &Font);
        chat.show();
        for index in 0..MESSAGES_SHOWN + 3 {
            chat.add_message(index.to_string());
        }
        let mut keys = KeyBindings::default();
        let mut input = InputState::default();
        input.scroll = 1.0;
        input.key_down(Key::Tab);
        field_input(&mut chat, UiInput::Scroll { amount: 1.0 });
        field_input(&mut chat, UiInput::KeyTab);
        chat.update_bindings(&input, &keys, false, false, &Font);
        assert_eq!((chat.scroll_pos, chat.mode), (1, ChatMode::Team));
        input.end_frame();
        keys.set(
            Binding::ChatScroll,
            BindingValue::Axis(Key::PageDown, Key::PageUp),
        );
        input.scroll = -1.0;
        input.key_down(Key::PageUp);
        chat.update_bindings(&input, &keys, false, false, &Font);
        assert_eq!((chat.scroll_pos, chat.mode), (2, ChatMode::Team));
        input.end_frame();
        chat.update_bindings(&input, &keys, false, false, &Font);
        assert_eq!(chat.scroll_pos, 3);
        input.key_down(Key::PageDown);
        input.key_up(Key::PageUp);
        chat.update_bindings(&input, &keys, false, false, &Font);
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
            let command = chat.update_bindings(&input, &keys, focused, console, &Font);
            input.end_frame();
            command
        };
        enter(&mut chat, false, false);
        assert!(!chat.shown);
        chat.sync(true, true, false, &Font);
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
