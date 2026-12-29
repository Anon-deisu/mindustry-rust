// Source: core/src/mindustry/logic/LCanvas.java
// Source: core/src/mindustry/logic/LStatement.java
// Source: core/src/mindustry/logic/LStatements.java
// Source: Arc/arc-core/src/arc/scene/ui/TextField.java
use super::statement_editor::{self, FieldPicker, StatementField};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, geom::{Intersector, Vec2}},
        scene::ui::text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldStyle, next_focus,
        },
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    logic::{LAssembler, LParser, LStatement, ParseError},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, alpha},
        fonts::{Cursor, icon_code, icon_font},
        styles::Drawable,
    },
};
use std::collections::{BTreeMap, HashSet};
mod content_picker;
use content_picker::{Choice, ChoiceLabel, PickerTabs};
mod sound_picker;
pub use sound_picker::{SoundAction, SoundChoice};
use sound_picker::SoundPicker;
mod statement_layout;
use statement_layout::{Cell, StatementLayout};
mod tooltips;
pub(crate) use tooltips::LogicTooltips;

pub const MAX_INSTRUCTIONS: usize = 1000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct StatementId(u64);

#[derive(Clone, Debug)]
pub struct StatementElem {
    pub id: StatementId,
    pub statement: LStatement,
    pub destination: Option<StatementId>,
    jump_height: f32,
    picker_tab: usize,
    layout: StatementLayout,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CanvasAction {
    AddAt(usize),
    SelectEffect(StatementId),
    Sound(SoundAction),
    Color(StatementId, usize),
    TextField(Vec<TextFieldCommand>),
    TextError(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Header(StatementId),
    Add(StatementId),
    Copy(StatementId),
    Delete(StatementId),
    Field(StatementId, usize),
    Picker(StatementId, usize),
    Jump(StatementId),
    Choice(usize),
    PickerTab(usize),
}

struct Selection {
    statement: StatementId,
    field: usize,
    values: Vec<Choice>,
    columns: usize,
    cell: [f32; 2],
    center: [f32; 2],
    scroll: f32,
    tabs: Option<PickerTabs>,
}
impl Selection {
    fn tab_height(&self) -> f32 {
        if self.tabs.is_some() { 50.0 } else { 0.0 }
    }
    fn tab_bounds(&self, pane: Bounds, index: usize, scale: f32) -> Bounds {
        let width = (pane.width - 8.0 * scale) / 4.0;
        let height = self.tab_height() * scale;
        Bounds::new(
            pane.x + 4.0 * scale + index as f32 * width,
            pane.y + pane.height - 4.0 * scale + self.scroll - height,
            width,
            height,
        )
    }
    fn height(&self, scale: f32) -> f32 {
        (self.values.len().div_ceil(self.columns) as f32 * self.cell[1] + self.tab_height() + 8.0) * scale
    }
    fn pane(&self, screen: [f32; 2], scale: f32) -> Bounds {
        let width = ((self.columns as f32 * self.cell[0] + 8.0) * scale).min(screen[0]);
        let height = self.height(scale).min(screen[1]);
        Bounds::new(
            (self.center[0] - width / 2.0).clamp(0.0, screen[0] - width),
            (self.center[1] - height / 2.0).clamp(0.0, screen[1] - height),
            width,
            height,
        )
    }
    fn choice_bounds(&self, pane: Bounds, index: usize, scale: f32) -> Bounds {
        let columns = self.columns;
        let width = (pane.width - 8.0 * scale) / columns as f32;
        let height = self.cell[1] * scale;
        Bounds::new(
            pane.x + 4.0 * scale + (index % columns) as f32 * width,
            pane.y + pane.height - (4.0 + self.tab_height()) * scale + self.scroll
                - (index / columns + 1) as f32 * height,
            width,
            height,
        )
    }
}
struct Drag {
    statement: StatementId,
    grab: [f32; 2],
    insert: usize,
}

pub struct LCanvas {
    pub statements: Vec<StatementElem>,
    pub effect_entries: crate::logic::logic_fx::LogicFxRef,
    pub privileged: bool,
    pub localized: bool,
    pub logic_unit_build: bool,
    pub logic_unit_deconstruct: bool,
    pub scroll: f32,
    next_id: u64,
    bounds: Bounds,
    screen: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    touched: bool,
    pressed: Option<Hit>,
    focused: Option<(StatementId, usize)>,
    selection: Option<Selection>,
    sounds: Option<SoundPicker>,
    pending_picker: Option<(StatementId, usize, FieldPicker)>,
    permanent_statuses: Option<HashSet<String>>,
    dragging: Option<Drag>,
    connecting: Option<StatementId>,
    editors: BTreeMap<(StatementId, usize), TextField>,
    status_names: HashSet<String>,
    text_style: TextFieldStyle,
}
impl Default for LCanvas {
    fn default() -> Self {
        Self {
            statements: Vec::new(),
            effect_entries: Default::default(),
            privileged: false,
            localized: true,
            logic_unit_build: true,
            logic_unit_deconstruct: false,
            scroll: 0.0,
            next_id: 0,
            bounds: Bounds::default(),
            screen: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            touched: false,
            pressed: None,
            focused: None,
            selection: None,
            sounds: None,
            pending_picker: None,
            permanent_statuses: None,
            dragging: None,
            connecting: None,
            editors: BTreeMap::new(),
            status_names: HashSet::new(),
            text_style: TextFieldStyle::default(),
        }
    }
}
impl LCanvas {
    fn fields(&self, statement: &LStatement) -> Vec<StatementField> {
        let mut fields = statement_editor::fields_with_effects(statement, &self.effect_entries.borrow());
        if statement.opcode == "status"
            && self.permanent_statuses.as_ref().is_some_and(|names| names.contains(&statement.fields[1]))
        {
            fields.retain(|field| field.index != 3);
        }
        fields
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for field in self.editors.values_mut() {
            field.cancel_native_repeat(field_id);
        }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if self.has_popup() {
            return None;
        }
        self.focused
            .and_then(|key| self.editors.get(&key))
            .filter(|field| field.focused())
            .map(TextField::instance_id)
    }

    pub fn is_compact(&self) -> bool {
        self.screen[0] < 1080.0 * self.scale
    }
    pub fn target_width(&self) -> f32 {
        if self.is_compact() {
            410.0 * self.scale
        } else {
            (self.screen[0] / self.scale * 0.95 - 80.0 * self.scale).clamp(400.0, 1200.0) * self.scale
        }
    }
    pub fn resize(&mut self, bounds: Bounds, screen: [f32; 2], scale: f32) {
        self.bounds = bounds;
        self.screen = screen;
        self.scale = scale;
    }
    /// Uses the canonical Arc field's glyph layout, UTF-16 buffer and cursor.
    pub fn set_text_style(&mut self, style: TextFieldStyle) {
        self.text_style = style;
    }
    pub fn prepare(&mut self, bundle: &Bundle, metrics: &impl TextMetrics) {
        for index in 0..self.statements.len() {
            self.statements[index].layout =
                self.layout_statement(&self.statements[index].statement, bundle, metrics);
        }
        self.clamp_scroll();
        for (id, card) in self.cards() {
            let element = &self.statements[self.index(id)];
            let color = statement_editor::color(&element.statement.opcode);
            for part in &element.layout.parts {
                let Cell::Editor(index) = part.cell else {
                    continue;
                };
                let key = (id, index);
                let bounds = part.bounds(card, self.scale);
                let editor = self
                    .editors
                    .entry(key)
                    .or_insert_with(|| TextField::new(&element.statement.fields[index], metrics));
                editor.scale = self.scale;
                editor.style = self.text_style.clone();
                if let Some(bg) = &mut editor.style.background {
                    let drawable = match &mut bg.drawable {
                        Drawable::Actor(_, inner) => inner.as_mut(),
                        drawable => drawable,
                    };
                    if let Drawable::Atlas(name) = drawable {
                        *drawable = Drawable::Tinted(*name, color);
                    }
                }
                editor.set_bounds(bounds, metrics);
                editor.set_focused(self.focused == Some(key));
                editor.prepare(metrics);
            }
        }
        self.editors.retain(|(id, index), _| {
            self.statements.iter().any(|element| {
                element.id == *id && element.layout.parts.iter().any(|part| part.cell == Cell::Editor(*index))
            })
        });
        if let Some(selection) = &self.selection {
            let center = self.field_center(selection.statement, selection.field);
            self.selection.as_mut().unwrap().center = center;
        }
    }
    fn edit_input(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> Option<CanvasAction> {
        let key = self.focused?;
        let response = self.editors.get_mut(&key).unwrap().input(event, metrics);
        if response.changed {
            match self.editors[&key].text() {
                Ok(value) => self.set_field(key.0, key.1, &value),
                Err(error) => return Some(CanvasAction::TextError(error.to_string())),
            }
        }
        let mut commands = Vec::new();
        for command in response.commands {
            match command {
                TextFieldCommand::TraverseFocus { backwards } => {
                    if !self.traverse(backwards) {
                        commands.push(TextFieldCommand::OnscreenKeyboard(false));
                    }
                }
                TextFieldCommand::Typed(_) => {}
                command => commands.push(command),
            }
        }
        (!commands.is_empty()).then_some(CanvasAction::TextField(commands))
    }
    fn traverse(&mut self, backwards: bool) -> bool {
        let current = self.focused.unwrap();
        let origin = self.editors[&current].bounds;
        let fields: Vec<_> = self
            .editors
            .iter()
            .map(|(&id, field)| TextFieldFocusTarget {
                id,
                position: [field.bounds.x, field.bounds.y],
                visible: true,
                disabled: field.disabled,
                focus_traversal: field.focus_traversal,
            })
            .collect();
        let Some(next) = next_focus(current, [origin.x, origin.y], &fields, backwards) else {
            return false;
        };
        self.editors.get_mut(&current).unwrap().set_focused(false);
        self.focused = Some(next);
        self.editors.get_mut(&next).unwrap().set_focused(true);
        true
    }
    pub fn can_add(&self) -> bool {
        self.statements.len() < MAX_INSTRUCTIONS
    }
    pub fn validate_text(&self) -> Result<(), std::string::FromUtf16Error> {
        for editor in self.editors.values() {
            editor.text()?;
        }
        Ok(())
    }
    pub fn index(&self, id: StatementId) -> usize {
        self.statements.iter().position(|s| s.id == id).unwrap()
    }
    pub fn statement(&self, id: StatementId) -> &StatementElem {
        &self.statements[self.index(id)]
    }
    pub fn statement_mut(&mut self, id: StatementId) -> &mut StatementElem {
        let index = self.index(id);
        &mut self.statements[index]
    }
    pub fn add_at(&mut self, at: usize, mut statement: LStatement) -> StatementId {
        statement_editor::prepare_ui(&mut statement);
        let id = StatementId(self.next_id);
        self.next_id += 1;
        self.statements.insert(
            at,
            StatementElem {
                id,
                statement,
                destination: None,
                jump_height: 60.0,
                picker_tab: 0,
                layout: StatementLayout::default(),
            },
        );
        id
    }
    pub fn copy(&mut self, id: StatementId) -> Result<StatementId, ParseError> {
        let index = self.index(id);
        let source = &self.statements[index];
        let destination = source.destination;
        let mut parser = LParser::new(&source.statement.write(), true);
        parser.status_names = self.status_names.clone();
        let statement = parser.parse()?.remove(0);
        let copy = self.add_at(index + 1, statement);
        self.statement_mut(copy).destination = destination;
        Ok(copy)
    }
    pub fn remove(&mut self, id: StatementId) {
        self.statements.remove(self.index(id));
        self.editors.retain(|(statement, _), _| *statement != id);
        for statement in &mut self.statements {
            if statement.destination == Some(id) {
                statement.destination = None;
            }
        }
        self.clear_interaction();
        self.clamp_scroll();
    }
    pub fn reorder(&mut self, id: StatementId, at: usize) {
        let statement = self.statements.remove(self.index(id));
        self.statements.insert(at, statement);
    }
    pub fn connect(&mut self, from: StatementId, to: Option<StatementId>) {
        self.statement_mut(from).destination = to;
    }
    pub fn clear_statements(&mut self) {
        self.statements.clear();
        self.editors.clear();
        self.scroll = 0.0;
        self.clear_interaction();
    }
    fn clear_interaction(&mut self) {
        self.touched = false;
        self.pressed = None;
        self.focused = None;
        self.selection = None;
        self.sounds = None;
        self.pending_picker = None;
        self.dragging = None;
        self.connecting = None;
    }
    pub fn save(&self) -> String {
        let statements: Vec<_> = self
            .statements
            .iter()
            .map(|element| {
                let mut statement = element.statement.clone();
                if statement.opcode == "jump" {
                    statement.fields[0] = match element.destination {
                        Some(id) => self.index(id).to_string(),
                        None => "-1".into(),
                    };
                }
                statement
            })
            .collect();
        LAssembler::write(&statements)
    }
    pub fn load(&mut self, text: &str) -> Result<(), ParseError> {
        self.load_parser(LParser::new(text, self.privileged))
    }
    pub fn load_parser(&mut self, parser: LParser) -> Result<(), ParseError> {
        self.status_names = parser.status_names.clone();
        self.permanent_statuses = None;
        let mut parsed = parser.parse()?;
        parsed.truncate(MAX_INSTRUCTIONS);
        self.clear_statements();
        for statement in parsed {
            self.add_at(self.statements.len(), statement);
        }
        for index in 0..self.statements.len() {
            if self.statements[index].statement.opcode == "jump" {
                let destination: i32 = self.statements[index].statement.fields[0].parse().unwrap();
                if destination >= 0 && (destination as usize) < self.statements.len() {
                    self.statements[index].destination =
                        Some(self.statements[destination as usize].id);
                }
            }
        }
        Ok(())
    }
    pub fn set_field(&mut self, id: StatementId, field: usize, text: &str) {
        self.statement_mut(id).statement.fields[field] = LStatement::sanitize(text);
    }
    pub fn choose(&mut self, id: StatementId, field: usize, value: &str) {
        let before = self.statement(id).statement.fields.clone();
        statement_editor::choose(&mut self.statement_mut(id).statement, field, value);
        let after = self.statement(id).statement.fields.clone();
        self.editors
            .retain(|(statement, index), _| *statement != id || before[*index] == after[*index]);
        self.clamp_scroll();
    }
    fn height(&self, element: &StatementElem) -> f32 {
        (38.0 + 2.0 + element.layout.height + 4.0 + 7.0) * self.scale
    }
    fn total_height(&self) -> f32 {
        self.statements
            .iter()
            .map(|s| self.height(s) + 10.0 * self.scale)
            .sum::<f32>() + 4.0 * self.scale
    }
    fn clamp_scroll(&mut self) {
        self.scroll = self
            .scroll
            .clamp(0.0, (self.total_height() - self.bounds.height).max(0.0));
    }
    fn cards_top(&self) -> f32 {
        self.bounds.y + self.bounds.height + self.scroll - 2.0 * self.scale
            - (self.bounds.height - self.total_height()).max(0.0) / 2.0
    }
    fn cards(&self) -> Vec<(StatementId, Bounds)> {
        let width = self.target_width();
        let x = self.bounds.x + (self.bounds.width - width) * 0.5;
        let mut y = self.cards_top();
        let mut cards = Vec::new();
        let mut position = 0;
        for element in &self.statements {
            if self
                .dragging
                .as_ref()
                .is_some_and(|drag| drag.statement == element.id)
            {
                continue;
            }
            if let Some(drag) = &self.dragging {
                if position == drag.insert {
                    y -= self.height(self.statement(drag.statement)) + 10.0 * self.scale;
                }
            }
            let height = self.height(element);
            y -= height;
            cards.push((element.id, Bounds::new(x, y, width, height)));
            y -= 10.0 * self.scale;
            position += 1;
        }
        if let Some(drag) = &self.dragging {
            let height = self.height(self.statement(drag.statement));
            cards.push((
                drag.statement,
                Bounds::new(
                    self.pointer[0] - drag.grab[0],
                    self.pointer[1] - drag.grab[1],
                    width,
                    height,
                ),
            ));
        }
        cards
    }
    fn header(&self, card: Bounds) -> Bounds {
        Bounds::new(
            card.x,
            card.y + card.height - 38.0 * self.scale,
            card.width,
            38.0 * self.scale,
        )
    }
    fn header_button(&self, card: Bounds, index: usize) -> Bounds {
        Bounds::new(
            card.x + card.width - (30.0 + index as f32 * 30.0) * self.scale,
            card.y + card.height - 31.0 * self.scale,
            24.0 * self.scale,
            24.0 * self.scale,
        )
    }
    fn jump_node(&self, card: Bounds) -> Bounds {
        Bounds::new(
            card.x + card.width - 26.0 * self.scale,
            card.y + (card.height - 59.0 * self.scale) / 2.0,
            30.0 * self.scale,
            30.0 * self.scale,
        )
    }
    fn field_center(&self, id: StatementId, field: usize) -> [f32; 2] {
        let card = self.cards().into_iter().find(|(other, _)| *other == id).unwrap().1;
        let button = self.statement(id).layout.parts.iter()
            .find(|part| part.cell == Cell::Picker(field) || part.cell == Cell::Button(field))
            .unwrap().bounds(card, self.scale);
        [button.x + button.width / 2.0, button.y + button.height / 2.0]
    }
    fn show_select(
        &mut self,
        id: StatementId,
        field: usize,
        values: Vec<Choice>,
        (columns, width, height): (usize, f32, f32),
    ) {
        self.selection = Some(Selection {
            statement: id,
            field,
            values,
            columns,
            cell: [width, height],
            center: self.field_center(id, field),
            scroll: 0.0,
            tabs: None,
        });
    }
    fn show_picker(&mut self, id: StatementId, field: usize) -> Option<CanvasAction> {
        let picker = self.fields(&self.statement(id).statement)
            .into_iter().find(|f| f.index == field).unwrap().picker.unwrap();
        match picker {
            FieldPicker::Color => return Some(CanvasAction::Color(id, field)),
            FieldPicker::Sound => return Some(CanvasAction::Sound(SoundAction::Open(id))),
            FieldPicker::Alignment | FieldPicker::LineAlignment => {
                let names = &statement_editor::ALIGNMENTS;
                let names = if picker == FieldPicker::LineAlignment { &names[3..6] } else { &names[..] };
                let values = names.iter().map(|name| Choice::token(name)).collect();
                self.show_select(id, field, values, (3, 150.0, 40.0));
            }
            FieldPicker::Layer => {
                let values = statement_editor::DRAW_LAYERS.iter().map(|(name, layer)| {
                    let value = format!("{layer:?}");
                    Choice {
                        label: ChoiceLabel::Layer(format!("{name} = {value}")),
                        value,
                    }
                }).collect();
                self.show_select(id, field, values, (1, 240.0, 40.0));
            }
            FieldPicker::Character => {
                let values = (32u8..127)
                    .map(|code| Choice {
                        label: ChoiceLabel::Text(char::from(code).to_string()),
                        value: code.to_string(),
                    })
                    .collect();
                self.show_select(id, field, values, (8, 32.0, 32.0));
            }
            picker => self.pending_picker = Some((id, field, picker)),
        }
        None
    }
    fn hit(&self) -> Option<Hit> {
        let has = |bounds: Bounds| bounds.contains(self.pointer[0], self.pointer[1]);
        if let Some(selection) = &self.selection {
            let pane = selection.pane(self.screen, self.scale);
            if has(pane) {
                if selection.tabs.is_some() {
                    for index in 0..4 {
                        if has(selection.tab_bounds(pane, index, self.scale)) {
                            return Some(Hit::PickerTab(index));
                        }
                    }
                }
                for index in 0..selection.values.len() {
                    if has(selection.choice_bounds(pane, index, self.scale)) {
                        return Some(Hit::Choice(index));
                    }
                }
            }
            return None;
        }
        if !has(self.bounds) {
            return None;
        }
        for (id, card) in self.cards().into_iter().rev() {
            if has(self.header_button(card, 0)) {
                return Some(Hit::Delete(id));
            }
            if self.can_add() && has(self.header_button(card, 1)) {
                return Some(Hit::Copy(id));
            }
            if self.can_add() && has(self.header_button(card, 2)) {
                return Some(Hit::Add(id));
            }
            if has(self.header(card)) {
                return Some(Hit::Header(id));
            }
            let element = self.statement(id);
            if element.statement.opcode == "jump" && has(self.jump_node(card)) {
                return Some(Hit::Jump(id));
            }
            for part in element.layout.parts.iter().rev() {
                if has(part.bounds(card, self.scale)) {
                    match part.cell {
                        Cell::Picker(index) => return Some(Hit::Picker(id, index)),
                        Cell::Editor(index) | Cell::Button(index) => return Some(Hit::Field(id, index)),
                        Cell::Label(_) | Cell::Parameter(_) => {}
                    }
                }
            }
        }
        None
    }
    fn hovered(&self) -> Option<StatementId> {
        if !self.bounds.contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        self.cards()
            .iter()
            .find(|(_, b)| b.contains(self.pointer[0], self.pointer[1]))
            .map(|(id, _)| *id)
    }
    fn move_drag(&mut self) {
        if let Some(drag) = &self.dragging {
            let top = self.pointer[1] - drag.grab[1] + self.height(self.statement(drag.statement));
            let mut y = self.cards_top();
            let mut insert = 0;
            for element in &self.statements {
                if element.id == drag.statement {
                    continue;
                }
                y -= self.height(element);
                if top < y {
                    insert += 1;
                }
                y -= 10.0 * self.scale;
            }
            self.dragging.as_mut().unwrap().insert = insert;
        }
    }
    /// LCanvas.act queries Core.input, including presses on empty pane space
    /// and the dialog footer, rather than just drags captured by a statement.
    pub(crate) fn observe_pointer(&mut self, event: &UiInput) {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [*x, *y],
            UiInput::PointerDown => self.touched = true,
            UiInput::PointerUp => self.touched = false,
            _ => {}
        }
    }
    pub fn update(&mut self, delta_ticks: f32) {
        let lanes = self.jump_lanes();
        let portrait = self.screen[0] < self.screen[1];
        for element in &mut self.statements {
            let lane = if self.connecting == Some(element.id) {
                0
            } else if element.destination.is_some() {
                lanes[&element.id]
            } else {
                continue;
            };
            let target = if portrait {
                20.0 + lane as f32 * 8.0
            } else {
                40.0 + lane as f32 * 10.0
            } * self.scale;
            element.jump_height = Mathf::lerp(target, element.jump_height, Mathf::pow(0.9, delta_ticks));
        }
        if self.touched {
            let distance = (self.pointer[1] - self.bounds.y).min(self.screen[1] - self.pointer[1]);
            if distance < 100.0 * self.scale {
                self.scroll += (self.screen[1] / 2.0 - self.pointer[1]).signum()
                    * 15.0
                    * self.scale
                    * delta_ticks;
                self.clamp_scroll();
                self.move_drag();
            }
        }
    }
    pub fn input(&mut self, event: UiInput, metrics: &impl TextMetrics) -> Option<CanvasAction> {
        if self.sounds.is_some() {
            return self.sound_input(event).map(CanvasAction::Sound);
        }
        if self.pending_picker.is_some() {
            match event {
                UiInput::PointerMoved { x, y } => self.pointer = [x, y],
                UiInput::KeyEscape => self.clear_interaction(),
                _ => {}
            }
            return None;
        }
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                self.move_drag();
                return self.edit_input(&UiInput::PointerMoved { x, y }, metrics);
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                self.focused = None;
                for field in self.editors.values_mut() {
                    field.set_focused(false);
                }
                match self.pressed {
                    Some(Hit::Header(id)) => {
                        let card = self
                            .cards()
                            .into_iter()
                            .find(|(other, _)| *other == id)
                            .unwrap()
                            .1;
                        self.dragging = Some(Drag {
                            statement: id,
                            grab: [self.pointer[0] - card.x, self.pointer[1] - card.y],
                            insert: self.index(id),
                        });
                    }
                    Some(Hit::Jump(id)) => {
                        self.connect(id, None);
                        self.connecting = Some(id);
                    }
                    Some(Hit::Field(id, index)) => {
                        let field = self
                            .fields(&self.statement(id).statement)
                            .into_iter()
                            .find(|f| f.index == index)
                            .unwrap();
                        if !field.button && field.choices.is_empty() {
                            self.focused = Some((id, index));
                            self.editors.get_mut(&(id, index)).unwrap().input(
                                &UiInput::PointerMoved {
                                    x: self.pointer[0],
                                    y: self.pointer[1],
                                },
                                metrics,
                            );
                            return self.edit_input(&UiInput::PointerDown, metrics);
                        }
                    }
                    None if self.selection.is_some() => self.selection = None,
                    _ => {}
                }
            }
            UiInput::PointerMiddleDown => {
                if let Some(Hit::Header(id)) = self.hit()
                    && let Err(error) = self.copy(id)
                {
                    return Some(CanvasAction::TextError(error.to_string()));
                }
            }
            UiInput::PointerUp => {
                if self.focused.is_some() {
                    self.edit_input(&UiInput::PointerUp, metrics);
                }
                if let Some(drag) = self.dragging.take() {
                    self.reorder(drag.statement, drag.insert);
                    self.pressed = None;
                    return None;
                }
                if let Some(from) = self.connecting.take() {
                    let destination = self.hovered().filter(|id| *id != from);
                    self.connect(from, destination);
                    self.pressed = None;
                    return None;
                }
                let hit = self.hit();
                let pressed = self.pressed.take();
                if pressed == hit {
                    match pressed {
                        Some(Hit::Picker(id, field)) => return self.show_picker(id, field),
                        Some(Hit::Delete(id)) => self.remove(id),
                        Some(Hit::Copy(id)) => {
                            if let Err(error) = self.copy(id) {
                                return Some(CanvasAction::TextError(error.to_string()));
                            }
                        }
                        Some(Hit::Add(id)) => return Some(CanvasAction::AddAt(self.index(id) + 1)),
                        Some(Hit::Field(id, field)) => {
                            if self.statement(id).statement.opcode == "effect" && field == 0 {
                                return Some(CanvasAction::SelectEffect(id));
                            }
                            if let Some(value) = statement_editor::toggle(&self.statement(id).statement, field) {
                                self.choose(id, field, value);
                                return None;
                            }
                            let mut descriptor = self
                                .fields(&self.statement(id).statement)
                                .into_iter()
                                .find(|f| f.index == field)
                                .unwrap();
                            if self.statement(id).statement.opcode == "ucontrol" && field == 0 {
                                descriptor.choices.retain(|value| match *value {
                                    "build" => self.logic_unit_build,
                                    "deconstruct" => self.logic_unit_deconstruct,
                                    _ => true,
                                });
                            }
                            if !descriptor.choices.is_empty() {
                                let mut grid = statement_editor::choice_grid(&self.statement(id).statement, field);
                                grid.0 = grid.0.min(descriptor.choices.len());
                                let values = descriptor.choices.into_iter().map(Choice::token).collect();
                                self.show_select(id, field, values, grid);
                            }
                        }
                        Some(Hit::PickerTab(index)) => {
                            let selection = self.selection.as_ref().unwrap();
                            let (id, field) = (selection.statement, selection.field);
                            self.statement_mut(id).picker_tab = index;
                            return self.show_picker(id, field);
                        }
                        Some(Hit::Choice(index)) => {
                            let selection = self.selection.take().unwrap();
                            self.choose(
                                selection.statement,
                                selection.field,
                                &selection.values[index].value,
                            );
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Text(_)
            | UiInput::TextField(_)
            | UiInput::SelectAll
            | UiInput::KeyBackspace
            | UiInput::KeyDelete
            | UiInput::KeyLeft
            | UiInput::KeyRight
            | UiInput::KeyHome
            | UiInput::KeyEnd
            | UiInput::KeyUp
            | UiInput::KeyDown
            | UiInput::KeyEnter
            | UiInput::KeyShiftEnter => return self.edit_input(&event, metrics),
            UiInput::KeyTab => {
                return self.edit_input(&event, metrics);
            }
            UiInput::KeyF5
            | UiInput::KeyBindingEvent(_)
            | UiInput::EditorKey { .. }
            | UiInput::PointerRightDown
            | UiInput::PointerRightUp
            | UiInput::PointerMiddleUp => {}
            UiInput::KeyEscape => self.clear_interaction(),
            UiInput::Scroll { amount } => {
                if let Some(selection) = &mut self.selection {
                    let pane = selection.pane(self.screen, self.scale);
                    let height = selection.height(self.scale);
                    selection.scroll = (selection.scroll + amount * 40.0 * self.scale)
                        .clamp(0.0, (height - pane.height).max(0.0));
                } else {
                    self.scroll += amount * 40.0 * self.scale;
                    self.clamp_scroll();
                }
            }
        }
        None
    }
    pub fn has_popup(&self) -> bool {
        self.selection.is_some() || self.pending_picker.is_some() || self.sounds.is_some()
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let cards = self.cards();
        list.push_clip(self.bounds.rect());
        if let Some(drag) = &self.dragging {
            let mut y = self.cards_top();
            for element in self
                .statements
                .iter()
                .filter(|s| s.id != drag.statement)
                .take(drag.insert)
            {
                y -= self.height(element) + 10.0 * self.scale;
            }
            let height = self.height(self.statement(drag.statement));
            list.color = WHITE;
            list.nine_patch(
                "pane",
                [
                    self.bounds.x + (self.bounds.width - self.target_width()) / 2.0,
                    y - height,
                    self.target_width(),
                    height,
                ],
                self.scale,
            );
        }
        let hover = self.hit();
        for (id, card) in &cards {
            let element = self.statement(*id).clone();
            let color = statement_editor::color(&element.statement.opcode);
            statement_shadow(list, *card);
            list.color = alpha(Color::BLACK, 0.3);
            list.rect(card.x, card.y, card.width, card.height);
            list.color = color;
            list.nine_patch("white-pane", card.rect(), self.scale);
            let header = self.header(*card);
            list.cursor_hit(header.rect(), Cursor::Hand);
            list.rect(header.x, header.y, header.width, header.height);
            let mut title =
                statement_editor::localized_name(&element.statement.opcode, bundle, self.localized);
            if let Some(destination) = element.destination {
                title.push_str(&format!(" -> {}", self.index(destination)));
            }
            list.text(
                title,
                [card.x + 6.0 * self.scale, header.y + 19.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
            list.text(
                self.index(*id).to_string(),
                [
                    card.x + card.width - 98.0 * self.scale,
                    header.y + 19.0 * self.scale,
                ],
                self.scale,
                0.0,
                align::RIGHT,
                FontKind::Outline,
            );
            for (position, icon) in ["cancel", "copy", "add"].iter().enumerate() {
                let bounds = self.header_button(*card, position);
                list.color = styles.get("logici").color("imageUpColor").unwrap();
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(icon).unwrap(),
                    [
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                    ],
                );
            }
            for part in &element.layout.parts {
                let bounds = part.bounds(*card, self.scale);
                let center = [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0];
                match &part.cell {
                    Cell::Label(text) | Cell::Parameter(text) => {
                        list.color = WHITE;
                        list.text(text, center, self.scale, 0.0, align::CENTER, FontKind::Default);
                    }
                    Cell::Editor(index) => {
                        self.editors.get_mut(&(*id, *index)).unwrap().draw(list, metrics, 1.0);
                    }
                    Cell::Button(index) | Cell::Picker(index) => {
                        let picker = matches!(part.cell, Cell::Picker(_));
                        let hit = if picker { Hit::Picker(*id, *index) } else { Hit::Field(*id, *index) };
                        let state = if self.pressed == Some(hit) { "down" }
                            else if hover == Some(hit) { "over" } else { "up" };
                        list.cursor_hit(bounds.rect(), Cursor::Hand);
                        styles.get("logict").drawable(state).unwrap()
                            .draw_tinted(list, bounds, self.scale, color, 1.0);
                        list.color = WHITE;
                        if picker {
                            crate::ui::icon_draw::centered_font(
                                list, icon_code("pencilSmall").unwrap(), icon_font("pencilSmall"), center,
                            );
                        } else {
                            let label = statement_editor::choice_label(
                                &element.statement, *index, &element.statement.fields[*index],
                                bundle, self.localized,
                            );
                            if matches!(element.statement.opcode.as_str(),
                                "control" | "setrule" | "message" | "cutscene" | "effect" | "fetch")
                            {
                                let margin = if matches!(element.statement.opcode.as_str(),
                                    "setrule" | "effect" | "fetch") { 5.0 * self.scale } else { 0.0 };
                                list.text_wrapped(label, center, bounds.width - 2.0 * margin, self.scale,
                                    align::CENTER, FontKind::Default);
                            } else {
                                list.text(label, center, self.scale, 0.0, align::CENTER, FontKind::Default);
                            }
                        }
                    }
                }
            }
            if element.statement.opcode == "jump" {
                let node = self.jump_node(*card);
                list.color = if hover == Some(Hit::Jump(*id)) { Pal::PLACE } else { WHITE };
                list.sprite(
                    "logic-node",
                    node.x + node.width / 2.0,
                    node.y + node.height / 2.0,
                    node.width,
                    node.height,
                    0.0,
                );
            }
        }
        let mut jumps: Vec<_> = self.statements.iter()
            .filter(|element| element.statement.opcode == "jump")
            .collect();
        jumps.sort_by_key(|element| hover == Some(Hit::Jump(element.id)));
        for element in jumps {
            let selecting = self.connecting == Some(element.id);
            let destination = if selecting {
                self.hovered()
            } else {
                element.destination
            };
            if destination.is_none() && !selecting {
                continue;
            }
            let source = cards.iter().find(|(id, _)| *id == element.id).unwrap().1;
            let node = self.jump_node(source);
            let from = [node.x + node.width / 2.0, node.y + node.height / 2.0];
            let to = match destination {
                Some(destination) => {
                    let card = cards.iter().find(|(id, _)| *id == destination).unwrap().1;
                    [card.x + card.width, card.y + card.height / 2.0]
                }
                None => [self.pointer[0] + node.width / 2.0, self.pointer[1] + node.height / 2.0],
            };
            if to[1] == from[1] {
                continue;
            }
            let height = element.jump_height;
            let dy = (to[1] - from[1]).signum() * height * 0.5;
            list.color = if hover == Some(Hit::Jump(element.id)) { Pal::PLACE } else { WHITE };
            list.stroke = 4.0 * self.scale;
            let a = [from[0] + height, from[1] + dy];
            let b = [from[0] + height, to[1] - dy];
            let mut intersection = Vec2::new(0.0, 0.0);
            if Intersector::intersect_segments(
                Vec2::new(from[0], from[1]),
                Vec2::new(a[0], a[1]),
                Vec2::new(to[0], to[1]),
                Vec2::new(b[0], b[1]),
                Some(&mut intersection),
            ) {
                list.line(from, [intersection.x, intersection.y]);
                list.line([intersection.x, intersection.y], to);
            } else {
                list.line(from, a);
                list.line(a, b);
                list.line(b, to);
            }
            list.sprite(
                "logic-node",
                to[0] + 7.5 * self.scale,
                to[1],
                -30.0 * self.scale,
                30.0 * self.scale,
                0.0,
            );
        }
        list.pop_clip();
        if let Some(selection) = &self.selection {
            let pane = selection.pane(self.screen, self.scale);
            list.color = WHITE;
            list.nine_patch("pane-solid", pane.rect(), self.scale);
            list.push_clip(pane.rect());
            self.draw_choices(list, bundle, styles, selection, pane);
            list.pop_clip();
        }
        if let Some(sounds) = &self.sounds {
            sounds.draw(list, bundle, styles, self);
        }
        list.reset();
    }
    /// Group equal-destination curves, then allocate nested intervals before
    /// their enclosing interval, as DragLayout.setJumpHeights does upstream.
    pub fn jump_lanes(&self) -> BTreeMap<StatementId, usize> {
        #[derive(Clone)]
        struct Curve {
            begin: usize,
            end: usize,
            flipped: bool,
            lane: Option<usize>,
        }
        let mut before = BTreeMap::<usize, Curve>::new();
        let mut after = BTreeMap::<usize, Curve>::new();
        for (index, element) in self.statements.iter().enumerate() {
            if let Some(destination) = element.destination {
                let end = self.index(destination);
                let flipped = index >= end;
                let curve = Curve {
                    begin: index.min(end),
                    end: index.max(end),
                    flipped,
                    lane: None,
                };
                let map = if flipped { &mut after } else { &mut before };
                let key = if flipped { curve.begin } else { curve.end };
                if let Some(previous) = map.get(&key) {
                    if (flipped && previous.end >= curve.end)
                        || (!flipped && previous.begin <= curve.begin)
                    {
                        continue;
                    }
                }
                map.insert(key, curve);
            }
        }
        let mut curves: Vec<_> = before.values().chain(after.values()).cloned().collect();
        curves.sort_by_key(|c| c.begin);
        fn lane(index: usize, curves: &mut [Curve], occupants: &[(usize, usize)]) -> usize {
            if let Some(lane) = curves[index].lane {
                return lane;
            }
            let end = curves[index].end;
            let mut nested = occupants.to_vec();
            let mut minimum = 0;
            for next in index + 1..curves.len() {
                if curves[next].end > end {
                    continue;
                }
                let begin = curves[next].begin;
                nested.retain(|(end, _)| *end > begin);
                let height = lane(next, curves, &nested);
                nested.push((curves[next].end, height));
                minimum = minimum.max(height + 1);
            }
            while occupants.iter().any(|(_, height)| *height == minimum) {
                minimum += 1;
            }
            curves[index].lane = Some(minimum);
            minimum
        }
        let mut occupants = Vec::new();
        for index in 0..curves.len() {
            occupants.retain(|(end, _)| *end > curves[index].begin);
            let height = lane(index, &mut curves, &occupants);
            occupants.push((curves[index].end, height));
        }
        for curve in curves {
            if curve.flipped {
                after.insert(curve.begin, curve);
            } else {
                before.insert(curve.end, curve);
            }
        }
        let mut result = BTreeMap::new();
        for (index, element) in self.statements.iter().enumerate() {
            if let Some(destination) = element.destination {
                let target = self.index(destination);
                let representative = if index >= target {
                    &after[&target]
                } else {
                    &before[&target]
                };
                result.insert(element.id, representative.lane.unwrap());
            }
        }
        result
    }
}

// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java (dropShadow)
fn statement_shadow(list: &mut DrawList, card: Bounds) {
    let center = alpha(Color::BLACK, 0.9);
    let x1 = card.x + 2.5;
    let x2 = card.x + card.width - 2.5;
    let y1 = card.y + 2.5;
    let y2 = card.y + card.height - 2.5;
    list.color = center;
    list.rect(x1, y1, x2 - x1, y2 - y1);
    let bx1 = x1 - 10.0;
    let bx2 = x2 + 10.0;
    let by1 = y1 - 10.0;
    let by2 = y2 + 10.0;
    list.color = WHITE;
    for points in [
        [[x1, y1], [bx1, by1], [bx2, by1], [x2, y1]],
        [[x2, y1], [bx2, by1], [bx2, by2], [x2, y2]],
        [[x1, y2], [bx1, by2], [bx2, by2], [x2, y2]],
        [[x1, y1], [bx1, by1], [bx1, by2], [x1, y2]],
    ] {
        list.textured_quad("white", points, [center, Color::CLEAR, Color::CLEAR, center]);
    }
}
