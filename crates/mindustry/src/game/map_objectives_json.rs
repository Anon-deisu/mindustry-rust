// Source: core/src/mindustry/game/MapObjectives.java
// Source: core/src/mindustry/io/JsonIO.java
use super::{MapObjective, MapObjectiveKind, MapObjectives, ObjectiveMarker, ObjectiveRef};
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    ctype::{ContentRef, ContentType, ContentValue},
    world::BlockStore,
};
use serde_json::{Map, Value};

impl MapObjectives {
    pub fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition) -> Result<Value, String> {
        let all = self.all();
        let mut array = Vec::with_capacity(all.len());
        for reference in all.iter() {
            let objective = reference.borrow();
            let mut value = objective_to_json(&objective, registry, blocks, position)?;
            let object = value.as_object_mut().unwrap();
            object.insert("parents".into(), Value::Array(objective.parents.iter().map(|parent| {
                all.iter().position(|entry| entry == parent)
                    .map_or(Value::from(-1), |index| Value::from(index as i32))
            }).collect()));
            object.insert("editorPos".into(),
                ((objective.editor_x << 16) | (objective.editor_y & 0xffff)).into());
            array.push(value);
        }
        Ok(Value::Array(array))
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry, read_context: &crate::io::json_io::JsonReadContext<'_>) -> Result<Self, String> {
        let array = value.as_array().ok_or("MapObjectives must be an array")?;
        let mut all = Vec::with_capacity(array.len());
        for value in array {
            let object = value.as_object().ok_or("MapObjective must be an object")?;
            let class = object.get("class").and_then(Value::as_str)
                .ok_or("MapObjective.class is required")?;
            if class.chars().next().is_some_and(char::is_lowercase) {
                return Ok(Self::default());
            }
            let mut objective = objective_from_json(object, class, registry, read_context)?;
            if let Some(value) = object.get("editorPos") {
                let packed: i32 = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
                objective.editor_x = (packed >> 16) as i16 as i32;
                objective.editor_y = packed as i16 as i32;
            }
            all.push(ObjectiveRef::new(objective));
        }
        let length = all.len();
        for (index, value) in array.iter().enumerate() {
            let parents: Vec<i32> = read(value.as_object().unwrap(), "parents", Vec::new())?;
            all[index].borrow_mut().parents = parents.into_iter()
                .filter(|&parent| parent >= 0 && (parent as usize) < length)
                .map(|parent| all[parent as usize].clone()).collect();
        }
        Ok(Self::from_refs(all))
    }
}

impl MapObjective {
    /// JsonIO.json.toJson(objective, Object.class), not the MapObjectives
    /// sequence serializer. Parents and editor coordinates are transient.
    pub fn to_clipboard_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition) -> Result<Value, String> {
        objective_to_json(self, registry, blocks, position)
    }
    pub fn from_clipboard_json(value: &Value, registry: &ContentRegistry, read_context: &crate::io::json_io::JsonReadContext<'_>) -> Result<Option<Self>, String> {
        if value.is_null() {
            return Ok(None);
        }
        let object = value.as_object().ok_or("MapObjective must be an object")?;
        let class = object.get("class").and_then(Value::as_str)
            .ok_or("MapObjective.class is required")?;
        // registerObjective registers both camelized and raw class tags. Only
        // the enclosing MapObjectives reader rejects the old lowercase format.
        let class = match class {
            "research" => "Research", "produce" => "Produce", "item" => "Item",
            "coreItem" => "CoreItem", "buildCount" => "BuildCount", "unitCount" => "UnitCount",
            "destroyUnits" => "DestroyUnits", "timer" => "Timer", "destroyBlock" => "DestroyBlock",
            "destroyBlocks" => "DestroyBlocks", "destroyCore" => "DestroyCore",
            "commandMode" => "CommandMode", "flag" => "Flag", class => class,
        };
        objective_from_json(object, class, registry, read_context).map(Some)
    }
}

fn objective_to_json(
    objective: &MapObjective,
    registry: &ContentRegistry,
    blocks: &BlockStore,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
    ) -> Result<Value, String> {
    let mut object = Map::new();
    object.insert("class".into(), objective.kind.type_name().into());
    object.insert("hidden".into(), objective.hidden.into());
    object.insert(
        "details".into(),
        serde_json::to_value(&objective.details).map_err(|e| e.to_string())?,
    );
    object.insert(
        "completionLogicCode".into(),
        serde_json::to_value(&objective.completion_logic_code).map_err(|e| e.to_string())?,
    );
    object.insert(
        "flagsAdded".into(),
        serde_json::to_value(&objective.flags_added).map_err(|e| e.to_string())?,
    );
    object.insert(
        "flagsRemoved".into(),
        serde_json::to_value(&objective.flags_removed).map_err(|e| e.to_string())?,
    );
    object.insert(
        "markers".into(),
        Value::Array(
            objective
                .markers
                .iter()
                .map(|marker| marker.to_json(registry, blocks, position))
                .collect::<Result<_, _>>()?,
        ),
    );
    object.insert("completed".into(), objective.is_completed().into());
    match &objective.kind {
        MapObjectiveKind::Research { content } | MapObjectiveKind::Produce { content } => {
            object.insert(
                "content".into(),
                content_name(registry, blocks, content)?.into(),
            );
        }
        MapObjectiveKind::Item { item, amount } | MapObjectiveKind::CoreItem { item, amount } => {
            object.insert(
                "item".into(),
                item.declared_name().into(),
            );
            object.insert("amount".into(), (*amount).into());
        }
        MapObjectiveKind::BuildCount { block, count } => {
            object.insert(
                "block".into(),
                blocks.resolve(block).name.clone().into(),
            );
            object.insert("count".into(), (*count).into());
        }
        MapObjectiveKind::UnitCount { unit, count } => {
            object.insert(
                "unit".into(),
                unit.declared_name().into(),
            );
            object.insert("count".into(), (*count).into());
        }
        MapObjectiveKind::DestroyUnits { count } => {
            object.insert("count".into(), (*count).into());
        }
        MapObjectiveKind::Timer {
            text,
            duration,
            countup,
        } => {
            object.insert(
                "text".into(),
                serde_json::to_value(text).map_err(|e| e.to_string())?,
            );
            object.insert("duration".into(), (*duration).into());
            object.insert("countup".into(), (*countup).into());
        }
        MapObjectiveKind::DestroyBlock { x, y, team, block } => {
            object.insert("pos".into(), serde_json::json!({"x": x, "y": y}));
            object.insert("team".into(), (*team).into());
            object.insert(
                "block".into(),
                blocks.resolve(block).name.clone().into(),
            );
        }
        MapObjectiveKind::DestroyBlocks {
            positions,
            team,
            block,
        } => {
            object.insert(
                "positions".into(),
                Value::Array(
                    positions
                        .iter()
                        .map(|&(x, y)| serde_json::json!({"x": x, "y": y}))
                        .collect(),
                ),
            );
            object.insert("team".into(), (*team).into());
            object.insert(
                "block".into(),
                blocks.resolve(block).name.clone().into(),
            );
        }
        MapObjectiveKind::Flag { flag, text } => {
            object.insert("flag".into(), flag.clone().into());
            object.insert(
                "text".into(),
                serde_json::to_value(text).map_err(|e| e.to_string())?,
            );
        }
        MapObjectiveKind::DestroyCore | MapObjectiveKind::CommandMode => {}
    }
    Ok(Value::Object(object))
}

