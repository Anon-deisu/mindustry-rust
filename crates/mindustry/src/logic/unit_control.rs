// Source: core/src/mindustry/logic/LExecutor.java
use super::{LUnitControl, LVar, LogicAccess, LogicExecutionError, LogicObject, VarRef};
use crate::{
    ContentId, EntityId,
    ai::types::{ControllerState, logic_ai::TRANSFER_DELAY},
    core::World,
    entities::{
        UnitWorld,
        units::{
            unit_controller::{UnitControllerKind, assign_kind},
            weapon_mount::WeaponTargetId,
        },
    },
    world::blocks::logic::runtime::LogicRuntime,
};

#[derive(Clone, Debug)]
pub struct LogicItemTransfer {
    pub unit: EntityId,
    pub building: EntityId,
    pub item: ContentId,
    pub amount: i32,
    pub to_building: bool,
    pub x: f32,
    pub y: f32,
}

pub fn bind(
    units: &UnitWorld,
    runtime: &LogicRuntime,
    kind: &LVar,
    binds: &mut Vec<i32>,
    output: &mut LVar,
    access: LogicAccess,
) {
    if !access.privileged && !runtime.rules.logic_unit_control {
        return;
    }
    let count = runtime.registry.count(crate::ctype::ContentType::Unit);
    if binds.len() != count {
        *binds = vec![0; count];
    }
    match kind.obj() {
        Some(LogicObject::Content { kind: 6, id })
            if units
                .unit_types
                .get(id)
                .is_some_and(|def| def.logic_controllable) =>
        {
            let sequence = runtime.unit_cache.get(&(access.team, *id));
            if let Some(sequence) = sequence.filter(|sequence| !sequence.is_empty()) {
                binds[*id as usize] %= sequence.len() as i32;
                let index = binds[*id as usize];
                if index < (sequence.len() as i32) {
                    output.setconst(Some(LogicObject::Unit(sequence[index as usize])));
                }
                binds[*id as usize] = binds[*id as usize].wrapping_add(1);
            } else {
                output.setconst(None);
            }
        }
        Some(LogicObject::Unit(id))
            if units.units.get(id).is_some_and(|unit| {
                (unit.team == access.team || access.privileged)
                    && units.unit_type(unit.type_id).logic_controllable
            }) =>
        {
            output.setconst(Some(LogicObject::Unit(*id)))
        }
        _ => output.setconst(None),
    }
}
pub fn control(
    world: &mut World,
    units: &mut UnitWorld,
    runtime: &mut LogicRuntime,
    environment: &crate::world::build::BuildEnvironment<'_>,
    unit_var: &LVar,
    kind: LUnitControl,
    params: &[VarRef; 5],
    access: LogicAccess,
) -> Result<(), LogicExecutionError> {
    if !access.privileged && !runtime.rules.logic_unit_control {
        return Ok(());
    }
    let Some(LogicObject::Unit(id)) = unit_var.obj() else {
        return Ok(());
    };
    let id = *id;
    let Some(unit) = units.units.get(&id) else {
        return Ok(());
    };
    let is_control = !matches!(kind, LUnitControl::Unbind | LUnitControl::Within);
    let controllable = unit.is_valid()
        && (unit.team == access.team || access.privileged)
        && units.ai.is_logic_controllable(id, unit.controller);
    let old_logic = matches!(unit.controller, UnitControllerKind::Logic(_));
    let has_ai = controllable && (old_logic || is_control);
    if !has_ai && is_control {
        return Ok(());
    }
    if has_ai {
        let unit = units.units.get_mut(&id).unwrap();
        if !old_logic {
            unit.mine_tile = None;
            unit.clear_building();
        }
        units
            .ai
            .logic_mut_optional(unit, access.processor, world.time, &mut world.rng);
    }
    let values = params.each_ref().map(|p| p.borrow().clone());
    let [p1, p2, p3, p4, p5] = &values;
    let (x, y, radius) = (p1.numf_world(), p2.numf_world(), p3.numf_world());
    match kind {
        LUnitControl::Unbind => {
            let unit = units.units.get_mut(&id).unwrap();
            if matches!(unit.controller, UnitControllerKind::Logic(_)) {
                unit.controller =
                    assign_kind(&units.unit_types[&unit.type_id], unit.team, &units.rules);
                units.ai.controllers.remove(&id);
            }
        }
        LUnitControl::Within => params[3]
            .borrow_mut()
            .setbool(units.units[&id].within(x, y, radius)),
        LUnitControl::Idle | LUnitControl::AutoPathfind => logic_ai(units, id).control = kind,
        LUnitControl::Move
        | LUnitControl::Stop
        | LUnitControl::Approach
        | LUnitControl::Pathfind => {
            let ai = logic_ai(units, id);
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
            let ai = logic_ai(units, id);
            ai.position_target.set(x, y);
            ai.aim_control = kind;
            ai.main_target = None;
            ai.shoot = p3.bool();
        }
        LUnitControl::Targetp => {
            let ai = logic_ai(units, id);
            ai.aim_control = kind;
            ai.main_target = match p1.obj() {
                Some(LogicObject::Unit(id)) => Some(WeaponTargetId::Unit(*id)),
                Some(LogicObject::Building(id)) => Some(WeaponTargetId::Building(*id)),
                _ => None,
            };
            ai.shoot = p2.bool();
        }
        LUnitControl::Boost => logic_ai(units, id).boost = p1.bool(),
        LUnitControl::Flag => units.units.get_mut(&id).unwrap().flag = p1.num(),
        LUnitControl::Mine => {
            let unit = &units.units[&id];
            let definition = units.unit_type(unit.type_id);
            if unit.can_mine_any(definition, &runtime.rules) {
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
                let result = super::payload_control::drop(world, units, environment, id);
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
                    super::payload_control::take_unit(world, units, id);
                    Ok(())
                } else {
                    super::payload_control::take_building(world, units, id)
                };
                std::mem::swap(&mut world.processors, runtime);
                result?;
                runtime.unit_timeouts.insert(id, world.time);
            }
        }
        LUnitControl::PayEnter => {
            std::mem::swap(&mut world.processors, runtime);
            let result = super::payload_control::enter(world, units, id);
            std::mem::swap(&mut world.processors, runtime);
            if let Some(task) = result? {
                world
                    .app_tasks
                    .post(crate::entities::application_tasks::ApplicationTask::PayloadUnitId(task));
            }
        }
        LUnitControl::Build => {
            let Some(LogicObject::Content {
                kind: 1,
                id: block_id,
            }) = p3.obj()
            else {
                return Ok(());
            };
            let block = world.block(*block_id);
            let unit = &units.units[&id];
            let definition = units.unit_types[&unit.type_id].clone();
            if !(runtime.rules.logic_unit_build || access.privileged)
                || !unit.can_build(&definition)
                || !block.can_be_built()
            {
                return Ok(());
            }
            let campaign = runtime.rules.sector.is_some();
            if !block.unlocked_now_rules(campaign, runtime.net_client, &runtime.rules.researched)
                && !crate::game::Team::all()[unit.team as usize].is_ai(&runtime.rules, campaign)
            {
                return Ok(());
            }
            let (tx, ty, rotation) = (
                World::to_tile(x - block.offset / 8.0),
                World::to_tile(y - block.offset / 8.0),
                p4.numi().rem_euclid(4),
            );
            let empty = unit.plans.is_empty();
            let ai = logic_ai(units, id);
            {
                let mut plan = ai.plan.borrow_mut();
                if plan.x != tx || plan.y != ty || plan.block != Some(block.id) || empty {
                    plan.progress = 0.0;
                    plan.initialized = false;
                    plan.stuck = false;
                }
                plan.set(tx, ty, rotation, block);
                plan.config = match p5.obj() {
                    Some(LogicObject::Content { kind, id }) => {
                        Some(std::rc::Rc::new(crate::io::type_io::Object::Content(
                            crate::ctype::ContentType::ALL[*kind as usize],
                            *id,
                        )))
                    }
                    Some(LogicObject::Building(id)) => world
                        .buildings
                        .get(id)
                        .map(|b| std::rc::Rc::new(crate::io::type_io::Object::Building(b.tile))),
                    _ => None,
                };
            }
            let plan = ai.plan.clone();
            let unit = units.units.get_mut(&id).unwrap();
            unit.clear_building();
            if world.tile(tx, ty).is_some_and(|tile| {
                !(tile.block == block.id
                    && tile
                        .build
                        .and_then(|id| world.buildings.get(&id))
                        .is_some_and(|b| b.rotation == rotation))
            }) {
                unit.update_building = true;
                unit.add_build(plan, true, &definition, world);
            }
        }
        LUnitControl::Deconstruct => {
            let unit = &units.units[&id];
            let definition = units.unit_types[&unit.type_id].clone();
            if !(runtime.rules.logic_unit_deconstruct || access.privileged)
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
            let ai = logic_ai(units, id);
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
            let unit = units.units.get_mut(&id).unwrap();
            unit.clear_building();
            if crate::world::build::Build::valid_break_with_rules(
                world,
                &runtime.rules,
                team,
                tx,
                ty,
            ) {
                unit.update_building = true;
                unit.add_build(plan, true, &definition, world);
            }
        }
        LUnitControl::GetBlock => {
            let unit = &units.units[&id];
            let def = units.unit_type(unit.type_id);
            let tile = if unit.within(x, y, def.max_range.max(def.build_range)) {
                world.tile_world(x, y)
            } else {
                None
            };
            if let Some(tile) = tile {
                params[2].borrow_mut().setobj(Some(LogicObject::Content {
                    kind: 1,
                    id: tile.block,
                }));
                params[3]
                    .borrow_mut()
                    .setobj(tile.build.map(LogicObject::Building));
                params[4].borrow_mut().setobj(Some(LogicObject::Content {
                    kind: 1,
                    id: if tile.overlay == 0 {
                        tile.floor
                    } else {
                        tile.overlay
                    },
                }));
            } else {
                for output in &params[2..5] {
                    output.borrow_mut().setobj(None);
                }
            }
        }
        LUnitControl::ItemDrop => {
            if matches!(p1.obj(), Some(LogicObject::Content { kind: 1, id: 0 })) {
                if !runtime.net_client {
                    units.units.get_mut(&id).unwrap().clear_item();
                }
                return Ok(());
            }
            if !timeout_done(runtime, id, world.time) {
                return Ok(());
            }
            let unit = &units.units[&id];
            let Some(target) = p1.building().and_then(|id| world.buildings.get(&id)) else {
                return Ok(());
            };
            let dropped = unit.stack.amount.min(p2.numi());
            let block = world.block(target.block);
            if target.team == unit.team
                && !target.dead
                && (block.always_allow_deposit || !runtime.rules.only_deposit_core)
                && dropped > 0
                && unit.within(target.x, target.y, 45.0 + block.size as f32 * 4.0)
            {
                let accepted =
                    world.accept_stack(target.tile, unit.stack.item, dropped, Some(unit.team));
                if accepted > 0 {
                    let (position, target_id, item, team, x, y) = (
                        target.tile,
                        target.id,
                        unit.stack.item,
                        unit.team,
                        unit.x,
                        unit.y,
                    );
                    if target.items.is_none() {
                        return Ok(());
                    }
                    let unit = units.units.get_mut(&id).unwrap();
                    unit.stack.amount = (unit.stack.amount - accepted).max(0);
                    world.handle_stack(position, item, accepted, Some(team));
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
            let Some(target) = p1.building().and_then(|id| world.buildings.get(&id)) else {
                return Ok(());
            };
            let Some(LogicObject::Content { kind: 0, id: item }) = p2.obj() else {
                return Ok(());
            };
            let item = *item;
            let Some(items) = &target.items else {
                return Ok(());
            };
            let def = units.unit_type(unit.type_id);
            if target.team == unit.team
                && !target.dead
                && unit.within(
                    target.x,
                    target.y,
                    45.0 + world.block(target.block).size as f32 * 4.0,
                )
            {
                let taken = items
                    .get(item)
                    .min(p3.numi().min(unit.max_accepted(item, def)));
                if taken > 0 {
                    let (position, target_id, x, y, type_id) =
                        (target.tile, target.id, target.x, target.y, unit.type_id);
                    let removed = world.remove_stack(position, item, taken);
                    if removed != 0 {
                        units.units.get_mut(&id).unwrap().add_item(
                            item,
                            removed,
                            &units.unit_types[&type_id],
                        );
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
fn logic_ai(units: &mut UnitWorld, id: EntityId) -> &mut crate::ai::types::LogicAI {
    let ControllerState::Logic(ai) = units.ai.controllers.get_mut(&id).unwrap() else {
        unreachable!()
    };
    ai
}
