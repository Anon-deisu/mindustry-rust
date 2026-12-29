// Source: core/src/mindustry/core/ContentLoader.java
use super::World;
use crate::{
    content::{
        Blocks, Bullets, ContentRegistry, Items, Liquids, Loadouts, StatusEffects, UnitTypes,
    },
    entities::CombatWorld,
    type_::{StatusEffect, UnitType},
};
use std::{collections::BTreeMap, sync::Arc};

/// Canonical base content moves to the application once; content initialization
/// and technology linking run after these source-order registrations.
pub struct BaseContent {
    pub world: World,
    pub statuses: Vec<StatusEffect>,
    pub combat: CombatWorld,
    pub unit_types: BTreeMap<crate::ContentId, Arc<UnitType>>,
    pub loadouts: Loadouts,
    pub planets: crate::content::Planets,
    pub serpulo_items: Vec<crate::ContentId>,
    pub erekir_items: Vec<crate::ContentId>,
    pub erekir_only_items: Vec<crate::ContentId>,
}
pub struct ContentLoader {
    pub registry: ContentRegistry,
    pub weather_defs: Vec<crate::type_::Weather>,
}
impl ContentLoader {
    pub fn load_block_color(world: &mut World, id: crate::ContentId, rgba: u32) {
        crate::graphics::block_icons::load_color(&mut world.blocks[id as usize], rgba);
    }
    pub fn new() -> Self {
        Self {
            registry: ContentRegistry::new(),
            weather_defs: Vec::new(),
        }
    }
    pub fn create_base_content(&mut self) -> Result<BaseContent, Box<dyn std::error::Error>> {
        let mut commands = crate::ai::unit_command::UnitCommand::load_all(&mut self.registry)?;
        let items = Items::load(&mut self.registry)?;
        let stances = crate::ai::unit_stance::UnitStance::load_all(
            &mut self.registry,
            &mut commands,
            &items.all,
        )?;
        let statuses = StatusEffects::load(&mut self.registry)?;
        let liquids = Liquids::load(&mut self.registry)?;
        let mut combat = CombatWorld::default();
        Bullets::load(&mut combat);
        UnitTypes::register_names(&mut self.registry)?;
        let mut units = UnitTypes::load(&self.registry, &mut combat, &liquids.all);
        let blocks = Blocks::load(&mut self.registry, &items.all)?;
        let mut world = blocks.into_world(items.all, liquids.all);
        world.unit_commands = commands;
        world.unit_stances = stances;
        Blocks::load_turrets(&mut world, &mut combat, &mut units, &mut self.registry)?;
        let loadouts = Loadouts::load(&self.registry, &world)?;
        self.weather_defs = crate::content::Weathers::load(&mut self.registry)?.all;
        let planets = crate::content::Planets::load(&mut self.registry, world.items.len())?;
        // The shared init pass runs after deferred mod reads. At this point
        // even a built-in status can still have its init block replaced.
        world
            .processors
            .register_blocks(&world.blocks, &world.items, &world.liquids, &self.registry, None);
        Ok(BaseContent {
            world,
            statuses: statuses.all,
            combat,
            unit_types: units
                .all
                .into_iter()
                .map(|unit| (unit.id, Arc::new(unit)))
                .collect(),
            loadouts,
            planets,
            serpulo_items: items.serpulo_items,
            erekir_items: items.erekir_items,
            erekir_only_items: items.erekir_only_items,
        })
    }
}
impl Default for ContentLoader {
    fn default() -> Self {
        Self::new()
    }
}
