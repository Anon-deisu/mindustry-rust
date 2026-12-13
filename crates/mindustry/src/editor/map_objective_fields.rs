// Source: core/src/mindustry/editor/MapObjectivesDialog.java (field interpreters).
#[path = "map_objective_marker_fields.rs"]
mod marker_fields;

use super::map_objectives_dialog::{ObjectivePane, close_bounds, draw_close};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::{
            text_area::TextArea,
            text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
            tooltip::{Tooltip, TooltipTarget},
        },
        util::strings,
    },
    ctype::{ContentKey, ContentType, ContentValue},
    game::{
        Team,
        map_objectives::{MapObjective, MapObjectiveKind},
        objective_markers::TextureReference,
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::{
            color_picker::ColorPicker, database_context::DatabaseContext,
            network_widgets::DialogFrame,
        },
        element::{Bounds, TextMetrics, WHITE, rgba},
        menu_builder::MenuAssetSource,
    },
};
use marker_fields::{MarkerValue, MarkerWidget};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum ObjectiveFieldCommand {
    Text(TextFieldCommand),
    EditLogic(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Path {
    Hidden,
    Details,
    Logic,
    FlagsAdded(usize),
    FlagsRemoved(usize),
    Content,
    Item,
    Block,
    Unit,
    Amount,
    Count,
    Text,
    Duration,
    Flag,
    Team,
    PosX,
    PosY,
    Position(usize, bool),
    Marker(usize, String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Array {
    Added,
    Removed,
    Positions,
    Markers,
}
#[derive(Clone, Debug)]
enum Value {
    Text(String),
    Int(i32),
    Float(f32),
    Bool(bool),
    Color(Color),
    Content(ContentValue),
    Team(u8),
}
#[derive(Clone, Copy, Debug)]
enum ContentChoice {
    Researchable,
    Block,
    Item,
    Unit,
}
#[derive(Clone, Debug)]
enum Widget {
    Text(bool),
    Int,
    Float(f32),
    Bool,
    IndexBool,
    Color,
    Content(ContentChoice),
    Team,
    Alignment { hor: bool, ver: bool },
    LabelFlag,
    Logic,
    Group(Array),
    MarkerGroup(usize),
    Title,
}
#[derive(Clone, Debug)]
struct Spec {
    path: Option<Path>,
    label: String,
    widget: Widget,
    value: Option<Value>,
    remove: Option<(Array, usize)>,
}
enum TextActor {
    Field(TextField),
    Area(TextArea),
}
impl TextActor {
    fn field(&self) -> &TextField {
        match self {
            Self::Field(f) => f,
            Self::Area(f) => f,
        }
    }
    fn field_mut(&mut self) -> &mut TextField {
        match self {
            Self::Field(f) => f,
            Self::Area(f) => f,
        }
    }
}
struct Row {
    spec: Spec,
    text: Option<TextActor>,
    checked: Option<i32>,
}
#[derive(Clone, Debug, PartialEq)]
enum Hit {
    Back,
    Field(usize),
    Remove(Array, usize),
    Add(Array),
    MoveMarker(usize, bool),
    PickContent(ContentValue),
    PickTeam(u8),
    PickAlignment(i32),
    PickMarker(usize),
    Flag(usize, i32),
}
enum Page {
    Fields,
    Content(Path, Vec<ContentValue>),
    Team(Path),
    Alignment(Path, bool, bool),
    Markers,
    Color(Path),
}

/// Field widgets hold text/cursor state; all getters and setters address the supplied original objective.
pub struct MapObjectiveFieldEditor {
    pub shown: bool,
    pub logic_localization: bool,
    frame: DialogFrame,
    rows: Vec<Row>,
    page: Page,
    picker: ColorPicker,
    picker_style: TextFieldStyle,
    mobile: bool,
    fields: ObjectivePane,
    selection: ObjectivePane,
    tooltips: Vec<Tooltip>,
    pressed: Option<Hit>,
    focused: Option<usize>,
    rebuild: bool,
    rebuild_array: Option<Array>,
}
impl Default for MapObjectiveFieldEditor {
    fn default() -> Self {
        Self {
            shown: false,
            logic_localization: true,
            frame: DialogFrame::default(),
            rows: Vec::new(),
            page: Page::Fields,
            picker: ColorPicker::default(),
            picker_style: TextFieldStyle::default(),
            mobile: false,
            fields: ObjectivePane::default(),
            selection: ObjectivePane::default(),
            tooltips: Vec::new(),
            pressed: None,
            focused: None,
            rebuild: true,
            rebuild_array: None,
        }
    }
}

fn spec(path: Path, name: &str, widget: Widget, value: Value) -> Spec {
    Spec {
        path: Some(path),
        label: name.into(),
        widget,
        value: Some(value),
        remove: None,
    }
}
fn group(array: Array, name: &str) -> Spec {
    Spec {
        path: None,
        label: name.into(),
        widget: Widget::Group(array),
        value: None,
        remove: None,
    }
}
// Source: MapObjectivesDialog's TextureHolder interpreter uses String.valueOf,
// not the shortened object names used by LExecutor.PrintI.
fn texture_content_text(value: &ContentValue, context: &DatabaseContext<'_>) -> String {
    match value {
        ContentValue::Item(_) | ContentValue::Liquid(_) | ContentValue::Status(_)
        | ContentValue::Block(_) | ContentValue::Unit(_) | ContentValue::Weather(_)
        | ContentValue::TeamEntry(_) => context.content_value(value).name.clone(),
        ContentValue::Other(key) => texture_content_key_text(*key, context),
    }
}
fn texture_content_key_text(key: ContentKey, context: &DatabaseContext<'_>) -> String {
    match key.content_type {
        ContentType::Item | ContentType::Block | ContentType::Liquid | ContentType::Status
        | ContentType::Unit | ContentType::Weather | ContentType::Sector | ContentType::Planet
        | ContentType::Team => context.content(key).name.clone(),
        ContentType::UnitCommand => context.logic.world.unit_commands[key.id as usize].to_string(),
        ContentType::UnitStance => context.logic.world.unit_stances.all[key.id as usize].to_string(),
        ContentType::MechUnused | ContentType::Bullet | ContentType::EffectUnused
        | ContentType::LoadoutUnused | ContentType::TypeidUnused | ContentType::Error
        | ContentType::AmmoUnused => format!("{}#{}", key.content_type.name(), key.id),
    }
}
fn texture_building_text(reference: &crate::world::BuildingRef, context: &DatabaseContext<'_>) -> String {
    let build = context.logic.world.resolve_building_ref(&context.logic.units, reference, None);
    format!(
        "Building#{}[{},{}]:{}",
        build.id,
        build.tile_x(),
        build.tile_y(),
        context.logic.world.resolve_block(&build.block).name
    )
}
fn texture_object_identity(class: &str, allocation: usize) -> String {
    // Object.hashCode's numeric value is VM-specific. Use the same original Rc
    // allocation identity convention as TechNodeRef, not an enum/Vec slot address.
    format!("{class}@{:x}", allocation as u32)
}
fn texture_logic_text(value: &crate::logic::LogicObject, context: &DatabaseContext<'_>) -> String {
    use crate::{arc::util::floating_decimal::float_to_java_string, logic::LogicObject};
    match value {
        LogicObject::String(value) => String::from_utf16_lossy(value),
        LogicObject::Building(reference) => texture_building_text(reference, context),
        LogicObject::Unit(reference) => {
            let unit = context.logic.units.resolve_ref(&context.logic.world, reference, None);
            format!(
                "Unit#{}:{} ({}, {})", unit.id,
                context.logic.units.resolve_unit_type(unit.type_ref()).name,
                float_to_java_string(unit.x), float_to_java_string(unit.y),
            )
        }
        LogicObject::Bullet(reference) => format!("Bullet#{}", reference.id()),
        LogicObject::Team(id) => Team::all()[*id as usize].to_string(),
        LogicObject::Item(reference) => context.logic.world.items.resolve(reference).name.clone(),
        LogicObject::Liquid(reference) => context.logic.world.liquids.resolve(reference).name.clone(),
        LogicObject::Status(reference) => context.logic.units.status_effects.resolve(reference).name.clone(),
        LogicObject::Block(reference) => context.logic.world.resolve_block(reference).name.clone(),
        LogicObject::TeamEntry(reference) => context.logic.world.team_entries.resolve(reference).name.clone(),
        LogicObject::Weather(reference) => crate::type_::Weather::resolve(
            &context.logic.weather.definitions, reference,
        ).name.clone(),
        LogicObject::UnitType(reference) => context.logic.units.resolve_unit_type(reference).name.clone(),
        LogicObject::Content { kind, id } => texture_content_key_text(
            ContentKey { content_type: ContentType::ALL[*kind as usize], id: *id }, context,
        ),
        LogicObject::Access(access) => access.name().into(),
        LogicObject::Sequence(value) => {
            let items = value.items.borrow();
            let values = items.iter().map(|value| match value {
                Some(value) => texture_logic_text(value, context),
                None => "null".into(),
            }).collect::<Vec<_>>();
            format!("[{}]", values.join(", "))
        }
        LogicObject::Array(value) => texture_object_identity(
            "[Ljava.lang.Object;", Rc::as_ptr(value) as usize,
        ),
        LogicObject::Boolean(value) => value.to_string(),
        LogicObject::Data(value) => texture_data_text(value, context),
    }
}
fn texture_data_text(value: &Rc<crate::logic::l_var::LogicData>, context: &DatabaseContext<'_>) -> String {
    use crate::{
        arc::util::floating_decimal::{double_to_java_string, float_to_java_string},
        io::type_io::Object,
    };
    match &value.0 {
        Object::Null => "null".into(),
        Object::Integer(value) => value.to_string(),
        Object::Long(value) => value.to_string(),
        Object::Float(value) => float_to_java_string(*value),
        Object::Double(value) => double_to_java_string(*value),
        Object::String(value) => value.clone(),
        Object::StringUtf16(value) => String::from_utf16_lossy(value),
        Object::Item(reference) => context.logic.world.items.resolve(reference).name.clone(),
        Object::Liquid(reference) => context.logic.world.liquids.resolve(reference).name.clone(),
        Object::Status(reference) => context.logic.units.status_effects.resolve(reference).name.clone(),
        Object::Block(reference) => context.logic.world.resolve_block(reference).name.clone(),
        Object::Weather(reference) => crate::type_::Weather::resolve(
            &context.logic.weather.definitions, reference,
        ).name.clone(),
        Object::TeamEntry(reference) => context.logic.world.team_entries.resolve(reference).name.clone(),
        Object::UnitType(reference) => context.logic.units.resolve_unit_type(reference).name.clone(),
        Object::Content(kind, id) => texture_content_key_text(
            ContentKey { content_type: *kind, id: *id }, context,
        ),
        Object::IntSeq(values) => format!(
            "[{}]", values.borrow().iter().map(i32::to_string).collect::<Vec<_>>().join(", "),
        ),
        Object::Point2(value) => value.borrow().to_string(),
        Object::Point2Array(value) => texture_object_identity("[Larc.math.geom.Point2;", value.allocation_id()),
        Object::TechNode(reference) => format!(
            "mindustry.content.TechTree$TechNode@{:x}", reference.identity_hash() as u32,
        ),
        Object::Boolean(value) => value.to_string(),
        Object::Building(position) => format!("BuildingBox{{pos={position}}}"),
        Object::LAccess(index) => crate::logic::LAccess::ALL[*index as usize].name().into(),
        Object::Bytes(value) => texture_object_identity("[B", value.allocation_id()),
        Object::Booleans(value) => texture_object_identity("[Z", value.allocation_id()),
        Object::Unit(reference) => texture_logic_text(
            &crate::logic::LogicObject::Unit(reference.clone()), context,
        ),
        Object::UnitBox(value) => format!("UnitBox{{id={}}}", *value.borrow()),
        Object::Vec2Array(value) => texture_object_identity("[Larc.math.geom.Vec2;", value.allocation_id()),
        Object::Vec2(value) => format!(
            "({},{})", float_to_java_string(value.borrow().x), float_to_java_string(value.borrow().y),
        ),
        Object::Team(id) => Team::all()[*id as usize].to_string(),
        Object::Ints(value) => texture_object_identity("[I", value.allocation_id()),
        Object::Objects(value) => texture_object_identity("[Ljava.lang.Object;", value.allocation_id()),
        Object::UnitCommand(id) => context.logic.world.unit_commands[*id as usize].to_string(),
    }
}
fn texture_text(holder: &crate::game::objective_markers::TextureHolder, context: &DatabaseContext<'_>) -> String {
    match &holder.borrow().value {
        TextureReference::String(value) => value.clone(),
        TextureReference::Content(value) => texture_content_text(value, context),
        TextureReference::Building(reference) => texture_building_text(reference, context),
        TextureReference::Other(value) => texture_logic_text(value, context),
        TextureReference::SelfHolder => texture_object_identity(
            "mindustry.game.MapObjectives$TextureHolder", holder.allocation_id(),
        ),
        TextureReference::None => "null".into(),
    }
}
fn specs(objective: &MapObjective, context: &DatabaseContext<'_>) -> Vec<Spec> {
    let mut rows = vec![
        Spec {
            path: None,
            label: objective.type_name_key(),
            widget: Widget::Title,
            value: None,
            remove: None,
        },
        spec(
            Path::Hidden,
            "hidden",
            Widget::Bool,
            Value::Bool(objective.hidden),
        ),
        spec(
            Path::Details,
            "details",
            Widget::Text(true),
            Value::Text(objective.details.clone().unwrap_or_default()),
        ),
        spec(
            Path::Logic,
            "completionLogicCode",
            Widget::Logic,
            Value::Text(objective.completion_logic_code.clone().unwrap_or_default()),
        ),
        group(Array::Added, "flagsAdded"),
    ];
    for (i, value) in objective.flags_added.iter().enumerate() {
        let mut row = spec(
            Path::FlagsAdded(i),
            "",
            Widget::Text(false),
            Value::Text(value.clone()),
        );
        row.remove = Some((Array::Added, i));
        rows.push(row);
    }
    rows.push(group(Array::Removed, "flagsRemoved"));
    for (i, value) in objective.flags_removed.iter().enumerate() {
        let mut row = spec(
            Path::FlagsRemoved(i),
            "",
            Widget::Text(false),
            Value::Text(value.clone()),
        );
        row.remove = Some((Array::Removed, i));
        rows.push(row);
    }
    rows.push(group(Array::Markers, "markers"));
    for (i, marker) in objective.markers.iter().enumerate() {
        rows.push(Spec {
            path: None,
            label: String::new(),
            widget: Widget::MarkerGroup(i),
            value: None,
            remove: Some((Array::Markers, i)),
        });
        for field in marker_fields::fields(marker, |value| texture_text(value, context)) {
            let widget = match field.widget {
                MarkerWidget::Bool => Widget::Bool,
                MarkerWidget::IndexBool => Widget::IndexBool,
                MarkerWidget::Int => Widget::Int,
                MarkerWidget::Float { scale } => Widget::Float(scale),
                MarkerWidget::Text { multiline } => Widget::Text(multiline),
                MarkerWidget::Color => Widget::Color,
                MarkerWidget::Alignment { hor, ver } => Widget::Alignment { hor, ver },
                MarkerWidget::LabelFlag => Widget::LabelFlag,
            };
            let value = match field.value {
                MarkerValue::Bool(v) => Value::Bool(v),
                MarkerValue::Int(v) => Value::Int(v),
                MarkerValue::Float(v) => Value::Float(v),
                MarkerValue::Text(v) => Value::Text(v),
                MarkerValue::Color(v) => Value::Color(v),
            };
            rows.push(spec(
                Path::Marker(i, field.path),
                &field.name,
                widget,
                value,
            ));
        }
    }
    use MapObjectiveKind::*;
    match &objective.kind {
        Research { content } | Produce { content } => rows.push(spec(
            Path::Content,
            "content",
            Widget::Content(ContentChoice::Researchable),
            Value::Content(content.clone()),
        )),
        Item { item, amount } | CoreItem { item, amount } => {
            rows.push(spec(
                Path::Item,
                "item",
                Widget::Content(ContentChoice::Item),
                Value::Content(ContentValue::Item(item.clone())),
            ));
            rows.push(spec(
                Path::Amount,
                "amount",
                Widget::Int,
                Value::Int(*amount),
            ));
        }
        BuildCount { block, count } => {
            rows.push(spec(
                Path::Block,
                "block",
                Widget::Content(ContentChoice::Block),
                Value::Content(ContentValue::Block(block.clone())),
            ));
            rows.push(spec(Path::Count, "count", Widget::Int, Value::Int(*count)));
        }
        UnitCount { unit, count } => {
            rows.push(spec(
                Path::Unit,
                "unit",
                Widget::Content(ContentChoice::Unit),
                Value::Content(ContentValue::Unit(unit.clone())),
            ));
            rows.push(spec(Path::Count, "count", Widget::Int, Value::Int(*count)));
        }
        DestroyUnits { count } => {
            rows.push(spec(Path::Count, "count", Widget::Int, Value::Int(*count)))
        }
        Timer { text, duration, .. } => {
            rows.push(spec(
                Path::Text,
                "text",
                Widget::Text(true),
                Value::Text(text.clone().unwrap_or_default()),
            ));
            rows.push(spec(
                Path::Duration,
                "duration",
                Widget::Float(60.0),
                Value::Float(*duration),
            ));
        }
        DestroyBlock { x, y, team, block } => {
            rows.push(spec(Path::PosX, "pos.x", Widget::Int, Value::Int(*x)));
            rows.push(spec(Path::PosY, "pos.y", Widget::Int, Value::Int(*y)));
            rows.push(spec(Path::Team, "team", Widget::Team, Value::Team(*team)));
            rows.push(spec(
                Path::Block,
                "block",
                Widget::Content(ContentChoice::Block),
                Value::Content(ContentValue::Block(block.clone())),
            ));
        }
        DestroyBlocks {
            positions,
            team,
            block,
        } => {
            rows.push(group(Array::Positions, "positions"));
            for (i, (x, y)) in positions.iter().enumerate() {
                let mut row = spec(Path::Position(i, false), "x", Widget::Int, Value::Int(*x));
                row.remove = Some((Array::Positions, i));
                rows.push(row);
                rows.push(spec(
                    Path::Position(i, true),
                    "y",
                    Widget::Int,
                    Value::Int(*y),
                ));
            }
            rows.push(spec(Path::Team, "team", Widget::Team, Value::Team(*team)));
            rows.push(spec(
                Path::Block,
                "block",
                Widget::Content(ContentChoice::Block),
                Value::Content(ContentValue::Block(block.clone())),
            ));
        }
        Flag { flag, text } => {
            rows.push(spec(
                Path::Flag,
                "flag",
                Widget::Text(false),
                Value::Text(flag.clone()),
            ));
            rows.push(spec(
                Path::Text,
                "text",
                Widget::Text(true),
                Value::Text(text.clone().unwrap_or_default()),
            ));
        }
        DestroyCore | CommandMode => {}
    }
    rows
}
fn set(objective: &mut MapObjective, path: &Path, value: Value) {
    use MapObjectiveKind::*;
    match (path, value) {
        (Path::Hidden, Value::Bool(v)) => objective.hidden = v,
        (Path::Details, Value::Text(v)) => objective.details = Some(v),
        (Path::Logic, Value::Text(v)) => objective.completion_logic_code = Some(v),
        (Path::FlagsAdded(i), Value::Text(v)) => objective.flags_added[*i] = v,
        (Path::FlagsRemoved(i), Value::Text(v)) => objective.flags_removed[*i] = v,
        (Path::Marker(i, path), value) => {
            let value = match value {
                Value::Bool(v) => MarkerValue::Bool(v),
                Value::Int(v) => MarkerValue::Int(v),
                Value::Float(v) => MarkerValue::Float(v),
                Value::Text(v) => MarkerValue::Text(v),
                Value::Color(v) => MarkerValue::Color(v),
                _ => unreachable!(),
            };
            marker_fields::set(&mut objective.markers[*i], path, value);
        }
        (path, value) => match (&mut objective.kind, path, value) {
            (Research { content } | Produce { content }, Path::Content, Value::Content(v)) => {
                *content = v
            }
            (Item { item, .. } | CoreItem { item, .. }, Path::Item, Value::Content(ContentValue::Item(v))) => {
                *item = v
            }
            (Item { amount, .. } | CoreItem { amount, .. }, Path::Amount, Value::Int(v)) => {
                *amount = v
            }
            (
                BuildCount { block, .. } | DestroyBlock { block, .. } | DestroyBlocks { block, .. },
                Path::Block,
                Value::Content(ContentValue::Block(reference)),
            ) => *block = reference,
            (
                BuildCount { count, .. } | UnitCount { count, .. } | DestroyUnits { count },
                Path::Count,
                Value::Int(v),
            ) => *count = v,
            (UnitCount { unit, .. }, Path::Unit, Value::Content(ContentValue::Unit(reference))) => *unit = reference,
            (Timer { text, .. } | Flag { text, .. }, Path::Text, Value::Text(v)) => *text = Some(v),
            (Timer { duration, .. }, Path::Duration, Value::Float(v)) => *duration = v,
            (Flag { flag, .. }, Path::Flag, Value::Text(v)) => *flag = v,
            (
                DestroyBlock { team, .. } | DestroyBlocks { team, .. },
                Path::Team,
                Value::Team(v),
            ) => *team = v,
            (DestroyBlock { x, .. }, Path::PosX, Value::Int(v)) => *x = v,
            (DestroyBlock { y, .. }, Path::PosY, Value::Int(v)) => *y = v,
            (DestroyBlocks { positions, .. }, Path::Position(i, y), Value::Int(v)) => {
                if *y {
                    positions[*i].1 = v;
                } else {
                    positions[*i].0 = v;
                }
            }
            _ => unreachable!("field path belongs to its current objective type"),
        },
    }
}

impl MapObjectiveFieldEditor {
    pub(super) fn set_mobile(&mut self, mobile: bool) {
        self.mobile = mobile;
    }

    pub(super) fn update(&mut self, delta_seconds: f32) {
        self.fields.act(delta_seconds);
        self.selection.act(delta_seconds);
    }

    pub(super) fn sync_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
    }

    pub fn show(&mut self, _objective: &MapObjective, _metrics: &impl TextMetrics) {
        self.shown = true;
        self.fields = ObjectivePane::default();
        self.clear_selection();
        self.pressed = None;
        self.focused = None;
        self.rows.clear();
        self.rebuild_array = None;
        self.rebuild = true;
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.clear_selection();
        self.focused = None;
        self.pressed = None;
        for row in &mut self.rows {
            if let Some(actor) = &mut row.text {
                actor.field_mut().set_focused(false);
            }
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.picker.resize(width, height, scale);
        self.layout_fields();
        self.layout_selection();
        for row in &mut self.rows {
            if let Some(actor) = &mut row.text {
                actor.field_mut().scale = scale;
            }
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if self.shown && matches!(self.page, Page::Color(_)) {
            return self.picker.focused_text_field_id();
        }
        self.shown
            .then_some(self.focused)
            .flatten()
            .filter(|&i| self.rows[i].text.as_ref().unwrap().field().focused())
            .map(|i| self.rows[i].text.as_ref().unwrap().field().instance_id())
    }
    pub fn native_text_focus(&self) -> bool {
        self.focused_text_field_id().is_some()
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.picker.cancel_native_repeat(id);
        for row in &mut self.rows {
            if let Some(actor) = &mut row.text {
                actor.field_mut().cancel_native_repeat(id);
            }
        }
    }
    pub fn accept_logic(&mut self, objective: &mut MapObjective, code: String) {
        set(objective, &Path::Logic, Value::Text(code));
    }
    fn area(&self) -> Bounds {
        let s = self.frame.scale;
        let width = (self.frame.width * 0.95 - 20.0 * s * s).min(700.0 * s);
        Bounds::new(
            (self.frame.width - width) / 2.0,
            84.0 * s,
            width,
            (self.frame.height - 154.0 * s).max(0.0),
        )
    }
    fn layout_fields(&mut self) {
        let area = self.area();
        let height = self.total_height();
        // Quad vertices put four numeric fields and one color picker on a single row.
        let width = if self.rows.iter().any(|row| vertex_field(row.spec.path.as_ref()).is_some()) {
            area.width.max((100.0 + 113.0 + 4.0 * (22.0 + 48.0 + 8.0)) * self.frame.scale)
        } else {
            area.width
        };
        self.fields.layout(area, [width, height]);
    }
    fn row_height(spec: &Spec) -> f32 {
        if let Some((_, _, column)) = vertex_field(spec.path.as_ref()) {
            return if column == 0 { 58.0 } else { 0.0 };
        }
        match spec.widget {
            Widget::Text(true) => 108.0,
            Widget::LabelFlag => 88.0,
            Widget::Color => 58.0,
            Widget::Group(_) | Widget::MarkerGroup(_) | Widget::Title => 50.0,
            _ => 48.0,
        }
    }
    fn row_bounds(&self, index: usize) -> Bounds {
        let index = if let Some((_, _, column)) = vertex_field(self.rows[index].spec.path.as_ref())
        {
            index - column
        } else {
            index
        };
        let a = self.fields.widget();
        let height = Self::row_height(&self.rows[index].spec) * self.frame.scale;
        let before = self.rows[..index]
            .iter()
            .map(|r| Self::row_height(&r.spec) * self.frame.scale)
            .sum::<f32>();
        Bounds::new(
            a.x,
            a.y + a.height - before - height,
            a.width,
            height,
        )
    }
    fn control_bounds(&self, index: usize) -> Bounds {
        let row = self.row_bounds(index);
        let s = self.frame.scale;
        if let Some((_, _, column)) = vertex_field(self.rows[index].spec.path.as_ref()) {
            let margin = 100.0 * s;
            let color_width = 113.0 * s;
            let w = (row.width - margin - color_width) / 4.0;
            let offset = if column > 2 { color_width - w } else { 0.0 };
            let label = if column == 2 { 55.0 * s } else { 22.0 * s };
            let width = if column == 2 { color_width } else { w };
            return Bounds::new(
                row.x + margin + column as f32 * w + offset + label,
                row.y + 4.0 * s,
                width - label - 8.0 * s,
                row.height - 8.0 * s,
            );
        }
        let left = if self.rows[index].spec.remove.is_some()
            || matches!(self.rows[index].spec.path, Some(Path::Position(_, _)))
        {
            48.0 * s
        } else {
            (row.width * 0.36).min(230.0 * s)
        };
        let inner = if vector_field(self.rows[index].spec.path.as_ref()).is_some() {
            40.0 * s
        } else {
            0.0
        };
        Bounds::new(
            row.x + left + inner,
            row.y + 4.0 * s,
            row.width - left - inner - 8.0 * s,
            row.height - 8.0 * s,
        )
    }
    fn total_height(&self) -> f32 {
        self.rows
            .iter()
            .map(|r| Self::row_height(&r.spec) * self.frame.scale)
            .sum()
    }
    fn prepare(
        &mut self,
        objective: &MapObjective,
        metrics: &impl TextMetrics,
        context: &DatabaseContext<'_>,
    ) {
        if !self.rebuild {
            return;
        }
        self.focused = None;
        let reset = self.rebuild_array.take();
        let mut previous = std::mem::take(&mut self.rows);
        self.rows = specs(objective, context)
            .into_iter()
            .map(|spec| {
                if reset.is_none() || row_section(&spec) != reset {
                    if let Some(index) = previous.iter().position(|row| same_row(&row.spec, &spec))
                    {
                        return previous.remove(index);
                    }
                }
                let text = match (&spec.widget, &spec.value) {
                    (Widget::Text(multiline), Some(Value::Text(text))) => Some(if *multiline {
                        TextActor::Area(TextArea::new(text, metrics))
                    } else {
                        TextActor::Field(TextField::new(text, metrics))
                    }),
                    (Widget::Int, Some(Value::Int(v))) => {
                        let mut f = TextField::new(&v.to_string(), metrics);
                        f.filter = Some(TextFieldFilter::DigitsOnly);
                        f.set_validator(Some(Rc::new(|units| {
                            let value = String::from_utf16(units).unwrap();
                            strings::parse_int(&value, i32::MIN) != i32::MIN
                        })));
                        Some(TextActor::Field(f))
                    }
                    (Widget::Float(scale), Some(Value::Float(v))) => {
                        let mut f = TextField::new(
                            &crate::arc::util::floating_decimal::float_to_java_string(*v / scale),
                            metrics,
                        );
                        f.filter = Some(TextFieldFilter::FloatsOnly);
                        f.set_validator(Some(Rc::new(|units| {
                            strings::parse_float(
                                &String::from_utf16(units).unwrap(),
                                f32::NEG_INFINITY,
                            ) != f32::NEG_INFINITY
                        })));
                        Some(TextActor::Field(f))
                    }
                    _ => None,
                };
                let checked = match (&spec.widget, &spec.value) {
                    (Widget::Bool, Some(Value::Bool(v))) => Some(i32::from(*v)),
                    (Widget::IndexBool | Widget::LabelFlag, Some(Value::Int(v))) => Some(*v),
                    _ => None,
                };
                Row {
                    spec,
                    text,
                    checked,
                }
            })
            .collect();
        self.layout_fields();
        self.rebuild = false;
    }
    fn contents(&self, choice: ContentChoice, context: &DatabaseContext<'_>) -> Vec<ContentValue> {
        let types: &[ContentType] = match choice {
            ContentChoice::Researchable => &[
                ContentType::Block,
                ContentType::Item,
                ContentType::Liquid,
                ContentType::Unit,
            ],
            ContentChoice::Block => &[ContentType::Block],
            ContentChoice::Item => &[ContentType::Item],
            ContentChoice::Unit => &[ContentType::Unit],
        };
        types
            .iter()
            .flat_map(|&kind| {
                (0..context.registry.count(kind)).map(move |i| ContentKey {
                    content_type: kind,
                    id: i as _,
                })
            })
            .filter(|&key| {
                !context.hidden(key)
                    && match choice {
                        ContentChoice::Researchable => context.content(key).tech_node.is_some(),
                        ContentChoice::Block => {
                            context.logic.world.blocks[key.id as usize].synthetic()
                        }
                        _ => true,
                    }
            })
            .map(|key| context.bind(key))
            .collect()
    }
    fn clear_selection(&mut self) {
        for tooltip in self.tooltips.drain(..) {
            tooltip.set_attached(false);
        }
        self.selection = ObjectivePane::default();
        self.page = Page::Fields;
    }
    fn layout_selection(&mut self) {
        let s = self.frame.scale;
        let (columns, count, cell) = match &self.page {
            Page::Markers => {
                self.selection.layout_types(&self.frame, marker_fields::TYPE_NAMES.len());
                return;
            }
            Page::Content(_, entries) => (entries.len().min(10), entries.len(), 38.0 * s),
            Page::Team(_) => (Team::base_teams().len(), Team::base_teams().len(), 48.0 * s),
            _ => return,
        };
        let content = [columns as f32 * cell, count.div_ceil(10) as f32 * cell];
        let width = content[0].min(self.frame.width);
        let height = content[1].min((self.frame.height - 64.0 * s).max(0.0));
        self.selection.layout(Bounds::new(
            (self.frame.width - width) / 2.0, (self.frame.height - height - 54.0 * s) / 2.0,
            width, height,
        ), content);
    }
    fn selection_image_bounds(&self, index: usize) -> Bounds {
        let (columns, size, pad) = match self.page {
            Page::Content(..) => (10, 32.0, 3.0),
            Page::Team(_) => (Team::base_teams().len(), 40.0, 4.0),
            _ => unreachable!(),
        };
        let s = self.frame.scale;
        let cell = size + 2.0 * pad;
        let grid = self.selection.widget();
        // The Image receives clicks and tooltip events inside its padding.
        Bounds::new(
            grid.x + ((index % columns) as f32 * cell + pad) * s,
            grid.y + grid.height - ((index / columns + 1) as f32 * cell - pad) * s,
            size * s, size * s,
        )
    }
    pub fn hand_cursor_at(&self, [x, y]: [f32; 2]) -> bool {
        self.shown && self.selection.clip().contains(x, y)
            && (0..self.tooltips.len()).any(|i| self.selection_image_bounds(i).contains(x, y))
    }
    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        let clip = self.selection.clip();
        self.tooltips.iter().enumerate().filter_map(|(index, tooltip)| {
            let b = self.selection_image_bounds(index);
            let x = b.x.max(clip.x);
            let y = b.y.max(clip.y);
            let width = (b.x + b.width).min(clip.x + clip.width) - x;
            let height = (b.y + b.height).min(clip.y + clip.height) - y;
            let visible = self.shown && width > 0.0 && height > 0.0;
            tooltip.set_attached(visible);
            visible.then(|| TooltipTarget {
                tooltip: tooltip.clone(),
                bounds: Bounds::new(x, y, width, height),
            })
        }).collect()
    }
    fn alignment_pane(&self, path: &Path, hor: bool, ver: bool) -> Bounds {
        let index = self
            .rows
            .iter()
            .position(|row| row.spec.path.as_ref() == Some(path))
            .unwrap();
        let anchor = self.control_bounds(index);
        let count = alignment_values(hor, ver).len();
        let s = self.frame.scale;
        let width = (count.min(3) as f32 * 150.0 * s + 8.0 * s).min(self.frame.width);
        let height = (count.div_ceil(3) as f32 * 40.0 * s + 8.0 * s).min(self.frame.height);
        Bounds::new(
            (anchor.x + anchor.width / 2.0 - width / 2.0).clamp(0.0, self.frame.width - width),
            (anchor.y + anchor.height / 2.0 - height / 2.0).clamp(0.0, self.frame.height - height),
            width,
            height,
        )
    }
    fn alignment_choice(&self, path: &Path, hor: bool, ver: bool, index: usize) -> Bounds {
        let pane = self.alignment_pane(path, hor, ver);
        let s = self.frame.scale;
        let width = (pane.width - 8.0 * s) / 3.0;
        Bounds::new(
            pane.x + 4.0 * s + (index % 3) as f32 * width,
            pane.y + pane.height - 4.0 * s - (index / 3 + 1) as f32 * 40.0 * s,
            width,
            40.0 * s,
        )
    }
    fn hit(&self) -> Option<Hit> {
        let pointer = self.frame.pointer;
        let has = |b: Bounds| b.contains(pointer[0], pointer[1]);
        if let Page::Alignment(path, hor, ver) = &self.page {
            if !has(self.alignment_pane(path, *hor, *ver)) {
                return None;
            }
            for (i, (_, value)) in alignment_values(*hor, *ver).into_iter().enumerate() {
                if has(self.alignment_choice(path, *hor, *ver, i)) {
                    return Some(Hit::PickAlignment(value));
                }
            }
            return None;
        }
        if matches!(self.page, Page::Fields | Page::Markers) && has(close_bounds(&self.frame)) {
            return Some(Hit::Back);
        }
        match &self.page {
            Page::Fields => {
                if !has(self.area()) {
                    return None;
                }
                for (i, row) in self.rows.iter().enumerate() {
                    let b = self.row_bounds(i);
                    if !has(b) {
                        continue;
                    }
                    let s = self.frame.scale;
                    match &row.spec.widget {
                        Widget::Group(array) => {
                            return has(Bounds::new(
                                b.x + b.width - 44.0 * s,
                                b.y + 4.0 * s,
                                40.0 * s,
                                40.0 * s,
                            ))
                            .then(|| Hit::Add(array.clone()));
                        }
                        Widget::MarkerGroup(index) => {
                            if has(Bounds::new(
                                b.x + b.width - 44.0 * s,
                                b.y + 4.0 * s,
                                40.0 * s,
                                40.0 * s,
                            )) {
                                return Some(Hit::MoveMarker(*index, false));
                            }
                            if has(Bounds::new(
                                b.x + b.width - 88.0 * s,
                                b.y + 4.0 * s,
                                40.0 * s,
                                40.0 * s,
                            )) {
                                return Some(Hit::MoveMarker(*index, true));
                            }
                            if has(Bounds::new(
                                b.x + b.width - 132.0 * s,
                                b.y + 4.0 * s,
                                40.0 * s,
                                40.0 * s,
                            )) {
                                return Some(Hit::Remove(Array::Markers, *index));
                            }
                        }
                        Widget::LabelFlag => {
                            let c = self.control_bounds(i);
                            if !has(c) {
                                continue;
                            }
                            return Some(Hit::Flag(
                                i,
                                if pointer[1] > c.y + c.height / 2.0 {
                                    1
                                } else {
                                    2
                                },
                            ));
                        }
                        Widget::Title => {}
                        _ => {
                            if let Some((array, index)) = &row.spec.remove {
                                if has(Bounds::new(b.x, b.y + 4.0 * s, 40.0 * s, 40.0 * s)) {
                                    return Some(Hit::Remove(array.clone(), *index));
                                }
                            }
                            let mut control = self.control_bounds(i);
                            match row.spec.widget {
                                Widget::Content(_) | Widget::Team | Widget::Logic => {
                                    control.width = 40.0 * s
                                }
                                Widget::Color => control.width = 50.0 * s,
                                _ => {}
                            }
                            if has(control) {
                                return Some(Hit::Field(i));
                            }
                        }
                    }
                }
            }
            Page::Content(_, entries) => {
                if has(self.selection.clip()) {
                    for (i, entry) in entries.iter().enumerate() {
                        if has(self.selection_image_bounds(i)) {
                            return Some(Hit::PickContent(entry.clone()));
                        }
                    }
                }
            }
            Page::Team(_) => {
                if has(self.selection.clip()) {
                    for (i, team) in Team::base_teams().iter().enumerate() {
                        if has(self.selection_image_bounds(i)) {
                            return Some(Hit::PickTeam(team.id));
                        }
                    }
                }
            }
            Page::Alignment(..) => unreachable!(),
            Page::Markers => {
                if has(self.selection.clip()) {
                    for i in 0..marker_fields::TYPE_NAMES.len() {
                        if has(self.selection.type_bounds(i, self.frame.scale)) {
                            return Some(Hit::PickMarker(i));
                        }
                    }
                }
            }
            Page::Color(_) => {}
        }
        None
    }
    fn blur(&mut self) {
        for row in &mut self.rows {
            if let Some(actor) = &mut row.text {
                actor.field_mut().set_focused(false);
            }
        }
        self.focused = None;
    }
    fn value(&self, objective: &MapObjective, path: &Path, context: &DatabaseContext<'_>) -> Value {
        specs(objective, context)
            .into_iter()
            .find(|row| row.path.as_ref() == Some(path))
            .unwrap()
            .value
            .unwrap()
    }
    fn activate(
        &mut self,
        hit: Hit,
        objective: &mut MapObjective,
        bundle: &Bundle,
        context: &DatabaseContext<'_>,
    ) -> Vec<ObjectiveFieldCommand> {
        let mut commands = Vec::new();
        match hit {
            Hit::Back => {
                if matches!(self.page, Page::Fields) {
                    self.hide();
                } else {
                    self.clear_selection();
                }
            }
            Hit::Add(array) => {
                self.blur();
                match array {
                    Array::Added => objective.flags_added.push(String::new()),
                    Array::Removed => objective.flags_removed.push(String::new()),
                    Array::Positions => {
                        let MapObjectiveKind::DestroyBlocks { positions, .. } = &mut objective.kind
                        else {
                            unreachable!()
                        };
                        positions.push((0, 0));
                    }
                    Array::Markers => {
                        self.page = Page::Markers;
                        self.layout_selection();
                    }
                }
                if array != Array::Markers {
                    self.rebuild_array = Some(array);
                    self.rebuild = true;
                }
            }
            Hit::Remove(array, index) => {
                self.blur();
                match array {
                    Array::Added => {
                        objective.flags_added.remove(index);
                    }
                    Array::Removed => {
                        objective.flags_removed.remove(index);
                    }
                    Array::Positions => {
                        let MapObjectiveKind::DestroyBlocks { positions, .. } = &mut objective.kind
                        else {
                            unreachable!()
                        };
                        positions.remove(index);
                    }
                    Array::Markers => {
                        objective.markers.remove(index);
                    }
                }
                self.rebuild_array = Some(array);
                self.rebuild = true;
            }
            Hit::MoveMarker(index, up) => {
                if up && index > 0 {
                    objective.markers.swap(index, index - 1);
                    self.rebuild_array = Some(Array::Markers);
                    self.rebuild = true;
                } else if !up && index + 1 < objective.markers.len() {
                    objective.markers.swap(index, index + 1);
                    self.rebuild_array = Some(Array::Markers);
                    self.rebuild = true;
                }
            }
            Hit::Field(index) => {
                let row = &self.rows[index];
                let path = row.spec.path.clone().unwrap();
                let widget = row.spec.widget.clone();
                let value = self.value(objective, &path, context);
                match (widget, value) {
                    (Widget::Bool, Value::Bool(_)) => {
                        let checked = self.rows[index].checked.unwrap() == 0;
                        self.rows[index].checked = Some(i32::from(checked));
                        set(objective, &path, Value::Bool(checked));
                    }
                    (Widget::IndexBool, Value::Int(_)) => {
                        let value = if self.rows[index].checked.unwrap() == -1 {
                            1
                        } else {
                            -1
                        };
                        self.rows[index].checked = Some(value);
                        set(objective, &path, Value::Int(value));
                    }
                    (Widget::Color, Value::Color(v)) => {
                        self.blur();
                        self.picker.show(v, true);
                        self.page = Page::Color(path);
                    }
                    (Widget::Content(choice), _) => {
                        self.blur();
                        let entries = self.contents(choice, context);
                        self.tooltips = entries.iter().map(|value| {
                            Tooltip::new(context.content_value(value).localized_name.clone())
                        }).collect();
                        self.page = Page::Content(path, entries);
                        self.layout_selection();
                    }
                    (Widget::Team, _) => {
                        self.blur();
                        self.tooltips = Team::base_teams().iter().map(|team| {
                            Tooltip::new(team.localized(bundle))
                        }).collect();
                        self.page = Page::Team(path);
                        self.layout_selection();
                    }
                    (Widget::Alignment { hor, ver }, _) => {
                        self.blur();
                        self.page = Page::Alignment(path, hor, ver);
                    }
                    (Widget::Logic, Value::Text(v)) => {
                        self.blur();
                        commands.push(ObjectiveFieldCommand::EditLogic(v));
                    }
                    _ => {}
                }
            }
            Hit::Flag(index, bit) => {
                let row = &mut self.rows[index];
                let current = row.checked.unwrap();
                let checked = current & bit != bit;
                row.checked = Some(if checked {
                    current | bit
                } else {
                    current & !bit
                });
                let Value::Int(value) = row.spec.value.as_ref().unwrap() else {
                    unreachable!()
                };
                set(
                    objective,
                    row.spec.path.as_ref().unwrap(),
                    Value::Int(if checked { *value | bit } else { *value & !bit }),
                );
            }
            Hit::PickContent(key) => {
                let Page::Content(path, _) = &self.page else {
                    unreachable!()
                };
                set(objective, path, Value::Content(key));
                self.clear_selection();
            }
            Hit::PickTeam(team) => {
                let Page::Team(path) = &self.page else {
                    unreachable!()
                };
                set(objective, path, Value::Team(team));
                self.clear_selection();
            }
            Hit::PickAlignment(value) => {
                let Page::Alignment(path, _, _) = &self.page else {
                    unreachable!()
                };
                set(objective, path, Value::Int(value));
                self.page = Page::Fields;
            }
            Hit::PickMarker(index) => {
                objective.markers.push(marker_fields::create(index));
                self.clear_selection();
                self.rebuild_array = Some(Array::Markers);
                self.rebuild = true;
            }
        }
        commands
    }
    pub fn input(
        &mut self,
        event: UiInput,
        objective: &mut MapObjective,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        context: &DatabaseContext<'_>,
    ) -> Vec<ObjectiveFieldCommand> {
        if !self.shown {
            return Vec::new();
        }
        self.prepare(objective, metrics, context);
        if let Page::Color(path) = &self.page {
            if let UiInput::PointerMoved { x, y } = event {
                self.frame.pointer = [x, y];
            } else if event == UiInput::PointerDown {
                let [x, y] = self.frame.pointer;
                self.picker.input_with_text(UiInput::PointerMoved { x, y }, &self.picker_style, metrics);
            }
            let (color, commands) = self.picker.input_with_text(event, &self.picker_style, metrics);
            if let Some(color) = color {
                set(objective, path, Value::Color(color));
            }
            if !self.picker.shown {
                self.page = Page::Fields;
            }
            return commands.into_iter().map(ObjectiveFieldCommand::Text).collect();
        }
        if matches!(self.page, Page::Alignment(..))
            && matches!(event, UiInput::PointerUp)
            && self.hit().is_none()
        {
            self.page = Page::Fields;
            self.pressed = None;
            return Vec::new();
        }
        if matches!(self.page, Page::Alignment(..)) && matches!(event, UiInput::KeyEscape) {
            self.hide();
            return Vec::new();
        }
        if matches!(event, UiInput::KeyEscape) {
            self.pressed = None;
            return self.activate(Hit::Back, objective, bundle, context);
        }
        if let UiInput::PointerMoved { x, y } = event {
            self.frame.pointer = [x, y];
        }
        let down = (event == UiInput::PointerDown).then(|| self.hit()).flatten();
        let consumed = match self.page {
            Page::Fields => {
                let text = matches!(down, Some(Hit::Field(i)) if self.rows[i].text.is_some());
                self.fields.input(&event, self.frame.pointer, text)
            }
            Page::Content(..) | Page::Team(_) | Page::Markers => {
                self.selection.input(&event, self.frame.pointer, false)
            }
            Page::Alignment(..) => false,
            Page::Color(_) => unreachable!(),
        };
        if consumed {
            self.pressed = None;
            return Vec::new();
        }
        match event {
            UiInput::PointerDown => {
                self.pressed = down;
                match self.pressed {
                    Some(Hit::Field(i)) if self.rows[i].text.is_some() => {
                        if self.focused != Some(i) {
                            self.blur();
                        }
                    }
                    _ => self.blur(),
                }
            }
            UiInput::PointerUp => {
                let hit = self.hit();
                let pressed = self.pressed.take();
                if hit.is_some() && hit == pressed {
                    let actions = self.activate(hit.unwrap(), objective, bundle, context);
                    if !actions.is_empty() || !matches!(self.page, Page::Fields) || self.rebuild {
                        return actions;
                    }
                }
            }
            _ => {}
        }
        if !matches!(self.page, Page::Fields) {
            return Vec::new();
        }
        let mut commands = Vec::new();
        let mut traverse = None;
        for index in 0..self.rows.len() {
            let bounds = self.control_bounds(index);
            let area = self.area();
            let row = &mut self.rows[index];
            if let Some(actor) = &mut row.text {
                let f = actor.field_mut();
                f.scale = self.frame.scale;
                f.mobile = self.mobile;
                f.set_bounds(bounds, metrics);
                if matches!(event, UiInput::PointerDown) {
                    let [x, y] = self.frame.pointer;
                    if !area.contains(x, y) || !bounds.contains(x, y) {
                        continue;
                    }
                    // A rebuilt sequence can receive a press without a preceding mouse move.
                    f.input(&UiInput::PointerMoved { x, y }, metrics);
                }
                if !matches!(
                    event,
                    UiInput::PointerMoved { .. } | UiInput::PointerDown | UiInput::PointerUp
                ) && !f.focused()
                {
                    continue;
                }
                let response = f.input(&event, metrics);
                if f.focused() {
                    self.focused = Some(index);
                }
                if response.changed {
                    let text = f.text().unwrap();
                    let value = match row.spec.widget {
                        Widget::Int => Value::Int(strings::parse_int(&text, i32::MIN)),
                        Widget::Float(scale) => {
                            Value::Float(strings::parse_float(&text, f32::NEG_INFINITY) * scale)
                        }
                        _ => Value::Text(text),
                    };
                    set(objective, row.spec.path.as_ref().unwrap(), value);
                }
                for command in response.commands {
                    match command {
                        TextFieldCommand::Typed(_) => {}
                        TextFieldCommand::TraverseFocus { backwards } => {
                            traverse = Some((index, backwards))
                        }
                        command => commands.push(ObjectiveFieldCommand::Text(command)),
                    }
                }
            }
        }
        if let Some((index, up)) = traverse {
            let fields: Vec<_> = self
                .rows
                .iter()
                .enumerate()
                .filter_map(|(i, row)| row.text.as_ref().map(|_| i))
                .collect();
            if fields.len() == 1 {
                commands.push(ObjectiveFieldCommand::Text(TextFieldCommand::OnscreenKeyboard(false)));
                return commands;
            }
            let current = fields.iter().position(|&i| i == index).unwrap();
            let next = if up {
                (current + fields.len() - 1) % fields.len()
            } else {
                (current + 1) % fields.len()
            };
            self.blur();
            let row = fields[next];
            self.rows[row]
                .text
                .as_mut()
                .unwrap()
                .field_mut()
                .set_focused(true);
            self.focused = Some(row);
        }
        commands
    }
}

fn row_section(spec: &Spec) -> Option<Array> {
    match (&spec.path, &spec.widget) {
        (Some(Path::FlagsAdded(_)), _) => Some(Array::Added),
        (Some(Path::FlagsRemoved(_)), _) => Some(Array::Removed),
        (Some(Path::Position(..)), _) => Some(Array::Positions),
        (Some(Path::Marker(..)), _) | (_, Widget::MarkerGroup(_)) => Some(Array::Markers),
        (_, Widget::Group(array)) => Some(*array),
        _ => None,
    }
}
fn same_row(a: &Spec, b: &Spec) -> bool {
    match (&a.path, &b.path) {
        (Some(a), Some(b)) => a == b,
        (None, None) => match (&a.widget, &b.widget) {
            (Widget::Title, Widget::Title) => true,
            (Widget::Group(a), Widget::Group(b)) => a == b,
            (Widget::MarkerGroup(a), Widget::MarkerGroup(b)) => a == b,
            _ => false,
        },
        _ => false,
    }
}
fn alignment_values(hor: bool, ver: bool) -> Vec<(&'static str, i32)> {
    [
        ("topLeft", 2 | 8),
        ("top", 2),
        ("topRight", 2 | 16),
        ("left", 8),
        ("center", 1),
        ("right", 16),
        ("bottomLeft", 4 | 8),
        ("bottom", 4),
        ("bottomRight", 4 | 16),
    ]
    .into_iter()
    .filter(|(_, v)| (hor || v & (8 | 16) == 0) && (ver || v & (2 | 4) == 0))
    .collect()
}
fn vertex_field(path: Option<&Path>) -> Option<(usize, usize, usize)> {
    let Path::Marker(marker, path) = path? else {
        return None;
    };
    let rest = path.strip_prefix("vertices.")?;
    let (index, name) = rest.split_once('.').unwrap();
    let column = match name {
        "x" => 0,
        "y" => 1,
        "color" => 2,
        "u" => 3,
        "v" => 4,
        _ => unreachable!(),
    };
    Some((*marker, index.parse().unwrap(), column))
}
fn vector_field(path: Option<&Path>) -> Option<(&str, bool)> {
    match path? {
        Path::PosX => Some(("pos", false)),
        Path::PosY => Some(("pos", true)),
        Path::Position(_, y) => Some(("", *y)),
        Path::Marker(_, path) => match path.as_str() {
            "pos.x" => Some(("pos", false)),
            "pos.y" => Some(("pos", true)),
            "endPos.x" => Some(("endPos", false)),
            "endPos.y" => Some(("endPos", true)),
            _ => None,
        },
        _ => None,
    }
}

impl MapObjectiveFieldEditor {
    fn check(&self, list: &mut DrawList, styles: &Styles, bounds: Bounds, checked: bool) {
        let over = bounds.contains(self.frame.pointer[0], self.frame.pointer[1]);
        let key = match (checked, over) {
            (true, true) => "checkboxOnOver",
            (true, false) => "checkboxOn",
            (false, true) => "checkboxOver",
            (false, false) => "checkboxOff",
        };
        styles.get("defaultCheck").drawable(key).unwrap().draw(
            list,
            Bounds::new(
                bounds.x,
                bounds.y + (bounds.height - 32.0 * self.frame.scale) / 2.0,
                32.0 * self.frame.scale,
                32.0 * self.frame.scale,
            ),
            self.frame.scale,
            1.0,
        );
    }
    fn icon_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        b: Bounds,
        icon: &str,
        pressed: bool,
    ) {
        let over = b.contains(self.frame.pointer[0], self.frame.pointer[1]);
        list.color = styles
            .get("emptyi")
            .color(if pressed {
                "imageDownColor"
            } else if over {
                "imageOverColor"
            } else {
                "imageUpColor"
            })
            .unwrap();
        crate::ui::icon_draw::centered_font(
            list,
            crate::ui::fonts::icon_code(icon).unwrap(),
            crate::ui::fonts::icon_font(icon),
            [b.x + b.width / 2.0, b.y + b.height / 2.0],
        );
    }
    fn button_background(&self, list: &mut DrawList, styles: &Styles, b: Bounds, pressed: bool) {
        self.button_background_as(list, styles, b, pressed, "defaultb");
    }
    fn button_background_as(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        b: Bounds,
        pressed: bool,
        style: &str,
    ) {
        let state = if pressed {
            "down"
        } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get(style)
            .drawable(state)
            .unwrap()
            .draw(list, b, self.frame.scale, 1.0);
    }
    fn label(list: &mut DrawList, text: &str, b: Bounds, scale: f32, color: Color) {
        list.color = color;
        list.text(
            text,
            [b.x, b.y + b.height / 2.0],
            scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
    }
    fn content_icon(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        value: &ContentValue,
        context: &DatabaseContext<'_>,
        selector: bool,
    ) {
        list.color = WHITE;
        if selector && matches!(value, ContentValue::Block(reference) if reference == &context.logic.world.block_ref(0)) {
            // The content selector wraps Icon.none.getRegion(), not the
            // natural Fonts.getGlyph drawable, in a 32-unit Scaling.fit Image.
            let size = 32.0 * self.frame.scale;
            list.glyph_region_fit(
                crate::ui::fonts::icon_code("none").unwrap(),
                crate::ui::fonts::icon_font("none"),
                [
                    bounds.x + (bounds.width - size) / 2.0,
                    bounds.y + (bounds.height - size) / 2.0,
                    size,
                    size,
                ],
            );
        } else {
            let icon = context.content_value(value).ui_icon.as_ref().unwrap();
            let size = if selector { 32.0 } else { 24.0 } * self.frame.scale;
            let ratio = (size / icon.width).min(size / icon.height);
            list.sprite(
                icon.name.clone(),
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
                icon.width * ratio,
                icon.height * ratio,
                0.0,
            );
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        objective: &MapObjective,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        context: &DatabaseContext<'_>,
    ) {
        if !self.shown {
            return;
        }
        self.prepare(objective, metrics, context);
        if let Page::Alignment(path, hor, ver) = &self.page {
            let path = path.clone();
            let hor = *hor;
            let ver = *ver;
            self.page = Page::Fields;
            self.draw(list, objective, bundle, styles, metrics, assets, context);
            self.page = Page::Alignment(path.clone(), hor, ver);
            let pane = self.alignment_pane(&path, hor, ver);
            list.color = WHITE;
            list.nine_patch("pane-solid", pane.rect(), self.frame.scale);
            list.push_clip(pane.rect());
            let Value::Int(current) = self.value(objective, &path, context) else {
                unreachable!()
            };
            for (i, (name, value)) in alignment_values(hor, ver).into_iter().enumerate() {
                let bounds = self.alignment_choice(&path, hor, ver, i);
                let state = if self.pressed == Some(Hit::PickAlignment(value)) {
                    "down"
                } else if current == value {
                    "checked"
                } else if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles.get("logicTogglet").drawable(state).unwrap().draw(
                    list,
                    bounds,
                    self.frame.scale,
                    1.0,
                );
                let label = if self.logic_localization {
                    bundle
                        .get(&format!("name.token.{name}"))
                        .unwrap_or(name)
                        .to_owned()
                } else {
                    name.to_owned()
                };
                list.color = WHITE;
                list.text(
                    label,
                    [
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                    ],
                    self.frame.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
            list.pop_clip();
            return;
        }
        if !matches!(self.page, Page::Fields) {
            let page = std::mem::replace(&mut self.page, Page::Fields);
            self.draw(list, objective, bundle, styles, metrics, assets, context);
            self.page = page;
        }
        if matches!(self.page, Page::Color(_)) {
            self.picker_style = TextFieldStyle::from_style(
                styles.get("defaultField"), assets, self.frame.scale,
            );
            self.picker.draw_with_text(list, bundle, styles, &self.picker_style, metrics);
            return;
        }
        self.frame.pressed = match self.pressed {
            Some(Hit::Field(i)) => Some(i + 1),
            _ => None,
        };
        let title = match self.page {
            Page::Markers => "@add",
            Page::Fields => "@editor.objectives",
            _ => "",
        };
        self.frame.background(list, bundle, styles, title);
        if matches!(self.page, Page::Fields | Page::Markers) {
            draw_close(&self.frame, list, bundle, styles, metrics, assets, self.pressed == Some(Hit::Back));
        }
        let s = self.frame.scale;
        match &self.page {
            Page::Fields => {
                let area = self.area();
                list.push_clip(area.rect());
                let current = specs(objective, context);
                for i in 0..self.rows.len() {
                    let b = self.row_bounds(i);
                    if b.y + b.height < area.y || b.y > area.y + area.height {
                        continue;
                    }
                    let control = self.control_bounds(i);
                    let spec = &current[i];
                    if matches!(
                        spec.widget,
                        Widget::Group(_) | Widget::MarkerGroup(_) | Widget::Title
                    ) {
                        list.color = WHITE;
                        list.nine_patch("button", [b.x, b.y, b.width, b.height - 4.0 * s], s);
                        let label = match spec.widget {
                            Widget::MarkerGroup(_) => String::new(),
                            Widget::Title => bundle
                                .get(&spec.label)
                                .unwrap_or(objective.kind.type_name())
                                .to_owned(),
                            Widget::Group(_) => format!("{}:", spec.label),
                            _ => unreachable!(),
                        };
                        Self::label(
                            list,
                            &label,
                            Bounds::new(b.x + 10.0 * s, b.y, b.width - 150.0 * s, b.height),
                            s,
                            rgba(0xffd37fff),
                        );
                        match &spec.widget {
                            Widget::Group(array) => self.icon_button(
                                list,
                                styles,
                                Bounds::new(
                                    b.x + b.width - 44.0 * s,
                                    b.y + 4.0 * s,
                                    40.0 * s,
                                    40.0 * s,
                                ),
                                "add",
                                self.pressed == Some(Hit::Add(array.clone())),
                            ),
                            Widget::MarkerGroup(index) => {
                                self.icon_button(
                                    list,
                                    styles,
                                    Bounds::new(
                                        b.x + b.width - 132.0 * s,
                                        b.y + 4.0 * s,
                                        40.0 * s,
                                        40.0 * s,
                                    ),
                                    "trash",
                                    self.pressed == Some(Hit::Remove(Array::Markers, *index)),
                                );
                                self.icon_button(
                                    list,
                                    styles,
                                    Bounds::new(
                                        b.x + b.width - 88.0 * s,
                                        b.y + 4.0 * s,
                                        40.0 * s,
                                        40.0 * s,
                                    ),
                                    "upOpen",
                                    self.pressed == Some(Hit::MoveMarker(*index, true)),
                                );
                                self.icon_button(
                                    list,
                                    styles,
                                    Bounds::new(
                                        b.x + b.width - 44.0 * s,
                                        b.y + 4.0 * s,
                                        40.0 * s,
                                        40.0 * s,
                                    ),
                                    "downOpen",
                                    self.pressed == Some(Hit::MoveMarker(*index, false)),
                                );
                            }
                            Widget::Title => {}
                            _ => unreachable!(),
                        }
                        continue;
                    }
                    if let Some((_, vertex, column)) = vertex_field(spec.path.as_ref()) {
                        if vertex == 0 && column == 0 {
                            Self::label(
                                list,
                                "vertices: ",
                                Bounds::new(b.x + 8.0 * s, b.y, 92.0 * s, b.height),
                                s,
                                WHITE,
                            );
                        }
                        let label_width = if column == 2 { 55.0 * s } else { 22.0 * s };
                        Self::label(
                            list,
                            &format!("{}:", spec.label),
                            Bounds::new(
                                control.x - label_width,
                                b.y,
                                label_width,
                                b.height,
                            ),
                            s,
                            WHITE,
                        );
                    } else if let Some((group, y)) = vector_field(spec.path.as_ref()) {
                        if !y && !group.is_empty() {
                            Self::label(
                                list,
                                &format!("{group}: "),
                                Bounds::new(
                                    b.x + 8.0 * s,
                                    b.y - b.height,
                                    control.x - b.x - 56.0 * s,
                                    b.height * 2.0,
                                ),
                                s,
                                WHITE,
                            );
                        }
                        Self::label(
                            list,
                            if y { "y:" } else { "x:" },
                            Bounds::new(control.x - 36.0 * s, b.y, 32.0 * s, b.height),
                            s,
                            WHITE,
                        );
                        if let Some((array, index)) = &spec.remove {
                            self.icon_button(
                                list,
                                styles,
                                Bounds::new(b.x, b.y + 4.0 * s, 40.0 * s, 40.0 * s),
                                "trash",
                                self.pressed == Some(Hit::Remove(array.clone(), *index)),
                            );
                        }
                    } else if let Some((array, index)) = &spec.remove {
                        self.icon_button(
                            list,
                            styles,
                            Bounds::new(b.x, b.y + 4.0 * s, 40.0 * s, 40.0 * s),
                            "trash",
                            self.pressed == Some(Hit::Remove(array.clone(), *index)),
                        );
                    } else {
                        Self::label(
                            list,
                            &format!("{}: ", spec.label),
                            Bounds::new(b.x + 8.0 * s, b.y, control.x - b.x - 16.0 * s, b.height),
                            s,
                            WHITE,
                        );
                    }
                    match (&spec.widget, spec.value.as_ref().unwrap()) {
                        (Widget::Bool, Value::Bool(_)) => {
                            self.check(list, styles, control, self.rows[i].checked.unwrap() != 0)
                        }
                        (Widget::IndexBool, Value::Int(_)) => {
                            self.check(list, styles, control, self.rows[i].checked.unwrap() != -1)
                        }
                        (Widget::LabelFlag, Value::Int(_)) => {
                            let v = self.rows[i].checked.unwrap();
                            for (offset, bit, key) in
                                [(0.5, 1, "marker.background"), (0.0, 2, "marker.outline")]
                            {
                                let b = Bounds::new(
                                    control.x,
                                    control.y + control.height * offset,
                                    control.width,
                                    control.height / 2.0,
                                );
                                self.check(list, styles, b, v & bit == bit);
                                Self::label(
                                    list,
                                    bundle.get(key).unwrap_or(key),
                                    Bounds::new(b.x + 36.0 * s, b.y, b.width - 36.0 * s, b.height),
                                    s,
                                    WHITE,
                                );
                            }
                        }
                        (Widget::Content(_), Value::Content(key)) => {
                            self.button_background(
                                list,
                                styles,
                                Bounds::new(control.x, control.y, 40.0 * s, control.height),
                                self.pressed == Some(Hit::Field(i)),
                            );
                            self.content_icon(
                                list,
                                Bounds::new(control.x, control.y, 40.0 * s, control.height),
                                key,
                                context,
                                false,
                            );
                        }
                        (Widget::Team, Value::Team(team)) => {
                            let b = Bounds::new(control.x, control.y, 40.0 * s, control.height);
                            self.button_background_as(
                                list,
                                styles,
                                b,
                                self.pressed == Some(Hit::Field(i)),
                                "squarei",
                            );
                            list.color = Team::get(i32::from(*team)).color;
                            list.rect(b.x + 8.0 * s, b.y + 8.0 * s, 24.0 * s, 24.0 * s);
                        }
                        (Widget::Color, Value::Color(color)) => {
                            let b = Bounds::new(control.x, control.y, 50.0 * s, control.height);
                            self.button_background_as(
                                list,
                                styles,
                                b,
                                self.pressed == Some(Hit::Field(i)),
                                "squarei",
                            );
                            list.color = WHITE;
                            list.sprite(
                                "alpha-bg",
                                b.x + b.width / 2.0,
                                b.y + b.height / 2.0,
                                b.width - 8.0 * s,
                                b.height - 8.0 * s,
                                0.0,
                            );
                            list.color = *color;
                            list.rect(
                                b.x + 4.0 * s,
                                b.y + 4.0 * s,
                                b.width - 8.0 * s,
                                b.height - 8.0 * s,
                            );
                        }
                        (Widget::Alignment { .. }, Value::Int(value)) => {
                            let name = crate::logic::l_statement::ALIGNS
                                .iter().copied()
                                .find(|(_, v)| v == value)
                                .map(|(name, _)| name)
                                .unwrap_or("center");
                            self.frame
                                .button(list, bundle, styles, i + 1, control, name, true);
                        }
                        (Widget::Logic, _) => {
                            let b = Bounds::new(control.x, control.y, 40.0 * s, control.height);
                            self.button_background(
                                list,
                                styles,
                                b,
                                self.pressed == Some(Hit::Field(i)),
                            );
                            list.color = WHITE;
                            crate::ui::icon_draw::centered_font(
                                list,
                                crate::ui::fonts::icon_code("pencil").unwrap(),
                                crate::ui::fonts::icon_font("pencil"),
                                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                            );
                        }
                        (Widget::Text(_) | Widget::Int | Widget::Float(_), _) => {
                            let field = self.rows[i].text.as_mut().unwrap().field_mut();
                            field.scale = s;
                            field.style = TextFieldStyle::from_style(
                                styles.get(if matches!(spec.widget, Widget::Text(true)) {
                                    "areaField"
                                } else {
                                    "defaultField"
                                }),
                                assets,
                                s,
                            );
                            field.set_bounds(control, metrics);
                            field.draw(list, metrics, 1.0);
                        }
                        _ => unreachable!(),
                    }
                }
                list.pop_clip();
            }
            Page::Content(_, entries) => {
                list.push_clip(self.selection.clip().rect());
                for (i, entry) in entries.iter().enumerate() {
                    self.content_icon(list, self.selection_image_bounds(i), entry, context, true);
                }
                list.pop_clip();
            }
            Page::Team(_) => {
                list.push_clip(self.selection.clip().rect());
                for (i, team) in Team::base_teams().iter().enumerate() {
                    let b = self.selection_image_bounds(i);
                    list.color = team.color;
                    list.rect(b.x, b.y, b.width, b.height);
                }
                list.pop_clip();
            }
            Page::Alignment(..) => unreachable!(),
            Page::Markers => {
                self.selection.type_style(assets, s);
                self.selection.layout_types(&self.frame, marker_fields::TYPE_NAMES.len());
                let pressed = match self.pressed { Some(Hit::PickMarker(i)) => Some(i), _ => None };
                self.selection.draw_types(list, bundle, styles, &self.frame, "marker",
                    marker_fields::TYPE_NAMES.into_iter(), pressed);
            }
            Page::Color(_) => unreachable!(),
        }
        list.color = WHITE;
    }
}
