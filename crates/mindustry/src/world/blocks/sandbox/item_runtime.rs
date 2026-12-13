// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
use super::ItemSourceBuild;
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        Building, BuildingRef,
        blocks::{
            defense::block_unit_world::{resolve_building, resolve_building_mut},
            distribution::{
                runtime::{LogisticsBlock, LogisticsState},
                state_refs, transfer_refs,
            },
        },
    },
};
use std::io;

pub fn update(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
) -> io::Result<()> {
    update_parts(
        world, combat, access, frame, receiver, delta, None, None, None,
    )
}
pub fn update_payload(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    building: &mut Building,
    state: &mut ItemSourceBuild,
    delta: f32,
    unit: Option<&mut Unit>,
) -> io::Result<()> {
    let receiver = building.object_ref();
    update_parts(
        world,
        combat,
        access,
        frame,
        &receiver,
        delta,
        unit,
        Some(building),
        Some(state),
    )
}
fn state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    receiver: &BuildingRef,
    unit: Option<&'a Unit>,
    original: Option<&'a ItemSourceBuild>,
) -> &'a ItemSourceBuild {
    if let Some(original) = original {
        return original;
    }
    let LogisticsState::ItemSource(state) =
        state_refs::state(world, access, receiver, unit, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    receiver: &BuildingRef,
    unit: Option<&'a mut Unit>,
    original: Option<&'a mut ItemSourceBuild>,
) -> &'a mut ItemSourceBuild {
    if let Some(original) = original {
        return original;
    }
    let LogisticsState::ItemSource(state) =
        state_refs::state_mut(world, access, receiver, unit, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn update_parts(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    mut unit: Option<&mut Unit>,
    mut building: Option<&mut Building>,
    mut original: Option<&mut ItemSourceBuild>,
) -> io::Result<()> {
    if state(
        world,
        access,
        receiver,
        unit.as_deref(),
        original.as_deref(),
    )
    .output_item
    .is_none()
    {
        return Ok(());
    }
    let source = resolve_building(
        world,
        access,
        receiver,
        unit.as_deref(),
        building.as_deref(),
    );
    let block = source.block.clone();
    let elapsed = source.edelta(delta);
    state_mut(
        world,
        access,
        receiver,
        unit.as_deref_mut(),
        original.as_deref_mut(),
    )
    .counter += elapsed;
    let limit = {
        let definition = world.logistics.definitions[&block.object_id()].borrow();
        let LogisticsBlock::ItemSource(config) = &*definition else {
            unreachable!()
        };
        60.0 / config.items_per_second as f32
    };
    while state(
        world,
        access,
        receiver,
        unit.as_deref(),
        original.as_deref(),
    )
    .counter
        >= limit
    {
        let item = state(
            world,
            access,
            receiver,
            unit.as_deref(),
            original.as_deref(),
        )
        .output_item.clone()
        .unwrap();
        resolve_building_mut(
            world,
            access,
            receiver,
            unit.as_deref_mut(),
            building.as_deref_mut(),
        )
        .items
        .as_mut()
        .unwrap()
        .set(&item, 1);
        transfer_refs::dump_item_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            Some(&item),
            unit.as_deref_mut(),
            building.as_deref_mut(),
        )?;
        let item = state(
            world,
            access,
            receiver,
            unit.as_deref(),
            original.as_deref(),
        )
        .output_item.clone()
        .unwrap();
        crate::world::blocks::production::runtime::produced_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            &item,
            1,
            unit.as_deref_mut(),
            building.as_deref_mut(),
        )?;
        let item = state(
            world,
            access,
            receiver,
            unit.as_deref(),
            original.as_deref(),
        )
        .output_item.clone()
        .unwrap();
        resolve_building_mut(
            world,
            access,
            receiver,
            unit.as_deref_mut(),
            building.as_deref_mut(),
        )
        .items
        .as_mut()
        .unwrap()
        .set(&item, 0);
        state_mut(
            world,
            access,
            receiver,
            unit.as_deref_mut(),
            original.as_deref_mut(),
        )
        .counter -= limit;
    }
    Ok(())
}
