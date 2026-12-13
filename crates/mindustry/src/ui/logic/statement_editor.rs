// Source: core/src/mindustry/logic/LStatement.java
// Source: core/src/mindustry/logic/LStatements.java
use crate::{
    arc::graphics::Color,
    graphics::Pal,
    logic::{
        ConditionOp, LAccess, LMarkerControl, LStatement, LUnitControl, LogicOp,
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
}

pub fn spec(opcode: &str) -> &'static StatementSpec {
    l_statements::STATEMENTS
        .iter()
        .find(|s| s.opcode == opcode)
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
        _ => unreachable!(),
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

pub fn category(opcode: &str) -> &'static str {
    match opcode {
        "noop" => "unknown",
        "read" | "write" | "draw" | "print" | "printchar" | "format" => "io",
        "drawflush" | "printflush" | "getlink" | "control" | "radar" | "sensor" => "block",
        "set" | "op" | "select" | "lookup" | "packcolor" | "unpackcolor" => "operation",
        "wait" | "stop" | "end" | "jump" | "setrate" => "control",
        "ubind" | "ucontrol" | "uradar" | "ulocate" => "unit",
        _ => "world",
    }
}

pub fn color(opcode: &str) -> Color {
    match category(opcode) {
        "unknown" => Pal::DARKISH_GRAY,
        "io" => Pal::LOGIC_IO,
        "block" => Pal::LOGIC_BLOCKS,
        "operation" => Pal::LOGIC_OPERATIONS,
        "control" => Pal::LOGIC_CONTROL,
        "unit" => Pal::LOGIC_UNITS,
        "world" => Pal::LOGIC_WORLD,
        _ => unreachable!(),
    }
}

pub fn available(
    privileged: bool,
    unit_control: bool,
    search: &str,
    bundle: &Bundle,
    localized: bool,
) -> Vec<&'static StatementSpec> {
    let search = search.to_lowercase();
    l_statements::STATEMENTS
        .iter()
        .filter(|s| {
            s.opcode != "noop"
                && s.opcode != "clientdata"
                && (!s.privileged || privileged)
                && (privileged || unit_control || category(s.opcode) != "unit")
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
        ("lookup", 0, _) => vec!["block", "unit", "item", "liquid", "team"],
        ("setblock", 0, _) => vec!["floor", "ore", "block"],
        ("query", 1, _) => vec!["unit", "building"],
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
        "select" if f[1] == "always" => vec![(0, "result"), (1, "if"), (4, "a"), (5, "b")],
        "select" => vec![(0, "result"), (2, "comp0"), (1, "op"), (3, "comp1"), (4, "a"), (5, "b")],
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
        "uradar" => vec![
            (0, "target1"),
            (1, "target2"),
            (2, "target3"),
            (3, "sort"),
            (5, "order"),
            (6, "result"),
        ],
        "query" if f[0] == "circle" => vec![
            (0, "shape"),
            (1, "type"),
            (2, "team"),
            (3, "x"),
            (4, "y"),
            (5, "radius"),
        ],
        "setblock" if f[0] != "block" => vec![(0, "layer"), (1, "block"), (2, "x"), (3, "y")],
        "status" if f[0] == "true" => vec![(0, "clear"), (1, "effect"), (2, "unit")],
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

pub fn fields_with_effects(statement: &LStatement, effects: &crate::logic::logic_fx::LogicFx) -> Vec<StatementField> {
    if statement.opcode != "effect" { return fields(statement); }
    let mut indexes = vec![(0, "type"), (1, "x"), (2, "y")];
    if let Some(entry) = effects.get(&statement.fields[0]) {
        let entry = entry.borrow();
        if entry.color { indexes.push((4, "color")); }
        if entry.size || entry.rotate { indexes.push((3, if entry.size { "size" } else { "rotation" })); }
        if entry.data.is_some() { indexes.push((5, "data")); }
    }
    indexes.into_iter().map(|(index, label)| field(statement, index, label)).collect()
}

pub fn choice_label(
    statement: &LStatement,
    index: usize,
    value: &str,
    bundle: &Bundle,
    localized: bool,
) -> String {
    if statement.opcode == "effect" && index == 0 {
        return if localized {
            bundle.get(&format!("name.token.{value}")).unwrap_or(value).into()
        } else { value.into() };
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

/// LCanvas.tooltip creates no listener when the normalized key is absent.
pub fn tooltip_key(key: &str, bundle: &Bundle) -> Option<String> {
    let key = key.to_lowercase().replace(' ', "");
    bundle.get(&key).map(|_| key)
}

/// Original parameter labels where serialized field names differ from the UI.
pub fn parameter_tooltip_key(
    statement: &LStatement,
    field: &StatementField,
    bundle: &Bundle,
    localized: bool,
) -> Option<String> {
    let label = match (statement.opcode.as_str(), field.index) {
        ("op", _) => return None,
        ("sensor", 1) => "in",
        ("radar" | "uradar", 0) => "target",
        ("radar" | "uradar", 1 | 2) => "and",
        ("radar", 4) => "from",
        ("radar" | "uradar", 5) => "order",
        ("radar" | "uradar", 6) => "output",
        _ => field.label,
    };
    let label = if localized {
        bundle.get(&format!("name.token.{label}")).unwrap_or(label)
    } else { label };
    tooltip_key(&format!("{}.{}", type_name(&statement.opcode), label.trim()), bundle)
}

pub fn enum_tooltip_key(
    statement: &LStatement,
    index: usize,
    value: &str,
    bundle: &Bundle,
) -> Option<String> {
    let kind = spec(&statement.opcode).fields[index].0;
    if matches!(kind, "String" | "boolean") { return None; }
    enum_type_tooltip_key(kind, value, bundle)
}

/// Java first checks the enum's declaring type, then the shared lenum key.
pub fn enum_type_tooltip_key(kind: &str, value: &str, bundle: &Bundle) -> Option<String> {
    tooltip_key(&format!("{kind}.{value}"), bundle)
        .or_else(|| tooltip_key(&format!("lenum.{value}"), bundle))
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
