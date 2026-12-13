// Source: core/src/mindustry/core/ContentLoader.java
use super::World;
use crate::{
    content::{
        ContentRegistry, DuplicateContentName, Items, Liquids, StatusEffects, blocks::Blocks,
    },
    type_::StatusEffect,
};

/// Loads the implemented content families in the original registration order.
/// Unit commands/types, planets, technologies, weather, and mod initialization
/// must be added before the complete createBaseContent pipeline is equivalent.
pub struct ContentLoader {
    pub registry: ContentRegistry,
    pub weather_defs: Vec<crate::type_::Weather>,
}
impl ContentLoader {
    pub fn new() -> Self {
        Self {
            registry: ContentRegistry::new(),
            weather_defs: Vec::new(),
        }
    }
    pub fn create_base_content(
        &mut self,
    ) -> Result<(World, Vec<StatusEffect>), DuplicateContentName> {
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
        let blocks = Blocks::load(&mut self.registry, &items.all, &liquids.all)?;
        self.weather_defs = crate::content::Weathers::load(&mut self.registry)?.all;
        crate::content::Planets::register_names(&mut self.registry)?;
        statuses.init();
        liquids.init();
        stances.init_all();
        let mut world = blocks.into_world(items.all, liquids.all);
        world.unit_commands = commands;
        world.unit_stances = stances;
        world
            .processors
            .register_blocks(&world.blocks, &self.registry);
        Ok((world, statuses.all))
    }
}
impl Default for ContentLoader {
    fn default() -> Self {
        Self::new()
    }
}
