// Source: core/src/mindustry/logic/LExecutor.java
use super::{LUnitControl, LVar, LogicAccess, LogicExecutionError, LogicObject, VarRef};
use crate::{
    ContentId, EntityId,
    ai::types::{ControllerState, logic_ai::TRANSFER_DELAY},
    core::World,
    entities::{
        UnitCombatAccess, UnitWorld,
        units::{unit_controller::UnitControllerKind, weapon_mount::WeaponTargetRef},
    },
    world::blocks::logic::runtime::LogicRuntime,
};

#[derive(Clone, Debug)]
pub struct LogicItemTransfer {
    pub unit: EntityId,
    pub building: EntityId,
    pub item: crate::ctype::ContentRef,
    pub amount: i32,
    pub to_building: bool,
    pub x: f32,
    pub y: f32,
}

pub fn bind(
    world: &World,
    units: &UnitWorld,
    runtime: &LogicRuntime,
    rules: &crate::game::Rules,
    kind: &LVar,
    binds: &mut Vec<i32>,
    output: &mut LVar,
    access: LogicAccess,
) {
    if !access.privileged && !rules.logic_unit_control {
        return;
    }
    let count = runtime.registry.count(crate::ctype::ContentType::Unit);
    if binds.len() != count {
        *binds = vec![0; count];
    }
    match kind.obj() {
        Some(LogicObject::UnitType(reference))
            if units.resolve_unit_type(reference).logic_controllable =>
        {
            let id = reference.id();
            let sequence = runtime.unit_cache.get(&(access.team, id));
            if let Some(sequence) = sequence.filter(|sequence| !sequence.is_empty()) {
                binds[id as usize] %= sequence.len() as i32;
                let index = binds[id as usize];
                if index < (sequence.len() as i32) {
                    output.setconst(Some(LogicObject::Unit(sequence[index as usize].clone())));
                }
                binds[id as usize] = binds[id as usize].wrapping_add(1);
            } else {
                output.setconst(None);
            }
        }
        Some(LogicObject::Unit(reference))
            if {
                let unit = units.resolve_ref(world, reference, None);
                (unit.team == access.team || access.privileged)
                    && units.resolve_unit_type(unit.type_ref()).logic_controllable
            } =>
        {
            output.setconst(Some(LogicObject::Unit(reference.clone())))
        }
        _ => output.setconst(None),
    }
}
pub fn control(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    runtime: &mut LogicRuntime,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    unit_var: &LVar,
    kind: LUnitControl,
    params: &[VarRef; 5],
    access: LogicAccess,
) -> Result<(), LogicExecutionError> {
    if !access.privileged && !frame.state.rules.borrow().logic_unit_control {
        return Ok(());
    }
    let Some(LogicObject::Unit(reference)) = unit_var.obj() else {
        return Ok(());
    };
    let id = reference.current_id();
    let unit = units.resolve_ref(world, reference, None);
    let is_control = !matches!(kind, LUnitControl::Unbind | LUnitControl::Within);
    let controllable = unit.is_valid()
        && (unit.team == access.team || access.privileged)
        && units.is_logic_controllable_ref(world, reference, None);
    let old_logic = matches!(&unit.controller, UnitControllerKind::Logic(_));
    let has_ai = controllable && (old_logic || is_control);
    if !has_ai && is_control {
        return Ok(());
    }
    if has_ai {
        units.logic_mut_ref(world, reference, access.processor);
        if !old_logic {
            let unit = units.resolve_ref_mut(world, reference, None);
            unit.mine_tile = None;
            unit.clear_building();
        }
        logic_ai(world, units, reference).control_timer =
            crate::ai::types::logic_ai::LOGIC_CONTROL_TIMEOUT;
    }
    let values = params.each_ref().map(|p| p.borrow().clone());
    let [p1, p2, p3, p4, p5] = &values;
    let (x, y, radius) = (p1.numf_world(), p2.numf_world(), p3.numf_world());
    match kind {
        LUnitControl::Unbind => {
            let unit = units.resolve_ref(world, reference, None);
            if matches!(&unit.controller, UnitControllerKind::Logic(_)) {
                units.reset_controller_ref(world, reference, &frame.state.rules.borrow())?;
            }
        }
        LUnitControl::Within => params[3].borrow_mut().setbool(
            units
                .resolve_ref(world, reference, None)
                .within(x, y, radius),
        ),
        LUnitControl::Idle | LUnitControl::AutoPathfind => logic_ai(world, units, reference).control = kind,
        LUnitControl::Move
        | LUnitControl::Stop
        | LUnitControl::Approach
        | LUnitControl::Pathfind => {
            let ai = logic_ai(world, units, reference);
            ai.control = kind;
            ai.move_x = x;
            ai.move_y = y;
            if kind == LUnitControl::Approach {
                ai.move_radius = radius;
            }
            if kind == LUnitControl::Stop {
                let unit = units.units.get_mut(&id).unwrap();
                unit.mine_tile = None;
                unit.clear_building();
            }
        }
        LUnitControl::Target => {
            let ai = logic_ai(world, units, reference);
            ai.position_target.set(x, y);
            ai.aim_control = kind;
            ai.main_target = None;
            ai.shoot = p3.bool();
        }
        LUnitControl::Targetp => {
            let ai = logic_ai(world, units, reference);
            ai.aim_control = kind;
            ai.main_target = match p1.obj() {
                Some(LogicObject::Unit(reference)) => {
                    Some(WeaponTargetRef::Unit(reference.clone()))
                }
                Some(LogicObject::Building(reference)) => {
                    Some(WeaponTargetRef::Building(reference.clone()))
                },
                _ => None,
            };
            ai.shoot = p2.bool();
        }
        LUnitControl::Boost => logic_ai(world, units, reference).boost = p1.bool(),
        LUnitControl::Flag => units.units.get_mut(&id).unwrap().flag = p1.num(),
        LUnitControl::Mine => {
            let unit = &units.units[&id];
            let definition = units.resolve_unit_type(unit.type_ref());
            if unit.can_mine_any(definition, &frame.state.rules.borrow()) {
                let tile = world.tile_world(x, y);
                let mine = if unit.valid_mine(tile, true, definition, world) {
                    tile.map(|tile| tile.pos())
                } else {
                    None
                };
                units.units.get_mut(&id).unwrap().mine_tile = mine;
            }
        }
        LUnitControl::PayDrop => {
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            if super::payload_control::is_payload_unit(units, id)
                && !units.units[&id].payloads.is_empty()
            {
                std::mem::swap(&mut world.processors, runtime);
                let result = super::payload_control::drop(world, units, combat, frame, id);
                std::mem::swap(&mut world.processors, runtime);
                result?;
                runtime.unit_timeouts.insert(id, world.time);
            }
        }
        LUnitControl::PayTake => {
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            if super::payload_control::is_payload_unit(units, id) {
                std::mem::swap(&mut world.processors, runtime);
                let result = if p1.bool() {
                    super::payload_control::take_unit(world, units, combat, frame, id)
                } else {
                    super::payload_control::take_building(world, units, combat, frame, id)
                };
                std::mem::swap(&mut world.processors, runtime);
                result?;
                runtime.unit_timeouts.insert(id, world.time);
            }
        }
        LUnitControl::PayEnter => {
            std::mem::swap(&mut world.processors, runtime);
            let result = super::payload_control::enter(world, units, combat, frame, id);
            std::mem::swap(&mut world.processors, runtime);
            if let Some(task) = result? {
                world
                    .app_tasks
                    .post(crate::entities::application_tasks::ApplicationTask::PayloadUnitId(task));
            }
        }
        LUnitControl::Build => {
            let plan = logic_ai(world, units, reference).plan.clone();
            let Some(LogicObject::Block(block_reference)) = p3.obj()
            else {
                return Ok(());
            };
            let block = world.resolve_block(block_reference);
            let unit = &units.units[&id];
            let definition = units.resolve_unit_type(unit.type_ref());
            if !(frame.state.rules.borrow().logic_unit_build || access.privileged)
                || !unit.can_build(&definition)
                || !block.can_be_built()
            {
                return Ok(());
            }
            let campaign = frame.state.rules.borrow().sector.is_some();
            if !block.unlocked_now_rules(
                campaign,
                frame.services.net.client(),
                &frame.state.rules.borrow().researched,
            ) && !crate::game::Team::all()[unit.team as usize]
                .is_ai(&frame.state.rules.borrow(), campaign)
            {
                return Ok(());
            }
            let (tx, ty, rotation) = (
                World::to_tile(x - block.offset / 8.0),
                World::to_tile(y - block.offset / 8.0),
                p4.numi().rem_euclid(4),
            );
            let empty = unit.plans.is_empty();
            {
                let mut plan = plan.borrow_mut();
                if plan.x != tx
                    || plan.y != ty
                    || plan.block.as_ref() != Some(block_reference)
                    || empty
                {
                    plan.progress = 0.0;
                    plan.initialized = false;
                    plan.stuck = false;
                }
                plan.set(tx, ty, rotation, block);
                plan.config = match p5.obj() {
                    Some(LogicObject::Block(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Block(
                            reference.clone(),
                        )))
                    }
                    Some(LogicObject::TeamEntry(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::TeamEntry(reference.clone())))
                    }
                    Some(LogicObject::Weather(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Weather(reference.clone())))
                    }
                    Some(LogicObject::Item(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Item(reference.clone())))
                    }
                    Some(LogicObject::Liquid(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Liquid(reference.clone())))
                    }
                    Some(LogicObject::Status(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Status(reference.clone())))
                    }
                    Some(LogicObject::UnitType(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::UnitType(reference.clone())))
                    }
                    Some(LogicObject::Content { kind, id }) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Content(
                            crate::ctype::ContentType::ALL[*kind as usize],
                            *id,
                        )))
                    }
                    Some(LogicObject::Building(reference)) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Building(
                            reference.clone(),
                        )))
                    }
                    _ => None,
                };
            }
            units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
                unit.clear_building();
                if world.tile(tx, ty).is_some_and(|tile| {
                    !(&tile.block == block_reference
                        && tile.build_id().and_then(|id| world.buildings.get(&id))
                            .is_some_and(|b| b.rotation == rotation))
                }) {
                    unit.update_building = true;
                    let definition = units.resolve_unit_type(unit.type_ref());
                    unit.add_build(plan, true, definition, world);
                }
            });
        }
        LUnitControl::Deconstruct => {
            let unit = &units.units[&id];
            let definition = units.resolve_unit_type(unit.type_ref());
            if !(frame.state.rules.borrow().logic_unit_deconstruct || access.privileged)
                || !unit.can_build(&definition)
            {
                return Ok(());
            }
            let (tx, ty, empty, team) = (
                World::to_tile(x),
                World::to_tile(y),
                unit.plans.is_empty(),
                unit.team,
            );
            let ai = logic_ai(world, units, reference);
            {
                let mut plan = ai.plan.borrow_mut();
                if plan.x != tx || plan.y != ty || !plan.breaking || empty {
                    plan.progress = 0.0;
                    plan.initialized = false;
                    plan.stuck = false;
                }
                plan.x = tx;
                plan.y = ty;
                plan.breaking = true;
            }
            let plan = ai.plan.clone();
            units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
                unit.clear_building();
                if crate::world::build::Build::valid_break_with_rules(
                    world, &frame.state.rules.borrow(), team, tx, ty,
                ) {
                    unit.update_building = true;
                    let definition = units.resolve_unit_type(unit.type_ref());
                    unit.add_build(plan, true, definition, world);
                }
            });
        }
        LUnitControl::GetBlock => {
            let unit = &units.units[&id];
            let def = units.resolve_unit_type(unit.type_ref());
            let tile = if unit.within(x, y, def.max_range.max(def.build_range)) {
                world.tile_world(x, y)
            } else {
                None
            };
            if let Some(tile) = tile {
                params[2]
                    .borrow_mut()
                    .setobj(Some(LogicObject::Block(tile.block.clone())));
                params[3]
                    .borrow_mut()
                    .setobj(tile.build.clone().map(LogicObject::Building));
                params[4].borrow_mut().setobj(Some(LogicObject::Block(
                    if tile.overlay == world.block_ref(crate::content::Blocks::AIR) {
                        tile.floor.clone()
                    } else {
                        tile.overlay.clone()
                    },
                )));
            } else {
                for output in &params[2..5] {
                    output.borrow_mut().setobj(None);
                }
            }
        }
        LUnitControl::ItemDrop => {
            if matches!(p1.obj(), Some(LogicObject::Block(block)) if block == &world.block_ref(crate::content::Blocks::AIR)) {
                if !frame.services.net.client() {
                    units.units.get_mut(&id).unwrap().clear_item();
                }
                return Ok(());
            }
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            let unit = &units.units[&id];
            let Some(target_ref) = p1.building() else {
                return Ok(());
            };
            let target = world.resolve_building_ref(units, &target_ref, None);
            let dropped = unit.stack.borrow().amount.min(p2.numi());
            let block = world.resolve_block(&target.block);
            if target.team == unit.team
                && world.building_is_valid(target)
                && (block.always_allow_deposit || !frame.state.rules.borrow().only_deposit_core)
                && dropped > 0
                && unit.within(target.x, target.y, 45.0 + block.size as f32 * 4.0)
            {
                let (target_id, item, team, x, y, has_items) = (
                    target.id,
                    unit.stack.borrow().item.as_ref().unwrap().clone(),
                    unit.team,
                    unit.x,
                    unit.y,
                    target.items.is_some(),
                );
                let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                    world,
                    &UnitCombatAccess::new(units),
                    frame,
                    &target_ref,
                    &item,
                    dropped,
                    Some(team),
                    None,
                    None,
                );
                if accepted > 0 {
                    if !has_items {
                        return Ok(());
                    }
                    let unit = units.units.get_mut(&id).unwrap();
                    let mut stack = unit.stack.borrow_mut();
                    stack.amount = (stack.amount - accepted).max(0);
                    drop(stack);
                    crate::world::blocks::distribution::stack_refs::handle_stack_ref(
                        world,
                        combat,
                        &mut UnitCombatAccess::new(units),
                        frame,
                        &target_ref,
                        &item,
                        accepted,
                        Some(team),
                        None,
                        None,
                    )?;
                    runtime.unit_timeouts.insert(id, world.time);
                    runtime.item_transfers.push(LogicItemTransfer {
                        unit: id,
                        building: target_id,
                        item,
                        amount: accepted,
                        to_building: true,
                        x,
                        y,
                    });
                }
            }
        }
        LUnitControl::ItemTake => {
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            let unit = &units.units[&id];
            let Some(target_ref) = p1.building() else {
                return Ok(());
            };
            let target = world.resolve_building_ref(units, &target_ref, None);
            let Some(LogicObject::Item(item_reference)) = p2.obj() else {
                return Ok(());
            };
            let item = item_reference.clone();
            let Some(items) = &target.items else {
                return Ok(());
            };
            let def = units.resolve_unit_type(unit.type_ref());
            if target.team == unit.team
                && world.building_is_valid(target)
                && unit.within(
                    target.x,
                    target.y,
                    45.0 + world.resolve_block(&target.block).size as f32 * 4.0,
                )
            {
                let taken = items
                    .get(&item)
                    .min(p3.numi().min(unit.max_accepted(&item, def)));
                if taken > 0 {
                    let (target_id, x, y) = (target.id, target.x, target.y);
                    let removed = crate::world::blocks::distribution::stack_refs::remove_stack_ref(
                        world,
                        &mut UnitCombatAccess::new(units),
                        frame,
                        &target_ref,
                        &item,
                        taken,
                        None,
                        None,
                    );
                    if removed != 0 {
                        units.with_unit_ref_mut_access(world, reference, |unit, _, units| {
                            let definition = units.resolve_unit_type(unit.type_ref());
                            unit.add_item(item.clone(), removed, definition);
                        });
                        runtime.item_transfers.push(LogicItemTransfer {
                            unit: id,
                            building: target_id,
                            item,
                            amount: removed,
                            to_building: false,
                            x,
                            y,
                        });
                    }
                    runtime.unit_timeouts.insert(id, world.time);
                }
            }
        }
    }
    Ok(())
}
fn timeout_done(runtime: &LogicRuntime, id: EntityId, time: f32) -> bool {
    time >= runtime.unit_timeouts.get(&id).copied().unwrap_or(0.0) + TRANSFER_DELAY
}
fn logic_ai<'a>(
    world: &'a mut World,
    units: &'a mut UnitWorld,
    reference: &crate::entities::unit_ref::UnitRef,
) -> &'a mut crate::ai::types::LogicAI {
    let ControllerState::Logic(ai) = units.controller_ref_mut(world, reference, None).unwrap() else {
        unreachable!()
    };
    ai
}
