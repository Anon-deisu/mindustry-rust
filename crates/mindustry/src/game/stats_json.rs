// Source: core/src/mindustry/game/GameStats.java
// Source: core/src/mindustry/game/CampaignStats.java
// Source: core/src/mindustry/io/JsonIO.java
use super::{CampaignStats, GameStats};
use crate::{ContentId, content::ContentRegistry, ctype::ContentType};
use serde_json::{Map, Value};
use std::collections::HashMap;

macro_rules! stats_json {
    ($type:ty; scalars {$($scalar:ident => $scalar_name:literal),* $(,)?}; maps {$($map:ident => ($map_name:literal,$kind:expr)),* $(,)?}) => {
        impl $type {
            pub fn to_json(&self, registry:&ContentRegistry)->Result<Value,String>{
                let mut object=Map::new();
                $(object.insert($scalar_name.into(),self.$scalar.into());)*
                $(object.insert($map_name.into(),write_map(&self.$map,$kind,registry)?);)*
                Ok(Value::Object(object))
            }
            pub fn from_json(value:&Value,registry:&ContentRegistry)->Result<Self,String>{
                let object=value.as_object().ok_or(concat!(stringify!($type)," must be an object"))?;
                let mut output=Self::default();
                $(if let Some(value)=object.get($scalar_name){output.$scalar=serde_json::from_value(value.clone()).map_err(|error|error.to_string())?;})*
                $(if let Some(value)=object.get($map_name){output.$map=read_map(value,$kind,registry)?;})*
                Ok(output)
            }
        }
    }
}
stats_json!(GameStats;
    scalars { enemy_units_destroyed=>"enemyUnitsDestroyed",waves_lasted=>"wavesLasted",buildings_built=>"buildingsBuilt",
        buildings_deconstructed=>"buildingsDeconstructed",buildings_destroyed=>"buildingsDestroyed",units_created=>"unitsCreated" };
    maps { placed_block_count=>("placedBlockCount",ContentType::Block),destroyed_block_count=>("destroyedBlockCount",ContentType::Block),core_item_count=>("coreItemCount",ContentType::Item) }
);
stats_json!(CampaignStats;
    scalars { playtime=>"playtime",sectors_lost=>"sectorsLost",sectors_captured=>"sectorsCaptured",waves_lasted=>"wavesLasted" };
    maps { enemy_units_destroyed=>("enemyUnitsDestroyed",ContentType::Unit),enemy_buildings_destroyed=>("enemyBuildingsDestroyed",ContentType::Block),
        units_produced=>("unitsProduced",ContentType::Unit),units_destroyed=>("unitsDestroyed",ContentType::Unit),buildings_built=>("buildingsBuilt",ContentType::Block),
        buildings_deconstructed=>("buildingsDeconstructed",ContentType::Block),buildings_destroyed=>("buildingsDestroyed",ContentType::Block) }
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
            let id = registry
                .id(kind, name)
                .or_else(|| {
                    if kind == ContentType::Block {
                        registry.id(kind, crate::io::save_file_reader::map_fallback(name))
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            Ok((
                id,
                serde_json::from_value(value.clone()).map_err(|error| error.to_string())?,
            ))
        })
        .collect()
}
