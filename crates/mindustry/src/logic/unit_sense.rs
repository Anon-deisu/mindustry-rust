// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/PlayerComp.java, isPinging
use super::{GlobalVars, LAccess, LVar, LogicObject};
use crate::{
    ai::types::ControllerState,
    core::{World, runtime_context::UnitFrameContext},
    entities::{UnitWorld, units::unit_controller::UnitControllerKind},
    game::Team,
    graphics::Viewport,
    input::remote_payload::is_payload_unit,
    world::blocks::payloads::Payload,
};
pub fn sense(
    units: &UnitWorld,
    reference: &crate::entities::unit_ref::UnitRef,
    property: &LogicObject,
    output: &mut LVar,
    world: &World,
    frame: &UnitFrameContext<'_, '_>,
) {
    let unit = units.resolve_ref(world, reference, None);
    if matches!(property, LogicObject::Block(_) | LogicObject::UnitType(_)) && !is_payload_unit(unit) {
        output.setnum(0.0);
        return;
    }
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
        output.setnum(if unit.has_effect(effect) {
            (unit.get_duration(effect) / 60.0) as f64
        } else {
            0.0
        });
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
    let player = || match &unit.controller {
        UnitControllerKind::Player(handle) => Some(frame.players.resolve_handle(handle)),
        _ => None,
    };
    match access {
        LAccess::Type => {
            output.setobj(unit.type_ref.clone().map(LogicObject::UnitType));
            return;
        }
        LAccess::Name => {
            output.setobj(player().and_then(|p| p.name.as_deref()).map(LogicObject::string));
            return;
        }
        LAccess::SelectedBlock => {
            output.setobj(player().and_then(|p| p.selected_block.clone()).map(LogicObject::Block));
            return;
        }
        LAccess::PingText => {
            output.setobj(player().filter(|p| p.ping_time > 0.0)
                .and_then(|p| p.ping_text.as_deref()).map(LogicObject::string));
            return;
        }
        LAccess::FirstItem => {
            let stack = unit.stack.borrow();
            output.setobj(if stack.amount == 0 { None } else { stack.item.clone().map(LogicObject::Item) });
            return;
        }
        LAccess::PayloadType => {
            if !is_payload_unit(unit) {
                output.setobj(None);
                return;
            }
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
            output.setobj(if !super::unit_control::unit_valid(world, units, unit) {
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
            let building = unit.build_plan()
                .filter(|plan| plan.breaking == (*access == LAccess::Breaking))
                .and_then(|plan| world.tile(plan.x, plan.y).unwrap().build.clone());
            output.setobj(building.map(LogicObject::Building));
            return;
        }
        _ => {}
    }
    let def = units.resolve_unit_type(unit.type_ref());
    let rules = &*frame.state.rules.borrow();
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
        LAccess::Dead => f64::from(unit.dead || !super::unit_control::unit_valid(world, units, unit)),
        LAccess::Team => unit.team as f64,
        LAccess::Shooting => f64::from(unit.is_shooting),
        LAccess::Boosting => f64::from(def.can_boost && unit.is_flying()),
        LAccess::Range => (def.max_range / 8.0) as f64,
        LAccess::ShootX => World::conv(unit.aim_x) as f64,
        LAccess::ShootY => World::conv(unit.aim_y) as f64,
        LAccess::CameraX | LAccess::CameraY | LAccess::CameraWidth | LAccess::CameraHeight => {
            player().map_or(0.0, |p| {
                let connection = frame.services.net.connections.values()
                    .find(|connection| connection.player == Some(p.id));
                let camera = match connection {
                    Some(con) => Viewport {
                        x: con.view_x,
                        y: con.view_y,
                        width: con.view_width,
                        height: con.view_height,
                    },
                    None => frame.services.effect_viewport.unwrap(),
                };
                World::conv(match access {
                    LAccess::CameraX => camera.x,
                    LAccess::CameraY => camera.y,
                    LAccess::CameraWidth => camera.width,
                    LAccess::CameraHeight => camera.height,
                    _ => unreachable!(),
                }) as f64
            })
        }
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
            if !super::unit_control::unit_valid(world, units, unit) {
                0.0
            } else {
                match &unit.controller {
                    UnitControllerKind::Logic(_) => GlobalVars::CTRL_PROCESSOR as f64,
                    UnitControllerKind::Player(_) => GlobalVars::CTRL_PLAYER as f64,
                    UnitControllerKind::Command if matches!(
                        units.controller_ref(world, reference),
                        Some(ControllerState::Command(command)) if command.has_command()
                    ) => GlobalVars::CTRL_COMMAND as f64,
                    _ => 0.0,
                }
            }
        }
        LAccess::Speed => (def.speed * 60.0 / 8.0 * unit.speed_multiplier) as f64,
        LAccess::PayloadCount | LAccess::TotalPayload if !is_payload_unit(unit) => 0.0,
        LAccess::PayloadCount => unit.payloads.len() as f64,
        LAccess::TotalPayload => (unit.payload_used(world, units) / 64.0) as f64,
        LAccess::PayloadCapacity => (def.payload_capacity / 64.0) as f64,
        LAccess::Size => (unit.hit_size / 8.0) as f64,
        LAccess::Color => {
            let mut color = Team::all()[unit.team as usize].color;
            color.a = 1.0;
            color.to_double_bits()
        }
        LAccess::SelectedRotation => player().map_or(0.0, |p| p.selected_rotation as f64),
        LAccess::PingX | LAccess::PingY => player().filter(|p| p.ping_time > 0.0)
            .map_or(f64::NAN, |p| World::conv(if *access == LAccess::PingX {
                p.ping_x
            } else {
                p.ping_y
            }) as f64),
        _ => f64::NAN,
    };
    output.setnum(value);
}
