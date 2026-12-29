// Source: core/src/mindustry/logic/LStatements.java
// Source: annotations/src/main/java/mindustry/annotations/misc/LogicStatementProcessor.java
use super::{LAssembler, LInstruction, LStatement};
use std::sync::RwLock;

#[derive(Clone, Copy, Debug)]
pub struct StatementSpec {
    pub opcode: &'static str,
    pub privileged: bool,
    pub fields: &'static [(&'static str, &'static str, &'static str)],
}

/// Native equivalent of appending a provider to LogicIO.allStatements.
/// The same descriptor drives parsing, the editor and LStatement.build.
#[derive(Clone, Copy)]
pub struct StatementExtension {
    pub spec: &'static StatementSpec,
    pub type_name: &'static str,
    pub category: i32,
    pub hidden: bool,
    pub non_privileged: bool,
    pub build: fn(&mut LAssembler, &LStatement) -> LInstruction,
}

static EXTENSIONS: RwLock<Vec<StatementExtension>> = RwLock::new(Vec::new());

impl StatementExtension {
    pub fn register(self) {
        EXTENSIONS.write().unwrap().push(self);
    }
}

pub fn extensions() -> Vec<StatementExtension> {
    EXTENSIONS.read().unwrap().clone()
}

pub fn extension(opcode: &str) -> Option<StatementExtension> {
    EXTENSIONS.read().unwrap().iter().find(|s| s.spec.opcode == opcode).copied()
}

