// Source: core/src/mindustry/ui/dialogs/CustomRulesDialog.java
// Source: Arc/arc-core/src/arc/scene/utils/Elem.java (newField)
// Source: Arc/arc-core/src/arc/scene/ui/TextField.java (next)
use crate::{
    arc::scene::ui::text_field::{
        TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldInput, TextFieldKey,
        TextFieldStyle, next_focus,
    },
    graphics::draw::DrawList,
    ui::{UiAction, UiInput, element::{Bounds, TextMetrics}},
};
use std::{collections::BTreeMap, io, rc::Rc};

struct Editor {
    field: TextField,
    // A rules dialog can be opened before the first frame with font metrics.
    initial: Option<String>,
    cursor_at_end: bool,
}

impl Editor {
    fn prepare(&mut self, metrics: &impl TextMetrics) -> &mut TextField {
        if let Some(text) = self.initial.take() {
            self.field.set_text(&text, metrics);
            if self.cursor_at_end {
                self.field.set_cursor_position(self.field.text_utf16().len());
            }
        }
        &mut self.field
    }
}

/// Rows retain their own Arc field while scrolling or collapsing a team.
/// Only the current table's visible rows participate in focus traversal.
pub struct RuleFields<K> {
    editors: BTreeMap<K, Editor>,
    traversal: Vec<TextFieldFocusTarget<K>>,
    focused: Option<K>,
}

impl<K: Copy + Ord> RuleFields<K> {
    pub fn new() -> Self {
        Self { editors: BTreeMap::new(), traversal: Vec::new(), focused: None }
    }

    pub fn add_search(&mut self, id: K, initial: String) {
        let mut field = TextField::default();
        field.set_focused(true);
        self.focused = Some(id);
        self.editors.insert(id, Editor {
            field,
            initial: Some(initial),
            cursor_at_end: true,
        });
    }

    pub fn add_validated(&mut self, id: K, initial: String, valid: impl Fn(&str) -> bool + 'static) {
        let mut field = TextField::default();
        field.set_validator(Some(Rc::new(move |text| {
            String::from_utf16(text).is_ok_and(|text| valid(&text))
        })));
        self.editors.insert(id, Editor {
            field,
            initial: Some(initial),
            cursor_at_end: false,
        });
    }

    pub fn focused_id(&self) -> Option<u64> {
        let field = &self.editors[&self.focused?].field;
        (!field.disabled).then(|| field.instance_id())
    }

    pub fn cancel_native_repeat(&mut self, id: u64) {
        if let Some(key) = self.focused {
            self.editors.get_mut(&key).unwrap().field.cancel_native_repeat(id);
        }
    }

    pub fn needs_layout(&self, event: &UiInput) -> bool {
        self.traversal.is_empty() || matches!(
            event,
            UiInput::PointerDown | UiInput::KeyTab | UiInput::KeyEnter | UiInput::KeyShiftEnter
                | UiInput::TextField(TextFieldInput::KeyDown {
                    key: TextFieldKey::Tab | TextFieldKey::Enter, ..
                })
        )
    }

    pub fn begin_layout(&mut self) {
        self.traversal.clear();
    }

    pub fn place(&mut self, id: K, bounds: Bounds, disabled: bool, scale: f32) {
        let field = &mut self.editors.get_mut(&id).unwrap().field;
        field.disabled = disabled;
        field.bounds = bounds;
        field.scale = scale;
        self.traversal.push(TextFieldFocusTarget {
            id,
            position: [bounds.x, bounds.y],
            visible: true,
            disabled,
            focus_traversal: field.focus_traversal,
        });
    }

    fn focus(&mut self, next: Option<K>, metrics: &impl TextMetrics) {
        if self.focused == next {
            return;
        }
        if let Some(old) = self.focused {
            let field = &mut self.editors.get_mut(&old).unwrap().field;
            field.text_input(&TextFieldInput::ImeCancel, metrics);
            field.set_focused(false);
        }
        if let Some(id) = next {
            self.editors.get_mut(&id).unwrap().field.set_focused(true);
        }
        self.focused = next;
    }

    pub fn input(
        &mut self,
        event: &UiInput,
        pointer: [f32; 2],
        hit: Option<K>,
        metrics: &impl TextMetrics,
        actions: &mut Vec<UiAction>,
    ) -> io::Result<Option<(K, String)>> {
        if matches!(event, UiInput::PointerDown) {
            self.focus(hit.filter(|id| self.editors.contains_key(id)), metrics);
        }
        let Some(id) = self.focused else { return Ok(None) };
        let field = self.editors.get_mut(&id).unwrap().prepare(metrics);
        if matches!(event, UiInput::PointerDown) {
            field.prepare(metrics);
            field.input(&UiInput::PointerMoved { x: pointer[0], y: pointer[1] }, metrics);
        }
        let response = field.input(event, metrics);
        if !field.focused() {
            self.focused = None;
        }
        // Elem.newField fires its listener only for valid edits. A rejected
        // value stays visible in the actor and never replaces the live rule.
        let edit = if response.changed && field.is_valid() {
            Some((id, field.text().map_err(io::Error::other)?))
        } else {
            None
        };
        let position = [field.bounds.x, field.bounds.y];
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { backwards } => {
                    if let Some(next) = next_focus(id, position, &self.traversal, backwards) {
                        self.focus(Some(next), metrics);
                    } else {
                        actions.push(UiAction::TextFieldCommand(TextFieldCommand::OnscreenKeyboard(false)));
                    }
                }
                command => actions.push(UiAction::TextFieldCommand(command)),
            }
        }
        Ok(edit)
    }

    pub fn draw(
        &mut self,
        id: K,
        list: &mut DrawList,
        style: &TextFieldStyle,
        metrics: &impl TextMetrics,
        mobile: bool,
        message: Option<&str>,
    ) {
        let field = self.editors.get_mut(&id).unwrap().prepare(metrics);
        field.mobile = mobile;
        field.style = style.clone();
        field.message_text = message.map(str::to_owned);
        field.draw(list, metrics, 1.0);
    }
}
