// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockClass,
        blocks::{defense::runtime::DefenseBlock, units::repair_turret::RepairTurret},
        consumers::Consumer,
    },
};

pub(super) fn construct(world: &mut World, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let turret = RepairTurret::new(&mut block);
    block.subclass = Some("RepairTurret".into());
    let reference = world.blocks.declare(block, BlockClass::RepairTurret);
    world.defense.register(&reference, DefenseBlock::RepairTurret(turret));
    reference
}

// Built-in repair points have already run init. Undo its additions before
// reading consumes and fields, once across all overrides of the same object.
pub(super) fn begin_declaration(world: &mut World, reference: &ContentRef) {
    let Some(definition) = world.defense.blocks.get(&reference.object_id()) else { return };
    let DefenseBlock::RepairTurret(turret) = &*definition.borrow() else { return };
    let block = world.blocks.resolve_mut(reference);
    let Some((power, previous)) = block.consumers.split_last() else { return };
    if !block.has_consumer(power) || !matches!(&*power.borrow(), Consumer::PowerCondition(_)) {
        return;
    }

    // RepairTurret.init adds its optional booster just before conditional
    // power. Keep every explicitly declared consumer by removing that exact ref.
    if turret.accept_coolant {
        let coolant = previous.last().unwrap();
        block.consume_builder.retain(|entry| !entry.ptr_eq(coolant));
        block.has_liquids = false;
    }
    block.remove_consumers(Consumer::is_power);
    block.clip_size = -1.0;
    block.light_clip_size = 0.0;
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(definition) = world.defense.blocks.get(&reference.object_id()) else {
        return false;
    };
    let mut definition = definition.borrow_mut();
    let DefenseBlock::RepairTurret(turret) = &mut *definition else { return false };
    let block = world.blocks.resolve_mut(reference);

    turret.init(block, |block| {
        block.initialize_content(&world.items, &world.liquids, false);
    });
    true
}