pub const STATEMENTS: &[StatementSpec] = &[
    StatementSpec {
        opcode: "noop",
        privileged: false,
        fields: &[],
    },
    StatementSpec {
        opcode: "read",
        privileged: false,
        fields: &[
            ("String", "output", "result"),
            ("String", "target", "cell1"),
            ("String", "address", "0"),
        ],
    },
    StatementSpec {
        opcode: "write",
        privileged: false,
        fields: &[
            ("String", "input", "result"),
            ("String", "target", "cell1"),
            ("String", "address", "0"),
        ],
    },
    StatementSpec {
        opcode: "draw",
        privileged: false,
        fields: &[
            ("GraphicsType", "type", "clear"),
            ("String", "x", "0"),
            ("String", "y", "0"),
            ("String", "p1", "0"),
            ("String", "p2", "0"),
            ("String", "p3", "0"),
            ("String", "p4", "0"),
        ],
    },
    StatementSpec {
        opcode: "print",
        privileged: false,
        fields: &[("String", "value", "\"frog\"")],
    },
    StatementSpec {
        opcode: "printchar",
        privileged: false,
        fields: &[("String", "value", "65")],
    },
    StatementSpec {
        opcode: "format",
        privileged: false,
        fields: &[("String", "value", "\"frog\"")],
    },
    StatementSpec {
        opcode: "drawflush",
        privileged: false,
        fields: &[("String", "target", "display1")],
    },
    StatementSpec {
        opcode: "printflush",
        privileged: false,
        fields: &[("String", "target", "message1")],
    },
    StatementSpec {
        opcode: "getlink",
        privileged: false,
        fields: &[("String", "output", "result"), ("String", "address", "0")],
    },
    StatementSpec {
        opcode: "control",
        privileged: false,
        fields: &[
            ("LAccess", "type", "enabled"),
            ("String", "target", "block1"),
            ("String", "p1", "0"),
            ("String", "p2", "0"),
            ("String", "p3", "0"),
            ("String", "p4", "0"),
        ],
    },
    StatementSpec {
        opcode: "radar",
        privileged: false,
        fields: &[
            ("RadarTarget", "target1", "enemy"),
            ("RadarTarget", "target2", "any"),
            ("RadarTarget", "target3", "any"),
            ("RadarSort", "sort", "distance"),
            ("String", "radar", "turret1"),
            ("String", "sortOrder", "1"),
            ("String", "output", "result"),
        ],
    },
    StatementSpec {
        opcode: "sensor",
        privileged: false,
        fields: &[
            ("String", "to", "result"),
            ("String", "from", "block1"),
            ("String", "type", "@copper"),
        ],
    },
    StatementSpec {
        opcode: "set",
        privileged: false,
        fields: &[("String", "to", "result"), ("String", "from", "0")],
    },
    StatementSpec {
        opcode: "op",
        privileged: false,
        fields: &[
            ("LogicOp", "op", "add"),
            ("String", "dest", "result"),
            ("String", "a", "a"),
            ("String", "b", "b"),
        ],
    },
    StatementSpec {
        opcode: "select",
        privileged: false,
        fields: &[
            ("String", "result", "result"),
            ("ConditionOp", "op", "notEqual"),
            ("String", "comp0", "x"),
            ("String", "comp1", "false"),
            ("String", "a", "a"),
            ("String", "b", "b"),
        ],
    },
    StatementSpec {
        opcode: "wait",
        privileged: false,
        fields: &[("String", "value", "0.5")],
    },
    StatementSpec {
        opcode: "stop",
        privileged: false,
        fields: &[],
    },
    StatementSpec {
        opcode: "lookup",
        privileged: false,
        fields: &[
            ("ContentType", "type", "item"),
            ("String", "result", "result"),
            ("String", "id", "0"),
        ],
    },
    StatementSpec {
        opcode: "packcolor",
        privileged: false,
        fields: &[
            ("String", "result", "result"),
            ("String", "r", "1"),
            ("String", "g", "0"),
            ("String", "b", "0"),
            ("String", "a", "1"),
        ],
    },
    StatementSpec {
        opcode: "unpackcolor",
        privileged: false,
        fields: &[
            ("String", "r", "r"),
            ("String", "g", "g"),
            ("String", "b", "b"),
            ("String", "a", "a"),
            ("String", "value", "color"),
        ],
    },
    StatementSpec {
        opcode: "end",
        privileged: false,
        fields: &[],
    },
    StatementSpec {
        opcode: "jump",
        privileged: false,
        fields: &[
            ("int", "destIndex", "0"),
            ("ConditionOp", "op", "notEqual"),
            ("String", "value", "x"),
            ("String", "compare", "false"),
        ],
    },
    StatementSpec {
        opcode: "ubind",
        privileged: false,
        fields: &[("String", "type", "@poly")],
    },
    StatementSpec {
        opcode: "ucontrol",
        privileged: false,
        fields: &[
            ("LUnitControl", "type", "move"),
            ("String", "p1", "0"),
            ("String", "p2", "0"),
            ("String", "p3", "0"),
            ("String", "p4", "0"),
            ("String", "p5", "0"),
        ],
    },
    StatementSpec {
        opcode: "uradar",
        privileged: false,
        fields: &[
            ("RadarTarget", "target1", "enemy"),
            ("RadarTarget", "target2", "any"),
            ("RadarTarget", "target3", "any"),
            ("RadarSort", "sort", "distance"),
            ("String", "radar", "0"),
            ("String", "sortOrder", "1"),
            ("String", "output", "result"),
        ],
    },
    StatementSpec {
        opcode: "ulocate",
        privileged: false,
        fields: &[
            ("LLocate", "locate", "building"),
            ("BlockFlag", "flag", "core"),
            ("String", "enemy", "true"),
            ("String", "ore", "@copper"),
            ("String", "outX", "outx"),
            ("String", "outY", "outy"),
            ("String", "outFound", "found"),
            ("String", "outBuild", "building"),
        ],
    },
    StatementSpec {
        opcode: "query",
        privileged: true,
        fields: &[
            ("QueryShape", "shape", "circle"),
            ("QueryType", "type", "unit"),
            ("String", "team", "null"),
            ("String", "x", "0"),
            ("String", "y", "0"),
            ("String", "w", "10"),
            ("String", "h", "10"),
        ],
    },
    StatementSpec {
        opcode: "getblock",
        privileged: true,
        fields: &[
            ("TileLayer", "layer", "block"),
            ("String", "result", "result"),
            ("String", "x", "0"),
            ("String", "y", "0"),
        ],
    },
    StatementSpec {
        opcode: "setblock",
        privileged: true,
        fields: &[
            ("TileLayer", "layer", "block"),
            ("String", "block", "@air"),
            ("String", "x", "0"),
            ("String", "y", "0"),
            ("String", "team", "@derelict"),
            ("String", "rotation", "0"),
        ],
    },
    StatementSpec {
        opcode: "spawn",
        privileged: true,
        fields: &[
            ("String", "type", "@dagger"),
            ("String", "x", "10"),
            ("String", "y", "10"),
            ("String", "rotation", "90"),
            ("String", "team", "@sharded"),
            ("String", "result", "result"),
            ("String", "effect", "true"),
        ],
    },
    StatementSpec {
        opcode: "bullet",
        privileged: true,
        fields: &[
            ("String", "result", "result"),
            ("String", "from", "@dagger"),
            ("String", "index", "0"),
            ("String", "x", "x"),
            ("String", "y", "y"),
            ("String", "rotation", "angle"),
            ("String", "team", "null"),
            ("String", "owner", "null"),
            ("String", "damage", "-1"),
            ("String", "velocityScl", "1"),
            ("String", "lifeScl", "1"),
            ("String", "aimX", "-1"),
            ("String", "aimY", "-1"),
        ],
    },
    StatementSpec {
        opcode: "status",
        privileged: true,
        fields: &[
            ("boolean", "clear", "false"),
            ("String", "effect", "@status-wet"),
            ("String", "unit", "unit"),
            ("String", "duration", "10"),
        ],
    },
    StatementSpec {
        opcode: "weathersense",
        privileged: true,
        fields: &[("String", "to", "result"), ("String", "weather", "@rain")],
    },
    StatementSpec {
        opcode: "weatherset",
        privileged: true,
        fields: &[("String", "weather", "@rain"), ("String", "state", "true")],
    },
    StatementSpec {
        opcode: "spawnwave",
        privileged: true,
        fields: &[
            ("String", "x", "10"),
            ("String", "y", "10"),
            ("String", "natural", "false"),
        ],
    },
    StatementSpec {
        opcode: "setrule",
        privileged: true,
        fields: &[
            ("LogicRule", "rule", "waveSpacing"),
            ("String", "value", "10"),
            ("String", "p1", "0"),
            ("String", "p2", "0"),
            ("String", "p3", "100"),
            ("String", "p4", "100"),
        ],
    },
    StatementSpec {
        opcode: "message",
        privileged: true,
        fields: &[
            ("MessageType", "type", "announce"),
            ("String", "duration", "3"),
            ("String", "outSuccess", "@wait"),
        ],
    },
    StatementSpec {
        opcode: "cutscene",
        privileged: true,
        fields: &[
            ("CutsceneAction", "action", "pan"),
            ("String", "p1", "100"),
            ("String", "p2", "100"),
            ("String", "p3", "0.06"),
            ("String", "p4", "0"),
        ],
    },
    StatementSpec {
        opcode: "effect",
        privileged: true,
        fields: &[
            ("String", "type", "warn"),
            ("String", "x", "0"),
            ("String", "y", "0"),
            ("String", "sizerot", "2"),
            ("String", "color", "%ffaaff"),
            ("String", "data", ""),
        ],
    },
    StatementSpec {
        opcode: "explosion",
        privileged: true,
        fields: &[
            ("String", "team", "@crux"),
            ("String", "x", "0"),
            ("String", "y", "0"),
            ("String", "radius", "5"),
            ("String", "damage", "50"),
            ("String", "air", "true"),
            ("String", "ground", "true"),
            ("String", "pierce", "false"),
            ("String", "effect", "true"),
        ],
    },
    StatementSpec {
        opcode: "setrate",
        privileged: false,
        fields: &[("String", "amount", "10")],
    },
    StatementSpec {
        opcode: "fetch",
        privileged: true,
        fields: &[
            ("FetchType", "type", "unit"),
            ("String", "result", "result"),
            ("String", "team", "@sharded"),
            ("String", "index", "0"),
            ("String", "extra", "@conveyor"),
        ],
    },
    StatementSpec {
        opcode: "sync",
        privileged: true,
        fields: &[("String", "variable", "var")],
    },
    StatementSpec {
        opcode: "clientdata",
        privileged: true,
        fields: &[
            ("String", "channel", "\"frog\""),
            ("String", "value", "\"bar\""),
            ("String", "reliable", "0"),
        ],
    },
    StatementSpec {
        opcode: "getflag",
        privileged: true,
        fields: &[
            ("String", "result", "result"),
            ("String", "flag", "\"flag\""),
        ],
    },
    StatementSpec {
        opcode: "setflag",
        privileged: true,
        fields: &[("String", "flag", "\"flag\""), ("String", "value", "true")],
    },
    StatementSpec {
        opcode: "setprop",
        privileged: true,
        fields: &[
            ("String", "type", "@copper"),
            ("String", "of", "block1"),
            ("String", "value", "0"),
        ],
    },
    StatementSpec {
        opcode: "playsound",
        privileged: true,
        fields: &[
            ("boolean", "positional", "false"),
            ("String", "id", "@sfx-shoot"),
            ("String", "volume", "1"),
            ("String", "pitch", "1"),
            ("String", "pan", "0"),
            ("String", "x", "@thisx"),
            ("String", "y", "@thisy"),
            ("String", "limit", "true"),
        ],
    },
    StatementSpec {
        opcode: "playmusic",
        privileged: true,
        fields: &[
            ("String", "name", "\"game1\""),
            ("String", "interrupt", "true"),
        ],
    },
    StatementSpec {
        opcode: "setmarker",
        privileged: true,
        fields: &[
            ("LMarkerControl", "type", "pos"),
            ("String", "id", "0"),
            ("String", "p1", "0"),
            ("String", "p2", "0"),
            ("String", "p3", "0"),
        ],
    },
    StatementSpec {
        opcode: "makemarker",
        privileged: true,
        fields: &[
            ("String", "type", "shape"),
            ("String", "id", "0"),
            ("String", "x", "0"),
            ("String", "y", "0"),
            ("String", "replace", "true"),
        ],
    },
    StatementSpec {
        opcode: "localeprint",
        privileged: true,
        fields: &[("String", "value", "\"name\"")],
    },
];

