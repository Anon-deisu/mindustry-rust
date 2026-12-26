// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
use super::{
    ItemWorldView,
    runtime::{LogisticsBlock, LogisticsState},
    state_refs,
    transfer_refs::{self, TransferView},
};
use crate::{
    ContentId, TeamId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        Building, BuildingRef, ItemContext,
        blocks::{
            defense::{block_unit_world, turrets::TurretDefinition},
            payloads::{
                BlockProducer,
                runtime::{PayloadDefinition, PayloadState},
            },
        },
    },
};
use std::io;

pub fn maximum_accepted_ref(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> i32 {
    let view = TransferView::new(world, access, detached_unit, detached_building);
    let key = view.capture(reference);
    let building = view.building(key);
    match world
        .payloads
        .definitions
        .get(&building.block.object_id())
        .map(crate::world::Definition::borrow)
        .as_deref()
    {
        Some(PayloadDefinition::Units(config)) => {
            return config.maximum_accepted(
                world.resolve_block(&building.block),
                item,
                building.team,
                ItemContext {
                    rules: &frame.state.rules,
                },
            );
        }
        Some(PayloadDefinition::SingleBlockProducer(config)) => {
            return BlockProducer::get_maximum_accepted(
                Some(world.resolve_block(&config.result)),
                item,
            );
        }
        Some(PayloadDefinition::Constructor(_)) => {
            let PayloadState::Producer(state) = view.payload_state(key).unwrap() else {
                unreachable!()
            };
            return BlockProducer::get_maximum_accepted(
                state
                    .recipe
                    .as_ref()
                    .map(|reference| world.resolve_block(reference)),
                item,
            );
        }
        _ => {}
    }
    match view.state(key) {
        Some(LogisticsState::Core(core)) => {
            core.maximum_accepted(frame.state.rules.core_incinerates)
        }
        Some(LogisticsState::Storage {
            linked_core: Some(core),
        }) => maximum_accepted_ref(
            world,
            access,
            frame,
            core,
            item,
            detached_unit,
            detached_building,
        ),
        Some(LogisticsState::Accelerator(state)) => {
            let definition = world.logistics.definitions[&building.block.object_id()].clone();
            let definition_body = definition.borrow();
            let LogisticsBlock::Accelerator(config) = &*definition_body else {
                unreachable!()
            };
            state.maximum_accepted(config, world.resolve_block(&config.launch_block), item)
        }
        _ => world.resolve_block(&building.block).item_capacity,
    }
}
pub fn can_unload_ref(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> bool {
    let building = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit,
        detached_building,
    );
    match state_refs::state(world, access, reference, detached_unit, detached_building) {
        Some(LogisticsState::StackConveyor(state)) => state.can_unload(),
        Some(LogisticsState::Core(_)) => {
            world.resolve_block(&building.block).unloadable
                && frame.state.rules.allow_core_unloaders
        }
        Some(LogisticsState::Storage {
            linked_core: Some(core),
        }) => can_unload_ref(world, access, frame, core, detached_unit, detached_building),
        _ => world.resolve_block(&building.block).unloadable,
    }
}
pub fn accept_stack_ref(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    amount: i32,
    source_team: Option<TeamId>,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> i32 {
    let building = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit,
        detached_building,
    );
    if let Some(accepted) = turret_accept_stack_ref(
        world,
        access,
        reference,
        item,
        amount,
        detached_unit,
        detached_building,
    ) {
        return accepted;
    }
    if let Some(accepted) =
        world
            .cargo
            .accept_stack(world.resolve_block(&building.block), building, amount)
    {
        return accepted;
    }
    match state_refs::state(world, access, reference, detached_unit, detached_building) {
        Some(LogisticsState::StackConveyor(state)) if !state.accepts_stack_item(building, item) => {
            0
        }
        Some(LogisticsState::Conveyor(state)) => state.accept_stack(amount),
        Some(
            LogisticsState::Router(_)
            | LogisticsState::Junction(_)
            | LogisticsState::DuctJunction(_),
        ) => 0,
        _ => {
            if world.resolve_block(&building.block).has_items
                && source_team.is_none_or(|team| team == building.team)
                && transfer_refs::accept_item_ref(
                    world,
                    access,
                    frame,
                    reference,
                    reference,
                    item,
                    detached_unit,
                    detached_building,
                )
            {
                (maximum_accepted_ref(
                    world,
                    access,
                    frame,
                    reference,
                    item,
                    detached_unit,
                    detached_building,
                ) - building.items.as_ref().unwrap().get(item))
                .min(amount)
            } else {
                0
            }
        }
    }
}

pub fn handle_stack_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    amount: i32,
    _source_team: Option<TeamId>,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if turret_accept_stack_ref(
        world,
        access,
        reference,
        item,
        amount,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .is_some()
    {
        for _ in 0..amount {
            transfer_refs::handle_item_ref(
                world,
                combat,
                access,
                frame,
                reference,
                reference,
                item,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
        }
        return Ok(());
    }
    if matches!(
        state_refs::state(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref()
        ),
        Some(LogisticsState::Core(_))
    ) {
        state_refs::handle_core_stack(
            world,
            access,
            frame,
            reference,
            item,
            amount,
            detached_unit,
            detached_building,
        );
        return Ok(());
    }
    let building = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let timers = world.timers.clone();
    let definition = world
        .logistics
        .definitions
        .get(&building.block.object_id())
        .cloned();
    state_refs::with_build_state(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
        |build, state| match state {
            Some(LogisticsState::StackConveyor(state)) => {
                state.handle_stack(build, item, amount, |build| {
                    state_refs::stack_effect(
                        &timers,
                        frame,
                        definition.as_ref().unwrap(),
                        build,
                        true,
                    );
                });
            }
            Some(LogisticsState::Conveyor(state)) => {
                let amount = amount.min((super::conveyor::CAPACITY - state.len) as i32);
                for index in (0..amount).rev() {
                    state.add(0);
                    state.xs[0] = 0.0;
                    state.ys[0] = index as f32 * super::conveyor::ITEM_SPACE;
                    state.ids[0] = item;
                    build.items.as_mut().unwrap().add(item, 1);
                }
                build.no_sleep();
            }
            Some(LogisticsState::Duct(state)) => {
                build.handle_stack(item, amount);
                state.current = Some(item);
            }
            Some(LogisticsState::DuctRouter(state)) => {
                build.handle_stack(item, amount);
                state.current = Some(item);
            }
            Some(LogisticsState::StackRouter(state)) => {
                build.handle_stack(item, amount);
                state.router.current = Some(item);
            }
            Some(LogisticsState::OverflowDuct(state)) => {
                build.handle_stack(item, amount);
                state.current = Some(item);
            }
            _ => {
                build.handle_stack(item, amount);
            }
        },
    );
    Ok(())
}

pub fn remove_stack_ref(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    amount: i32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> i32 {
    let building = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if turret_accept_stack_ref(
        world,
        access,
        reference,
        item,
        amount,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .is_some()
    {
        return 0;
    }
    let team = building.team;
    let current = state_refs::state(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if matches!(current, Some(LogisticsState::Core(_))) {
        return state_refs::remove_core_stack(
            world,
            access,
            frame,
            reference,
            item,
            amount,
            detached_unit,
            detached_building,
        );
    }
    let linked = matches!(
        current,
        Some(LogisticsState::Storage {
            linked_core: Some(_)
        })
    );
    let building = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let timers = world.timers.clone();
    let definition = world
        .logistics
        .definitions
        .get(&building.block.object_id())
        .cloned();
    let removed = state_refs::with_build_state(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
        |build, state| {
            let removed = match state {
                Some(LogisticsState::StackConveyor(state)) => {
                    return state.remove_stack(build, item, amount, |build| {
                        state_refs::stack_effect(
                            &timers,
                            frame,
                            definition.as_ref().unwrap(),
                            build,
                            false,
                        );
                    });
                }
                Some(LogisticsState::Conveyor(state)) => {
                    let value = state.remove_stack_from_building(build, item, amount);
                    build.no_sleep();
                    value
                }
                Some(LogisticsState::Router(state)) => {
                    let value = state.remove_stack_from_building(build, item, amount);
                    build.no_sleep();
                    value
                }
                Some(LogisticsState::Duct(state)) => {
                    state.remove_stack_from_building(build, item, amount)
                }
                Some(LogisticsState::DuctRouter(state)) => {
                    state.remove_stack_from_building(build, item, amount)
                }
                Some(LogisticsState::StackRouter(state)) => {
                    state.router.remove_stack_from_building(build, item, amount)
                }
                Some(LogisticsState::DuctJunction(state)) => {
                    state.remove_stack_from_building(build, item, amount)
                }
                Some(LogisticsState::OverflowDuct(state)) => {
                    state.remove_stack_from_building(build, item, amount)
                }
                _ => build.remove_stack(item, amount),
            };
            removed
        },
    );
    if linked && team == frame.state.rules.default_team && frame.state.is_campaign() {
        let sector = frame.state.rules.sector.unwrap();
        frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
            .info
            .handle_core_item(item, -removed, world.item_count);
    }
    removed
}
pub fn item_taken_ref(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) {
    match state_refs::state(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    ) {
        Some(LogisticsState::Storage {
            linked_core: Some(core),
        }) => {
            let core = core.clone();
            item_taken_ref(
                world,
                access,
                frame,
                &core,
                item,
                detached_unit,
                detached_building,
            );
        }
        Some(LogisticsState::Core(_)) => state_refs::core_item_taken(
            world,
            access,
            frame,
            reference,
            item,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        ),
        Some(LogisticsState::StackConveyor(_)) => {
            let timers = world.timers.clone();
            let building = block_unit_world::resolve_building(
                world,
                access,
                reference,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            let definition = world.logistics.definitions[&building.block.object_id()].clone();
            state_refs::with_build_state(
                world,
                access,
                reference,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
                |build, state| {
                    let LogisticsState::StackConveyor(state) = state.unwrap() else {
                        unreachable!()
                    };
                    state.item_taken(build, |build| {
                        state_refs::stack_effect(&timers, frame, &definition, build, false);
                    });
                },
            );
        }
        _ => {}
    }
}

// ItemTurretBuild.acceptStack reads the receiver's original ammo state.
fn turret_accept_stack_ref(
    world: &World,
    access: &UnitCombatAccess<'_>,
    reference: &BuildingRef,
    item: ContentId,
    amount: i32,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> Option<i32> {
    let view = TransferView::new(world, access, detached_unit, detached_building);
    let key = view.capture(reference);
    let building = view.building(key);
    let definition = world
        .defense
        .turrets
        .blocks
        .get(&building.block.object_id())?;
    let config = definition.borrow();
    let TurretDefinition::Item(config) = &*config else {
        return None;
    };
    let state = if let Some(payload) = view.payload(key) {
        payload.defense.as_ref().unwrap().turret.as_ref().unwrap()
    } else {
        &world.defense.turrets.states[&building.id]
    };
    Some(config.accept_stack(state, item, amount))
}
