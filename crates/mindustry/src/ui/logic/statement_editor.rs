// Source: core/src/mindustry/logic/LStatement.java
// Source: core/src/mindustry/logic/LStatements.java
// Source: core/src/mindustry/game/MapObjectives.java
// Source: core/src/mindustry/graphics/Layer.java
use crate::{
    arc::graphics::Color,
    graphics::Layer,
    logic::{
        ConditionOp, GlobalVars, LAccess, LCategory, LMarkerControl, LStatement, LUnitControl, LogicOp,
        l_statements::{self, StatementSpec},
    },
    ui::Bundle,
};

/// The field index is the serialized LogicIO field, not its visual position.
#[derive(Clone, Debug)]
pub struct StatementField {
    pub index: usize,
    pub label: &'static str,
    pub choices: Vec<&'static str>,
    pub button: bool,
    pub picker: Option<FieldPicker>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldPicker {
    Color,
    Alignment,
    LineAlignment,
    Layer,
    Character,
    Unit,
    Ore,
    Sensor,
    Property,
    Status,
    Weather,
    Sound,
}

pub const ALIGNMENTS: [&str; 9] = [
    "@topLeft", "@top", "@topRight",
    "@left", "@center", "@right",
    "@bottomLeft", "@bottom", "@bottomRight",
];

// Layer.class.getFields() in declaration order.
pub const DRAW_LAYERS: &[(&str, f32)] = &[
    ("min", Layer::MIN),
    ("background", Layer::BACKGROUND),
    ("floor", Layer::FLOOR),
    ("scorch", Layer::SCORCH),
    ("debris", Layer::DEBRIS),
    ("blockUnder", Layer::BLOCK_UNDER),
    ("block", Layer::BLOCK),
    ("blockCracks", Layer::BLOCK_CRACKS),
    ("blockAfterCracks", Layer::BLOCK_AFTER_CRACKS),
    ("blockAdditive", Layer::BLOCK_ADDITIVE),
    ("blockProp", Layer::BLOCK_PROP),
    ("blockOver", Layer::BLOCK_OVER),
    ("blockBuilding", Layer::BLOCK_BUILDING),
    ("turret", Layer::TURRET),
    ("turretHeat", Layer::TURRET_HEAT),
    ("groundUnit", Layer::GROUND_UNIT),
    ("power", Layer::POWER),
    ("legUnit", Layer::LEG_UNIT),
    ("darkness", Layer::DARKNESS),
    ("plans", Layer::PLANS),
    ("flyingUnitLow", Layer::FLYING_UNIT_LOW),
    ("bullet", Layer::BULLET),
    ("effect", Layer::EFFECT),
    ("flyingUnit", Layer::FLYING_UNIT),
    ("overlayUI", Layer::OVERLAY_UI),
    ("buildBeam", Layer::BUILD_BEAM),
    ("shields", Layer::SHIELDS),
    ("weather", Layer::WEATHER),
    ("light", Layer::LIGHT),
    ("playerName", Layer::PLAYER_NAME),
    ("fogOfWar", Layer::FOG_OF_WAR),
    ("space", Layer::SPACE),
    ("end", Layer::END),
    ("endPixeled", Layer::END_PIXELED),
    ("max", Layer::MAX),
];

/// LStatements.showSelect columns and unscaled cell dimensions.
pub fn choice_grid(statement: &LStatement, index: usize) -> (usize, f32, f32) {
    let kind = spec(&statement.opcode).fields[index].0;
    match (statement.opcode.as_str(), kind) {
        ("draw" | "ucontrol", _) | ("ulocate", "BlockFlag") => (2, 120.0, 50.0),
        ("control" | "ulocate", _) | (_, "RadarTarget") => (2, 110.0, 50.0),
        (_, "RadarSort") => (2, 100.0, 50.0),
        (_, "LogicOp") => (4, 64.0, 38.0),
        (_, "ConditionOp") => (3, 95.0, 38.0),
        ("query", _) => (4, 100.0, 38.0),
        ("setrule" | "message" | "fetch", _) => (2, 150.0, 38.0),
        ("cutscene", _) => (3, 120.0, 40.0),
        ("setmarker", _) => (3, 140.0, 50.0),
        ("makemarker", _) => (2, 160.0, 50.0),
        _ => (4, 60.0, 38.0),
    }
}

pub fn toggle(statement: &LStatement, index: usize) -> Option<&'static str> {
    let current = statement.fields[index].as_str();
    match (statement.opcode.as_str(), index) {
        ("query", 0) => Some(if current == "circle" { "rect" } else { "circle" }),
        ("status" | "playsound", 0) => Some(if current == "true" { "false" } else { "true" }),
        _ => None,
    }
}

