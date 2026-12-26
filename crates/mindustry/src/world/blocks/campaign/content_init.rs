// Source: core/src/mindustry/world/blocks/campaign/{LaunchPad,LandingPad,Accelerator}.java
use crate::{core::World, ctype::ContentRef};

use crate::world::blocks::distribution::runtime::{LogisticsBlock, LogisticsRuntime};

/// Called once at ContentLoader's init phase, after all Mod field assignments.
/// The declaration's original base and Definition remain the receiver.
pub(crate) fn initialize(world: &mut World, reference: &ContentRef) {
    let definition = world.logistics.definitions[&reference.object_id()].clone();
    let item_configuration = match &mut *definition.borrow_mut() {
        LogisticsBlock::LaunchPad(_) => false,
        LogisticsBlock::LandingPad(config) => {
            config.init(world.blocks.resolve_mut(reference));
            true
        }
        LogisticsBlock::Accelerator(config) => {
            let requirements = world
                .blocks
                .resolve(&config.launch_block)
                .requirements
                .clone();
            config.init(
                world.blocks.resolve_mut(reference),
                &requirements,
                world.items.len(),
            );
            false
        }
        _ => unreachable!("campaign init dispatch requires its actual subtype"),
    };
    world.blocks.resolve_mut(reference).initialize_content(
        &world.items,
        &world.liquids,
        item_configuration,
    );
}

impl LogisticsRuntime {
    /// Subclass part of checkContentArrayCapacity; the caller first runs Block's
    /// array resize. This never repeats init or replaces a derived capacity.
    pub(crate) fn check_content_array_capacity(
        &self,
        reference: &ContentRef,
        items: usize,
        _liquids: usize,
    ) {
        if let Some(definition) = self.definitions.get(&reference.object_id()) {
            if let LogisticsBlock::Accelerator(config) = &mut *definition.borrow_mut() {
                config.check_content_array_capacity(items);
            }
        }
    }
}
