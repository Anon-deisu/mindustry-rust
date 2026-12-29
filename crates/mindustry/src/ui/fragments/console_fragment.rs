// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java
use std::{cell::RefCell, rc::Rc, string::FromUtf16Error};

use crate::{
    arc::{
        graphics::Color,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldStyle},
    },
    graphics::draw::{DrawList, FontKind, align},
    input::{Binding, InputState, KeyBindings},
    ui::{
        Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, alpha},
        fragments::menu_fragment::MenuPlatform,
        menu_builder::MenuAssetSource,
    },
};

const MESSAGES_SHOWN: usize = 30;
const VARIABLES: &str = concat!(
    "var unit = Vars.player.unit();",
    "var player = Vars.player;",
    "var team = Vars.player.team();",
    "var core = Vars.player.core();",
    "var items = Vars.player.team().items();",
    "var build = Vars.world.buildWorld(Core.input.mouseWorldX(), Core.input.mouseWorldY());",
    "var cursor = Vars.world.tileWorld(Core.input.mouseWorldX(), Core.input.mouseWorldY());",
    "var cursorUnit = Units.closestEnemy(null, Core.input.mouseWorldX(), Core.input.mouseWorldY(), 70, u => true);\n",
);

pub enum ConsoleAction {
    Open,
    Submit(String),
}

/// Menu, host callbacks and the two input modes use the same fragment.
pub type ConsoleRef = Rc<RefCell<ConsoleFragment>>;

#[derive(Default)]
pub struct ConsoleFragment {
    open: bool,
    shown: bool,
    field: TextField,
    // Script calls have no font atlas. Project their edits into the field
    // before the next input or draw, using the current native font metrics.
    pending_input: Option<Vec<u16>>,
    history: Vec<String>,
    draft: Vec<u16>,
    history_pos: usize,
    messages: Vec<String>,
    scroll_pos: usize,
}

impl ConsoleFragment {
    pub fn open(&self) -> bool {
        self.open
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    pub fn inject_console_variables(&self) -> &'static str {
        VARIABLES
    }

    pub fn clear_messages(&mut self) {
        self.messages.clear();
        self.history.clear();
        self.draft.clear();
        self.history_pos = 0;
        self.scroll_pos = 0;
    }

    pub fn toggle_mobile(&mut self) {
        self.shown = !self.shown;
        self.open = false;
        self.field.set_focused(false);
    }

    pub fn close(&mut self) {
        self.shown = false;
        self.open = false;
        self.field.set_focused(false);
    }

    pub fn hide(&mut self) {
        self.field.set_focused(false);
        self.open = false;
        self.clear_chat_input();
    }

    pub fn toggle(&mut self) -> Result<ConsoleAction, FromUtf16Error> {
        self.open = !self.open;
        self.field.set_focused(self.open);
        if self.open {
            Ok(ConsoleAction::Open)
        } else {
            self.scroll_pos = 0;
            let text = match &self.pending_input {
                Some(input) => String::from_utf16(input)?,
                None => self.field.text()?,
            };
            self.clear_chat_input();
            Ok(ConsoleAction::Submit(text))
        }
    }

    pub fn field_contains(&self, [x, y]: [f32; 2]) -> bool {
        self.open && self.field.bounds.contains(x, y)
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.field.focused().then(|| self.field.instance_id())
    }

    pub fn unfocus(&mut self, metrics: &impl TextMetrics) {
        self.field.text_input(&TextFieldInput::ImeCancel, metrics);
        self.field.set_focused(false);
    }

    pub fn clear_chat_input(&mut self) {
        self.history_pos = 0;
        self.draft.clear();
        self.pending_input = Some(Vec::new());
    }

    pub fn update_chat(&mut self) {
        self.pending_input = Some(if self.history_pos == 0 {
            self.draft.clone()
        } else {
            self.history[self.history_pos - 1].encode_utf16().collect()
        });
    }

    fn apply_input(&mut self, metrics: &impl TextMetrics) {
        if let Some(input) = self.pending_input.take() {
            self.field.text_input(&TextFieldInput::ImeCancel, metrics);
            self.field.set_text_utf16(&input, metrics);
            self.field.set_cursor_position(self.field.text_utf16().len());
        }
    }

    pub fn update_bindings(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        enabled: bool,
        has_other_focus: bool,
        metrics: &impl TextMetrics,
    ) -> Result<Option<ConsoleAction>, FromUtf16Error> {
        self.apply_input(metrics);
        if has_other_focus {
            if self.field.focused() {
                self.unfocus(metrics);
            }
            return Ok(None);
        }

        let mut action = None;
        if input.tap(bindings, Binding::Console) && (enabled || self.shown) {
            self.shown = !self.shown;
            if self.shown {
                if !self.open && enabled {
                    action = Some(self.toggle()?);
                }
                self.field.set_focused(true);
            } else {
                self.unfocus(metrics);
            }
            self.clear_chat_input();
            self.apply_input(metrics);
        }
        if !self.shown {
            return Ok(None);
        }
        if enabled && input.tap(bindings, Binding::Chat) && self.field.composition.is_none() {
            action = Some(self.toggle()?);
            self.apply_input(metrics);
        }
        if self.open && self.field.composition.is_none() {
            let old = self.history_pos;
            if input.tap(bindings, Binding::ChatHistoryPrev) && old < self.history.len() {
                if old == 0 {
                    self.draft = self.field.text_utf16().to_vec();
                }
                self.history_pos += 1;
            }
            if input.tap(bindings, Binding::ChatHistoryNext) && self.history_pos > 0 {
                self.history_pos -= 1;
            }
            if self.history_pos != old {
                self.update_chat();
                self.apply_input(metrics);
            }
        }
        self.scroll(input.axis(bindings, Binding::ChatScroll));
        Ok(action)
    }

