// Source: core/src/mindustry/entities/comp/UnitComp.java
//! Live-unit numeric, item, payload, controller and camera sensors.
use super::{GlobalVars, LAccess, LVar, LogicObject};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{unit_world::UnitWorld, units::unit_controller::UnitControllerKind},
    game::Team,
    graphics::Viewport,
    net::ConnectionStore,
    world::blocks::payloads::Payload,
};

fn camera(
    controller: &UnitControllerKind,
    sensor: LAccess,
    connections: &ConnectionStore,
    local: Option<Viewport>,
) -> f64 {
    let UnitControllerKind::Player(player) = controller else {
        return 0.0;
    };
    let view = match connections.values().find(|c| c.player == Some(*player)) {
        Some(connection) => Viewport {
            x: connection.view_x,
            y: connection.view_y,
            width: connection.view_width,
            height: connection.view_height,
        },
        None => local.unwrap(),
    };
    World::conv(match sensor {
        LAccess::CameraX => view.x,
        LAccess::CameraY => view.y,
        LAccess::CameraWidth => view.width,
        LAccess::CameraHeight => view.height,
        _ => unreachable!(),
    }) as f64
}

pub fn sense(
    units: &UnitWorld,
    reference: &crate::entities::unit_ref::UnitRef,
    property: &LogicObject,
    output: &mut LVar,
    world: &World,
    frame: &UnitFrameContext<'_, '_>,
) {
    let rules = &frame.state.rules;
    let players = &*frame.players;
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
                UnitControllerKind::Player(id) => players
                    .players
                    .get(id)
                    .and_then(|player| player.name.clone()),
                _ => None,
            };
            output.setobj(name.map(|name| LogicObject::string(&name)));
            return;
        }
        LAccess::SelectedBlock => {
            let block = match &unit.controller {
                UnitControllerKind::Player(id) => players
                    .players
                    .get(id)
                    .and_then(|player| player.selected_block.clone()),
                _ => None,
            };
            output.setobj(block.map(LogicObject::Block));
            return;
        }
        LAccess::PingText => {
            let text = match &unit.controller {
                UnitControllerKind::Player(id) => players.players.get(id).and_then(|player| {
                    (player.ping_time > 0.0)
                        .then(|| player.ping_text.clone())
                        .flatten()
                }),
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
        LAccess::CameraX | LAccess::CameraY | LAccess::CameraWidth | LAccess::CameraHeight => {
            camera(
                &unit.controller,
                *access,
                &frame.services.net.connections,
                frame.services.effect_viewport,
            )
        }
        LAccess::SelectedRotation => match &unit.controller {
            UnitControllerKind::Player(id) => players
                .players
                .get(id)
                .map_or(0.0, |player| player.selected_rotation as f64),
            _ => 0.0,
        },
        LAccess::PingX => match &unit.controller {
            UnitControllerKind::Player(id) => players
                .players
                .get(id)
                .filter(|player| player.ping_time > 0.0)
                .map_or(f64::NAN, |player| World::conv(player.ping_x) as f64),
            _ => f64::NAN,
        },
        LAccess::PingY => match &unit.controller {
            UnitControllerKind::Player(id) => players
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
            use crate::ai::types::ControllerState;
            if !unit.is_valid() {
                0.0
            } else {
                match &unit.controller {
                    UnitControllerKind::Logic(_) => GlobalVars::CTRL_PROCESSOR as f64,
                    UnitControllerKind::Player(_) => GlobalVars::CTRL_PLAYER as f64,
                    UnitControllerKind::Command
                        if matches!(
                            units.controller_ref(world, reference),
                            Some(ControllerState::Command(command)) if command.has_command()
                        ) =>
                    {
                        GlobalVars::CTRL_COMMAND as f64
                    }
                    _ => 0.0,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::NetConnection;

    #[test]
    fn camera_reads_the_controlling_players_view_in_tile_units() {
        let mut sessions = ConnectionStore::default();
        let mut remote = NetConnection::new(1, "127.0.0.1".into(), 0);
        remote.player = Some(7);
        remote.view_x = 24.0;
        remote.view_y = 16.0;
        remote.view_width = 160.0;
        remote.view_height = 96.0;
        sessions.insert(1, remote);
        let local = Some(Viewport {
            x: 80.0,
            y: 40.0,
            width: 256.0,
            height: 144.0,
        });
        for (sensor, remote_value, local_value) in [
            (LAccess::CameraX, 3.0, 10.0),
            (LAccess::CameraY, 2.0, 5.0),
            (LAccess::CameraWidth, 20.0, 32.0),
            (LAccess::CameraHeight, 12.0, 18.0),
        ] {
            assert_eq!(
                camera(&UnitControllerKind::Player(7), sensor, &sessions, None),
                remote_value
            );
            assert_eq!(
                camera(&UnitControllerKind::Player(8), sensor, &sessions, local),
                local_value
            );
            assert_eq!(
                camera(&UnitControllerKind::Ai, sensor, &sessions, None),
                0.0
            );
        }
    }
}