fn objective_from_json(
    object: &Map<String, Value>,
    class: &str,
    registry: &ContentRegistry,
        read_context: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<MapObjective, String> {
    use MapObjectiveKind::*;
    let kind = match class {
        "Research" | "Produce" => {
            let content = object
                .get("content")
                .and_then(Value::as_str)
                .and_then(|name| registry.by_name_value(name))
                .unwrap_or_else(|| ContentValue::Item(registry.item_builtin_reference(crate::content::Items::COPPER)));
            if class == "Research" {
                Research { content }
            } else {
                Produce { content }
            }
        }
        "Item" | "CoreItem" => {
            let item = object.get("item")
                .and_then(Value::as_str)
                .and_then(|name| registry.id(ContentType::Item, name))
                .map(|id| registry.item_reference(id))
                .unwrap_or_else(|| registry.item_builtin_reference(crate::content::Items::COPPER));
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
            block: block_content(object, Blocks::CONVEYOR, registry)?,
            count: read(object, "count", 1)?,
        },
        "UnitCount" => UnitCount {
            unit: registry.unit_reference(content(object, "unit", ContentType::Unit, "dagger", registry)?),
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
                team: read::<i32>(object, "team", 2)? as u8,
                block: block_content(object, Blocks::ROUTER, registry)?,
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
                team: read::<i32>(object, "team", 2)? as u8,
                block: block_content(object, Blocks::ROUTER, registry)?,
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
            .map(|value| ObjectiveMarker::from_json(value, registry, read_context.building, read_context.marker_textures))
            .collect::<Result<_, _>>()?;
    }
    Ok(objective)
}
fn read<T: serde::de::DeserializeOwned>(
    object: &Map<String, Value>,
    key: &str,
    default: T,
) -> Result<T, String> {
    match object.get(key) {
        Some(value) => serde_json::from_value(value.clone()).map_err(|e| e.to_string()),
        None => Ok(default),
    }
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
    value: &'a ContentValue,
) -> Result<&'a str, String> {
    match value {
        ContentValue::Item(reference) | ContentValue::Liquid(reference) | ContentValue::Status(reference) => Ok(reference.declared_name()),
        ContentValue::Block(reference) => Ok(&blocks.resolve(reference).name),
        ContentValue::Unit(reference) => Ok(reference.declared_name()),
        ContentValue::Weather(reference) => Ok(reference.declared_name()),
        ContentValue::TeamEntry(reference) => Ok(reference.declared_name()),
        ContentValue::Other(key) => name(registry, key.content_type, key.id),
    }
}
// MapObjective constructors supply the block only when the field is absent.
// An explicit name follows JsonIO's Block serializer and ContentLoader.getByName.
fn block_content(
    object: &Map<String, Value>,
    default: ContentId,
    registry: &ContentRegistry,
) -> Result<ContentRef, String> {
    use crate::io::save_file_reader::{FALLBACK, MOD_CONTENT_NAME_MAP};

    let Some(value) = object.get("block") else {
        return Ok(registry.block_builtin_reference(default));
    };
    let name = value.as_str().ok_or("MapObjective.block must be a block name")?;
    let lookup = |name: &str| {
        let key = MOD_CONTENT_NAME_MAP.iter()
            .find(|(old, _)| *old == name)
            .map_or(name, |(_, new)| *new);
        registry.id(ContentType::Block, key)
    };
    let id = lookup(name).or_else(|| {
        FALLBACK.iter().find(|(old, _)| *old == name)
            .and_then(|(_, new)| lookup(new))
    });
    Ok(match id {
        Some(id) => registry.block_reference(id),
        None => registry.block_builtin_reference(Blocks::AIR),
    })
}
fn content(
    object: &Map<String, Value>,
    key: &str,
    kind: ContentType,
    default: &str,
    registry: &ContentRegistry,
) -> Result<ContentId, String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .and_then(|name| registry.id(kind, name))
        .or_else(|| registry.id(kind, default))
        .ok_or_else(|| format!("Required default {kind} {default} is missing"))
}
