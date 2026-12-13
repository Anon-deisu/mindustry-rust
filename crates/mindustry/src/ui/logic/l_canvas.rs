// Source: core/src/mindustry/logic/LCanvas.java
// Source: Arc/arc-core/src/arc/scene/ui/TextField.java
mod tooltips;

use super::statement_editor::{self, StatementField};
use crate::{
    arc::{
        math::geom::{Intersector, Vec2},
        scene::ui::text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldInput, TextFieldStyle,
            next_focus,
        },
    },
    graphics::{
        Layer, Pal,
        draw::{DrawList, FontKind, align},
    },
    logic::{LAssembler, LParser, LStatement, ParseError},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, alpha},
        fonts::icon_code,
    },
};
use std::collections::{BTreeMap, HashSet};

pub const MAX_INSTRUCTIONS: usize = crate::logic::LExecutor::MAX_INSTRUCTIONS;
const ALIGN_VALUES: &[&str] = &[
    "@topLeft", "@top", "@topRight",
    "@left", "@center", "@right",
    "@bottomLeft", "@bottom", "@bottomRight",
];
// The public fields of Layer.java, in declaration order for SetMarkerStatement.
const DRAW_LAYERS: &[(&str, f32)] = &[
    ("min", Layer::MIN), ("background", Layer::BACKGROUND), ("floor", Layer::FLOOR),
    ("scorch", Layer::SCORCH), ("debris", Layer::DEBRIS), ("blockUnder", Layer::BLOCK_UNDER),
    ("block", Layer::BLOCK), ("blockCracks", Layer::BLOCK_CRACKS),
    ("blockAfterCracks", Layer::BLOCK_AFTER_CRACKS), ("blockAdditive", Layer::BLOCK_ADDITIVE),
    ("blockProp", Layer::BLOCK_PROP), ("blockOver", Layer::BLOCK_OVER),
    ("blockBuilding", Layer::BLOCK_BUILDING), ("turret", Layer::TURRET),
    ("turretHeat", Layer::TURRET_HEAT), ("groundUnit", Layer::GROUND_UNIT),
    ("power", Layer::POWER), ("legUnit", Layer::LEG_UNIT), ("darkness", Layer::DARKNESS),
    ("plans", Layer::PLANS), ("flyingUnitLow", Layer::FLYING_UNIT_LOW),
    ("bullet", Layer::BULLET), ("effect", Layer::EFFECT), ("flyingUnit", Layer::FLYING_UNIT),
    ("overlayUI", Layer::OVERLAY_UI), ("buildBeam", Layer::BUILD_BEAM),
    ("shields", Layer::SHIELDS), ("weather", Layer::WEATHER), ("light", Layer::LIGHT),
    ("playerName", Layer::PLAYER_NAME), ("fogOfWar", Layer::FOG_OF_WAR),
    ("space", Layer::SPACE), ("end", Layer::END), ("endPixeled", Layer::END_PIXELED),
    ("max", Layer::MAX),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct StatementId(u64);

#[derive(Clone, Debug)]
pub struct StatementElem {
    pub id: StatementId,
    pub statement: LStatement,
    pub destination: Option<StatementId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CanvasAction {
    AddAt(usize),
    SelectEffect(StatementId),
    SelectContent(StatementId),
    EffectColor(StatementId),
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
    EffectColor(StatementId),
    ContentSelect(StatementId),
    ValueSelect(StatementId, usize),
    Jump(StatementId),
    Choice(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChoiceKind {
    Parameter,
    Character,
    Alignment,
    Layer,
}

struct Selection {
    statement: StatementId,
    field: usize,
    kind: ChoiceKind,
    values: Vec<String>,
    scroll: f32,
    anchor: Bounds,
    columns: usize,
    cell: [f32; 2],
    opening: f32,
    closing: Option<f32>,
}

#[derive(Default)]
struct WorldLayout {
    height: f32,
    fields: Vec<Bounds>,
    labels: Vec<(&'static str, [f32; 2])>,
}

impl Selection {
    fn height(&self, scale: f32) -> f32 {
        self.values.len().div_ceil(self.columns) as f32 * self.cell[1] * scale
    }
}

struct Drag {
    statement: StatementId,
    address: usize,
    grab: [f32; 2],
    insert: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragButton {
    Left,
    Right,
    Middle,
}

pub struct LCanvas {
    pub statements: Vec<StatementElem>,
    pub effect_entries: crate::logic::logic_fx::LogicFxRef,
    pub privileged: bool,
    pub localized: bool,
    pub logic_unit_build: bool,
    pub logic_unit_deconstruct: bool,
    pub permanent_statuses: HashSet<String>,
    pub scroll: f32,
    status_names: HashSet<String>,
    next_id: u64,
    bounds: Bounds,
    screen: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    focused: Option<(StatementId, usize)>,
    selection: Option<Selection>,
    drag_button: Option<DragButton>,
    dragging: Option<Drag>,
    connecting: Option<StatementId>,
    jump_heights: BTreeMap<StatementId, f32>,
    editors: BTreeMap<(StatementId, usize), TextField>,
    text_style: TextFieldStyle,
    op_equals_width: f32,
    world_tokens: BTreeMap<&'static str, (String, f32)>,
    tooltip_cache: tooltips::TooltipCache,
    content_tabs: BTreeMap<StatementId, usize>,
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
            permanent_statuses: HashSet::new(),
            scroll: 0.0,
            status_names: HashSet::new(),
            next_id: 0,
            bounds: Bounds::default(),
            screen: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            focused: None,
            selection: None,
            drag_button: None,
            dragging: None,
            connecting: None,
            jump_heights: BTreeMap::new(),
            editors: BTreeMap::new(),
            text_style: TextFieldStyle::default(),
            op_equals_width: 0.0,
            world_tokens: ["of", "x", "y", "w", "h", "block-unit", "flag"]
                .map(|key| (key, (key.into(), 0.0))).into(),
            tooltip_cache: Default::default(),
            content_tabs: BTreeMap::new(),
        }
    }
}
impl LCanvas {
    fn fields(&self, statement: &LStatement) -> Vec<StatementField> {
        let mut fields = statement_editor::fields_with_effects(statement, &self.effect_entries.borrow());
        if statement.opcode == "makemarker" {
            fields[0].choices = vec![
                "shapeText", "point", "shape", "text", "line", "texture", "quad", "light",
            ];
        }
        if statement.opcode == "status" && statement.fields[1].strip_prefix("@status-")
            .is_some_and(|name| self.permanent_statuses.contains(name))
        {
            fields.retain(|field| field.index != 3);
        }
        fields
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for field in self.editors.values_mut() { field.cancel_native_repeat(field_id); }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if self.has_popup() { return None; }
        self.focused.and_then(|key| self.editors.get(&key))
            .filter(|field| field.focused())
            .map(TextField::instance_id)
    }

    pub(crate) fn composing(&self) -> bool {
        self.focused.is_some_and(|key| self.editors[&key].composition.is_some())
    }

    // Dialog.show/hide temporarily transfers keyboard focus. Keep the field key
    // for restoration, but never carry SDL's candidate selection across fields.
    pub(crate) fn set_keyboard_active(&mut self, active: bool, metrics: &impl TextMetrics) {
        if let Some(key) = self.focused {
            let field = self.editors.get_mut(&key).unwrap();
            if field.focused() && !active {
                field.text_input(&TextFieldInput::NativeFocusLost, metrics);
            }
            field.set_focused(active);
        }
    }

    pub(crate) fn blur(&mut self, metrics: &impl TextMetrics) {
        self.set_keyboard_active(false, metrics);
        self.focused = None;
    }

    pub(crate) fn set_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
    }

    pub(crate) fn cancel_press(&mut self) {
        self.pressed = None;
        self.drag_button = None;
        self.connecting = None;
        if let Some(drag) = self.dragging.take() {
            self.reorder(drag.statement, drag.address);
        }
    }

    pub fn is_compact(&self) -> bool {
        self.screen[0] < 1080.0 * self.scale
    }
    pub fn target_width(&self) -> f32 {
        if self.is_compact() {
            410.0 * self.scale
        } else {
            (self.screen[0] / self.scale * 0.95 - 80.0).clamp(400.0, 1200.0) * self.scale
        }
    }
    pub fn resize(&mut self, bounds: Bounds, screen: [f32; 2], scale: f32) {
        self.bounds = bounds;
        self.screen = screen;
        self.scale = scale;
        self.clamp_scroll();
    }
    /// Uses the canonical Arc field's glyph layout, UTF-16 buffer and cursor.
    pub fn set_text_style(&mut self, style: TextFieldStyle) {
        self.text_style = style;
    }
    pub fn prepare(&mut self, metrics: &impl TextMetrics) {
        self.op_equals_width = metrics.width(" = ", FontKind::Default, self.scale);
        for (text, width) in self.world_tokens.values_mut() {
            *width = metrics.width(text, FontKind::Default, self.scale);
        }
        for (id, card) in self.cards() {
            let fields = self.fields(&self.statement(id).statement);
            for (position, field) in fields.into_iter().enumerate() {
                let mut bounds = self.field_bounds(&self.statement(id).statement, card, position);
                if let Some(selection) = &mut self.selection
                    && selection.statement == id && selection.field == field.index
                    && selection.closing.is_none()
                {
                    selection.anchor = if selection.kind == ChoiceKind::Parameter {
                        bounds
                    } else {
                        Bounds::new(bounds.x + bounds.width - 40.0 * self.scale, bounds.y,
                            40.0 * self.scale, bounds.height)
                    };
                }
                if field.button || !field.choices.is_empty() {
                    continue;
                }
                let key = (id, field.index);
                if Self::has_accessory(&self.statement(id).statement, field.index) { bounds.width -= 40.0 * self.scale; }
                let value = self.statement(id).statement.fields[field.index].clone();
                let editor = self
                    .editors
                    .entry(key)
                    .or_insert_with(|| TextField::new(&value, metrics));
                editor.scale = self.scale;
                editor.style = self.text_style.clone();
                editor.set_bounds(bounds, metrics);
                editor.prepare(metrics);
            }
        }
        self.editors
            .retain(|(id, _), _| self.statements.iter().any(|element| element.id == *id));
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
                TextFieldCommand::TraverseFocus { backwards } => self.traverse(key, backwards),
                TextFieldCommand::Typed(_) => {}
                command => commands.push(command),
            }
        }
        (!commands.is_empty()).then_some(CanvasAction::TextField(commands))
    }
    fn traverse(&mut self, current: (StatementId, usize), backwards: bool) {
        let fields: Vec<_> = self
            .statements
            .iter()
            .flat_map(|element| {
                self.fields(&element.statement)
                    .into_iter()
                    .filter(|field| !field.button && field.choices.is_empty())
                    .map(move |field| (element.id, field.index))
            })
            .map(|id| {
                let field = &self.editors[&id];
                TextFieldFocusTarget {
                    id,
                    position: [field.bounds.x, field.bounds.y],
                    visible: true,
                    disabled: field.disabled,
                    focus_traversal: field.focus_traversal,
                }
            })
            .collect();
        let bounds = self.editors[&current].bounds;
        if let Some(next) = next_focus(current, [bounds.x, bounds.y], &fields, backwards) {
            self.editors.get_mut(&current).unwrap().set_focused(false);
            self.focused = Some(next);
            self.editors.get_mut(&next).unwrap().set_focused(true);
        }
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
    fn address(&self, id: StatementId) -> usize {
        // DragLayout only refreshes the labels of children still in the layout.
        if let Some(drag) = &self.dragging {
            if drag.statement == id {
                return drag.address;
            }
        }
        self.index(id)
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
        if statement.opcode == "jump" {
            self.jump_heights.insert(id, 60.0);
        }
        self.statements.insert(
            at,
            StatementElem {
                id,
                statement,
                destination: None,
            },
        );
        id
    }
    pub fn copy(&mut self, id: StatementId) -> Result<Option<StatementId>, ParseError> {
        let index = self.index(id);
        let destination = self.statements[index].destination;
        if self.statements[index].statement.opcode == "jump" {
            self.statements[index].statement.fields[0] = self.destination_field(destination);
        }
        let Some(mut statement) = self.statements[index].statement.copy(&self.status_names)? else {
            return Ok(None);
        };
        if statement.opcode == "jump" {
            let target: i32 = statement.fields[0].parse().unwrap();
            if target > index as i32 {
                statement.fields[0] = target.wrapping_add(1).to_string();
            }
        }
        let copy = self.add_at(index + 1, statement);
        self.setup_jump(index + 1);
        Ok(Some(copy))
    }
    fn copy_action(&mut self, id: StatementId) -> Option<CanvasAction> {
        self.copy(id).err().map(|error| CanvasAction::TextError(error.to_string()))
    }
    fn setup_jump(&mut self, index: usize) {
        if self.statements[index].statement.opcode == "jump" {
            let target: i32 = self.statements[index].statement.fields[0].parse().unwrap();
            self.statements[index].destination = self.statements.get(target as usize).map(|s| s.id);
        }
    }
    pub fn remove(&mut self, id: StatementId) {
        self.clear_interaction();
        self.statements.remove(self.index(id));
        self.jump_heights.remove(&id);
        self.editors.retain(|(statement, _), _| *statement != id);
        self.content_tabs.remove(&id);
        for statement in &mut self.statements {
            if statement.destination == Some(id) {
                statement.destination = None;
            }
        }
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
        self.clear_interaction();
        self.statements.clear();
        self.jump_heights.clear();
        self.editors.clear();
        self.content_tabs.clear();
        self.scroll = 0.0;
    }
    fn clear_interaction(&mut self) {
        self.clear_tooltips();
        self.cancel_press();
        if let Some(key) = self.focused.take() {
            self.editors.get_mut(&key).unwrap().set_focused(false);
        }
        self.selection = None;
    }
    fn destination_field(&self, destination: Option<StatementId>) -> String {
        match destination {
            Some(id) => self.index(id).to_string(),
            None => "-1".into(),
        }
    }
    pub fn save(&self) -> String {
        let statements: Vec<_> = self
            .statements
            .iter()
            .map(|element| {
                let mut statement = element.statement.clone();
                if statement.opcode == "jump" {
                    statement.fields[0] = self.destination_field(element.destination);
                }
                statement
            })
            .collect();
        LAssembler::write(&statements)
    }
    pub fn load(&mut self, text: &str) -> Result<(), ParseError> {
        let parsed = LAssembler::read(text, self.privileged, self.status_names.clone())?;
        self.load_statements(parsed);
        Ok(())
    }
    pub fn load_parser(&mut self, parser: LParser) -> Result<(), ParseError> {
        self.status_names = parser.status_names.clone();
        self.load_statements(parser.parse()?);
        Ok(())
    }
    fn load_statements(&mut self, mut parsed: Vec<LStatement>) {
        parsed.truncate(MAX_INSTRUCTIONS);
        self.clear_statements();
        for statement in parsed {
            self.add_at(self.statements.len(), statement);
        }
        for index in 0..self.statements.len() {
            self.setup_jump(index);
        }
    }
    pub fn set_field(&mut self, id: StatementId, field: usize, text: &str) {
        self.statement_mut(id).statement.fields[field] = LStatement::sanitize(text);
    }
    pub fn choose(&mut self, id: StatementId, field: usize, value: &str) {
        let before = self.statement(id).statement.fields.clone();
        statement_editor::choose(&mut self.statement_mut(id).statement, field, value);
        let after = self.statement(id).statement.fields.clone();
        // These selectors rebuild the input actors from the retained statement fields.
        let rebuild = matches!(
            (self.statement(id).statement.opcode.as_str(), field),
            ("jump" | "select", 1) | ("op" | "setrule", 0)
        );
        if field == 0 && self.statement(id).statement.opcode == "setrule" {
            // SetRuleStatement.rebuild detaches the selector button from the scene.
            self.selection = None;
        }
        self.editors
            .retain(|(statement, index), _| *statement != id || (!rebuild && before[*index] == after[*index]));
        self.focused = self.focused.filter(|key| self.editors.contains_key(key));
        self.clamp_scroll();
    }
    fn columns(&self) -> usize {
        ((self.target_width() - 16.0 * self.scale) / (200.0 * self.scale)) as usize
    }
    fn height(&self, element: &StatementElem) -> f32 {
        if element.statement.opcode == "jump" {
            return (49.0 + 64.0) * self.scale;
        }
        if element.statement.opcode == "op" {
            return self.operation_layout(&element.statement).0;
        }
        if let Some(layout) = self.world_layout(&element.statement) {
            return layout.height;
        }
        let count = self.fields(&element.statement).len();
        (49.0 + count.div_ceil(self.columns()) as f32 * 64.0) * self.scale
    }
    fn total_height(&self) -> f32 {
        self.statements
            .iter()
            .map(|s| self.height(s) + 10.0 * self.scale)
            .sum()
    }
    fn clamp_scroll(&mut self) {
        self.scroll = self
            .scroll
            .clamp(0.0, (self.total_height() - self.bounds.height).max(0.0));
    }
    fn card_x(&self) -> f32 {
        self.bounds.x + (self.bounds.width - self.target_width()) * 0.5
            - if self.is_compact() { 0.0 } else { 25.0 * self.scale }
    }
    fn cards(&self) -> Vec<(StatementId, Bounds)> {
        let width = self.target_width();
        let x = self.card_x();
        let mut y = self.bounds.y + self.bounds.height + self.scroll;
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
            card.x + card.width - 15.0 * self.scale,
            card.y + 9.0 * self.scale,
            30.0 * self.scale,
            30.0 * self.scale,
        )
    }
    // OperationStatement uses a left-aligned WrapTable. Bounds are relative
    // to the top left of the card, in visual order, including the gap for " = ".
    fn operation_layout(&self, statement: &LStatement) -> (f32, [Bounds; 4]) {
        let mut bounds = [Bounds::default(); 4];
        let left = 8.0 * self.scale;
        let right = self.target_width() - left;
        let mut x = left;
        let mut top = 40.0 * self.scale;
        let mut row_start = 0;
        let mut row_height = 0.0_f32;
        let height = 40.0 * self.scale;
        for (i, field) in self.fields(statement).iter().enumerate() {
            let (width, pad) = if field.index == 0 { (64.0, 4.0) } else { (180.0, 2.0) };
            let width = width * self.scale;
            let pad = pad * self.scale;
            let cell_width = width + 2.0 * pad;
            if x + cell_width > right {
                top += row_height;
                row_start = i;
                row_height = 0.0;
                x = left;
            }
            row_height = row_height.max(height + 2.0 * pad);
            bounds[i] = Bounds::new(x + pad, 0.0, width, height);
            for cell in &mut bounds[row_start..=i] {
                cell.y = -top - (row_height + height) / 2.0;
            }
            x += cell_width;
            if field.index == 1 {
                x += self.op_equals_width;
            }
        }
        (top + row_height + 11.0 * self.scale, bounds)
    }
    // LStatement.fields keeps a named parameter and its editor in one subtable.
    // The equals sign, flag and block/unit captions are separate WrapTable cells.
    fn world_layout(&self, statement: &LStatement) -> Option<WorldLayout> {
        let opcode = statement.opcode.as_str();
        if !matches!(opcode, "setrule" | "getflag" | "setflag") {
            return None;
        }
        let mut layout = WorldLayout::default();
        let s = self.scale;
        let compact = self.is_compact();
        let left = 8.0 * s;
        let right = self.target_width() - left;
        let mut x = left;
        let mut top = 40.0 * s;
        // Only the leading rule button has 4 units of padding instead of 2.
        let mut row = (if opcode == "setrule" { 48.0 } else { 44.0 }) * s;
        let mut place = |width: f32| {
            if x > left && x + width > right {
                x = left;
                top += row;
                row = 44.0 * s;
            }
            let origin = [x, -top - row / 2.0];
            x += width;
            origin
        };
        for field in self.fields(statement) {
            let (x, y, width) = match (opcode, field.index) {
                ("setrule", 0) => {
                    let [x, y] = place(168.0 * s);
                    (x + 4.0 * s, y, 160.0)
                }
                ("setrule", 2..) => {
                    if field.index == 2 && statement.fields[0] == "mapArea" {
                        layout.labels.push((" = ", place(self.op_equals_width)));
                    }
                    let label_width = self.world_tokens[field.label].1;
                    let cell_width = if compact { 198.0 } else { 202.0 };
                    let [x, y] = place(label_width + cell_width * s);
                    let (label_x, field_x) = if compact {
                        (x + 186.0 * s, x + 2.0 * s)
                    } else {
                        (x + 10.0 * s, x + 12.0 * s + label_width)
                    };
                    layout.labels.push((field.label, [label_x, y]));
                    (field_x, y, 180.0)
                }
                _ => {
                    if field.index == 1 {
                        if opcode == "setrule"
                            && matches!(statement.fields[0].as_str(), "ban" | "unban")
                        {
                            let width = self.world_tokens["block-unit"].1;
                            layout.labels.push(("block-unit", place(width)));
                        } else {
                            layout.labels.push((" = ", place(self.op_equals_width)));
                        }
                        if opcode == "getflag" {
                            layout.labels.push(("flag", place(self.world_tokens["flag"].1)));
                        }
                    }
                    let width = match (opcode, compact) {
                        ("setrule", _) => 180.0,
                        (_, true) => 100.0,
                        (_, false) => 190.0,
                    };
                    let [x, y] = place((width + 4.0) * s);
                    (x + 2.0 * s, y, width)
                }
            };
            layout.fields.push(Bounds::new(x, y - 20.0 * s, width * s, 40.0 * s));
        }
        layout.height = top + row + 11.0 * s;
        Some(layout)
    }
    fn field_bounds(&self, statement: &LStatement, card: Bounds, position: usize) -> Bounds {
        if let Some(layout) = self.world_layout(statement) {
            let mut bounds = layout.fields[position];
            bounds.x += card.x;
            bounds.y += card.y + card.height;
            return bounds;
        }
        if statement.opcode == "op" {
            let mut bounds = self.operation_layout(statement).1[position];
            bounds.x += card.x;
            bounds.y += card.y + card.height;
            return bounds;
        }
        // JumpStatement.useWrapping is false. Leave room at the right for the node.
        if statement.opcode == "jump" {
            let operand = if self.is_compact() { 140.0 } else { 180.0 };
            let (x, width) = if statement.fields[1] == "always" {
                (12.0, 90.0)
            } else {
                match position {
                    0 => (8.0, operand),
                    1 => (operand + 14.0, 48.0),
                    2 => (operand + 68.0, operand),
                    _ => unreachable!(),
                }
            };
            return Bounds::new(
                card.x + x * self.scale,
                card.y + 15.0 * self.scale,
                width * self.scale,
                40.0 * self.scale,
            );
        }
        let width = (card.width - 16.0 * self.scale) / self.columns() as f32;
        Bounds::new(
            card.x + 8.0 * self.scale + (position % self.columns()) as f32 * width,
            card.y + card.height - (96.0 + (position / self.columns()) as f32 * 64.0) * self.scale,
            width - 8.0 * self.scale,
            38.0 * self.scale,
        )
    }
    pub fn content_field(statement: &LStatement) -> Option<usize> {
        match statement.opcode.as_str() {
            "sensor" => Some(2),
            "setprop" | "ubind" => Some(0),
            "status" => Some(1),
            _ => None,
        }
    }
    pub fn color_field(statement: &LStatement) -> Option<usize> {
        match statement.opcode.as_str() {
            "effect" => Some(4),
            "draw" if statement.fields[0] == "col" => Some(1),
            "setmarker" if statement.fields[0] == "color" => Some(2),
            "setmarker" if statement.fields[0] == "colori" => Some(3),
            _ => None,
        }
    }
    fn has_accessory(statement: &LStatement, field: usize) -> bool {
        Self::color_field(statement) == Some(field)
            || Self::content_field(statement) == Some(field)
            || Self::value_picker(statement, field).is_some()
    }
    fn value_picker(statement: &LStatement, field: usize) -> Option<ChoiceKind> {
        match (statement.opcode.as_str(), field) {
            ("printchar", 0) => Some(ChoiceKind::Character),
            ("draw", 3) if statement.fields[0] == "print" => Some(ChoiceKind::Alignment),
            ("setmarker", 2) => match statement.fields[0].as_str() {
                "textAlign" | "lineAlign" => Some(ChoiceKind::Alignment),
                "drawLayer" => Some(ChoiceKind::Layer),
                _ => None,
            },
            _ => None,
        }
    }
    fn show_value_picker(&mut self, id: StatementId, field: usize) {
        let statement = &self.statement(id).statement;
        let kind = Self::value_picker(statement, field).unwrap();
        let (columns, cell, values) = match kind {
            ChoiceKind::Character => (8, [32.0, 32.0], (32..127).map(|n| n.to_string()).collect()),
            ChoiceKind::Alignment => {
                let aligns = if statement.fields[0] == "lineAlign" { &ALIGN_VALUES[3..6] } else { ALIGN_VALUES };
                (3, [150.0, 40.0], aligns.iter().map(|name| (*name).to_owned()).collect())
            }
            ChoiceKind::Layer => (1, [240.0, 40.0], DRAW_LAYERS.iter().map(|(name, _)| (*name).to_owned()).collect()),
            ChoiceKind::Parameter => unreachable!(),
        };
        let position = self.fields(statement).iter().position(|entry| entry.index == field).unwrap();
        let card = self.cards().into_iter().find(|(other, _)| *other == id).unwrap().1;
        self.selection = Some(Selection {
            statement: id, field, kind, values, scroll: 0.0,
            anchor: self.effect_color_button(self.field_bounds(statement, card, position)),
            columns, cell, opening: 0.0, closing: None,
        });
    }
    pub fn content_selection_bounds(&self, id: StatementId) -> Bounds {
        let statement = &self.statement(id).statement;
        let field = Self::content_field(statement).unwrap();
        let position = self.fields(statement).iter().position(|entry| entry.index == field).unwrap();
        let card = self.cards().into_iter().find(|(other, _)| *other == id).unwrap().1;
        self.effect_color_button(self.field_bounds(statement, card, position))
    }
    pub fn content_tab(&self, id: StatementId) -> usize {
        self.content_tabs.get(&id).copied().unwrap_or(0)
    }
    pub fn set_content_tab(&mut self, id: StatementId, tab: usize) {
        self.content_tabs.insert(id, tab);
    }
    fn effect_color_button(&self, bounds: Bounds) -> Bounds {
        Bounds::new(bounds.x + bounds.width - 40.0 * self.scale, bounds.y,
            40.0 * self.scale, bounds.height)
    }
    fn selection_frame(&self) -> Bounds {
        let selection = self.selection.as_ref().unwrap();
        let padding = 8.0 * self.scale;
        let width = (selection.cell[0] * selection.columns as f32 * self.scale + padding)
            .min(self.screen[0]);
        let height = (selection.height(self.scale) + padding).min(self.screen[1]);
        let anchor = selection.anchor;
        Bounds::new(
            (anchor.x + (anchor.width - width) / 2.0).clamp(0.0, self.screen[0] - width),
            (anchor.y + (anchor.height - height) / 2.0).clamp(0.0, self.screen[1] - height),
            width,
            height,
        )
    }
    fn selection_pane(&self) -> Bounds {
        let frame = self.selection_frame();
        let margin = 4.0 * self.scale;
        Bounds::new(
            frame.x + margin, frame.y + margin,
            frame.width - 2.0 * margin, frame.height - 2.0 * margin,
        )
    }
    fn choice_bounds(&self, index: usize) -> Bounds {
        let pane = self.selection_pane();
        let selection = self.selection.as_ref().unwrap();
        let [w, h] = selection.cell.map(|size| size * self.scale);
        Bounds::new(
            pane.x + (index % selection.columns) as f32 * w,
            pane.y + pane.height + selection.scroll - (index / selection.columns + 1) as f32 * h,
            w,
            h,
        )
    }
    fn hide_selection(&mut self) {
        self.pressed = None;
        self.selection.as_mut().unwrap().closing = Some(0.0);
    }
    pub(crate) fn closing_over_pointer(&self) -> bool {
        self.selection.as_ref().is_some_and(|selection| selection.closing.is_some())
            && self.selection_frame().contains(self.pointer[0], self.pointer[1])
    }
    fn hit(&self) -> Option<Hit> {
        let has = |bounds: Bounds| bounds.contains(self.pointer[0], self.pointer[1]);
        if let Some(selection) = &self.selection && selection.closing.is_none() {
            if has(self.selection_pane()) {
                for index in 0..selection.values.len() {
                    if has(self.choice_bounds(index)) {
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
            for (position, field) in self.fields(&element.statement)
                .iter()
                .enumerate()
            {
                let bounds = self.field_bounds(&element.statement, card, position);
                if Self::color_field(&element.statement) == Some(field.index) && has(self.effect_color_button(bounds)) {
                    return Some(Hit::EffectColor(id));
                }
                if Self::content_field(&element.statement) == Some(field.index) && has(self.effect_color_button(bounds)) {
                    return Some(Hit::ContentSelect(id));
                }
                if Self::value_picker(&element.statement, field.index).is_some() && has(self.effect_color_button(bounds)) {
                    return Some(Hit::ValueSelect(id, field.index));
                }
                if has(bounds) {
                    return Some(Hit::Field(id, field.index));
                }
            }
        }
        None
    }
    fn hovered(&self) -> Option<StatementId> {
        if !self.bounds.contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        let has = |bounds: Bounds| bounds.contains(self.pointer[0], self.pointer[1]);
        self.cards()
            .into_iter()
            .rev()
            .find(|(id, card)| {
                has(*card)
                    || (self.statement(*id).statement.opcode == "jump" && has(self.jump_node(*card)))
            })
            .map(|(id, _)| id)
    }
    fn move_drag(&mut self) {
        if let Some(drag) = &self.dragging {
            let top = self.pointer[1] - drag.grab[1] + self.height(self.statement(drag.statement));
            let mut y = self.bounds.y + self.bounds.height + self.scroll;
            let mut rows = self.statements.iter().filter(|s| s.id != drag.statement)
                .enumerate().peekable();
            let mut insert = 0;
            while let Some((index, element)) = rows.next() {
                y -= self.height(element);
                let next_top = y - 10.0 * self.scale;
                if top < y && rows.peek().is_none_or(|(_, next)| top > next_top - self.height(next)) {
                    insert = index + 1;
                    break;
                }
                y = next_top;
            }
            self.dragging.as_mut().unwrap().insert = insert;
        }
    }
    pub fn update(&mut self, delta_ticks: f32) {
        if let Some(selection) = &mut self.selection {
            selection.opening = (selection.opening + delta_ticks / 60.0).min(0.3);
        }
        if let Some(Selection { closing: Some(elapsed), .. }) = &mut self.selection {
            *elapsed += delta_ticks / 60.0;
            if *elapsed >= 0.3 {
                self.selection = None;
            }
        }
        if self.dragging.is_some() || self.connecting.is_some() {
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
        let (base, step) = if self.screen[0] < self.screen[1] {
            (20.0, 8.0)
        } else {
            (40.0, 10.0)
        };
        let mut lanes = self.jump_lanes();
        if let Some(source) = self.connecting {
            lanes.insert(source, 0);
        }
        let decay = 0.9_f32.powf(delta_ticks);
        for (id, lane) in lanes {
            let target = (base + lane as f32 * step) * self.scale;
            let height = self.jump_heights.get_mut(&id).unwrap();
            *height = target + (*height - target) * decay;
        }
    }
    pub fn input(&mut self, event: UiInput, metrics: &impl TextMetrics) -> Option<CanvasAction> {
        self.prepare(metrics);
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                self.move_drag();
                return self.edit_input(&UiInput::PointerMoved { x, y }, metrics);
            }
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                // LStatement.showSelectTable: the full-screen hitter owns this
                // press. Blank space inside the table is not the hitter.
                if self.closing_over_pointer() {
                    return None;
                }
                if self.has_popup()
                    && !self.selection_frame().contains(self.pointer[0], self.pointer[1])
                {
                    self.hide_selection();
                    return None;
                }
                let hit = self.hit();
                let button = match event {
                    UiInput::PointerRightDown => DragButton::Right,
                    UiInput::PointerMiddleDown => DragButton::Middle,
                    _ => DragButton::Left,
                };
                if let (DragButton::Middle, Some(Hit::Header(id))) = (button, hit) {
                    return self.copy_action(id);
                }
                if self.pressed.is_some()
                    || (button != DragButton::Left && !matches!(hit, Some(Hit::Header(_) | Hit::Jump(_))))
                {
                    return None;
                }
                self.pressed = hit;
                if button == DragButton::Left
                    && !self.focused.is_some_and(|(id, index)| hit == Some(Hit::Field(id, index)))
                {
                    self.blur(metrics);
                }
                match self.pressed {
                    Some(Hit::Header(id)) => {
                        self.drag_button = Some(button);
                        let card = self
                            .cards()
                            .into_iter()
                            .find(|(other, _)| *other == id)
                            .unwrap()
                            .1;
                        // Arc's toFront changes the child order seen by saveUI as well.
                        let address = self.index(id);
                        self.reorder(id, self.statements.len() - 1);
                        self.dragging = Some(Drag {
                            statement: id,
                            address,
                            grab: [self.pointer[0] - card.x, self.pointer[1] - card.y],
                            insert: address,
                        });
                    }
                    Some(Hit::Jump(id)) => {
                        self.drag_button = Some(button);
                        self.connect(id, None);
                        self.connecting = Some(id);
                    }
                    Some(Hit::Field(id, index)) => {
                        let field = self.fields(&self.statement(id).statement)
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
                    _ => {}
                }
            }
            UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                let button = match event {
                    UiInput::PointerRightUp => DragButton::Right,
                    UiInput::PointerMiddleUp => DragButton::Middle,
                    _ => DragButton::Left,
                };
                if self.pressed.is_none()
                    || self.drag_button.is_some_and(|active| active != button)
                    || (self.drag_button.is_none() && button != DragButton::Left)
                {
                    return None;
                }
                self.drag_button = None;
                if matches!(self.pressed, Some(Hit::Field(_, _))) {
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
                        Some(Hit::EffectColor(id)) => return Some(CanvasAction::EffectColor(id)),
                        Some(Hit::ContentSelect(id)) => return Some(CanvasAction::SelectContent(id)),
                        Some(Hit::ValueSelect(id, field)) => self.show_value_picker(id, field),
                        Some(Hit::Delete(id)) => self.remove(id),
                        Some(Hit::Copy(id)) => return self.copy_action(id),
                        Some(Hit::Add(id)) => return Some(CanvasAction::AddAt(self.index(id) + 1)),
                        Some(Hit::Field(id, field)) => {
                            if self.statement(id).statement.opcode == "effect" && field == 0 {
                                return Some(CanvasAction::SelectEffect(id));
                            }
                            let statement = &self.statement(id).statement;
                            let toggle = match (statement.opcode.as_str(), field) {
                                ("status" | "playsound", 0) => {
                                    Some(if statement.fields[0] == "true" { "false" } else { "true" })
                                }
                                ("query", 0) => {
                                    Some(if statement.fields[0] == "circle" { "rect" } else { "circle" })
                                }
                                _ => None,
                            };
                            if let Some(value) = toggle {
                                self.choose(id, field, value);
                                return None;
                            }
                            let mut descriptor =
                                self.fields(&self.statement(id).statement)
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
                                let statement = &self.statement(id).statement;
                                let position = self.fields(statement).iter()
                                    .position(|entry| entry.index == field).unwrap();
                                let card = self.cards().into_iter().find(|(other, _)| *other == id).unwrap().1;
                                let (columns, cell) = match (statement.opcode.as_str(), field) {
                                    ("op", 0) => (4, [64.0, 38.0]),
                                    ("setrule" | "fetch" | "message", 0) => (2, [150.0, 38.0]),
                                    ("jump" | "select", 1) => (3, [95.0, 38.0]),
                                    ("draw" | "ucontrol", 0) | ("ulocate", 1) => (2, [120.0, 50.0]),
                                    ("control" | "ulocate", 0) | ("radar" | "uradar", 0..=2) => (2, [110.0, 50.0]),
                                    ("radar" | "uradar", 3) => (2, [100.0, 50.0]),
                                    ("query", 1) => (4, [100.0, 38.0]),
                                    ("cutscene", 0) => (3, [120.0, 40.0]),
                                    ("setmarker", 0) => (3, [140.0, 50.0]),
                                    ("makemarker", 0) => (2, [160.0, 50.0]),
                                    _ => (4, [60.0, 38.0]),
                                };
                                self.selection = Some(Selection {
                                    statement: id,
                                    field,
                                    kind: ChoiceKind::Parameter,
                                    values: descriptor.choices.into_iter().map(str::to_owned).collect(),
                                    scroll: 0.0,
                                    anchor: self.field_bounds(statement, card, position),
                                    columns,
                                    cell,
                                    opening: 0.0,
                                    closing: None,
                                });
                            }
                        }
                        Some(Hit::Choice(index)) => {
                            self.hide_selection();
                            let selection = self.selection.as_ref().unwrap();
                            let value = selection.values[index].clone();
                            let value = if selection.kind == ChoiceKind::Layer {
                                crate::arc::util::floating_decimal::float_to_java_string(DRAW_LAYERS[index].1)
                            } else { value };
                            self.choose(selection.statement, selection.field, &value);
                        }
                        _ => {}
                    }
                }
            }
            UiInput::TextField(TextFieldInput::NativeFocusLost) => {
                self.cancel_press();
                return self.edit_input(&event, metrics);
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
            UiInput::KeyF5 | UiInput::KeyBindingEvent(_) => {}
            UiInput::KeyEscape if self.has_popup() => self.hide_selection(),
            UiInput::KeyEscape => self.clear_interaction(),
            UiInput::Scroll { amount } => {
                if self.has_popup() {
                    let pane = self.selection_pane();
                    let selection = self.selection.as_mut().unwrap();
                    let height = selection.height(self.scale);
                    selection.scroll = (selection.scroll + amount * 40.0 * self.scale)
                        .clamp(0.0, (height - pane.height).max(0.0));
                } else {
                    self.scroll += amount * 40.0 * self.scale;
                    self.clamp_scroll();
                    self.move_drag();
                }
            }
        }
        None
    }
    pub fn has_popup(&self) -> bool {
        self.selection.as_ref().is_some_and(|selection| selection.closing.is_none())
    }
    pub(crate) fn selection_visible(&self) -> bool {
        self.selection.is_some()
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        for (&key, (text, _)) in &mut self.world_tokens {
            let label = if self.localized {
                bundle.get(&format!("name.token.{key}")).unwrap_or(key)
            } else {
                key
            };
            label.clone_into(text);
        }
        self.prepare(metrics);
        let cards = self.cards();
        let hot_node = match self.hit() {
            Some(Hit::Jump(id)) => Some(id),
            _ => None,
        };
        list.push_clip(self.bounds.rect());
        if let Some(drag) = &self.dragging {
            let mut y = self.bounds.y + self.bounds.height + self.scroll;
            for element in self
                .statements
                .iter()
                .filter(|s| s.id != drag.statement)
                .take(drag.insert)
            {
                y -= self.height(element) + 10.0 * self.scale;
            }
            let height = self.height(self.statement(drag.statement));
            list.color = Pal::GRAY;
            list.nine_patch(
                "pane",
                [
                    self.card_x(),
                    y - height,
                    self.target_width(),
                    height,
                ],
                self.scale,
            );
        }
        for (id, card) in &cards {
            let element = self.statement(*id).clone();
            let color = statement_editor::color(&element.statement.opcode);
            list.color = alpha(color, 0.22);
            list.nine_patch("white-pane", card.rect(), self.scale);
            list.color = alpha(color, 0.30);
            let header = self.header(*card);
            list.rect(header.x, header.y, header.width, header.height);
            list.color = color;
            let mut title =
                statement_editor::localized_name(&element.statement.opcode, bundle, self.localized);
            if let Some(destination) = element.destination {
                title.push_str(&format!(" -> {}", self.address(destination)));
            }
            list.text(
                title,
                [card.x + 8.0 * self.scale, header.y + 19.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
            list.text(
                self.address(*id).to_string(),
                [
                    card.x + card.width - 104.0 * self.scale,
                    header.y + 19.0 * self.scale,
                ],
                self.scale,
                0.0,
                align::RIGHT,
                FontKind::Outline,
            );
            for (position, icon) in ["cancel", "copy", "add"].iter().enumerate() {
                let bounds = self.header_button(*card, position);
                list.color = if position > 0 && !self.can_add() {
                    Pal::GRAY
                } else {
                    WHITE
                };
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(icon).unwrap(),
                    [
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                    ],
                );
            }
            if let Some(layout) = self.world_layout(&element.statement) {
                list.color = WHITE;
                for (key, [x, y]) in layout.labels {
                    let text = if key == " = " { key } else { self.world_tokens[key].0.as_str() };
                    list.text(
                        text,
                        [card.x + x, card.y + card.height + y],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
            }
            for (position, field) in self.fields(&element.statement)
                .iter()
                .enumerate()
            {
                self.draw_field(
                    list,
                    bundle,
                    styles,
                    &element,
                    field,
                    self.field_bounds(&element.statement, *card, position),
                    metrics,
                );
            }
            if element.statement.opcode == "jump" {
                let node = self.jump_node(*card);
                list.color = if hot_node == Some(*id) { Pal::PLACE } else { WHITE };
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
        // JumpCurve.act brings the hovered curve in front of shared segments.
        for element in self.statements.iter()
            .filter(|element| Some(element.id) != hot_node)
            .chain(hot_node.map(|id| self.statement(id)))
        {
            if element.statement.opcode != "jump" {
                continue;
            }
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
            let height = self.jump_heights[&element.id];
            let dy = (to[1] - from[1]).signum() * height * 0.5;
            list.color = if hot_node == Some(element.id) { Pal::PLACE } else { WHITE };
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
            let close_alpha = match selection.closing {
                Some(elapsed) => {
                    let t = elapsed / 0.3;
                    1.0 - t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
                }
                None => 1.0,
            };
            let opacity = close_alpha * crate::arc::math::Interp::FADE.apply(selection.opening / 0.3);
            list.color = alpha(WHITE, opacity);
            list.nine_patch("pane-solid", self.selection_frame().rect(), self.scale);
            list.push_clip(self.selection_pane().rect());
            let statement = &self.statement(selection.statement).statement;
            let current = &statement.fields[selection.field];
            for (index, value) in selection.values.iter().enumerate() {
                let b = self.choice_bounds(index);
                if selection.kind == ChoiceKind::Parameter && matches!(statement.opcode.as_str(), "op" | "setrule") {
                    let state = if self.pressed == Some(Hit::Choice(index)) {
                        "down"
                    } else if current == value {
                        "checked"
                    } else if b.contains(self.pointer[0], self.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    };
                    styles.get("logicTogglet").drawable(state).unwrap().draw(list, b, self.scale, opacity);
                    list.color = alpha(WHITE, opacity);
                } else {
                    list.color = alpha(if current == value { Pal::ACCENT } else { WHITE }, opacity);
                }
                let label = match selection.kind {
                    ChoiceKind::Parameter => statement_editor::choice_label(
                        statement, selection.field, value, bundle, self.localized,
                    ),
                    ChoiceKind::Character => char::from_u32(value.parse().unwrap()).unwrap().to_string(),
                    ChoiceKind::Alignment => {
                        let name = value.strip_prefix('@').unwrap();
                        if self.localized { bundle.get(&format!("name.token.{name}")).unwrap_or(name).into() }
                        else { name.into() }
                    }
                    ChoiceKind::Layer => {
                        if self.localized { bundle.get(&format!("layer.{value}")).unwrap_or(value).into() }
                        else { value.clone() }
                    }
                };
                list.text(
                    label,
                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
            list.pop_clip();
        }
        list.reset();
    }
    fn draw_field(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        element: &StatementElem,
        field: &StatementField,
        bounds: Bounds,
        metrics: &impl TextMetrics,
    ) {
        let operation = element.statement.opcode == "op";
        let rule = element.statement.opcode == "setrule";
        if operation {
            if field.index == 1 {
                list.color = WHITE;
                list.text(
                    " = ",
                    [bounds.x + bounds.width + 2.0 * self.scale, bounds.y + bounds.height / 2.0],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
        } else if !rule && !matches!(element.statement.opcode.as_str(), "getflag" | "setflag") {
            let label = if self.localized {
                bundle
                    .get(&format!("name.token.{}", field.label))
                    .unwrap_or(field.label)
            } else {
                field.label
            };
            list.color = statement_editor::color(&element.statement.opcode);
            list.text(
                label,
                [bounds.x + 4.0 * self.scale, bounds.y + 48.0 * self.scale],
                self.scale * 0.8,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        if !field.button && field.choices.is_empty() {
            let editor = self.editors.get_mut(&(element.id, field.index)).unwrap();
            editor.draw(list, metrics, 1.0);
            if Self::has_accessory(&element.statement, field.index) {
                let button = self.effect_color_button(bounds);
                styles.get("logict").drawable("up").unwrap().draw(list, button, self.scale, 1.0);
                list.color = WHITE;
                crate::ui::icon_draw::centered_font(
                    list,
                    icon_code("pencilSmall").unwrap(),
                    crate::ui::fonts::icon_font("pencilSmall"),
                    [button.x + button.width / 2.0, button.y + button.height / 2.0],
                );
            }
        } else {
            let (x, alignment) = if operation || rule {
                let state = if self.pressed == Some(Hit::Field(element.id, field.index)) {
                    "down"
                } else if !self.has_popup() && bounds.contains(self.pointer[0], self.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles.get("logict").drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
                (bounds.x + bounds.width / 2.0, align::CENTER)
            } else {
                styles
                    .get("nodeField")
                    .drawable("background")
                    .unwrap()
                    .draw(list, bounds, self.scale, 1.0);
                (bounds.x + 5.0 * self.scale, align::LEFT)
            };
            list.push_clip(bounds.rect());
            list.color = WHITE;
            let label = statement_editor::choice_label(
                &element.statement,
                field.index,
                &element.statement.fields[field.index],
                bundle,
                self.localized,
            );
            let y = bounds.y + bounds.height / 2.0;
            if rule {
                let margin = 5.0 * self.scale;
                list.text_wrapped(
                    label, [bounds.x + margin, y], bounds.width - 2.0 * margin,
                    self.scale, align::CENTER, FontKind::Default,
                );
            } else {
                list.text(label, [x, y], self.scale, 0.0, alignment, FontKind::Default);
            }
            list.pop_clip();
        }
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
        for element in &self.statements {
            if let Some(destination) = element.destination {
                let index = self.address(element.id);
                let end = self.address(destination);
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
        for element in &self.statements {
            if let Some(destination) = element.destination {
                let target = self.address(destination);
                let representative = if self.address(element.id) >= target {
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
