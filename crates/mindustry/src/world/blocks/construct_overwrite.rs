// Source: core/src/mindustry/entities/comp/BuildingComp.java (overwrote)
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java
// Source: core/src/mindustry/world/blocks/power/Battery.java
// Source: core/src/mindustry/world/blocks/defense/ForceProjector.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
use super::{
    defense::{
        block_unit_world,
        runtime::{DefenseBlock, DefenseState},
    },
    distribution::{
        runtime::{LogisticsBlock, LogisticsState},
        stack_refs, state_refs,
    },
    payloads::runtime::PayloadDefinition,
    units::UnitDefinition,
};
use crate::{
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{BuildingRef, building_ref::find_in_unit},
};
use std::io;

enum InventoryOverwrite {
    Conveyor,
    StackConveyor,
    Storage,
    Battery,
}

/// Runs the original virtual callback at constructFinish, while the previous
/// objects are still retained by the ConstructBuild's reference list.
pub fn overwrote(
    world: &mut World,
    receiver: &BuildingRef,
    previous: &[BuildingRef],
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    let block =
        block_unit_world::resolve_building(world, access, receiver, detached.as_deref(), None)
            .block
            .clone();
    let logistics_kind = world
        .logistics
        .definitions
        .get(&block.object_id())
        .and_then(|definition| match &*definition.borrow() {
            LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_) => {
                Some(InventoryOverwrite::Conveyor)
            }
            LogisticsBlock::StackConveyor(_) => Some(InventoryOverwrite::StackConveyor),
            LogisticsBlock::Storage(_) | LogisticsBlock::Core(_) => {
                Some(InventoryOverwrite::Storage)
            }
            LogisticsBlock::Battery(_) => Some(InventoryOverwrite::Battery),
            _ => None,
        });
    match logistics_kind {
        Some(InventoryOverwrite::Conveyor) => {
            let first = &previous[0];
            if let Some(LogisticsState::Conveyor(old)) =
                state_refs::state(world, access, first, detached.as_deref(), None)
            {
                // The Java override explicitly clones these three arrays.
                let (ids, xs, ys, len, clog_heat, last_inserted, mid, min_item) = (
                    old.ids,
                    old.xs,
                    old.ys,
                    old.len,
                    old.clog_heat,
                    old.last_inserted,
                    old.mid,
                    old.min_item,
                );
                let items = block_unit_world::resolve_building(
                    world,
                    access,
                    first,
                    detached.as_deref(),
                    None,
                )
                .items
                .as_ref()
                .unwrap()
                .share();
                state_refs::with_build_state(
                    world,
                    access,
                    receiver,
                    detached.as_deref_mut(),
                    None,
                    |build, state| {
                        let LogisticsState::Conveyor(state) = state.unwrap() else {
                            unreachable!()
                        };
                        state.ids = ids;
                        state.xs = xs;
                        state.ys = ys;
                        state.len = len;
                        state.clog_heat = clog_heat;
                        state.last_inserted = last_inserted;
                        state.mid = mid;
                        state.min_item = min_item;
                        build.items.as_mut().unwrap().add_module(&items);
                    },
                );
            }
        }
        Some(InventoryOverwrite::StackConveyor) => {
            let first = &previous[0];
            if matches!(
                state_refs::state(world, access, first, detached.as_deref(), None),
                Some(LogisticsState::Conveyor(_))
            ) {
                let items = block_unit_world::resolve_building(
                    world,
                    access,
                    first,
                    detached.as_deref(),
                    None,
                )
                .items
                .as_ref()
                .unwrap();
                if let Some(item) = items.first() {
                    let amount = items.get(item);
                    stack_refs::handle_stack_ref(
                        world,
                        combat,
                        access,
                        frame,
                        receiver,
                        item,
                        amount,
                        None,
                        detached.as_deref_mut(),
                        None,
                    )?;
                }
            }
        }
        Some(InventoryOverwrite::Storage) => {
            if !matches!(
                state_refs::state(world, access, receiver, detached.as_deref(), None),
                Some(LogisticsState::Storage {
                    linked_core: Some(_)
                })
            ) {
                let mut items = block_unit_world::resolve_building(
                    world,
                    access,
                    receiver,
                    detached.as_deref(),
                    None,
                )
                .items
                .as_ref()
                .unwrap()
                .share();
                for other in previous {
                    let build = block_unit_world::resolve_building(
                        world,
                        access,
                        other,
                        detached.as_deref(),
                        None,
                    );
                    if let Some(old_items) = &build.items {
                        if !old_items.ptr_eq(&items)
                            && !matches!(
                                state_refs::state(world, access, other, detached.as_deref(), None),
                                Some(LogisticsState::Storage {
                                    linked_core: Some(_)
                                })
                            )
                        {
                            items.add_module(old_items);
                        }
                    }
                }
                let capacity = world.resolve_block(&block).item_capacity;
                items.each(|item, amount| {
                    let mut shared = items.share();
                    shared.set(item, amount.min(capacity));
                });
            }
        }
        Some(InventoryOverwrite::Battery) => {
            for other in previous {
                let build = block_unit_world::resolve_building(
                    world,
                    access,
                    other,
                    detached.as_deref(),
                    None,
                );
                if let (Some(power), Some(cons)) =
                    (&build.power, &world.resolve_block(&build.block).cons_power)
                {
                    if cons.power().buffered {
                        let amount = cons.power().capacity * power.status;
                        let capacity = world
                            .resolve_block(&block)
                            .cons_power
                            .as_ref()
                            .unwrap()
                            .power()
                            .capacity;
                        let target = block_unit_world::resolve_building_mut(
                            world,
                            access,
                            receiver,
                            detached.as_deref_mut(),
                            None,
                        );
                        let status = &mut target.power.as_mut().unwrap().status;
                        *status = Mathf::clamp(*status + amount / capacity);
                    }
                }
            }
        }
        None => {}
    }
    if world
        .defense
        .blocks
        .get(&block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), DefenseBlock::Force(_)))
    {
        if let Some(first) = previous.first() {
            if block_unit_world::resolve_building(world, access, first, detached.as_deref(), None)
                .block
                == block
            {
                if let Some(DefenseState::Force {
                    broken, buildup, ..
                }) = defense_state(world, access, first, detached.as_deref())
                {
                    let (broken, buildup) = (*broken, *buildup);
                    let DefenseState::Force {
                        broken: target_broken,
                        buildup: target_buildup,
                        ..
                    } = defense_state_mut(world, access, receiver, detached.as_deref_mut())
                        .unwrap()
                    else {
                        unreachable!()
                    };
                    *target_broken = broken;
                    *target_buildup = buildup;
                }
            }
        }
    }
    if world
        .payloads
        .definitions
        .get(&block.object_id())
        .is_some_and(|definition| {
            matches!(
                &*definition.borrow(),
                PayloadDefinition::Units(UnitDefinition::Reconstructor(_))
            )
        })
    {
        let first = block_unit_world::resolve_building(
            world,
            access,
            &previous[0],
            detached.as_deref(),
            None,
        );
        if first.block == block {
            let items = first.items.as_ref().unwrap().share();
            block_unit_world::resolve_building_mut(
                world,
                access,
                receiver,
                detached.as_deref_mut(),
                None,
            )
            .items
            .as_mut()
            .unwrap()
            .add_module(&items);
        }
    }
    Ok(())
}

fn defense_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached: Option<&'a Unit>,
) -> Option<&'a DefenseState> {
    let payload = detached
        .and_then(|unit| find_in_unit(unit, reference))
        .or_else(|| block_unit_world::building_ref_parts(world, access).find_payload(reference));
    if let Some(payload) = payload {
        payload
            .defense
            .as_ref()
            .and_then(|state| state.defense.as_ref())
    } else {
        let building = block_unit_world::resolve_building(world, access, reference, detached, None);
        world.defense.states.get(&building.id)
    }
}

fn defense_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached: Option<&'a mut Unit>,
) -> Option<&'a mut DefenseState> {
    let live = world
        .buildings
        .values()
        .find(|build| build.reference == *reference)
        .map(|build| build.id);
    if let Some(id) = live {
        return world.defense.states.get_mut(&id);
    }
    block_unit_world::building_ref_parts_mut(world, access)
        .find_payload(reference, detached, None)
        .and_then(|payload| payload.defense.as_mut())
        .and_then(|state| state.defense.as_mut())
}
