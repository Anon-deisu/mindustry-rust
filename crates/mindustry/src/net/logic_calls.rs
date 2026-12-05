// Source: core/src/mindustry/logic/LExecutor.java: logicExplosion
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    TeamId,
    arc::graphics::Color,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    net::{rpc::RpcPacket, rpc_schema::RpcId},
};
use std::io;

/// Generated Call.logicExplosion: execute locally before encoding its arguments.
pub fn logic_explosion(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    team: Option<TeamId>,
    x: f32,
    y: f32,
    radius: f32,
    damage: f32,
    air: bool,
    ground: bool,
    pierce: bool,
    effect: bool,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::LogicExplosion) {
        logic_explosion_body(
            world, units, combat, frame, team, x, y, radius, damage, air, ground, pierce, effect,
        )?;
    }
    if frame.services.net.transmits(RpcId::LogicExplosion) {
        let packet = RpcPacket::new(RpcId::LogicExplosion, |out| {
            // TypeIO.writeTeam encodes null as Team.derelict's ordinal, zero.
            out.write_u8(team.unwrap_or(0))?;
            out.write_f32(x)?;
            out.write_f32(y)?;
            out.write_f32(radius)?;
            out.write_f32(damage)?;
            out.write_bool(air)?;
            out.write_bool(ground)?;
            out.write_bool(pierce)?;
            out.write_bool(effect)
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

/// Original server-called RPC body, also executed upon client delivery.
pub fn logic_explosion_body(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    team: Option<TeamId>,
    x: f32,
    y: f32,
    radius: f32,
    damage: f32,
    air: bool,
    ground: bool,
    pierce: bool,
    effect: bool,
) -> io::Result<()> {
    if damage < 0.0 {
        return Ok(());
    }
    combat.damage_area_scaled_with(
        world, &mut UnitCombatAccess::new(units), team, x, y, radius, damage,
        pierce, air, ground, frame,
    )?;
    if effect {
        let (name, rotation) = if pierce {
            ("spawnShockwave", World::conv(radius))
        } else {
            ("dynamicExplosion", World::conv(radius) / 8.0)
        };
        frame.emit_plain_effect(&world.timers, name, x, y, rotation, Color::WHITE);
    }
    Ok(())
}

/// The caller dispatches only packets delivered by the server.
pub fn read_logic_explosion(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (team, x, y, radius, damage, air, ground, pierce, effect) = packet.read(|input| {
        Ok((
            Some(input.read_u8()?),
            input.read_f32()?,
            input.read_f32()?,
            input.read_f32()?,
            input.read_f32()?,
            input.read_bool()?,
            input.read_bool()?,
            input.read_bool()?,
            input.read_bool()?,
        ))
    })?;
    logic_explosion_body(
        world, units, combat, frame, team, x, y, radius, damage, air, ground, pierce, effect,
    )
}
