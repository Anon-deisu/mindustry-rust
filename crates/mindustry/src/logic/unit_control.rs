// Source: core/src/mindustry/logic/LExecutor.java
// Source: core/src/mindustry/entities/comp/BlockUnitComp.java, isValid
use super::{LUnitControl, LVar, LogicAccess, LogicExecutionError, LogicObject, VarRef};
use crate::{
    EntityId,
    ai::types::{ControllerState, logic_ai::TRANSFER_DELAY},
    core::World,
    entities::{
        Unit, UnitCombatAccess, UnitRef, UnitWorld,
        units::{unit_controller::UnitControllerKind, weapon_mount::WeaponTargetRef},
    },
    input::remote_payload::is_payload_unit,
    net::item_transfer_calls,
    world::blocks::{distribution::stack_refs, logic::runtime::LogicRuntime},
};

pub fn bind(
    world: &World,
    units: &UnitWorld,
    runtime: &LogicRuntime,
    state: &mut crate::game::GameState,
    kind: &LVar,
    binds: &mut Vec<i32>,
    output: &mut LVar,
    access: LogicAccess,
) {
    if !access.privileged && !state.rules.borrow().logic_unit_control {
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
            let sequence = state.teams.get_mut(access.team).unit_cache(id);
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
pub(super) fn unit_valid(world: &World, units: &UnitWorld, unit: &Unit) -> bool {
    if unit.entity_kind == crate::type_::UnitEntityKind::Block {
        units.unit_block_building(&unit.reference).is_some_and(|building| {
            world.building_is_valid(world.resolve_building_ref(units, &building, None))
        })
    } else {
        unit.is_valid()
    }
}

pub(super) fn check_logic_ai<'a>(
    world: &'a mut World,
    units: &'a mut UnitWorld,
    reference: &UnitRef,
    access: &LogicAccess,
    control: bool,
) -> Option<&'a mut crate::ai::types::LogicAI> {
    let unit = units.resolve_ref(world, reference, None);
    if !unit_valid(world, units, unit)
        || !(unit.team == access.team || access.privileged)
        || !units.is_logic_controllable_ref(world, reference, None)
    {
        return None;
    }
    if matches!(&unit.controller, UnitControllerKind::Logic(_)) {
        return Some(units.logic_mut_ref(world, reference, access.processor.clone()));
    }
    if !control {
        return None;
    }
    units.logic_mut_ref(world, reference, access.processor.clone());
    let unit = units.resolve_ref_mut(world, reference, None);
    unit.mine_tile = None;
    unit.clear_building();
    Some(logic_ai(world, units, reference))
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
    let is_control = !matches!(kind, LUnitControl::Unbind | LUnitControl::Within);
    if let Some(ai) = check_logic_ai(world, units, reference, &access, is_control) {
        ai.control_timer = crate::ai::types::logic_ai::LOGIC_CONTROL_TIMEOUT;
    } else if is_control {
        return Ok(());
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
                let unit = units.resolve_ref_mut(world, reference, None);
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
                }
                Some(LogicObject::Bullet(reference)) => {
                    Some(WeaponTargetRef::Bullet(reference.clone()))
                }
                _ => None,
            };
            ai.shoot = p2.bool();
        }
        LUnitControl::Boost => logic_ai(world, units, reference).boost = p1.bool(),
        LUnitControl::Flag => units.resolve_ref_mut(world, reference, None).flag = p1.num(),
        LUnitControl::Mine => {
            let unit = units.resolve_ref(world, reference, None);
            let definition = units.resolve_unit_type(unit.type_ref());
            if unit.can_mine_any(definition, &frame.state.rules.borrow()) {
                let tile = world.tile_world(x, y);
                let mine = if unit.valid_mine(tile, true, definition, world) {
                    tile.map(|tile| tile.pos())
                } else {
                    None
                };
                units.resolve_ref_mut(world, reference, None).mine_tile = mine;
            }
        }
        LUnitControl::PayDrop => {
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            let unit = units.resolve_ref(world, reference, None);
            if is_payload_unit(unit) && unit.has_payload() {
                std::mem::swap(&mut world.processors, runtime);
                let result = super::payload_control::drop(world, units, combat, frame, reference);
                std::mem::swap(&mut world.processors, runtime);
                result?;
                runtime.unit_timeouts.insert(reference.current_id(), world.time);
            }
        }
        LUnitControl::PayTake => {
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            if is_payload_unit(units.resolve_ref(world, reference, None)) {
                std::mem::swap(&mut world.processors, runtime);
                let result = if p1.bool() {
                    super::payload_control::take_unit(world, units, combat, frame, reference)
                } else {
                    super::payload_control::take_building(world, units, combat, frame, reference)
                };
                std::mem::swap(&mut world.processors, runtime);
                result?;
                runtime.unit_timeouts.insert(reference.current_id(), world.time);
            }
        }
        LUnitControl::PayEnter => {
            std::mem::swap(&mut world.processors, runtime);
            let result = super::payload_control::enter(world, units, combat, frame, reference);
            std::mem::swap(&mut world.processors, runtime);
            result?;
        }
        LUnitControl::Build => {
            let plan = logic_ai(world, units, reference).plan.clone();
            let Some(LogicObject::Block(block_reference)) = p3.obj()
            else {
                return Ok(());
            };
            let block = world.resolve_block(block_reference);
            let unit = units.resolve_ref(world, reference, None);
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
                        && tile.build.as_ref().is_some_and(|build| {
                            world.resolve_building_ref(units, build, None).rotation == rotation
                        }))
                }) {
                    unit.update_building = true;
                    let definition = units.resolve_unit_type(unit.type_ref());
                    unit.add_build(plan, true, definition, world);
                }
            });
        }
        LUnitControl::Deconstruct => {
            let unit = units.resolve_ref(world, reference, None);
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
            let unit = units.resolve_ref(world, reference, None);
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
                    units.resolve_ref_mut(world, reference, None).clear_item();
                }
                return Ok(());
            }
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            let unit = units.resolve_ref(world, reference, None);
            let Some(target_ref) = p1.building() else {
                return Ok(());
            };
            let target = world.resolve_building_ref(units, &target_ref, None);
            let dropped = unit.stack.borrow().amount.min(p2.numi());
            let block = world.resolve_block(&target.block);
            if target.team == unit.team
                && world.building_is_valid(target)
                && stack_refs::allow_deposit(world, target, &frame.state.rules.borrow())
                && dropped > 0
                && unit.within(target.x, target.y, 45.0 + block.size as f32 * 4.0)
            {
                let (item, team, x, y) = (
                    unit.stack.borrow().item.as_ref().unwrap().clone(),
                    unit.team,
                    unit.x,
                    unit.y,
                );
                let accepted = stack_refs::accept_stack_ref(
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
                    // Turret resupply triggers may invoke listeners synchronously.
                    std::mem::swap(&mut world.processors, runtime);
                    let result = item_transfer_calls::transfer_item_to_ref(
                        world, units, combat, frame, reference, item, accepted, x, y, &target_ref, None,
                    );
                    std::mem::swap(&mut world.processors, runtime);
                    result?;
                    runtime.unit_timeouts.insert(reference.current_id(), world.time);
                }
            }
        }
        LUnitControl::ItemTake => {
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            let unit = units.resolve_ref(world, reference, None);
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
                    item_transfer_calls::take_items_ref(
                        world, units, frame, &target_ref, item, taken, reference, None,
                    )?;
                    runtime.unit_timeouts.insert(reference.current_id(), world.time);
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
