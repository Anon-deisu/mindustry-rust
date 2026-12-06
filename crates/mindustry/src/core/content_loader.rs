// Source: core/src/mindustry/core/ContentLoader.java
use super::World;
use crate::{
    content::{
        ContentRegistry, DuplicateContentName, Items, Liquids, StatusEffects, blocks::Blocks,
    },
    type_::StatusEffect,
};

/// Canonical base content moves to the application once; content initialization
/// and technology linking run after these source-order registrations.
pub struct BaseContent {
    pub world: World,
    pub statuses: crate::type_::StatusEffectStore,
    pub unit_types: crate::entities::UnitTypeStore,
    pub combat: crate::entities::CombatWorld,
    pub planets: crate::content::Planets,
    pub serpulo_items: Vec<crate::ctype::ContentRef>,
    pub erekir_items: Vec<crate::ctype::ContentRef>,
    pub erekir_only_items: Vec<crate::ctype::ContentRef>,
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
    pub fn create_base_content(&mut self) -> Result<BaseContent, DuplicateContentName> {
        let mut commands = crate::ai::unit_command::UnitCommand::load_all(&mut self.registry)?;
        let items = Items::load(&mut self.registry)?;
        let mut stances = crate::ai::unit_stance::UnitStance::load_all(
            &mut self.registry,
            &mut commands,
            &items.all,
        )?;
        let mut statuses = StatusEffects::load(&mut self.registry)?;
        let mut liquids = Liquids::load(&mut self.registry)?;
        crate::content::UnitTypes::register_names(&mut self.registry)?;
        let mut combat = crate::entities::CombatWorld::default();
        crate::content::Bullets::load(&mut combat, &self.registry);
        let unit_types = crate::content::UnitTypes::load(
            &mut self.registry,
            &mut combat,
            &liquids.all,
        ).all.into_iter().collect();
        let blocks = Blocks::load(&mut self.registry, &items.all, &liquids.all)?;
        self.weather_defs = crate::content::Weathers::load(&mut self.registry)?.all;
        let planets = crate::content::Planets::load(&mut self.registry, items.all.len())?;
        statuses.init();
        liquids.init();
        stances.init_all();
        let mut world = blocks.into_world(items.all, liquids.all);
        world.unit_commands = commands;
        world.unit_stances = stances;
        world
            .processors
            .register_blocks(&world.blocks, &self.registry);
        Ok(BaseContent {
            world,
            statuses: statuses.all,
            unit_types,
            combat,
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
