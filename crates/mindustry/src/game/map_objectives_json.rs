// Source: core/src/mindustry/game/MapObjectives.java
// Source: core/src/mindustry/io/JsonIO.java
use super::{
    MapObjective, MapObjectiveKind, MapObjectives, ObjectiveMarker, ObjectiveRef,
    json_fields::{read, read_block, read_unlockable},
};
use crate::{
    ContentId,
    content::{ContentRegistry, Items, UnitTypes},
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
    io::json_value::{as_int, as_string, field, float_json},
    world::BlockStore,
};
use serde_json::{Map, Value};

impl MapObjectives {
    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<Value, String> {
        let all = self.all();
        let mut array = Vec::with_capacity(all.len());
        for reference in all.iter() {
            let objective = reference.borrow();
            let mut value = objective_to_json(&objective, registry, blocks)?;
            let object = value.as_object_mut().unwrap();
            object.insert(
                "parents".into(),
                Value::Array(
                    objective
                        .parents
                        .iter()
                        .map(|parent| {
                            all.iter()
                                .position(|entry| entry == parent)
                                .map_or(Value::from(-1), |index| Value::from(index as i32))
                        })
                        .collect(),
                ),
            );
            object.insert(
                "editorPos".into(),
                ((objective.editor_x << 16) | (objective.editor_y & 0xffff)).into(),
            );
            array.push(value);
        }
        Ok(Value::Array(array))
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        let array = value.as_array().ok_or("MapObjectives must be an array")?;
        let mut all = Vec::with_capacity(array.len());
        for value in array {
            let object = value.as_object().ok_or("MapObjective must be an object")?;
            let class = field(object, "class")
                .and_then(Value::as_str)
                .ok_or("MapObjective.class is required")?;
            if class.chars().next().is_some_and(char::is_lowercase) {
                return Ok(Self::default());
            }
            let mut objective = objective_from_json(object, class, registry)?;
            if let Some(value) = field(object, "editorPos") {
                let packed = as_int(value, "editorPos")?;
                objective.editor_x = (packed >> 16) as i16 as i32;
                objective.editor_y = packed as i16 as i32;
            }
            all.push(ObjectiveRef::new(objective));
        }
        let length = all.len();
        for (index, value) in array.iter().enumerate() {
            let Some(parents) = field(value.as_object().unwrap(), "parents") else {
                continue;
            };
            let mut objective = all[index].borrow_mut();
            for parent in parents.as_array().ok_or("MapObjective.parents must be an array")? {
                let parent = as_int(parent, "parents")?;
                if parent >= 0 && (parent as usize) < length {
                    objective.parents.push(all[parent as usize].clone());
                }
            }
        }
        Ok(Self::from_refs(all))
    }
}

impl MapObjective {
    /// JsonIO.json.toJson(objective, Object.class), not the MapObjectives
    /// sequence serializer. Parents and editor coordinates are transient.
    pub fn to_clipboard_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<Value, String> {
        objective_to_json(self, registry, blocks)
    }
    pub fn from_clipboard_json(
        value: &Value,
        registry: &ContentRegistry,
    ) -> Result<Option<Self>, String> {
        if value.is_null() {
            return Ok(None);
        }
        let object = value.as_object().ok_or("MapObjective must be an object")?;
        let class = field(object, "class")
            .and_then(Value::as_str)
            .ok_or("MapObjective.class is required")?;
        // registerObjective registers both camelized and raw class tags. Only
        // the enclosing MapObjectives reader rejects the old lowercase format.
        let class = match class {
            "research" => "Research",
            "produce" => "Produce",
            "item" => "Item",
            "coreItem" => "CoreItem",
            "buildCount" => "BuildCount",
            "unitCount" => "UnitCount",
            "destroyUnits" => "DestroyUnits",
            "timer" => "Timer",
            "destroyBlock" => "DestroyBlock",
            "destroyBlocks" => "DestroyBlocks",
            "destroyCore" => "DestroyCore",
            "commandMode" => "CommandMode",
            "flag" => "Flag",
            class => class,
        };
        objective_from_json(object, class, registry).map(Some)
    }
}

