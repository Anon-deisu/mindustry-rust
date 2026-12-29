// Source: core/src/mindustry/game/GameStats.java
// Source: core/src/mindustry/game/CampaignStats.java
// Source: core/src/mindustry/io/JsonIO.java
use super::{CampaignStats, GameStats, json_fields::{JsonField, read_block}};
use crate::{
    ContentId,
    content::ContentRegistry,
    ctype::{ContentRef, ContentType},
    io::json_value::as_int,
    world::BlockStore,
};
use serde_json::{Map, Value};
use std::collections::HashMap;

macro_rules! stats_json {
    ($type:ty; scalars {$($scalar:ident => $scalar_name:literal),* $(,)?}; maps {$($map:ident => ($map_name:literal,$kind:expr)),* $(,)?}; block_maps {$($block_map:ident => $block_map_name:literal),* $(,)?}) => {
        impl $type {
            pub fn to_json(&self, registry:&ContentRegistry, blocks:&BlockStore)->Result<Value,String>{
                let mut object=Map::new();
                // Arc Json.writeFields compares each field to the default prototype.
                // ObjectIntMap.equals distinguishes an empty map from a stored zero.
                $(if self.$scalar != 0 {
                    object.insert($scalar_name.into(), self.$scalar.into());
                })*
                $(if !self.$map.is_empty() {
                    object.insert($map_name.into(), write_map(&self.$map, $kind, registry)?);
                })*
                $(if !self.$block_map.is_empty() {
                    object.insert($block_map_name.into(), write_block_map(&self.$block_map, blocks));
                })*
                Ok(Value::Object(object))
            }
            pub fn from_json(value:&Value,registry:&ContentRegistry)->Result<Self,String>{
                let object=value.as_object().ok_or(concat!(stringify!($type)," must be an object"))?;
                let mut output=Self::default();
                $(if let Some(value)=object.get($scalar_name){output.$scalar=JsonField::read(value,$scalar_name)?;})*
                $(if let Some(value)=object.get($map_name){output.$map=read_map(value,$kind,registry)?;})*
                $(if let Some(value)=object.get($block_map_name){output.$block_map=read_block_map(value,registry)?;})*
                Ok(output)
            }
        }
    }
}
stats_json!(GameStats;
    scalars { enemy_units_destroyed=>"enemyUnitsDestroyed",waves_lasted=>"wavesLasted",buildings_built=>"buildingsBuilt",
        buildings_deconstructed=>"buildingsDeconstructed",buildings_destroyed=>"buildingsDestroyed",units_created=>"unitsCreated" };
    maps { core_item_count=>("coreItemCount",ContentType::Item) };
    block_maps { placed_block_count=>"placedBlockCount",destroyed_block_count=>"destroyedBlockCount" }
);
stats_json!(CampaignStats;
    scalars { playtime=>"playtime",sectors_lost=>"sectorsLost",sectors_captured=>"sectorsCaptured",waves_lasted=>"wavesLasted" };
    maps { enemy_units_destroyed=>("enemyUnitsDestroyed",ContentType::Unit),
        units_produced=>("unitsProduced",ContentType::Unit),units_destroyed=>("unitsDestroyed",ContentType::Unit) };
    block_maps { enemy_buildings_destroyed=>"enemyBuildingsDestroyed",buildings_built=>"buildingsBuilt",
        buildings_deconstructed=>"buildingsDeconstructed",buildings_destroyed=>"buildingsDestroyed" }
);
fn write_map(
    values: &HashMap<ContentId, i32>,
    kind: ContentType,
    registry: &ContentRegistry,
) -> Result<Value, String> {
    let mut object = Map::new();
    for (&id, &value) in values {
        let name = registry
            .name(kind, id)
            .ok_or_else(|| format!("Unknown {kind} ID {id}"))?;
        object.insert(name.into(), value.into());
    }
    Ok(Value::Object(object))
}
fn read_map(
    value: &Value,
    kind: ContentType,
    registry: &ContentRegistry,
) -> Result<HashMap<ContentId, i32>, String> {
    value
        .as_object()
        .ok_or("Content statistics must be an object")?
        .iter()
        .map(|(name, value)| {
            let id = registry.id(kind, name).unwrap_or(0);
            Ok((id, as_int(value, name)?))
        })
        .collect()
}

fn write_block_map(values: &HashMap<ContentRef, i32>, blocks: &BlockStore) -> Value {
    let mut object = Map::new();
    for (reference, &value) in values {
        object.insert(blocks.resolve(reference).name.clone(), value.into());
    }
    Value::Object(object)
}

fn read_block_map(
    value: &Value,
    registry: &ContentRegistry,
) -> Result<HashMap<ContentRef, i32>, String> {
    value
        .as_object()
        .ok_or("Content statistics must be an object")?
        .iter()
        .map(|(name, value)| Ok((read_block(registry, name), as_int(value, name)?)))
        .collect()
}
