// Source: core/src/mindustry/entities/comp/UnitComp.java
//! Live-unit numeric, item, payload, and status sensors. Player/controller and
//! build/mining sensors require their corresponding live component integration.
use super::{GlobalVars, LAccess, LVar, LogicObject};
use crate::{
    EntityId, core::World, entities::unit_world::UnitWorld, game::Team,
    world::blocks::payloads::Payload,
};
pub fn sense(
    units: &UnitWorld,
    id: EntityId,
    property: &LogicObject,
    output: &mut LVar,
    world: &World,
    _globals: &GlobalVars,
) {
    let Some(unit) = units.units.get(&id) else {
        output.setobj(None);
        return;
    };
    let def = &units.unit_type(unit.type_id);
    if let LogicObject::Content { kind, id } = property {
        let value = match kind {
            0 if unit.stack.item == *id => unit.stack.amount as f64,
            1 => unit
                .payloads
                .iter()
                .filter(|p| matches!(p,Payload::Build(p)if p.build.block==*id))
                .count() as f64,
            6 => unit
                .payloads
                .iter()
                .filter(|p| matches!(p,Payload::Unit(p)if p.unit.type_id==*id))
                .count() as f64,
            5 => unit
                .statuses
                .iter()
                .find(|entry| entry.effect == *id)
                .map_or(0.0, |entry| (entry.time / 60.0) as f64),
            _ => f64::NAN,
        };
        output.setnum(value);
        return;
    }
    let LogicObject::Access(access) = property else {
        output.setobj(None);
        return;
    };
    match access {
        LAccess::Type => {
            output.setobj(Some(LogicObject::Content {
                kind: 6,
                id: unit.type_id,
            }));
            return;
        }
        LAccess::FirstItem => {
            output.setobj((unit.stack.amount != 0).then_some(LogicObject::Content {
                kind: 0,
                id: unit.stack.item,
            }));
            return;
        }
        LAccess::PayloadType => {
            output.setobj(unit.payloads.last().map(|p| match p {
                Payload::Unit(p) => LogicObject::Content {
                    kind: 6,
                    id: p.unit.type_id,
                },
                Payload::Build(p) => LogicObject::Content {
                    kind: 1,
                    id: p.build.block,
                },
            }));
            return;
        }
        _ => {}
    }
    let value = match access {
        LAccess::TotalItems => unit.stack.amount as f64,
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
        LAccess::Speed => (def.speed * 60.0 / 8.0 * unit.speed_multiplier) as f64,
        LAccess::PayloadCount => unit.payloads.len() as f64,
        LAccess::TotalPayload => (unit.payload_used(&world.blocks) / 64.0) as f64,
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