fn objective_to_json(
    objective: &MapObjective,
    registry: &ContentRegistry,
    blocks: &BlockStore,
) -> Result<Value, String> {
    let mut object = Map::new();
    object.insert("class".into(), objective.kind.type_name().into());
    // Json.writeFields compares each value with the no-argument prototype.
    // JsonIO adds parents and editorPos separately, only for the executor.
    if objective.hidden {
        object.insert("hidden".into(), true.into());
    }
    if let Some(details) = &objective.details {
        object.insert("details".into(), details.clone().into());
    }
    if let Some(code) = &objective.completion_logic_code {
        object.insert("completionLogicCode".into(), code.clone().into());
    }
    for (name, flags) in [
        ("flagsAdded", &objective.flags_added),
        ("flagsRemoved", &objective.flags_removed),
    ] {
        if !flags.is_empty() {
            object.insert(name.into(), Value::from(flags.clone()));
        }
    }
    if !objective.markers.is_empty() {
        let markers = objective
            .markers
            .iter()
            .map(|marker| marker.to_json(registry, blocks))
            .collect::<Result<_, _>>()?;
        object.insert("markers".into(), Value::Array(markers));
    }
    if objective.is_completed() {
        object.insert("completed".into(), true.into());
    }
    use MapObjectiveKind::*;
    match &objective.kind {
        Research { content } | Produce { content } => {
            if content.key() != COPPER {
                object.insert(
                    "content".into(),
                    content_name(registry, blocks, content)?.into(),
                );
            }
        }
        Item { item, amount } | CoreItem { item, amount } => {
            if *item != Items::COPPER {
                object.insert("item".into(), name(registry, ContentType::Item, *item)?.into());
            }
            let default = if matches!(objective.kind, Item { .. }) {
                1
            } else {
                2
            };
            if *amount != default {
                object.insert("amount".into(), (*amount).into());
            }
        }
        BuildCount { count, .. } | UnitCount { count, .. } | DestroyUnits { count } => {
            match &objective.kind {
                BuildCount { block, .. } => {
                    write_block(&mut object, registry, blocks, block, "conveyor");
                }
                UnitCount { unit, .. } if *unit != UnitTypes::DAGGER => {
                    object.insert(
                        "unit".into(),
                        name(registry, ContentType::Unit, *unit)?.into(),
                    );
                }
                _ => {}
            }
            if *count != 1 {
                object.insert("count".into(), (*count).into());
            }
        }
        Timer {
            text,
            duration,
            countup,
        } => {
            if let Some(text) = text {
                object.insert("text".into(), text.clone().into());
            }
            if *duration != 60.0 * 30.0 {
                object.insert("duration".into(), float_json(*duration));
            }
            if countup.to_bits() != 0 {
                object.insert("countup".into(), float_json(*countup));
            }
        }
        DestroyBlock { team, block, .. } | DestroyBlocks { team, block, .. } => {
            match &objective.kind {
                DestroyBlock { x, y, .. } if *x != 0 || *y != 0 => {
                    object.insert("pos".into(), point_json(*x, *y));
                }
                DestroyBlocks { positions, .. } if !positions.is_empty() => {
                    object.insert(
                        "positions".into(),
                        Value::Array(positions.iter().map(|&(x, y)| point_json(x, y)).collect()),
                    );
                }
                _ => {}
            }
            if *team != super::team::CRUX {
                object.insert("team".into(), (*team).into());
            }
            write_block(&mut object, registry, blocks, block, "router");
        }
        Flag { flag, text } => {
            if flag != "flag" {
                object.insert("flag".into(), flag.clone().into());
            }
            if let Some(text) = text {
                object.insert("text".into(), text.clone().into());
            }
        }
        DestroyCore | CommandMode => {}
    }
    Ok(Value::Object(object))
}

const COPPER: ContentKey = ContentKey {
    content_type: ContentType::Item,
    id: Items::COPPER,
};

fn write_block(
    object: &mut Map<String, Value>,
    registry: &ContentRegistry,
    blocks: &BlockStore,
    block: &ContentRef,
    default: &str,
) {
    let prototype = registry
        .id(ContentType::Block, default)
        .map(|id| registry.block_reference(id));
    if prototype.as_ref() != Some(block) {
        object.insert("block".into(), blocks.resolve(block).name.clone().into());
    }
}

fn point_json(x: i32, y: i32) -> Value {
    let mut point = Map::new();
    if x != 0 {
        point.insert("x".into(), x.into());
    }
    if y != 0 {
        point.insert("y".into(), y.into());
    }
    Value::Object(point)
}

