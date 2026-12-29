// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
// Source: core/src/mindustry/world/Tile.java
// Source: core/src/mindustry/entities/bullet/BulletType.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoLoader.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitBlock.java
// Source: core/src/mindustry/world/blocks/defense/AutoDoor.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/core/NetClient.java
use super::{Net, arc_net_provider::ConnectionId, rpc::RpcPacket, rpc_schema::RpcId};
use crate::{ContentId, EntityId, TeamId, TilePosition, io::type_io};
use std::io;

pub fn build_destroyed(
    net: &mut Net,
    position: Option<TilePosition>,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::BuildDestroyed, local_body, || {
        RpcPacket::new(RpcId::BuildDestroyed, |out| {
            out.write_i32(position.unwrap_or(-1))
        })
    })
}
pub fn build_health_update(net: &mut Net, buildings: &[i32]) -> io::Result<()> {
    if net.transmits(RpcId::BuildHealthUpdate) {
        net.send_rpc(&RpcPacket::new(RpcId::BuildHealthUpdate, |out| {
            type_io::write_int_seq(out, buildings)
        })?)?;
    }
    Ok(())
}
pub fn create_bullet(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitCombatAccess<'_>,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    spawn: crate::entities::combat_world::CreateBullet,
    detached: Option<&mut crate::entities::Unit>,
    detached_building: Option<&mut crate::world::Building>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::CreateBullet) {
        combat.execute_create_bullet_body(world, spawn, units, frame, detached, detached_building)?;
    }
    if frame.services.net.transmits(RpcId::CreateBullet) {
        let packet = RpcPacket::new(RpcId::CreateBullet, |out| {
            out.write_i16(spawn.bullet_type)?;
            out.write_u8(spawn.team)?;
            out.write_f32(spawn.position.x)?;
            out.write_f32(spawn.position.y)?;
            out.write_f32(spawn.angle)?;
            out.write_f32(spawn.damage)?;
            out.write_f32(spawn.velocity_scale)?;
            out.write_f32(spawn.lifetime_scale)
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}
pub fn unit_tether_block_spawned(
    net: &mut Net,
    tile: Option<TilePosition>,
    id: EntityId,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::UnitTetherBlockSpawned, local_body, || {
        RpcPacket::new(RpcId::UnitTetherBlockSpawned, |out| {
            out.write_i32(tile.unwrap_or(-1))?;
            out.write_i32(id)
        })
    })
}
pub fn assembler_drone_spawned(
    net: &mut Net,
    tile: Option<TilePosition>,
    id: EntityId,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::AssemblerDroneSpawned, local_body, || {
        RpcPacket::new(RpcId::AssemblerDroneSpawned, |out| {
            out.write_i32(tile.unwrap_or(-1))?;
            out.write_i32(id)
        })
    })
}
pub fn assembler_unit_spawned(
    net: &mut Net,
    tile: Option<TilePosition>,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::AssemblerUnitSpawned, local_body, || {
        RpcPacket::new(RpcId::AssemblerUnitSpawned, |out| {
            out.write_i32(tile.unwrap_or(-1))
        })
    })
}
pub fn unit_block_spawn(
    net: &mut Net,
    tile: Option<TilePosition>,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::UnitBlockSpawn, local_body, || {
        RpcPacket::new(RpcId::UnitBlockSpawn, |out| {
            out.write_i32(tile.unwrap_or(-1))
        })
    })
}
pub fn auto_door_toggle(
    net: &mut Net,
    tile: Option<TilePosition>,
    open: bool,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::AutoDoorToggle, local_body, || {
        RpcPacket::new(RpcId::AutoDoorToggle, |out| {
            out.write_i32(tile.unwrap_or(-1))?;
            out.write_bool(open)
        })
    })
}
pub fn player_spawn(
    net: &mut Net,
    tile: Option<TilePosition>,
    player: Option<EntityId>,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::PlayerSpawn, local_body, || {
        RpcPacket::new(RpcId::PlayerSpawn, |out| {
            out.write_i32(tile.unwrap_or(-1))?;
            out.write_i32(player.unwrap_or(-1))
        })
    })
}
pub fn set_rules(
    net: &mut Net,
    rules: &crate::game::Rules,
    registry: &crate::content::ContentRegistry,
    blocks: &crate::world::BlockStore,
) -> io::Result<()> {
    if net.transmits(RpcId::SetRules) {
        net.send_rpc(&RpcPacket::new(RpcId::SetRules, |out| {
            type_io::write_rules(out, rules, registry, blocks)
        })?)?;
    }
    Ok(())
}

// Source: core/src/mindustry/logic/LExecutor.java:1913
// The local body applies the area on the authoritative server, then the
// generated remote call carries the same four tile bounds to connected peers.
pub fn set_map_area(
    net: &mut Net,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::SetMapArea, local_body, || {
        RpcPacket::new(RpcId::SetMapArea, |out| {
            out.write_i32(x)?;
            out.write_i32(y)?;
            out.write_i32(width)?;
            out.write_i32(height)
        })
    })
}