pub fn enum_values(kind: &str) -> &'static [&'static str] {
    match kind {
        "BlockFlag" => &[
            "core",
            "storage",
            "generator",
            "turret",
            "factory",
            "repair",
            "battery",
            "reactor",
            "extinguisher",
            "drill",
            "shield",
            "launchPad",
            "unitCargoUnloadPoint",
            "unitAssembler",
            "hasFogRadius",
            "steamVent",
            "blockRepair",
            "synced",
        ],
        "ConditionOp" => &[
            "equal",
            "notEqual",
            "lessThan",
            "lessThanEq",
            "greaterThan",
            "greaterThanEq",
            "strictEqual",
            "always",
        ],
        "ContentType" => &[
            "item",
            "block",
            "mech_UNUSED",
            "bullet",
            "liquid",
            "status",
            "unit",
            "weather",
            "effect_UNUSED",
            "sector",
            "loadout_UNUSED",
            "typeid_UNUSED",
            "error",
            "planet",
            "ammo_UNUSED",
            "team",
            "unitCommand",
            "unitStance",
        ],
        "CutsceneAction" => &["active", "pan", "zoom", "stop", "shake", "getHud", "setHud"],
        "FetchType" => &[
            "unit",
            "unitCount",
            "player",
            "playerCount",
            "core",
            "coreCount",
            "build",
            "buildCount",
        ],
        "GraphicsType" => &[
            "clear",
            "color",
            "col",
            "stroke",
            "line",
            "rect",
            "lineRect",
            "poly",
            "linePoly",
            "triangle",
            "image",
            "print",
            "translate",
            "scale",
            "rotate",
            "reset",
        ],
        "LAccess" => &[
            "totalItems",
            "firstItem",
            "totalLiquids",
            "totalPower",
            "itemCapacity",
            "liquidCapacity",
            "powerCapacity",
            "powerNetStored",
            "powerNetCapacity",
            "powerNetIn",
            "powerNetOut",
            "ammo",
            "ammoCapacity",
            "currentAmmoType",
            "memoryCapacity",
            "health",
            "maxHealth",
            "heat",
            "shield",
            "armor",
            "efficiency",
            "progress",
            "timescale",
            "rotation",
            "x",
            "y",
            "velocityX",
            "velocityY",
            "shootX",
            "shootY",
            "cameraX",
            "cameraY",
            "cameraWidth",
            "cameraHeight",
            "displayWidth",
            "displayHeight",
            "bufferSize",
            "operations",
            "size",
            "solid",
            "dead",
            "range",
            "shooting",
            "boosting",
            "mineX",
            "mineY",
            "mining",
            "buildX",
            "buildY",
            "pingX",
            "pingY",
            "pingText",
            "building",
            "breaking",
            "speed",
            "team",
            "type",
            "flag",
            "flying",
            "controlled",
            "controller",
            "name",
            "payloadCount",
            "payloadType",
            "totalPayload",
            "payloadCapacity",
            "maxUnits",
            "id",
            "selectedBlock",
            "selectedRotation",
            "bulletLifetime",
            "bulletTime",
            "enabled",
            "shoot",
            "shootp",
            "config",
            "color",
        ],
        "LLocate" => &["ore", "building", "spawn", "damaged"],
        "LMarkerControl" => &[
            "remove",
            "world",
            "minimap",
            "light",
            "autoscale",
            "pos",
            "endPos",
            "drawLayer",
            "color",
            "radius",
            "stroke",
            "outline",
            "rotation",
            "shape",
            "arc",
            "flushText",
            "fontSize",
            "textHeight",
            "textAlign",
            "lineAlign",
            "labelFlags",
            "texture",
            "textureSize",
            "posi",
            "uvi",
            "colori",
        ],
        "LUnitControl" => &[
            "idle",
            "stop",
            "move",
            "approach",
            "pathfind",
            "autoPathfind",
            "boost",
            "target",
            "targetp",
            "itemDrop",
            "itemTake",
            "payDrop",
            "payTake",
            "payEnter",
            "mine",
            "flag",
            "build",
            "deconstruct",
            "getBlock",
            "within",
            "unbind",
        ],
        "LogicOp" => &[
            "add",
            "sub",
            "mul",
            "div",
            "idiv",
            "mod",
            "emod",
            "pow",
            "equal",
            "notEqual",
            "land",
            "lessThan",
            "lessThanEq",
            "greaterThan",
            "greaterThanEq",
            "strictEqual",
            "shl",
            "shr",
            "ushr",
            "or",
            "and",
            "xor",
            "not",
            "max",
            "min",
            "angle",
            "angleDiff",
            "len",
            "noise",
            "abs",
            "sign",
            "log",
            "logn",
            "log10",
            "floor",
            "ceil",
            "round",
            "sqrt",
            "rand",
            "sin",
            "cos",
            "tan",
            "asin",
            "acos",
            "atan",
        ],
        "LogicRule" => &[
            "currentWaveTime",
            "waveTimer",
            "waves",
            "wave",
            "waveSpacing",
            "waveSending",
            "attackMode",
            "enemyCoreBuildRadius",
            "dropZoneRadius",
            "unitCap",
            "mapArea",
            "lighting",
            "canGameOver",
            "ambientLight",
            "unitLight",
            "solarMultiplier",
            "dragMultiplier",
            "ban",
            "unban",
            "pauseDisabled",
            "musicVolume",
            "buildSpeed",
            "unitHealth",
            "unitBuildSpeed",
            "unitMineSpeed",
            "unitCost",
            "unitDamage",
            "blockHealth",
            "blockDamage",
            "rtsMinWeight",
            "rtsMinSquad",
        ],
        "MessageType" => &["notify", "announce", "toast", "mission"],
        "QueryShape" => &["circle", "rect"],
        "QueryType" => &["unit", "building", "bullet"],
        "RadarSort" => &["distance", "health", "shield", "armor", "maxHealth"],
        "RadarTarget" => &[
            "any", "enemy", "ally", "player", "attacker", "flying", "boss", "ground",
        ],
        "TileLayer" => &["floor", "ore", "block", "building"],
        _ => &[],
    }
}

