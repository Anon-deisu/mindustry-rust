// Source: core/src/mindustry/entities/comp/UnitComp.java
//! Live-unit numeric, item, payload, and status sensors. Player/controller and
//! build/mining sensors require their corresponding live component integration.
use super::{GlobalVars, LAccess, LVar, LogicObject};
use crate::{
    core::World,
    entities::{PlayerWorld, unit_world::UnitWorld},
    game::Team,
    world::blocks::payloads::Payload,
};
pub fn sense(
    units: &UnitWorld,
    reference: &crate::entities::unit_ref::UnitRef,
    property: &LogicObject,
    output: &mut LVar,
    world: &World,
    rules: &crate::game::Rules,
    players: &PlayerWorld,
    _globals: &GlobalVars,
) {
    let unit = units.resolve_ref(world, reference, None);
    let def = &units.unit_type(unit.type_id);
    if let LogicObject::Block(reference) = property {
        output.setnum(
            unit.payloads
                .iter()
                .filter(|payload| matches!(payload, Payload::Build(payload) if &payload.build.block == reference))
                .count() as f64,
        );
        return;
    }
    if let LogicObject::Content { kind, id } = property {
        let value = match kind {
            0 if unit.stack.item == *id => unit.stack.amount as f64,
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
                Payload::Build(p) => LogicObject::Block(p.build.block.clone()),
            }));
            return;
        }
        LAccess::Controller => {
            use crate::entities::units::unit_controller::UnitControllerKind;
            output.setobj(if !unit.is_valid() {
                None
            } else {
                match &unit.controller {
                    UnitControllerKind::Logic(controller) => {
                        controller.clone().map(LogicObject::Building)
                    }
                    _ => Some(LogicObject::Unit(reference.clone())),
                }
            });
            return;
        }
        LAccess::Name => {
            let name = match &unit.controller {
                crate::entities::units::unit_controller::UnitControllerKind::Player(id) => {
                    players.players.get(id).and_then(|player| player.name.clone())
                }
                _ => None,
            };
            output.setobj(name.map(|name| LogicObject::string(&name)));
            return;
        }
        LAccess::SelectedBlock => {
            let block = match &unit.controller {
                crate::entities::units::unit_controller::UnitControllerKind::Player(id) => {
                    players
                        .players
                        .get(id)
                        .and_then(|player| player.selected_block.clone())
                }
                _ => None,
            };
            output.setobj(block.map(LogicObject::Block));
            return;
        }
        LAccess::PingText => {
            let text = match &unit.controller {
                crate::entities::units::unit_controller::UnitControllerKind::Player(id) => {
                    players.players.get(id).and_then(|player| {
                        (player.ping_time > 0.0)
                            .then(|| player.ping_text.clone())
                            .flatten()
                    })
                }
                _ => None,
            };
            output.setobj(text.map(|text| LogicObject::string(&text)));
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
        LAccess::CameraX | LAccess::CameraY | LAccess::CameraWidth | LAccess::CameraHeight => 0.0,
        LAccess::SelectedRotation => match &unit.controller {
            crate::entities::units::unit_controller::UnitControllerKind::Player(id) => players
                .players
                .get(id)
                .map_or(0.0, |player| player.selected_rotation as f64),
            _ => 0.0,
        },
        LAccess::PingX => match &unit.controller {
            crate::entities::units::unit_controller::UnitControllerKind::Player(id) => players
                .players
                .get(id)
                .filter(|player| player.ping_time > 0.0)
                .map_or(f64::NAN, |player| World::conv(player.ping_x) as f64),
            _ => f64::NAN,
        },
        LAccess::PingY => match &unit.controller {
            crate::entities::units::unit_controller::UnitControllerKind::Player(id) => players
                .players
                .get(id)
                .filter(|player| player.ping_time > 0.0)
                .map_or(f64::NAN, |player| World::conv(player.ping_y) as f64),
            _ => f64::NAN,
        },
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
