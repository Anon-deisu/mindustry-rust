// Source: core/src/mindustry/entities/comp/UnitComp.java
//! Live-unit numeric, item, payload, and status sensors. Player/controller and
//! build/mining sensors require their corresponding live component integration.
use super::{GlobalVars, LAccess, LVar, LogicObject};
use crate::{
    core::World, entities::unit_world::UnitWorld, game::Team, world::blocks::payloads::Payload,
};
pub fn sense(
    units: &UnitWorld,
    reference: &crate::entities::unit_ref::UnitRef,
    property: &LogicObject,
    output: &mut LVar,
    world: &World,
    rules: &crate::game::Rules,
    _globals: &GlobalVars,
) {
    let unit = units.resolve_ref(world, reference, None);
    if let LogicObject::Block(reference) = property {
        output.setnum(
            unit.payloads
                .iter()
                .filter(|payload| {
                    let body = payload.borrow();
                    let Payload::Build(build) = &*body else { return false };
                    let build = build.build.clone();
                    drop(body);
                    &world.resolve_building_ref(units, &build, None).block == reference
                })
                .count() as f64,
        );
        return;
    }
    if let LogicObject::UnitType(reference) = property {
        output.setnum(unit.payloads.iter().filter(|payload| {
            let body = payload.borrow();
            let Payload::Unit(unit) = &*body else { return false };
            let unit = unit.unit.clone();
            drop(body);
            units.resolve_ref(world, &unit, None).type_ref.as_ref() == Some(reference)
        }).count() as f64);
        return;
    }
    if let LogicObject::Item(item) = property {
        let stack = unit.stack.borrow();
        output.setnum(if stack.item.as_ref() == Some(item) { stack.amount as f64 } else { f64::NAN });
        return;
    }
    if let LogicObject::Status(effect) = property {
        output.setnum((unit.get_duration(effect) / 60.0) as f64);
        return;
    }
    if let LogicObject::Content { .. } = property {
        output.setnum(f64::NAN);
        return;
    }
    let LogicObject::Access(access) = property else {
        output.setobj(None);
        return;
    };
    match access {
        LAccess::Type => {
            output.setobj(unit.type_ref.clone().map(LogicObject::UnitType));
            return;
        }
        LAccess::FirstItem => {
            let stack = unit.stack.borrow();
            output.setobj(if stack.amount == 0 { None } else { stack.item.clone().map(LogicObject::Item) });
            return;
        }
        LAccess::PayloadType => {
            output.setobj(unit.payloads.last().and_then(|payload| {
                let body = payload.borrow();
                match &*body {
                    Payload::Unit(unit) => {
                        let unit = unit.unit.clone();
                        drop(body);
                        units.resolve_ref(world, &unit, None).type_ref.clone().map(LogicObject::UnitType)
                    }
                    Payload::Build(build) => {
                        let build = build.build.clone();
                        drop(body);
                        Some(LogicObject::Block(world.resolve_building_ref(units, &build, None).block.clone()))
                    }
                }
            }));
            return;
        }
        LAccess::Controller => {
            use crate::entities::units::unit_controller::UnitControllerKind;
            output.setobj(if !unit.is_valid() {
                None
            } else {
                match &unit.controller {
                    UnitControllerKind::Logic(controller) => controller.clone().map(LogicObject::Building),
                    _ => Some(LogicObject::Unit(reference.clone())),
                }
            });
            return;
        }
        LAccess::Building | LAccess::Breaking => {
            output.setobj(
                unit.build_plan()
                    .filter(|plan| plan.breaking == (*access == LAccess::Breaking))
                    .and_then(|plan| world.build(plan.x, plan.y))
                    .map(|building| LogicObject::Building(building.object_ref())),
            );
            return;
        }
        _ => {}
    }
    let def = units.resolve_unit_type(unit.type_ref());
    let value = match access {
        LAccess::TotalItems => unit.stack.borrow().amount as f64,
        LAccess::ItemCapacity => def.item_capacity as f64,
        LAccess::Rotation => unit.rotation as f64,
        LAccess::Health => unit.health as f64,
        LAccess::MaxHealth => unit.max_health as f64,
        LAccess::Shield => unit.shield_comp.shield as f64,
        LAccess::Flying => f64::from(unit.is_flying()),
        LAccess::X => World::conv(unit.x) as f64,
        LAccess::Y => World::conv(unit.y) as f64,
        LAccess::VelocityX => (unit.vel.x * 60.0 / 8.0) as f64,
        LAccess::VelocityY => (unit.vel.y * 60.0 / 8.0) as f64,
        LAccess::Dead => f64::from(unit.dead || !unit.added),
        LAccess::Team => unit.team as f64,
        LAccess::Shooting => f64::from(unit.is_shooting),
        LAccess::Boosting => f64::from(def.can_boost && unit.is_flying()),
        LAccess::Range => (def.max_range / 8.0) as f64,
        LAccess::ShootX => World::conv(unit.aim_x) as f64,
        LAccess::ShootY => World::conv(unit.aim_y) as f64,
        LAccess::Armor => {
            (if unit.armor_override >= 0.0 {
                unit.armor_override
            } else {
                unit.shield_comp.armor
            }) as f64
        }
        LAccess::Flag => unit.flag,
        LAccess::BuildX => unit.build_plan().map_or(-1.0, |plan| plan.x as f64),
        LAccess::BuildY => unit.build_plan().map_or(-1.0, |plan| plan.y as f64),
        LAccess::Mining => f64::from(unit.mining(def, world, rules, rules.editor)),
        LAccess::MineX => {
            if unit.mining(def, world, rules, rules.editor) {
                (unit.mine_tile.unwrap() >> 16) as i16 as f64
            } else {
                -1.0
            }
        }
        LAccess::MineY => {
            if unit.mining(def, world, rules, rules.editor) {
                unit.mine_tile.unwrap() as i16 as f64
            } else {
                -1.0
            }
        }
        LAccess::Controlled => {
            use crate::{
                ai::types::ControllerState, entities::units::unit_controller::UnitControllerKind,
            };
            if !unit.is_valid() {
                0.0
            } else {
                match &unit.controller{
                UnitControllerKind::Logic(_)=>GlobalVars::CTRL_PROCESSOR as f64,
                UnitControllerKind::Player(_)=>GlobalVars::CTRL_PLAYER as f64,
                UnitControllerKind::Command=>if units.controller_ref(world, reference).is_some_and(|state|matches!(state,ControllerState::Command(command)if command.has_command())){GlobalVars::CTRL_COMMAND as f64}else{0.0},_=>0.0,
            }
            }
        }
        LAccess::Speed => (def.speed * 60.0 / 8.0 * unit.speed_multiplier) as f64,
        LAccess::PayloadCount => unit.payloads.len() as f64,
        LAccess::TotalPayload => (unit.payload_used(world, units) / 64.0) as f64,
        LAccess::PayloadCapacity => (def.payload_capacity / 64.0) as f64,
        LAccess::Size => (unit.hit_size / 8.0) as f64,
        LAccess::Color => {
            let mut color = Team::all()[unit.team as usize].color;
            color.a = 1.0;
            color.to_double_bits()
        }
        _ => f64::NAN,
    };
    output.setnum(value);
}