    pub fn input(
        &mut self,
        event: &UiInput,
        pointer: [f32; 2],
        metrics: &impl TextMetrics,
    ) -> Option<Vec<TextFieldCommand>> {
        self.apply_input(metrics);
        if matches!(event, UiInput::Scroll { .. }) {
            return Some(Vec::new());
        }
        if !self.open {
            return None;
        }
        if matches!(event, UiInput::PointerDown) {
            let [x, y] = pointer;
            if !self.field.bounds.contains(x, y) {
                self.unfocus(metrics);
                return None;
            }
            self.field.input(&UiInput::PointerMoved { x, y }, metrics);
        }
        let mut response = self.field.input(event, metrics);
        if !response.handled
            && !(self.field.focused() && matches!(event, UiInput::TextField(_) | UiInput::Text(_)))
        {
            return None;
        }
        // The field has no typed listener and no sibling field for Tab traversal.
        response.commands.retain(|command| {
            !matches!(
                command,
                TextFieldCommand::Typed(_) | TextFieldCommand::TraverseFocus { .. }
            )
        });
        Some(response.commands)
    }

    pub fn add_message(&mut self, message: String) {
        self.messages.insert(0, message);
    }

    pub fn scroll(&mut self, amount: f32) {
        self.scroll_pos =
            (self.scroll_pos as f32 + amount).clamp(0.0, self.messages.len() as f32) as usize;
    }

    pub fn can_scroll_up(&self) -> bool {
        self.scroll_pos < self.messages.len()
    }

    pub fn can_scroll_down(&self) -> bool {
        self.scroll_pos > 0
    }

    /// Returns the script to evaluate in the same realm used by loaded mods.
    pub fn submit(&mut self, message: &str) -> Option<String> {
        if message.trim_matches(' ').is_empty() {
            return None;
        }
        if message == "clear" {
            self.clear_messages();
            return None;
        }
        if self.history.first().is_none_or(|last| last != message) {
            self.history.insert(0, message.to_owned());
        }
        self.add_message(format!("[lightgray]> {}", message.replace('[', "[[")));
        Some(format!("{}{message}", self.inject_console_variables()))
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        scene: MenuPlatform,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
        width: f32,
        scale: f32,
    ) {
        self.apply_input(metrics);
        let offset = 4.0 * scale;
        // Table.margin and Cell.pad scale their arguments again in setup().
        let pad = offset * scale;
        let bottom = scene.margin_bottom + pad;
        let shadow = alpha(Color::BLACK, 0.7);
        if self.open {
            let label_width = metrics.width(">", FontKind::Default, scale);
            let field_height = 28.0 * scale;
            let row_height = (field_height + pad)
                .max(metrics.line_height(FontKind::Default, scale) + 6.0 * scale);
            let scene_width = width - scene.margin_left - scene.margin_right;
            self.field.scale = scale;
            self.field.style =
                TextFieldStyle::from_style(styles.get("defaultField"), assets, scale);
            self.field.style.background = None;
            self.field.bounds = Bounds::new(
                scene.margin_left + (3.0 * pad + label_width).round(),
                bottom + (row_height - field_height + pad) / 2.0,
                (scene_width - 4.0 * pad - label_width).round(),
                field_height.round(),
            );
            list.color = shadow;
            list.rect(
                offset,
                self.field.bounds.y,
                self.field.bounds.width + 15.0,
                self.field.bounds.height - 1.0,
            );
            list.color = WHITE;
            list.text(
                ">",
                [
                    scene.margin_left + (2.0 * pad).round(),
                    bottom + (row_height + 6.0 * scale) / 2.0,
                ],
                scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            self.field.draw(list, metrics, 1.0);
        }
        let spacing = 10.0 * scale;
        let text_width = width - offset * 2.0;
        let chat_space = if scene.mobile { 60.0 } else { 50.0 };
        let mut y = offset + chat_space * scale + bottom - spacing - 1.0;
        let descent = metrics
            .text_field_layout(&[], FontKind::Default, scale)
            .descent;
        for message in self
            .messages
            .iter()
            .skip(self.scroll_pos)
            .take(MESSAGES_SHOWN)
        {
            let height = metrics.wrapped_height(message, FontKind::Default, scale, text_width)
                + 2.0 * descent;
            y += height + spacing;
            list.color = shadow;
            list.rect(
                offset,
                y - height - 2.0,
                text_width + offset,
                height + spacing,
            );
            list.color = WHITE;
            list.text_wrapped(
                message,
                [offset + 2.0 * scale, y + offset],
                text_width,
                scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