pub fn spec(opcode: &str) -> &'static StatementSpec {
    l_statements::STATEMENTS
        .iter()
        .find(|s| s.opcode == opcode)
        .or_else(|| l_statements::extension(opcode).map(|s| s.spec))
        .unwrap()
}

pub fn create(opcode: &str) -> LStatement {
    let definition = spec(opcode);
    LStatement {
        opcode: opcode.into(),
        fields: definition.fields.iter().map(|f| f.2.into()).collect(),
        privileged: definition.privileged,
    }
}

pub fn type_name(opcode: &str) -> &'static str {
    match opcode {
        "noop" => "Invalid",
        "read" => "Read",
        "write" => "Write",
        "draw" => "Draw",
        "print" => "Print",
        "printchar" => "PrintChar",
        "format" => "Format",
        "drawflush" => "DrawFlush",
        "printflush" => "PrintFlush",
        "getlink" => "GetLink",
        "control" => "Control",
        "radar" => "Radar",
        "sensor" => "Sensor",
        "set" => "Set",
        "op" => "Operation",
        "select" => "Select",
        "wait" => "Wait",
        "stop" => "Stop",
        "lookup" => "Lookup",
        "packcolor" => "PackColor",
        "unpackcolor" => "UnpackColor",
        "end" => "End",
        "jump" => "Jump",
        "ubind" => "UnitBind",
        "ucontrol" => "UnitControl",
        "uradar" => "UnitRadar",
        "ulocate" => "UnitLocate",
        "query" => "Query",
        "getblock" => "GetBlock",
        "setblock" => "SetBlock",
        "spawn" => "SpawnUnit",
        "bullet" => "SpawnBullet",
        "status" => "ApplyStatus",
        "weathersense" => "WeatherSense",
        "weatherset" => "WeatherSet",
        "spawnwave" => "SpawnWave",
        "setrule" => "SetRule",
        "message" => "FlushMessage",
        "cutscene" => "Cutscene",
        "effect" => "Effect",
        "explosion" => "Explosion",
        "setrate" => "SetRate",
        "fetch" => "Fetch",
        "sync" => "Sync",
        "clientdata" => "ClientData",
        "getflag" => "GetFlag",
        "setflag" => "SetFlag",
        "setprop" => "SetProp",
        "playsound" => "PlaySound",
        "playmusic" => "PlayMusic",
        "setmarker" => "SetMarker",
        "makemarker" => "MakeMarker",
        "localeprint" => "LocalePrint",
        _ => l_statements::extension(opcode).unwrap().type_name,
    }
}

pub fn localized_name(opcode: &str, bundle: &Bundle, localized: bool) -> String {
    let name = type_name(opcode);
    if localized {
        if let Some(text) = bundle.get(&format!("instruction.{}", name.to_lowercase())) {
            return text.to_owned();
        }
    }
    let mut text = String::new();
    for (index, ch) in name.chars().enumerate() {
        if index > 0 && ch.is_uppercase() {
            text.push(' ');
        }
        text.push(ch);
    }
    text
}