// Source: core/src/mindustry/logic/LExecutor.java:2032
pub fn logic_explosion(
    net: &mut Net,
    team: Option<TeamId>,
    x: f32,
    y: f32,
    radius: f32,
    damage: f32,
    air: bool,
    ground: bool,
    pierce: bool,
    effect: bool,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::LogicExplosion, local_body, || {
        RpcPacket::new(RpcId::LogicExplosion, |out| {
            out.write_u8(team.unwrap_or(0))?;
            out.write_f32(x)?;
            out.write_f32(y)?;
            out.write_f32(radius)?;
            out.write_f32(damage)?;
            out.write_bool(air)?;
            out.write_bool(ground)?;
            out.write_bool(pierce)?;
            out.write_bool(effect)
        })
    })
}

// Source: core/src/mindustry/type/Weather.java:257
pub fn create_weather(
    net: &mut Net,
    weather: ContentId,
    intensity: f32,
    duration: f32,
    wind_x: f32,
    wind_y: f32,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::CreateWeather, local_body, || {
        RpcPacket::new(RpcId::CreateWeather, |out| {
            out.write_i16(weather)?;
            out.write_f32(intensity)?;
            out.write_f32(duration)?;
            out.write_f32(wind_x)?;
            out.write_f32(wind_y)
        })
    })
}

pub fn send_message(
    net: &mut Net,
    message: &str,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::SendMessage, local_body, || {
        RpcPacket::new(RpcId::SendMessage, |out| {
            type_io::write_string(out, Some(message))
        })
    })
}

// Source: core/src/mindustry/entities/comp/PlayerComp.java:sendMessage
/// Player.sendMessage(text) targets one remote connection and carries null
/// unformatted text and sender, unlike the broadcast overload above.
pub fn send_player_message(net: &mut Net, connection: ConnectionId, text: &str) -> io::Result<()> {
    send_player_chat(net, connection, text, None, None)
}

pub fn send_player_chat(
    net: &mut Net,
    connection: ConnectionId,
    text: &str,
    unformatted: Option<&str>,
    sender: Option<EntityId>,
) -> io::Result<()> {
    if net.transmits(RpcId::SendMessage2) {
        net.send_rpc_to(connection, &chat_packet(text, unformatted, sender)?)?;
    }
    Ok(())
}

pub(crate) fn chat_packet(
    text: &str,
    unformatted: Option<&str>,
    sender: Option<EntityId>,
) -> io::Result<RpcPacket> {
    RpcPacket::new(RpcId::SendMessage2, |out| {
        type_io::write_string(out, Some(text))?;
        type_io::write_string(out, unformatted)?;
        out.write_i32(sender.unwrap_or(-1))
    })
}