pub fn read(tokens: &[String]) -> LStatement {
    read_builtin(tokens)
        .or_else(|| read_extension(tokens))
        .unwrap_or_else(LStatement::invalid)
}

pub(super) fn read_builtin(tokens: &[String]) -> Option<LStatement> {
    let spec = STATEMENTS.iter().find(|spec| spec.opcode == tokens[0])?;
    Some(read_fields(spec, tokens))
}

pub(super) fn read_extension(tokens: &[String]) -> Option<LStatement> {
    Some(read_fields(extension(&tokens[0])?.spec, tokens))
}

fn read_fields(spec: &StatementSpec, tokens: &[String]) -> LStatement {
    let mut fields: Vec<String> = spec.fields.iter().map(|f| f.2.to_owned()).collect();
    for (index, value) in tokens.iter().skip(1).take(fields.len()).enumerate() {
        let kind = spec.fields[index].0;
        fields[index] = if kind == "boolean" {
            value.eq_ignore_ascii_case("true").to_string()
        } else if kind == "int" {
            match i32::try_from(crate::arc::util::strings::parse_long(value, i64::MIN)) {
                Ok(number) => number.to_string(),
                Err(_) => return LStatement::invalid(),
            }
        } else if kind == "String" || enum_values(kind).contains(&value.as_str()) {
            value.clone()
        } else {
            return LStatement::invalid();
        };
    }
    if spec.opcode == "draw" {
        if fields[0] == "color" && fields[4] == "0" {
            fields[4] = "255".into();
        }
        if fields[0] == "print" && super::l_statement::align(&fields[3]).is_some() {
            fields[3].insert(0, '@');
        }
    }
    LStatement {
        opcode: spec.opcode.to_owned(),
        fields,
        privileged: spec.privileged,
    }
}