pub fn category(opcode: &str) -> i32 {
    match opcode {
        "noop" => LCategory::UNKNOWN,
        "read" | "write" | "draw" | "print" | "printchar" | "format" => LCategory::IO,
        "drawflush" | "printflush" | "getlink" | "control" | "radar" | "sensor" => LCategory::BLOCK,
        "set" | "op" | "select" | "lookup" | "packcolor" | "unpackcolor" => LCategory::OPERATION,
        "wait" | "stop" | "end" | "jump" | "setrate" => LCategory::CONTROL,
        "ubind" | "ucontrol" | "uradar" | "ulocate" => LCategory::UNIT,
        "query" | "getblock" | "setblock" | "spawn" | "bullet" | "status" | "weathersense"
        | "weatherset" | "spawnwave" | "setrule" | "message" | "cutscene" | "effect"
        | "explosion" | "fetch" | "sync" | "clientdata" | "getflag" | "setflag" | "setprop"
        | "playsound" | "playmusic" | "setmarker" | "makemarker" | "localeprint" => LCategory::WORLD,
        _ => l_statements::extension(opcode).unwrap().category,
    }
}

pub fn color(opcode: &str) -> Color {
    LCategory::color(category(opcode))
}

pub fn available(
    privileged: bool,
    unit_control: bool,
    search: &str,
    bundle: &Bundle,
    localized: bool,
) -> Vec<&'static StatementSpec> {
    let search = search.to_lowercase();
    let extensions = l_statements::extensions()
        .into_iter()
        .filter(|s| !s.hidden && !(privileged && s.non_privileged))
        .map(|s| s.spec);
    l_statements::STATEMENTS
        .iter()
        .chain(extensions)
        .filter(|s| {
            s.opcode != "noop"
                && s.opcode != "clientdata"
                && (!s.privileged || privileged)
                && (privileged || unit_control || category(s.opcode) != LCategory::UNIT)
                && (search.is_empty()
                    || type_name(s.opcode).to_lowercase().contains(&search)
                    || localized_name(s.opcode, bundle, localized)
                        .to_lowercase()
                        .contains(&search))
        })
        .collect()
}

fn field(statement: &LStatement, index: usize, label: &'static str) -> StatementField {
    let kind = spec(&statement.opcode).fields[index].0;
    let choices = match (statement.opcode.as_str(), index, kind) {
        ("control", 0, _) => LAccess::controls().map(LAccess::name).collect(),
        ("lookup", 0, _) => GlobalVars::LOOKABLE_CONTENT.iter().map(|kind| kind.name()).collect(),
        ("makemarker", 0, _) => vec![
            "shapeText", "point", "shape", "text", "line", "texture", "quad", "light",
        ],
        ("setblock", 0, _) => crate::logic::TileLayer::SETTABLE.iter().map(|layer| layer.name()).collect(),
        ("query", 1, _) => crate::logic::QueryType::QUERYABLE.iter().map(|kind| kind.name()).collect(),
        ("ulocate", 1, _) => vec![
            "core",
            "storage",
            "generator",
            "turret",
            "factory",
            "repair",
            "battery",
            "reactor",
            "drill",
            "shield",
        ],
        (_, _, "boolean") => vec!["false", "true"],
        _ => l_statements::enum_values(kind).to_vec(),
    };
    StatementField {
        index,
        label,
        choices,
        button: statement.opcode == "effect" && index == 0,
        picker: match (statement.opcode.as_str(), statement.fields[0].as_str(), index) {
            ("draw", "col", 1) | ("effect", _, 4)
            | ("setmarker", "color", 2) | ("setmarker", "colori", 3) => Some(FieldPicker::Color),
            ("draw", "print", 3) | ("setmarker", "textAlign", 2) => Some(FieldPicker::Alignment),
            ("setmarker", "lineAlign", 2) => Some(FieldPicker::LineAlignment),
            ("setmarker", "drawLayer", 2) => Some(FieldPicker::Layer),
            ("printchar", _, 0) => Some(FieldPicker::Character),
            ("ubind", _, 0) => Some(FieldPicker::Unit),
            ("ulocate", "ore", 3) => Some(FieldPicker::Ore),
            ("sensor", _, 2) => Some(FieldPicker::Sensor),
            ("setprop", _, 0) => Some(FieldPicker::Property),
            ("status", _, 1) => Some(FieldPicker::Status),
            ("weathersense", _, 1) | ("weatherset", _, 0) => Some(FieldPicker::Weather),
            ("playsound", _, 1) => Some(FieldPicker::Sound),
            _ => None,
        },
    }
}