// Source: core/src/mindustry/entities/Units.java
// Source: core/src/mindustry/io/TypeIO.java
pub fn unit_despawn(
    logic: &mut crate::core::Logic,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    unit: Option<&crate::entities::unit_ref::UnitRef>,
) -> io::Result<()> {
    let mut frame = crate::core::runtime_context::UnitFrameContext {
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    };
    unit_despawn_parts(
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        &mut frame,
        unit,
        None,
    )
}
pub fn unit_safe_death(
    logic: &mut crate::core::Logic,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    unit: Option<&crate::entities::unit_ref::UnitRef>,
) -> io::Result<()> {
    let mut frame = crate::core::runtime_context::UnitFrameContext {
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    };
    unit_safe_death_parts(
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        &mut frame,
        unit,
        None,
    )
}
pub fn unit_despawn_parts(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    reference: Option<&crate::entities::unit_ref::UnitRef>,
    mut detached: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::UnitDespawn) {
        if let Some(reference) = reference {
            units.unit_despawn_ref(world, combat, frame, reference, detached.as_deref_mut());
        }
    }
    if frame.services.net.transmits(RpcId::UnitDespawn) {
        let packet = RpcPacket::new(RpcId::UnitDespawn, |out| {
            crate::io::player_serialization::write_unit_reference_with_detached(
                out,
                reference,
                world,
                units,
                frame.services.player_units,
                detached.as_deref(),
            )
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}
pub fn unit_safe_death_parts(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    reference: Option<&crate::entities::unit_ref::UnitRef>,
    mut detached: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::UnitSafeDeath) {
        if let Some(reference) = reference {
            units.unit_safe_death_ref(world, combat, frame, reference, detached.as_deref_mut());
        }
    }
    if frame.services.net.transmits(RpcId::UnitSafeDeath) {
        let packet = RpcPacket::new(RpcId::UnitSafeDeath, |out| {
            crate::io::player_serialization::write_unit_reference_with_detached(
                out,
                reference,
                world,
                units,
                frame.services.player_units,
                detached.as_deref(),
            )
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn unit_death_parts(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
    detached: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::UnitDeath) {
        units.unit_death(world, combat, frame, id, detached)?;
    }
    if frame.services.net.transmits(RpcId::UnitDeath) {
        frame
            .services
            .net
            .send_rpc(&RpcPacket::new(RpcId::UnitDeath, |out| out.write_i32(id))?)?;
    }
    Ok(())
}
// Source: core/src/mindustry/core/NetClient.java:completeObjective
pub fn complete_objective_parts(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    scripts: crate::core::logic::ScriptFrame<'_>,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    index: i32,
    delta: f32,
) -> io::Result<Option<crate::logic::LogicError>> {
    let error = if frame.services.net.invokes_locally(RpcId::CompleteObjective) {
        crate::game::objective_runtime::complete_objective_body(
            world, units, combat, scripts, frame, index, delta,
        )?
    } else {
        None
    };
    if frame.services.net.transmits(RpcId::CompleteObjective) {
        frame
            .services
            .net
            .send_rpc(&RpcPacket::new(RpcId::CompleteObjective, |out| {
                out.write_i32(index)
            })?)?;
    }
    Ok(error)
}
pub fn unit_destroy_parts(
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
    detached: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::UnitDestroy) {
        units.unit_destroy(world, combat, frame, id, detached)?;
    }
    if frame.services.net.transmits(RpcId::UnitDestroy) {
        frame
            .services
            .net
            .send_rpc(&RpcPacket::new(RpcId::UnitDestroy, |out| {
                out.write_i32(id)
            })?)?;
    }
    Ok(())
}

// Source: core/src/mindustry/entities/Units.java:notifyUnitSpawn
// Source: core/src/mindustry/io/TypeIO.java:writeUnitContainer
pub fn unit_spawn_parts(
    net: &mut Net,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    fog: bool,
    reference: &crate::entities::unit_ref::UnitRef,
    registry: &crate::content::ContentRegistry,
) -> io::Result<()> {
    unit_spawn_parts_with_controller(
        net,
        world,
        units,
        fog,
        reference,
        registry,
        units.controller_ref(world, reference),
    )
}
pub fn unit_spawn_parts_with_controller(
    net: &mut Net,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    fog: bool,
    reference: &crate::entities::unit_ref::UnitRef,
    registry: &crate::content::ContentRegistry,
    controller: Option<&crate::ai::types::ControllerState>,
) -> io::Result<()> {
    if net.transmits(RpcId::UnitSpawn) {
        let unit = units.resolve_ref(world, reference, None);
        let writer = crate::io::entity_save::EntityWriter {
            world,
            units,
            registry,
            fog,
        };
        let class = writer.class_id(unit)?;
        let packet = RpcPacket::new(RpcId::UnitSpawn, |output| {
            output.write_i32(unit.id)?;
            output.write_u8(class)?;
            crate::io::entity_sync::write_unit_sync(
                unit, world, units, fog, registry, controller, output,
            )
        })?;
        net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn unit_spawn_from_parts(
    net: &mut Net,
    world: &crate::core::World,
    units: &crate::entities::UnitCombatAccess<'_>,
    fog: bool,
    unit: &crate::entities::Unit,
    registry: &crate::content::ContentRegistry,
    controller: Option<&crate::ai::types::ControllerState>,
) -> io::Result<()> {
    if net.transmits(RpcId::UnitSpawn) {
        let writer = crate::io::entity_save::EntityWriter {
            world,
            units,
            registry,
            fog,
        };
        let class = writer.class_id(unit)?;
        let packet = RpcPacket::new(RpcId::UnitSpawn, |output| {
            output.write_i32(unit.id)?;
            output.write_u8(class)?;
            crate::io::entity_sync::write_unit_sync_from_parts(
                unit, world, units, fog, registry, controller, output,
            )
        })?;
        net.send_rpc(&packet)?;
    }
    Ok(())
}

// Source: core/src/mindustry/game/Teams.java:destroyPayload
pub fn destroy_payload(
    net: &mut Net,
    position: Option<TilePosition>,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::DestroyPayload, local_body, || {
        RpcPacket::new(RpcId::DestroyPayload, |out| {
            out.write_i32(position.unwrap_or(-1))
        })
    })
}
// Source: core/src/mindustry/world/Tile.java:setTeams
pub fn set_teams(
    net: &mut Net,
    positions: &[i32],
    team: TeamId,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::SetTeams, local_body, || {
        RpcPacket::new(RpcId::SetTeams, |out| {
            type_io::write_ints(out, positions)?;
            out.write_u8(team)
        })
    })
}

// Source: core/src/mindustry/logic/LExecutor.java:setFlag
pub fn set_flag(
    net: &mut Net,
    flag: &str,
    add: bool,
    local_body: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    net.generated_call(RpcId::SetFlag, local_body, || {
        RpcPacket::new(RpcId::SetFlag, |output| {
            type_io::write_string(output, Some(flag))?;
            output.write_bool(add)
        })
    })
}
