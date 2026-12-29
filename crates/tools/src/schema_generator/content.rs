// Source: tools/src/mindustry/tools/SchemaGenerator.java (writeDefaultContent)
use super::{Sources, UNLOCKABLE, write};
use crate::{Result, headless_setup::HeadlessSetup};
use mindustry::{
    ContentId,
    ctype::ContentType,
    type_::{UnitTypeClass, WeatherKind},
};
use serde_json::json;
use std::{collections::HashMap, path::Path};

pub fn write_default_content(root: &Path, sources: &Sources) -> Result<()> {
    let HeadlessSetup { runtime, .. } = HeadlessSetup::setup(&root.join("core/assets"))?;
    let logic = &runtime.logic;
    let world = &logic.world;
    let block_types: HashMap<_, _> = sources
        .types
        .values()
        .filter(|c| c.name.starts_with("mindustry.world.blocks.") || c.name == super::BLOCK)
        .map(|c| (c.simple.as_str(), c.name.as_str()))
        .collect();
    let mut content = json!({});
    let mut mappings = json!({});
    for kind in ContentType::ALL {
        let Some(class) = kind.content_class() else {
            continue;
        };
        let base = class.java_name();
        let names = runtime.content.names(kind);
        if names.is_empty() || !sources.extends(&sources.types[base], UNLOCKABLE) {
            continue;
        }
        mappings[kind.name()] = base.into();
        let mut values = json!({});
        for (id, name) in names.iter().enumerate() {
            let concrete = match kind {
                ContentType::Block => {
                    let block = world.blocks.current(id as ContentId);
                    match world.blocks.class(&block.reference()).java_name() {
                        Some(named) => named,
                        // Java anonymous configuration classes expose their immediate parent.
                        None => block_types[block.subclass.as_deref().unwrap()],
                    }
                }
                ContentType::Liquid if world.liquids[id].cell.is_some() => {
                    "mindustry.type.CellLiquid"
                }
                ContentType::Unit => match logic.units.unit_type(id as ContentId).type_class() {
                    UnitTypeClass::Unit => base,
                    UnitTypeClass::Erekir => "mindustry.type.unit.ErekirUnitType",
                    UnitTypeClass::Tank => "mindustry.type.unit.TankUnitType",
                    UnitTypeClass::Missile => "mindustry.type.unit.MissileUnitType",
                    UnitTypeClass::Neoplasm => "mindustry.type.unit.NeoplasmUnitType",
                },
                ContentType::Weather => match &logic.weather.definitions[id].kind {
                    WeatherKind::Base => base,
                    WeatherKind::Particle(_) => "mindustry.type.weather.ParticleWeather",
                    WeatherKind::Rain(_) => "mindustry.type.weather.RainWeather",
                },
                _ => base,
            };
            values[name] = concrete.into();
        }
        content[kind.name()] = values;
    }
    content["mappings"] = mappings;
    write(&root.join("build/schemas"), "allContent", &content)
}
