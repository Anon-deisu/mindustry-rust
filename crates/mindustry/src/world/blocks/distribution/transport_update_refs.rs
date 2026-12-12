// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/distribution/Junction.java
// Source: core/src/mindustry/world/blocks/distribution/Router.java
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/DuctJunction.java
// Source: core/src/mindustry/world/blocks/distribution/DuctRouter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowDuct.java
// Source: core/src/mindustry/world/blocks/distribution/StackRouter.java
// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidBridge.java
// Source: core/src/mindustry/world/blocks/distribution/BufferedItemBridge.java
// Source: core/src/mindustry/world/blocks/distribution/DuctBridge.java
// Source: core/src/mindustry/world/blocks/distribution/DirectionalUnloader.java
// Source: core/src/mindustry/world/blocks/storage/Unloader.java
//! End canonical state borrows before synchronous destination callbacks.
use super::super::{
    Duct, ItemWorldView, Junction, Router, RouterControl, TransportKind, runtime::LogisticsState,
    state_refs, transfer_refs,
};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{Building, BuildingRef, Definition, blocks::defense::block_unit_world},
};
use std::{cell::Ref, io};
use super::LogisticsBlock;

/// Shared update statements in the two source routing duct classes.
fn routing_fields(state: &mut LogisticsState) -> (&mut Option<ContentRef>, &mut f32) {
    match state {
        LogisticsState::DuctRouter(state) => (&mut state.current, &mut state.progress),
        LogisticsState::OverflowDuct(state) => (&mut state.current, &mut state.progress),
        _ => unreachable!("routing duct update owns routing duct state"),
    }
}

fn overflow_target(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    item: &ContentRef,
    invert: bool,
) -> Option<BuildingRef> {
    let body = building(world, access, source);
    let (rotation, team, dump) = (body.rotation, body.team, body.cdump);
    let accepts = |other: &BuildingRef| {
        building(world, access, other).team == team
            && transfer_refs::accept_item_ref(world, access, frame, other, source, item, None, None)
    };
    if invert {
        let left = nearby(world, access, source, (rotation + 1) % 4);
        let right = nearby(world, access, source, (rotation + 3) % 4);
        match (
            left.as_ref().is_some_and(accepts),
            right.as_ref().is_some_and(accepts),
        ) {
            (true, false) => return left,
            (false, true) => return right,
            (true, true) => return if dump == 0 { left } else { right },
            (false, false) => {}
        }
    }
    let front = nearby(world, access, source, rotation);
    if front.as_ref().is_some_and(accepts) {
        return front;
    }
    if invert {
        return None;
    }
    for i in -1..=1 {
        let direction = (rotation + ((i + dump + 1) % 3) - 1).rem_euclid(4);
        if direction == rotation {
            continue;
        }
        if let Some(other) = nearby(world, access, source, direction) {
            if accepts(&other) {
                return Some(other);
            }
        }
    }
    None
}

fn duct_router_target(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    item: &ContentRef,
) -> Option<BuildingRef> {
    let body = building(world, access, source);
    let (rotation, team, dump, count) = (
        body.rotation,
        body.team,
        body.cdump as usize,
        body.proximity.len(),
    );
    for i in 0..count {
        let router = building(world, access, source);
        let other = router.proximity[(i + dump) % count].clone();
        let target = building(world, access, &other);
        // DuctRouter.target uses relativeTo(Building), including multiblock centers.
        let relative = crate::world::Tile::relative_float(router.x, router.y, target.x, target.y) as i32;
        let sort_item = match state_refs::state(world, access, source, None, None).unwrap() {
            LogisticsState::DuctRouter(state) => state.sort_item.clone(),
            LogisticsState::StackRouter(state) => state.router.sort_item.clone(),
            _ => unreachable!("DuctRouter target uses its actual subclass state"),
        };
        let accepted = !(sort_item.is_some()
            && (Some(item) == sort_item.as_ref()) != (relative == rotation))
            && relative != (rotation + 2) % 4
            && target.team == team
            && transfer_refs::accept_item_ref(
                world, access, frame, &other, source, item, None, None,
            );
        let body = block_unit_world::resolve_building_mut(world, access, source, None, None);
        body.cdump = (body.cdump + 1) % count as i32;
        if accepted {
            return Some(other);
        }
    }
    None
}