fn objective_from_json(
    object: &Map<String, Value>,
    class: &str,
    registry: &ContentRegistry,
) -> Result<MapObjective, String> {
    use MapObjectiveKind::*;
    let kind = match class {
        "Research" | "Produce" => {
            let content = object
                .get("content")
                .map(|value| read_unlockable(registry, value))
                .transpose()?
                .flatten()
                .unwrap_or(ContentValue::Other(COPPER));
            if class == "Research" {
                Research { content }
            } else {
                Produce { content }
            }
        }
        "Item" | "CoreItem" => {
            let item = content(object, "item", ContentType::Item, "copper", registry)?;
            if class == "Item" {
                Item {
                    item,
                    amount: read(object, "amount", 1)?,
                }
            } else {
                CoreItem {
                    item,
                    amount: read(object, "amount", 2)?,
                }
            }
        }
        "BuildCount" => BuildCount {
            block: block_content(object, "block", "conveyor", registry)?,
            count: read(object, "count", 1)?,
        },
        "UnitCount" => UnitCount {
            unit: content(object, "unit", ContentType::Unit, "dagger", registry)?,
            count: read(object, "count", 1)?,
        },
        "DestroyUnits" => DestroyUnits {
            count: read(object, "count", 1)?,
        },
        "Timer" => Timer {
            text: read(object, "text", None)?,
            duration: read(object, "duration", 60.0 * 30.0)?,
            countup: read(object, "countup", 0.0)?,
        },
        "DestroyBlock" => {
            let (x, y) = match object.get("pos") {
                Some(value) => point(value)?,
                None => (0, 0),
            };
            DestroyBlock {
                x,
                y,
                team: read(object, "team", super::team::CRUX)?,
                block: block_content(object, "block", "router", registry)?,
            }
        }
        "DestroyBlocks" => {
            let positions = match object.get("positions") {
                Some(value) => value
                    .as_array()
                    .ok_or("DestroyBlocks.positions must be an array")?
                    .iter()
                    .map(point)
                    .collect::<Result<_, _>>()?,
                None => Vec::new(),
            };
            DestroyBlocks {
                positions,
                team: read(object, "team", super::team::CRUX)?,
                block: block_content(object, "block", "router", registry)?,
            }
        }
        "DestroyCore" => DestroyCore,
        "CommandMode" => CommandMode,
        "Flag" => Flag {
            flag: read(object, "flag", "flag".into())?,
            text: read(object, "text", None)?,
        },
        _ => return Err(format!("Unknown map objective class {class}")),
    };
    let mut objective = MapObjective::new(kind);
    objective.hidden = read(object, "hidden", false)?;
    objective.details = read(object, "details", None)?;
    objective.completion_logic_code = read(object, "completionLogicCode", None)?;
    objective.flags_added = read(object, "flagsAdded", Vec::new())?;
    objective.flags_removed = read(object, "flagsRemoved", Vec::new())?;
    objective.set_completed_from_save(read(object, "completed", false)?);
    if let Some(value) = object.get("markers") {
        objective.markers = value
            .as_array()
            .ok_or("MapObjective.markers must be an array")?
            .iter()
            .map(|value| ObjectiveMarker::from_json(value, registry))
            .collect::<Result<_, _>>()?;
    }
    Ok(objective)
}
fn point(value: &Value) -> Result<(i32, i32), String> {
    let object = value.as_object().ok_or("Point2 must be an object")?;
    Ok((read(object, "x", 0)?, read(object, "y", 0)?))
}
fn name(registry: &ContentRegistry, kind: ContentType, id: ContentId) -> Result<&str, String> {
    registry
        .name(kind, id)
        .ok_or_else(|| format!("Unknown {kind} ID {id}"))
}
fn content_name<'a>(
    registry: &'a ContentRegistry,
    blocks: &'a BlockStore,
    value: &ContentValue,
) -> Result<&'a str, String> {
    match value {
        ContentValue::Block(reference) => Ok(&blocks.resolve(reference).name),
        ContentValue::Other(key) => name(registry, key.content_type, key.id),
    }
}
fn block_content(
    object: &Map<String, Value>,
    key: &str,
    default: &str,
    registry: &ContentRegistry,
) -> Result<ContentRef, String> {
    match object.get(key) {
        Some(value) => {
            let name = as_string(value, key)?;
            Ok(read_block(registry, name.as_deref().unwrap_or("")))
        }
        None => registry
            .id(ContentType::Block, default)
            .map(|id| registry.block_reference(id))
            .ok_or_else(|| format!("Required default block {default} is missing")),
    }
}
fn content(
    object: &Map<String, Value>,
    key: &str,
    kind: ContentType,
    default: &str,
    registry: &ContentRegistry,
) -> Result<ContentId, String> {
    let name = object
        .get(key)
        .map(|value| as_string(value, key))
        .transpose()?
        .flatten();
    name.as_deref()
        .and_then(|name| registry.id(kind, name))
        .or_else(|| registry.id(kind, default))
        .ok_or_else(|| format!("Required default {kind} {default} is missing"))
}