/// Rebuilds exactly the parameter-dependent parts of a statement editor.
/// Hidden serialized parameters remain in the canonical statement.
pub fn fields(statement: &LStatement) -> Vec<StatementField> {
    let f = &statement.fields;
    let indexes: Vec<(usize, &'static str)> = match statement.opcode.as_str() {
        "jump" if f[1] == "always" => vec![(1, "if")],
        "jump" => vec![(2, "if"), (1, "op"), (3, "compare")],
        "op" => {
            let op = LogicOp::from_name(&f[0]).unwrap();
            if op.unary() {
                vec![(1, "result"), (0, "op"), (2, "a")]
            } else if op.func() {
                vec![(1, "result"), (0, "op"), (2, "a"), (3, "b")]
            } else {
                vec![(1, "result"), (2, "a"), (0, "op"), (3, "b")]
            }
        }
        "select" if f[1] == "always" => vec![(0, "result"), (1, "if"), (4, "then"), (5, "else")],
        "select" => vec![(0, "result"), (2, "if"), (1, "op"), (3, "compare"), (4, "then"), (5, "else")],
        "lookup" => vec![(1, "result"), (0, "type"), (2, "id")],
        "printchar" => vec![(0, "char")],
        "sensor" => vec![(0, "to"), (2, "type"), (1, "in")],
        "control" => {
            let mut fields = vec![(0, "type"), (1, "of")];
            fields.extend(
                LAccess::from_name(&f[0])
                    .unwrap()
                    .params()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (i + 2, *p)),
            );
            fields
        }
        "ucontrol" => {
            let mut fields = vec![(0, "type")];
            fields.extend(
                LUnitControl::from_name(&f[0])
                    .unwrap()
                    .params()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (i + 1, *p)),
            );
            fields
        }
        "setmarker" => {
            let mut fields = vec![(0, "type"), (1, "id")];
            fields.extend(
                LMarkerControl::from_name(&f[0])
                    .unwrap()
                    .params()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (i + 2, *p)),
            );
            fields
        }
        "draw" => {
            let params: &[(usize, &str)] = match f[0].as_str() {
                "clear" => &[(1, "r"), (2, "g"), (3, "b")],
                "color" => &[(1, "r"), (2, "g"), (3, "b"), (4, "a")],
                "col" => &[(1, "color")],
                "stroke" => &[(1, "stroke")],
                "line" => &[(1, "x"), (2, "y"), (3, "x2"), (4, "y2")],
                "rect" | "lineRect" => &[(1, "x"), (2, "y"), (3, "width"), (4, "height")],
                "poly" | "linePoly" => &[
                    (1, "x"),
                    (2, "y"),
                    (3, "sides"),
                    (4, "radius"),
                    (5, "rotation"),
                ],
                "triangle" => &[
                    (1, "x"),
                    (2, "y"),
                    (3, "x2"),
                    (4, "y2"),
                    (5, "x3"),
                    (6, "y3"),
                ],
                "image" => &[
                    (1, "x"),
                    (2, "y"),
                    (3, "image"),
                    (4, "size"),
                    (5, "rotation"),
                ],
                "print" => &[(1, "x"), (2, "y"), (3, "align")],
                "translate" | "scale" => &[(1, "x"), (2, "y")],
                "rotate" => &[(3, "angle")],
                "reset" => &[],
                _ => unreachable!(),
            };
            let mut fields = vec![(0, "type")];
            fields.extend_from_slice(params);
            fields
        }
        "ulocate" => {
            let mut fields = vec![(0, "locate")];
            match f[0].as_str() {
                "building" => fields.extend([(1, "group"), (2, "enemy")]),
                "ore" => fields.push((3, "ore")),
                "spawn" | "damaged" => {}
                _ => unreachable!(),
            }
            fields.extend([(4, "outX"), (5, "outY"), (6, "found")]);
            if f[0] != "ore" {
                fields.push((7, "building"));
            }
            fields
        }
        "radar" | "uradar" => {
            let mut fields = vec![(6, "result")];
            if statement.opcode == "radar" {
                fields.push((4, "from"));
            }
            fields.extend([(0, "target1"), (1, "target2"), (2, "target3"), (5, "order"), (3, "sort")]);
            fields
        }
        "query" if f[0] == "circle" => vec![
            (0, "shape"),
            (1, "type"),
            (2, "team"),
            (3, "x"),
            (4, "y"),
            (5, "radius"),
        ],
        "query" => vec![(0, "shape"), (1, "type"), (2, "team"), (3, "x"), (4, "y"), (5, "width"), (6, "height")],
        "getblock" => vec![(1, " ="), (0, "layer"), (2, "x"), (3, "y")],
        "setblock" => {
            let mut fields = vec![(0, "layer"), (2, "x"), (3, "y"), (1, "block")];
            if f[0] == "block" {
                fields.extend([(4, "team"), (5, "rotation")]);
            }
            fields
        }
        "spawn" => vec![(5, "-spawn"), (0, "type"), (1, "x"), (2, "y"), (4, "team"), (3, "angle"), (6, "effect")],
        "spawnwave" => vec![(2, "natural"), (0, "x"), (1, "y")],
        "clientdata" => vec![(1, "value"), (0, "channel"), (2, "reliable")],
        "setrate" => vec![(0, "ipt = ")],
        "status" if f[0] == "true" => vec![(0, "clear"), (1, "effect"), (2, "target")],
        "status" => vec![(0, "clear"), (1, "effect"), (2, "target"), (3, "seconds")],
        "playsound" if f[0] == "true" => vec![
            (0, "positional"),
            (1, "id"),
            (2, "volume"),
            (3, "pitch"),
            (5, "x"),
            (6, "y"),
            (7, "limit"),
        ],
        "playsound" => vec![
            (0, "positional"),
            (1, "id"),
            (2, "volume"),
            (3, "pitch"),
            (4, "pan"),
            (7, "limit"),
        ],
        "message" if f[0] == "notify" || f[0] == "mission" => vec![(0, "type"), (2, "success")],
        "message" => vec![(0, "type"), (1, "duration"), (2, "success")],
        "cutscene" => {
            let labels: &[&str] = match f[0].as_str() {
                "active" | "getHud" => &["result"],
                "pan" => &["x", "y", "speed"],
                "zoom" => &["level"],
                "stop" => &[],
                "shake" => &["amount", "duration"],
                "setHud" => &["shown"],
                _ => unreachable!(),
            };
            let mut fields = vec![(0, "action")];
            fields.extend(labels.iter().enumerate().map(|(i, p)| (i + 1, *p)));
            fields
        }
        "setrule" if f[0] == "mapArea" => vec![(0, "rule"), (2, "x"), (3, "y"), (4, "w"), (5, "h")],
        "setrule" if team_rule(&f[0]) => vec![(0, "rule"), (2, "of"), (1, "value")],
        "setrule" => vec![(0, "rule"), (1, "value")],
        "fetch" => {
            let mut fields = vec![(1, "result"), (0, "type"), (2, "team")];
            if !f[0].ends_with("Count") {
                fields.push((3, "#"));
            }
            if matches!(f[0].as_str(), "build" | "buildCount") {
                fields.push((4, "block"));
            }
            if matches!(f[0].as_str(), "unit" | "unitCount") {
                fields.push((4, "unit"));
            }
            fields
        }
        _ => spec(&statement.opcode)
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| (i, f.1))
            .collect(),
    };
    indexes
        .into_iter()
        .map(|(i, label)| field(statement, i, label))
        .collect()
}