pub fn stack_router(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::StackRouter(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    let capacity = world
        .resolve_block(&building(world, access, source).block)
        .item_capacity;
    let unloading =
        state_refs::with_build_state(world, access, source, None, None, |body, state| {
            let LogisticsState::StackRouter(state) = state.unwrap() else {
                unreachable!()
            };
            let efficiency = if body.enabled {
                body.efficiency + config().base_efficiency
            } else {
                0.0
            };
            let cap = config().router.speed;
            if !state.unloading
                && state.router.current.is_some()
                && body.items.as_ref().unwrap().total() >= capacity
            {
                if state.router.progress < cap {
                    state.router.progress += efficiency;
                }
                if state.router.progress >= cap {
                    state.unloading = true;
                    state.router.progress %= cap;
                }
            }
            state.unloading && state.router.current.is_some()
        });
    if unloading {
        let current = |world: &World, access: &UnitCombatAccess<'_>| {
            let LogisticsState::StackRouter(state) =
                state_refs::state(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            state.router.current.as_ref().unwrap().clone()
        };
        let item = current(world, access);
        let mut target = duct_router_target(world, access, frame, source, &item);
        while let Some(destination) = target {
            let item = current(world, access);
            if building(world, access, source)
                .items
                .as_ref()
                .unwrap()
                .get(&item)
                <= 0
            {
                break;
            }
            transfer_refs::handle_item_ref(
                world,
                combat,
                access,
                frame,
                &destination,
                source,
                &item,
                None,
                None,
            )?;
            state_refs::with_build_state(world, access, source, None, None, |body, state| {
                let LogisticsState::StackRouter(state) = state.unwrap() else {
                    unreachable!()
                };
                body.items
                    .as_mut()
                    .unwrap()
                    .remove(state.router.current.as_ref().unwrap(), 1);
            });
            let item = current(world, access);
            target = duct_router_target(world, access, frame, source, &item);
        }
        state_refs::with_build_state(world, access, source, None, None, |body, state| {
            let LogisticsState::StackRouter(state) = state.unwrap() else {
                unreachable!()
            };
            if body
                .items
                .as_ref()
                .unwrap()
                .get(state.router.current.as_ref().unwrap())
                == 0
            {
                state.router.current = None;
                state.unloading = false;
            }
        });
    }
    let needs_item = state_refs::with_build_state(world, access, source, None, None, |body, state| {
        let LogisticsState::StackRouter(state) = state.unwrap() else {
            unreachable!()
        };
        let items = body.items.as_ref().unwrap();
        let needs_item = (state.router.current.is_none()
            || state.router.current.as_ref().is_some_and(|item| items.get(item) == 0))
            && items.total() > 0;
        if items.total() == 0 {
            state.unloading = false;
            state.router.current = None;
        }
        needs_item
    });
    if needs_item {
        let item = first_item(world, access, source);
        let LogisticsState::StackRouter(state) = state_refs::state_mut(world, access, source, None, None).unwrap() else {
            unreachable!()
        };
        state.router.current = item;
    }
    Ok(())
}

pub fn routing_duct(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let fields = || match &*definition.borrow() {
        LogisticsBlock::DuctRouter(config) => (config.speed, None),
        LogisticsBlock::OverflowDuct(config) => (config.speed, Some(config.invert)),
        _ => unreachable!(),
    };
    let increment = building(world, access, source).edelta(delta) / fields().0 * 2.0;
    let item = {
        let state = state_refs::state_mut(world, access, source, None, None).unwrap();
        let (current, progress) = routing_fields(state);
        *progress += increment;
        if current.is_none() {
            *progress = 0.0;
            None
        } else if *progress >= 1.0 - 1.0 / fields().0 {
            current.clone()
        } else {
            None
        }
    };
    if let Some(item) = item {
        let target = match fields().1 {
            Some(invert) => overflow_target(world, access, frame, source, &item, invert),
            None => duct_router_target(world, access, frame, source, &item),
        };
        if let Some(target) = target {
            let (current, _) =
                routing_fields(state_refs::state_mut(world, access, source, None, None).unwrap());
            let sent = current.as_ref().unwrap().clone();
            transfer_refs::handle_item_ref(
                world, combat, access, frame, &target, source, &sent, None, None,
            )?;
            state_refs::with_build_state(world, access, source, None, None, |body, state| {
                let (current, progress) = routing_fields(state.unwrap());
                if fields().1.is_some() {
                    body.cdump = if body.cdump == 0 { 2 } else { 0 };
                }
                body.items.as_mut().unwrap().remove(current.as_ref().unwrap(), 1);
                *current = None;
                *progress %= 1.0 - 1.0 / fields().0;
            });
        }
    }
    let has_items = building(world, access, source).items.as_ref().unwrap().total() > 0;
    let (current, _) = routing_fields(state_refs::state_mut(world, access, source, None, None).unwrap());
    if current.is_none() && has_items {
        let item = first_item(world, access, source);
        let (current, _) = routing_fields(state_refs::state_mut(world, access, source, None, None).unwrap());
        *current = item;
    }
    Ok(())
}

fn approach(value: f32, target: f32, amount: f32) -> f32 {
    if value < target {
        (value + amount).min(target)
    } else {
        (value - amount).max(target)
    }
}

pub fn conveyor(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    use super::super::conveyor::ITEM_SPACE;
    let sleeping =
        state_refs::with_build_state(world, access, source, None, None, |body, state| {
            let LogisticsState::Conveyor(state) = state.unwrap() else {
                unreachable!()
            };
            state.min_item = 1.0;
            state.mid = 0;
            if state.len == 0 && (body.time_scale - 1.0).abs() <= 0.000001 {
                state.clog_heat = 0.0;
                body.sleep(delta);
                true
            } else {
                false
            }
        });
    if sleeping {
        return Ok(());
    }
    let LogisticsState::Conveyor(state) =
        state_refs::state(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    let initial_len = state.len;
    let next_max = if state.aligned {
        let next = state.next_conveyor.as_ref().unwrap();
        let LogisticsState::Conveyor(next_state) =
            state_refs::state(world, access, next, None, None).unwrap()
        else {
            unreachable!()
        };
        1.0 - (ITEM_SPACE - next_state.min_item).max(0.0)
    } else {
        1.0
    };
    let moved = config().speed * building(world, access, source).edelta(delta);
    for i in (0..initial_len).rev() {
        let (past_end, item, next) = {
            let LogisticsState::Conveyor(state) =
                state_refs::state_mut(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            let next_pos = if i == state.len - 1 {
                100.0
            } else {
                state.ys[i + 1]
            } - ITEM_SPACE;
            let movement = (next_pos - state.ys[i]).max(0.0).min(moved);
            state.ys[i] += movement;
            if state.ys[i] > next_max {
                state.ys[i] = next_max;
            }
            if state.ys[i] > 0.5 && i > 0 {
                state.mid = i - 1;
            }
            state.xs[i] = approach(state.xs[i], 0.0, moved * 2.0);
            (state.ys[i] >= 1.0, state.ids[i].clone(), state.next.clone())
        };
        let mut passed = false;
        if past_end && let Some(item) = item {
            if let Some(destination) = next {
                if building(world, access, &destination).team
                    == building(world, access, source).team
                    && transfer_refs::accept_item_ref(
                        world,
                        access,
                        frame,
                        &destination,
                        source,
                        &item,
                        None,
                        None,
                    )
                {
                    let LogisticsState::Conveyor(state) =
                        state_refs::state(world, access, source, None, None).unwrap()
                    else {
                        unreachable!()
                    };
                    let destination = state.next.as_ref().unwrap().clone();
                    transfer_refs::handle_item_ref(
                        world,
                        combat,
                        access,
                        frame,
                        &destination,
                        source,
                        &item,
                        None,
                        None,
                    )?;
                    passed = true;
                }
            }
        }
        if passed {
            let LogisticsState::Conveyor(state) =
                state_refs::state(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            if state.aligned {
                let x = state.xs[i];
                let next = state.next_conveyor.as_ref().unwrap().clone();
                let LogisticsState::Conveyor(next_state) =
                    state_refs::state_mut(world, access, &next, None, None).unwrap()
                else {
                    unreachable!()
                };
                next_state.xs[next_state.last_inserted] = x;
            }
            state_refs::with_build_state(world, access, source, None, None, |body, state| {
                let LogisticsState::Conveyor(state) = state.unwrap() else {
                    unreachable!()
                };
                body.items
                    .as_mut()
                    .unwrap()
                    .remove(state.ids[i].as_ref().unwrap(), (state.len - i) as i32);
                state.len = i.min(state.len);
            });
        } else {
            let LogisticsState::Conveyor(state) =
                state_refs::state_mut(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            if state.ys[i] < state.min_item {
                state.min_item = state.ys[i];
            }
        }
    }
    state_refs::with_build_state(world, access, source, None, None, |body, state| {
        let LogisticsState::Conveyor(state) = state.unwrap() else {
            unreachable!()
        };
        if state.min_item < ITEM_SPACE + if state.blend_bits == 1 { 0.3 } else { 0.0 } {
            state.clog_heat = approach(state.clog_heat, 1.0, delta / 60.0);
        } else {
            state.clog_heat = 0.0;
        }
        body.no_sleep();
    });
    Ok(())
}

fn router_control(
    world: &World,
    access: &mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> Option<RouterControl> {
    let LogisticsState::Router(state) =
        state_refs::state(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    let id = state.control_unit_id?;
    let body = building(world, access, source);
    let (health, ammo, team, x, y) = (
        body.health,
        if body.items.as_ref().unwrap().total() > 0 {
            1.0
        } else {
            0.0
        },
        body.team,
        body.x,
        body.y,
    );
    let unit = &mut access.world.block_units.get_mut(&id).unwrap().unit;
    if !unit.is_player() {
        return None;
    }
    unit.health = health;
    unit.ammo = ammo;
    unit.team = team;
    unit.x = x;
    unit.y = y;
    Some(RouterControl {
        aim_x: unit.aim_x,
        aim_y: unit.aim_y,
        shooting: unit.is_shooting,
    })
}

fn router_target(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    item: &ContentRef,
    set: bool,
) -> Option<BuildingRef> {
    if let Some(control) = router_control(world, access, source) {
        let body = building(world, access, source);
        let angle =
            crate::arc::math::Angles::angle_between(body.x, body.y, control.aim_x, control.aim_y);
        let direction = (((angle + 45.0) / 90.0) as i32).rem_euclid(4);
        return if control.shooting {
            nearby(world, access, source, direction).filter(|other| {
                transfer_refs::accept_item_ref(
                    world, access, frame, other, source, item, None, None,
                )
            })
        } else {
            None
        };
    }
    let LogisticsState::Router(state) =
        state_refs::state(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    let counter = state.cycles[item.id() as usize] as usize;
    let from = state.last_input;
    let count = building(world, access, source).proximity.len();
    for i in 0..count {
        let other = building(world, access, source).proximity[(i + counter) % count].clone();
        if set {
            let LogisticsState::Router(state) =
                state_refs::state_mut(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            state.cycles[item.id() as usize] =
                ((state.cycles[item.id() as usize] as usize + 1) % count) as i8;
        }
        if from == Some(building(world, access, &other).tile)
            && building(world, access, &other).block == world.block_ref(crate::content::Blocks::OVERFLOW_GATE)
        {
            continue;
        }
        if transfer_refs::accept_item_ref(world, access, frame, &other, source, item, None, None) {
            return Some(other);
        }
    }
    None
}

pub fn router(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::Router(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    let LogisticsState::Router(state) = state_refs::state(world, access, source, None, None).unwrap() else {
        unreachable!()
    };
    if state.last_item.is_none() && building(world, access, source).items.as_ref().unwrap().total() > 0 {
        let item = first_item(world, access, source);
        let LogisticsState::Router(state) = state_refs::state_mut(world, access, source, None, None).unwrap() else {
            unreachable!()
        };
        state.last_item = item;
    }
    let item = state_refs::with_build_state(world, access, source, None, None, |body, state| {
        let LogisticsState::Router(state) = state.unwrap() else {
            unreachable!()
        };
        if state.last_item.is_some() {
            state.time += 1.0 / config().speed * body.delta(delta);
        }
        state.last_item.clone()
    });
    if let Some(item) = item {
        if let Some(target) = router_target(world, access, frame, source, &item, false) {
            let LogisticsState::Router(state) =
                state_refs::state(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            let view = transfer_refs::TransferView::new(world, access, None, None);
            if state.time >= 1.0
                || !(view.kind(view.capture(&target)) == TransportKind::Router
                    || world
                        .resolve_block(&building(world, access, &target).block)
                        .instant_transfer)
            {
                router_target(world, access, frame, source, &item, true);
                let LogisticsState::Router(state) =
                    state_refs::state(world, access, source, None, None).unwrap()
                else {
                    unreachable!()
                };
                let sent = state.last_item.as_ref().unwrap().clone();
                transfer_refs::handle_item_ref(
                    world, combat, access, frame, &target, source, &sent, None, None,
                )?;
                state_refs::with_build_state(world, access, source, None, None, |body, state| {
                    let LogisticsState::Router(state) = state.unwrap() else {
                        unreachable!()
                    };
                    body.items
                        .as_mut()
                        .unwrap()
                        .remove(state.last_item.as_ref().unwrap(), 1);
                    state.last_item = None;
                });
            }
        }
    }
    Ok(())
}

fn stack_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a super::super::StackConveyorBuild {
    let LogisticsState::StackConveyor(state) =
        state_refs::state(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn stack_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a mut super::super::StackConveyorBuild {
    let LogisticsState::StackConveyor(state) =
        state_refs::state_mut(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}

pub fn stack_conveyor(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::StackConveyor(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    use super::super::stack_conveyor::StackConveyorState;
    use crate::arc::{graphics::Color, math::Mathf};
    let needs_item = state_refs::with_build_state(world, access, source, None, None, |body, state| {
        let LogisticsState::StackConveyor(state) = state.unwrap() else {
            unreachable!()
        };
        let efficiency = if body.enabled {
            body.efficiency + config().base_efficiency
        } else {
            1.0
        };
        if state.cooldown > 0.0 {
            state.cooldown = Mathf::clamp_range(
                state.cooldown - config().speed * efficiency * body.delta(delta),
                0.0,
                config().recharge,
            );
        }
        state.link != -1 && !(state.cooldown > 0.0)
            && state.last_item.as_ref().is_none_or(|item| !body.items.as_ref().unwrap().has(item))
    });
    if needs_item {
        let item = first_item(world, access, source);
        stack_state_mut(world, access, source).last_item = item;
    }
    let state = stack_state(world, access, source);
    if state.link == -1 || state.cooldown > 0.0 || !building(world, access, source).enabled {
        return Ok(());
    }
    if state.state == StackConveyorState::Unload {
        loop {
            let item = stack_state(world, access, source).last_item.clone();
            let moved = if let Some(item) = item.as_ref().filter(|_| !config().output_router) {
                let destination = nearby(
                    world,
                    access,
                    source,
                    building(world, access, source).rotation,
                );
                if let Some(destination) = destination.filter(|other| {
                    building(world, access, other).team == building(world, access, source).team
                        && transfer_refs::accept_item_ref(
                            world, access, frame, other, source, item, None, None,
                        )
                }) {
                    transfer_refs::handle_item_ref(
                        world,
                        combat,
                        access,
                        frame,
                        &destination,
                        source,
                        item,
                        None,
                        None,
                    )?;
                    true
                } else {
                    false
                }
            } else {
                transfer_refs::dump_item_ref(
                    world, combat, access, frame, source, item.as_ref(), None, None,
                )?
            };
            if !moved {
                break;
            }
            // The source reads lastItem again after the virtual handleItem call.
            let item = stack_state(world, access, source).last_item.as_ref().unwrap().clone();
            if !config().output_router {
                block_unit_world::resolve_building_mut(world, access, source, None, None)
                    .items
                    .as_mut()
                    .unwrap()
                    .remove(&item, 1);
            }
            if !building(world, access, source)
                .items
                .as_ref()
                .unwrap()
                .has(&item)
            {
                let body = building(world, access, source);
                let unload_effect = config().unload_effect.clone();
                frame.emit_position_effect(
                    world,
                    &unload_effect,
                    body.x,
                    body.y,
                    0.0,
                    Color::WHITE,
                );
                let state = stack_state_mut(world, access, source);
                state.link = -1;
                state.last_item = None;
                break;
            }
        }
    } else {
        let body = building(world, access, source);
        if stack_state(world, access, source).state != StackConveyorState::Load
            || body.items.as_ref().unwrap().total() >= world.resolve_block(&body.block).item_capacity
        {
            let destination = nearby(world, access, source, body.rotation);
            if let Some(destination) = destination.filter(|other| {
                building(world, access, other).team == building(world, access, source).team
                    && matches!(state_refs::state(world, access, other, None, None), Some(LogisticsState::StackConveyor(state)) if state.link == -1)
            }) {
                let cargo = building(world, access, source).items.as_ref().unwrap().share();
                block_unit_world::resolve_building_mut(world, access, &destination, None, None).items.as_mut().unwrap().add_module(&cargo);
                let last_item = stack_state(world, access, source).last_item.clone();
                let position = building(world, access, source).tile;
                let next = stack_state_mut(world, access, &destination);
                next.last_item = last_item;
                next.link = position;
                stack_state_mut(world, access, source).link = -1;
                block_unit_world::resolve_building_mut(world, access, source, None, None).items.as_mut().unwrap().clear();
                stack_state_mut(world, access, source).cooldown = config().recharge;
                stack_state_mut(world, access, &destination).cooldown = 1.0;
            }
        }
    }
    Ok(())
}

fn bridge_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a super::super::ItemBridgeBuild {
    match state_refs::state(world, access, source, None, None).unwrap() {
        LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state) => state,
        LogisticsState::BufferedItemBridge(state) => &state.bridge,
        _ => unreachable!(),
    }
}
fn bridge_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a mut super::super::ItemBridgeBuild {
    match state_refs::state_mut(world, access, source, None, None).unwrap() {
        LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state) => state,
        LogisticsState::BufferedItemBridge(state) => &mut state.bridge,
        _ => unreachable!(),
    }
}
fn buffered_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a mut super::super::BufferedItemBridgeBuild {
    let LogisticsState::BufferedItemBridge(state) =
        state_refs::state_mut(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}

pub fn item_bridge(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::ItemBridge(config) => config,
            LogisticsBlock::LiquidBridge(config) => &config.bridge,
            LogisticsBlock::BufferedItemBridge(config) => &config.bridge,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });
    let buffered = matches!(&*definition.borrow(), LogisticsBlock::BufferedItemBridge(_));
    let buffered_config = || Ref::map(definition.borrow(), |value| match value {
        LogisticsBlock::BufferedItemBridge(config) => config,
        _ => unreachable!("Buffered bridge keeps its original definition"),
    });

    use crate::arc::math::Mathf;
    let time = world.time;
    if block_unit_world::resolve_building_mut(world, access, source, None, None).timer(
        super::super::ItemBridge::TIMER_CHECK_MOVED,
        30.0,
        time,
    ) {
        let state = bridge_state_mut(world, access, source);
        state.was_moved = state.moved;
        state.moved = false;
    }
    let scaled_delta = building(world, access, source).delta(delta);
    {
        let state = bridge_state_mut(world, access, source);
        state.time_speed = Mathf::approach(
            state.time_speed,
            if state.was_moved { 1.0 } else { 0.0 },
            delta / 60.0,
        );
        state.time += state.time_speed * scaled_delta;
    }
    let position = building(world, access, source).tile;
    let mut index = 0;
    while index < bridge_state(world, access, source).incoming.len() {
        let incoming = bridge_state(world, access, source).incoming[index];
        let valid = {
            let view = transfer_refs::TransferView::new(world, access, detached_unit.as_deref(), None);
            config().link_valid_view(&view, view.capture(source), incoming, false)
                && bridge_state(world, access, &world.current_build_ref(incoming).unwrap()).link
                    == position
        };
        if valid {
            index += 1;
        } else {
            bridge_state_mut(world, access, source)
                .incoming
                .swap_remove(index);
        }
    }
    let link = bridge_state(world, access, source).link;
    let valid = {
        let view = transfer_refs::TransferView::new(world, access, detached_unit.as_deref(), None);
        config().link_valid_view(&view, view.capture(source), link, true)
    };
    bridge_state_mut(world, access, source).had_valid_link = valid;
    if !valid {
        if matches!(
            state_refs::state(world, access, source, None, None),
            Some(LogisticsState::LiquidBridge(_))
        ) {
            let liquid = building(world, access, source).liquids.as_ref().unwrap().current().clone();
            crate::world::blocks::liquid::transfer_refs::dump_liquid_ref(
                world, combat, access, frame, source, &liquid, 1.0, -1, detached_unit, None,
            )?;
        } else if buffered {
            transfer_refs::dump_item_ref(
                world, combat, access, frame, source, None, detached_unit, None,
            )?;
        } else {
            transfer_refs::dump_accumulate_ref(
                world, combat, access, frame, source, None, delta, detached_unit, None,
            )?;
        }
        // Source doDump precedes the warmup reset, including synchronous callbacks.
        bridge_state_mut(world, access, source).warmup = 0.0;
        return Ok(());
    }
    let other = world.current_build_ref(link).unwrap();
    let incoming = &mut bridge_state_mut(world, access, &other).incoming;
    if !incoming.contains(&position) {
        incoming.push(position);
    }
    let efficiency = building(world, access, source).efficiency;
    {
        let state = bridge_state_mut(world, access, source);
        state.warmup = Mathf::approach(state.warmup, efficiency, delta / 30.0);
    }
    if matches!(
        state_refs::state(world, access, source, None, None),
        Some(LogisticsState::LiquidBridge(_))
    ) {
        if bridge_state(world, access, source).warmup >= 0.25 {
            // Java compound assignment reads moved before invoking moveLiquid.
            let moved = bridge_state(world, access, source).moved;
            let liquid = building(world, access, source).liquids.as_ref().unwrap().current().clone();
            let amount = crate::world::blocks::liquid::transfer_refs::move_liquid_ref(
                world, combat, access, frame, source, &other, &liquid, delta, detached_unit, None,
            )?;
            bridge_state_mut(world, access, source).moved = moved | (amount > 0.05);
        }
    } else if buffered {
        if buffered_state_mut(world, access, source).buffer.accepts()
            && building(world, access, source)
                .items
                .as_ref()
                .unwrap()
                .total()
                > 0
        {
            let item = take_item(world, access, source).unwrap();
            buffered_state_mut(world, access, source)
                .buffer
                .accept(item.id(), time);
        }
        let scale = building(world, access, source).time_scale;
        let item = buffered_state_mut(world, access, source)
            .buffer
            .poll(buffered_config().speed / scale, time)
            .filter(|item| *item != -1)
            .map(|item| world.items.current_ref(item));
        if block_unit_world::resolve_building_mut(world, access, source, None, None).timer(
            super::super::BufferedItemBridgeBuild::TIMER_ACCEPT,
            4.0 / scale,
            time,
        ) && let Some(item) = item
            && transfer_refs::accept_item_ref(
                world, access, frame, &other, source, &item, detached_unit.as_deref(), None,
            )
        {
            bridge_state_mut(world, access, source).moved = true;
            transfer_refs::handle_item_ref(
                world, combat, access, frame, &other, source, &item, detached_unit.as_deref_mut(), None,
            )?;
            buffered_state_mut(world, access, source).buffer.remove();
        }
    } else {
        let amount = building(world, access, source).edelta(delta);
        bridge_state_mut(world, access, source).transport_counter += amount;
        while bridge_state(world, access, source).transport_counter >= config().transport_time {
            let item = take_item(world, access, source);
            if let Some(item) = item {
                if transfer_refs::accept_item_ref(
                    world, access, frame, &other, source, &item, detached_unit.as_deref(), None,
                ) {
                    transfer_refs::handle_item_ref(
                        world, combat, access, frame, &other, source, &item, detached_unit.as_deref_mut(), None,
                    )?;
                    bridge_state_mut(world, access, source).moved = true;
                } else {
                    let items =
                        block_unit_world::resolve_building_mut(world, access, source, None, None)
                            .items
                            .as_mut()
                            .unwrap();
                    items.add(&item, 1);
                    items.undo_flow(&item);
                }
            }
            bridge_state_mut(world, access, source).transport_counter -= config().transport_time;
        }
    }
    Ok(())
}

fn duct_bridge_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a super::super::DuctBridgeBuild {
    let LogisticsState::DuctBridge(state) =
        state_refs::state(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn duct_bridge_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a mut super::super::DuctBridgeBuild {
    let LogisticsState::DuctBridge(state) =
        state_refs::state_mut(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}
pub fn duct_bridge(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::DuctBridge(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    let link = super::super::DirectionBridge::find_link_ref(
        world, access, source, config().bridge.range,
    );
    duct_bridge_state_mut(world, access, source)
        .bridge
        .last_link = link.clone();
    let rotation = building(world, access, source).rotation;
    if let Some(other) = link.as_ref() {
        duct_bridge_state_mut(world, access, other).bridge.occupied[(rotation % 4) as usize] =
            Some(source.clone());
        let target = building(world, access, other);
        if building(world, access, source)
            .items
            .as_ref()
            .unwrap()
            .any()
            && target.items.as_ref().unwrap().total() < world.resolve_block(&target.block).item_capacity
        {
            let amount = building(world, access, source).edelta(delta);
            duct_bridge_state_mut(world, access, source).progress += amount;
            while duct_bridge_state(world, access, source).progress > config().speed {
                let item = take_item(world, access, source);
                if let Some(item) = item {
                    let target = building(world, access, other);
                    if target.items.as_ref().unwrap().total()
                        < world.resolve_block(&target.block).item_capacity
                    {
                        transfer_refs::handle_item_ref(
                            world, combat, access, frame, other, source, &item, detached_unit.as_deref_mut(), None,
                        )?;
                    }
                }
                duct_bridge_state_mut(world, access, source).progress -= config().speed;
            }
        }
    } else if building(world, access, source)
        .items
        .as_ref()
        .unwrap()
        .any()
    {
        let item = first_item(world, access, source).unwrap();
        if let Some(other) = nearby(world, access, source, rotation).filter(|other| {
            building(world, access, other).team == building(world, access, source).team
                && transfer_refs::accept_item_ref(
                    world, access, frame, other, source, &item, detached_unit.as_deref(), None,
                )
        }) {
            transfer_refs::handle_item_ref(
                world, combat, access, frame, &other, source, &item, detached_unit.as_deref_mut(), None,
            )?;
            block_unit_world::resolve_building_mut(world, access, source, None, None)
                .items
                .as_mut()
                .unwrap()
                .remove(&item, 1);
        }
    }
    crate::world::blocks::liquid::update_refs::clean_occupied(world, access, source);
    Ok(())
}

fn directional_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a super::super::DirectionalUnloaderBuild {
    let LogisticsState::DirectionalUnloader(state) =
        state_refs::state(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn directional_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a mut super::super::DirectionalUnloaderBuild {
    let LogisticsState::DirectionalUnloader(state) =
        state_refs::state_mut(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}
pub fn directional_unloader(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::DirectionalUnloader(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    use super::super::stack_refs;
    let amount = building(world, access, source).edelta(delta);
    directional_state_mut(world, access, source).unload_timer += amount;
    if directional_state(world, access, source).unload_timer < config().speed {
        return Ok(());
    }
    let body = building(world, access, source);
    let team = body.team;
    // Building.front() and back() use the same anchor stride on both axes.
    let step = world.resolve_block(&body.block).size / 2 + 1;
    let dir = crate::arc::math::geom::Geometry::d4(body.rotation);
    let (dx, dy) = (dir.x * step, dir.y * step);
    let front = world.tile(body.tile_x() + dx, body.tile_y() + dy)
        .and_then(|tile| tile.build.clone());
    let back = world.tile(body.tile_x() - dx, body.tile_y() - dy)
        .and_then(|tile| tile.build.clone());
    if let (Some(front), Some(back)) = (front, back) {
        if building(world, access, &back).items.is_some()
            && building(world, access, &front).team == team
            && building(world, access, &back).team == team
            && stack_refs::can_unload_ref(world, access, frame, &back, None, None)
            && (config().allow_core_unload
                || !matches!(
                    state_refs::state(world, access, &back, None, None),
                    Some(
                        LogisticsState::Core(_)
                            | LogisticsState::Storage {
                                linked_core: Some(_)
                            }
                    )
                ))
        {
            let state = directional_state(world, access, source);
            let (selected, offset) = (state.unload_item.clone(), state.offset);
            let item = if let Some(item) = selected.as_ref() {
                (building(world, access, &back)
                    .items
                    .as_ref()
                    .unwrap()
                    .has(item)
                    && transfer_refs::accept_item_ref(
                        world, access, frame, &front, source, item, None, None,
                    ))
                .then(|| item.clone())
            } else {
                (0..world.item_count)
                    .map(|index| world.items.current_ref(((index + offset as usize) % world.item_count) as crate::ContentId))
                    .find(|item| {
                        building(world, access, &back)
                            .items
                            .as_ref()
                            .unwrap()
                            .has(item)
                            && transfer_refs::accept_item_ref(
                                world, access, frame, &front, source, item, None, None,
                            )
                    })
            };
            if let Some(item) = item {
                transfer_refs::handle_item_ref(
                    world, combat, access, frame, &front, source, &item, None, None,
                )?;
                block_unit_world::resolve_building_mut(world, access, &back, None, None)
                    .items
                    .as_mut()
                    .unwrap()
                    .remove(&item, 1);
                stack_refs::item_taken_ref(world, access, frame, &back, &item, None, None);
                if selected.is_none() {
                    directional_state_mut(world, access, source).offset = item.id() as i32 + 1;
                }
            }
        }
    }
    directional_state_mut(world, access, source).unload_timer %= config().speed;
    Ok(())
}

fn unloader_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a crate::world::blocks::storage::UnloaderBuild {
    let LogisticsState::Unloader(state) =
        state_refs::state(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn unloader_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a mut crate::world::blocks::storage::UnloaderBuild {
    let LogisticsState::Unloader(state) =
        state_refs::state_mut(world, access, source, None, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn can_provide_item(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    other: &BuildingRef,
    item: &ContentRef,
) -> bool {
    super::super::stack_refs::can_unload_ref(world, access, frame, other, None, None)
        && building(world, access, other)
            .items
            .as_ref()
            .is_some_and(|items| items.has(item))
}
fn unloader_item_possible(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    item: &ContentRef,
) -> bool {
    let (mut provider, mut recipient, mut distinct) = (false, false, false);
    let count = unloader_state(world, access, source).possible_blocks.len();
    for i in 0..count {
        let candidate = &unloader_state(world, access, source).possible_blocks[i];
        let other = candidate.building.clone();
        let load = candidate.not_storage
            && transfer_refs::accept_item_ref(
                world, access, frame, &other, source, item, None, None,
            );
        let unload = can_provide_item(world, access, frame, &other, item);
        let candidate = &mut unloader_state_mut(world, access, source).possible_blocks[i];
        candidate.can_load = load;
        candidate.can_unload = unload;
        distinct |= (provider && load) || (recipient && unload);
        provider |= unload;
        recipient |= load;
    }
    distinct
}
fn unloader_load_factor(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    other: &BuildingRef,
    item: &ContentRef,
) -> f32 {
    let max = super::super::stack_refs::maximum_accepted_ref(
        world, access, frame, other, item, None, None,
    );
    match building(world, access, other).items.as_ref() {
        Some(items) if max != 0 => items.get(item) as f32 / max as f32,
        _ => 0.0,
    }
}
pub fn unloader(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::Unloader(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    let amount = building(world, access, source).delta(delta);
    let state = unloader_state_mut(world, access, source);
    state.unload_timer += amount;
    if state.unload_timer < config().speed || state.possible_blocks.len() < 2 {
        return Ok(());
    }
    let selected = state.sort_item.clone();
    let item = if let Some(item) = selected.as_ref() {
        unloader_item_possible(world, access, frame, source, item).then(|| item.clone())
    } else {
        let mut found = None;
        let count = world.item_count;
        for index in 0..count {
            let rotation = unloader_state(world, access, source).rotations;
            let item = world.items.current_ref(((rotation as usize + index + 1) % count) as crate::ContentId);
            if unloader_item_possible(world, access, frame, source, &item) {
                found = Some(item);
                break;
            }
        }
        found
    };
    let Some(item) = item else {
        let state = unloader_state_mut(world, access, source);
        state.unload_timer = crate::arc::math::Mathf::min(state.unload_timer, config().speed);
        return Ok(());
    };
    unloader_state_mut(world, access, source).rotations = item.id() as i32;
    let count = unloader_state(world, access, source).possible_blocks.len();
    for i in 0..count {
        let other = unloader_state(world, access, source).possible_blocks[i]
            .building
            .clone();
        let load_factor = unloader_load_factor(world, access, frame, &other, &item);
        let candidate = &mut unloader_state_mut(world, access, source).possible_blocks[i];
        candidate.load_factor = load_factor;
        candidate.last_used = candidate.last_used.wrapping_add(1) % i32::MAX;
    }
    unloader_state_mut(world, access, source)
        .possible_blocks
        .sort_by(|a, b| {
            (!a.not_storage)
                .cmp(&(!b.not_storage))
                .then_with(|| (a.can_unload && !a.can_load).cmp(&(b.can_unload && !b.can_load)))
                .then_with(|| (a.can_unload || !a.can_load).cmp(&(b.can_unload || !b.can_load)))
                .then_with(|| a.load_factor.total_cmp(&b.load_factor))
                .then_with(|| b.last_used.cmp(&a.last_used))
        });
    let mut any = false;
    while unloader_state(world, access, source).unload_timer >= config().speed {
        let to = (0..count).find(|&i| {
            let candidate = &unloader_state(world, access, source).possible_blocks[i];
            candidate.can_load
                && transfer_refs::accept_item_ref(
                    world,
                    access,
                    frame,
                    &candidate.building,
                    source,
                    &item,
                    None,
                    None,
                )
        });
        unloader_state_mut(world, access, source).dumping_to = to;
        let from = (0..count).rev().find(|&i| {
            let candidate = &unloader_state(world, access, source).possible_blocks[i];
            candidate.can_unload
                && can_provide_item(world, access, frame, &candidate.building, &item)
        });
        unloader_state_mut(world, access, source).dumping_from = from;
        let (Some(from), Some(to)) = (from, to) else {
            break;
        };
        let state = unloader_state(world, access, source);
        let donor = state.possible_blocks[from].building.clone();
        let destination = state.possible_blocks[to].building.clone();
        let from_load = unloader_load_factor(world, access, frame, &donor, &item);
        let to_load = unloader_load_factor(world, access, frame, &destination, &item);
        let state = unloader_state_mut(world, access, source);
        state.possible_blocks[from].load_factor = from_load;
        state.possible_blocks[to].load_factor = to_load;
        if from_load != to_load || !state.possible_blocks[from].can_load {
            transfer_refs::handle_item_ref(
                world,
                combat,
                access,
                frame,
                &destination,
                source,
                &item,
                None,
                None,
            )?;
            super::super::stack_refs::remove_stack_ref(
                world, access, frame, &donor, &item, 1, None, None,
            );
            let state = unloader_state_mut(world, access, source);
            state.possible_blocks[to].last_used = 0;
            state.possible_blocks[from].last_used = 0;
            state.unload_timer -= config().speed;
            any = true;
        } else {
            break;
        }
    }
    if !any {
        let state = unloader_state_mut(world, access, source);
        state.unload_timer = crate::arc::math::Mathf::min(state.unload_timer, config().speed);
    }
    Ok(())
}

fn first_item(world: &World, access: &UnitCombatAccess<'_>, source: &BuildingRef) -> Option<ContentRef> {
    building(world, access, source).items.as_ref().unwrap().first(&world.items)
}

fn take_item(world: &World, access: &UnitCombatAccess<'_>, source: &BuildingRef) -> Option<ContentRef> {
    building(world, access, source).items.as_ref().unwrap().share().take(&world.items)
}

fn building<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    source: &BuildingRef,
) -> &'a Building {
    block_unit_world::resolve_building(world, access, source, None, None)
}
fn nearby(
    world: &World,
    access: &UnitCombatAccess<'_>,
    source: &BuildingRef,
    direction: i32,
) -> Option<BuildingRef> {
    let view = transfer_refs::TransferView::new(world, access, None, None);
    view.nearby(view.capture(source), direction)
        .map(|key| view.reference(key))
}

pub fn duct_junction(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::DuctJunction(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    let increment = building(world, access, source).edelta(delta) / config().speed * 2.0;
    for direction in 0..4 {
        let pending = {
            let LogisticsState::DuctJunction(state) =
                state_refs::state_mut(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            if let Some(item) = state.item_data[direction].clone() {
                state.times[direction] += increment;
                (state.times[direction] >= 1.0 - 1.0 / config().speed).then_some(item)
            } else {
                state.times[direction] = 0.0;
                None
            }
        };
        if let Some(item) = pending {
            if let Some(destination) = nearby(world, access, source, direction as i32) {
                if building(world, access, &destination).team
                    == building(world, access, source).team
                    && transfer_refs::accept_item_ref(
                        world,
                        access,
                        frame,
                        &destination,
                        source,
                        &item,
                        None,
                        None,
                    )
                {
                    transfer_refs::handle_item_ref(
                        world,
                        combat,
                        access,
                        frame,
                        &destination,
                        source,
                        &item,
                        None,
                        None,
                    )?;
                    state_refs::with_build_state(
                        world,
                        access,
                        source,
                        None,
                        None,
                        |body, state| {
                            let LogisticsState::DuctJunction(state) = state.unwrap() else {
                                unreachable!()
                            };
                            state.item_data[direction] = None;
                            body.items.as_mut().unwrap().remove(&item, 1);
                            state.times[direction] %= 1.0 - 1.0 / config().speed;
                        },
                    );
                }
            }
        }
    }
    Ok(())
}

pub fn duct(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
    delta: f32,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::Duct(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    let edelta = building(world, access, source).edelta(delta);
    let (current, has_next, progress) = {
        let LogisticsState::Duct(state) =
            state_refs::state_mut(world, access, source, None, None).unwrap()
        else {
            unreachable!()
        };
        state.progress += edelta / config().speed * 2.0;
        (state.current.clone(), state.next.is_some(), state.progress)
    };
    if let (Some(item), true) = (current, has_next) {
        if progress >= 1.0 - 1.0 / config().speed
            && let Some(destination) = nearby(
                world,
                access,
                source,
                building(world, access, source).rotation,
            )
            && building(world, access, &destination).team == building(world, access, source).team
            && transfer_refs::accept_item_ref(
                world,
                access,
                frame,
                &destination,
                source,
                &item,
                None,
                None,
            )
        {
            transfer_refs::handle_item_ref(
                world,
                combat,
                access,
                frame,
                &destination,
                source,
                &item,
                None,
                None,
            )?;
            state_refs::with_build_state(world, access, source, None, None, |body, state| {
                let LogisticsState::Duct(state) = state.unwrap() else {
                    unreachable!()
                };
                body.items
                    .as_mut()
                    .unwrap()
                    .remove(state.current.as_ref().unwrap(), 1);
                state.current = None;
                state.progress %= 1.0 - 1.0 / config().speed;
            });
        }
    } else {
        let LogisticsState::Duct(state) =
            state_refs::state_mut(world, access, source, None, None).unwrap()
        else {
            unreachable!()
        };
        state.progress = 0.0;
    }
    let LogisticsState::Duct(state) = state_refs::state(world, access, source, None, None).unwrap() else {
        unreachable!()
    };
    if state.current.is_none() && building(world, access, source).items.as_ref().unwrap().total() > 0 {
        let item = first_item(world, access, source);
        let LogisticsState::Duct(state) = state_refs::state_mut(world, access, source, None, None).unwrap() else {
            unreachable!()
        };
        state.current = item;
    }
    Ok(())
}

pub fn junction(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    definition: &Definition<LogisticsBlock>,
) -> io::Result<()> {
    let config = || Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::Junction(config) => config,
            _ => unreachable!("Original logistics definition matches its building subtype"),
        });

    for direction in 0..4 {
        let time = world.time;
        let time_scale = building(world, access, source).time_scale;
        let item = {
            let LogisticsState::Junction(state) =
                state_refs::state_mut(world, access, source, None, None).unwrap()
            else {
                unreachable!()
            };
            if state.buffer.indexes[direction] <= 0 {
                continue;
            }
            if state.buffer.indexes[direction] > config().capacity as i32 {
                state.buffer.indexes[direction] = config().capacity as i32;
            }
            state
                .buffer
                .poll(direction, config().speed / time_scale, time)
        };
        if let Some(item) = item {
            if item == -1 {
                continue;
            }
            let item = world.items.current_ref(item);
            if let Some(target) = nearby(world, access, source, direction as i32) {
                if transfer_refs::accept_item_ref(
                    world, access, frame, &target, source, &item, None, None,
                ) && building(world, access, &target).team
                    == building(world, access, source).team
                {
                    transfer_refs::handle_item_ref(
                        world, combat, access, frame, &target, source, &item, None, None,
                    )?;
                    let LogisticsState::Junction(state) =
                        state_refs::state_mut(world, access, source, None, None).unwrap()
                    else {
                        unreachable!()
                    };
                    state.buffer.remove(direction);
                }
            }
        }
    }
    Ok(())
}