pub fn fields_with_effects(
    statement: &LStatement,
    effects: &crate::logic::logic_fx::LogicFx,
) -> Vec<StatementField> {
    if statement.opcode != "effect" {
        return fields(statement);
    }
    let mut indexes = vec![(0, "type"), (1, "x"), (2, "y")];
    if let Some(entry) = effects.get(&statement.fields[0]) {
        let entry = entry.borrow();
        if entry.color {
            indexes.push((4, "color"));
        }
        if entry.size || entry.rotate {
            indexes.push((3, if entry.size { "size" } else { "rotation" }));
        }
        if entry.data.is_some() {
            indexes.push((5, "data"));
        }
    }
    indexes
        .into_iter()
        .map(|(index, label)| field(statement, index, label))
        .collect()
}

pub fn choice_label(
    statement: &LStatement,
    index: usize,
    value: &str,
    bundle: &Bundle,
    localized: bool,
) -> String {
    let token = match (statement.opcode.as_str(), index) {
        ("effect" | "makemarker" | "query", 0) => Some(value),
        ("playsound", 0) => Some(if value == "true" { "positional" } else { "global" }),
        ("status", 0) => Some(if value == "true" { "clear" } else { "apply" }),
        ("draw", 3) | ("setmarker", 2) => value.strip_prefix('@'),
        _ => None,
    };
    if let Some(value) = token {
        return if localized {
            bundle
                .get(&format!("name.token.{value}"))
                .unwrap_or(value)
                .into()
        } else {
            value.into()
        };
    }
    let kind = spec(&statement.opcode).fields[index].0;
    let symbol = match kind {
        "LogicOp" => Some(LogicOp::from_name(value).unwrap().symbol()),
        "ConditionOp" => Some(ConditionOp::from_name(value).unwrap().symbol()),
        _ => None,
    };
    if let Some(symbol) = symbol {
        if localized
            && matches!(
                symbol,
                "not" | "and" | "or" | "b-and" | "xor" | "flip" | "always"
            )
        {
            return bundle
                .get(&format!("name.token.{symbol}"))
                .unwrap_or(symbol)
                .into();
        }
        return symbol.into();
    }
    if localized {
        let key = format!("{}.label.{}", kind.to_lowercase(), value.to_lowercase());
        if let Some(label) = bundle.get(&key) {
            return label.into();
        }
    }
    value.into()
}

fn team_rule(rule: &str) -> bool {
    matches!(
        rule,
        "buildSpeed"
            | "unitHealth"
            | "unitBuildSpeed"
            | "unitMineSpeed"
            | "unitCost"
            | "unitDamage"
            | "blockHealth"
            | "blockDamage"
            | "rtsMinSquad"
            | "rtsMinWeight"
    )
}

pub fn choose(statement: &mut LStatement, index: usize, value: &str) {
    statement.fields[index] = value.into();
    if statement.opcode == "draw" && index == 0 {
        match value {
            "color" => statement.fields[4] = "255".into(),
            "image" => {
                statement.fields[3] = "@copper".into();
                statement.fields[4] = "32".into();
                statement.fields[5] = "0".into();
            }
            "print" => statement.fields[3] = "@bottomLeft".into(),
            _ => {}
        }
    }
    prepare_ui(statement);
}

pub fn prepare_ui(statement: &mut LStatement) {
    if statement.opcode == "setrule"
        && team_rule(&statement.fields[0])
        && statement.fields[2] == "0"
    {
        statement.fields[2] = "@sharded".into();
    }
}
