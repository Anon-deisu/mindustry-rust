// Source: core/src/mindustry/input/InputHandler.java:unitControl,unitClear,buildingControlSelect,unitBuildingControlSelect
// Source: core/src/mindustry/entities/comp/UnitComp.java:playerControllable
// Source: core/src/mindustry/entities/comp/SegmentComp.java:playerControllable
// Source: core/src/mindustry/entities/Effect.java:at,create
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
// Source: core/src/mindustry/io/TypeIO.java:writeUnit
//! Local remote-method bodies and their generated Call adapters share the one
//! canonical frame. The incoming dispatcher forwards only after body success.
use crate::{
    ContentId, EntityId, TilePosition,
    ai::types::ControllerState,
    arc::{graphics::Color, math::Angles},
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitWorld,
        abilities::ShieldEffectData,
        effect::{EffectData, EffectSpawn},
        entity_pool::EntityHandle,
        simulation_timers::SimulationTask,
        unit_creation::UnitCreateContext,
        unit_ref::UnitRef,
    },
    game::event_type::UnitControlEvent,
    io::type_io,
    net::{
        administration::{ActionDecision, ActionType, PlayerAction},
        net::now_millis,
        rpc::RpcPacket,
        rpc_schema::RpcId,
        validate_exception::ValidateException,
    },
    world::{
        BuildingRef,
        blocks::{distribution::runtime::LogisticsBlock, storage::CoreBlock},
    },
};
use std::{io, rc::Rc};

/// Time.run retains the actual selected Unit and reads its coordinates when
/// the task executes, even when that Unit has since left Groups.unit.
#[derive(Clone)]
pub struct UnitSpiritTask {
    pub unit: UnitRef,
}

impl UnitSpiritTask {
    pub fn run(
        &self,
        world: &mut World,
        units: &UnitWorld,
        combat: &CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let unit = units.resolve_ref(world, &self.unit, None);
        emit_effect(
            world,
            units,
            combat,
            frame,
            "unitControl",
            unit.x,
            unit.y,
            Some(Rc::new(ShieldEffectData::Unit(self.unit.clone()))),
            Some(unit.id),
        );
    }
}

/// UnitComp.playerControllable includes privileged LogicAI ownership, not just
/// the UnitType flag. LogicAI remains an AIController for isAI().
pub fn player_controllable(world: &World, units: &UnitWorld, reference: &UnitRef) -> bool {
    let unit = units.resolve_ref(world, reference, None);
    if !units.unit_type(unit.type_id).player_controllable {
        return false;
    }
    if unit.entity_kind == crate::type_::UnitEntityKind::Segment {
        return crate::entities::comp::segment_comp::is_head(unit);
    }
    if let Some(ControllerState::Logic(controller)) = units.controller_ref(world, reference) {
        if let Some(building) = &controller.controller {
            let building = world.resolve_building_ref(units, building, None);
            if world.resolve_block(&building.block).privileged {
                return false;
            }
        }
    }
    true
}

/// BuildingComp.canControlSelect dispatches to the selected building's subtype.
pub fn can_control_select(
    world: &World,
    units: &UnitWorld,
    state: &crate::game::GameState,
    building: &BuildingRef,
    unit: &UnitRef,
) -> io::Result<bool> {
    let block = &world.resolve_building_ref(units, building, None).block;
    if world
        .logistics
        .definitions
        .get(&block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
    {
        Ok(CoreBlock::can_control_select(world, units, building, unit))
    } else {
        let unit = units.resolve_ref(world, unit, None);
        world
            .can_enter_unit_payload_ref(building, unit, units.unit_type(unit.type_id), units, state)
            .map_err(io::Error::other)
    }
}

pub fn call_building_control_select(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    building: Option<&BuildingRef>,
) -> io::Result<()> {
    let player = player.map(|id| frame.players.player(id).reference.clone());
    if frame
        .services
        .net
        .invokes_locally(RpcId::BuildingControlSelect)
    {
        building_control_select(
            world,
            units,
            combat,
            frame,
            player.as_ref().map(EntityHandle::id),
            building,
        )?;
    }
    if frame.services.net.transmits(RpcId::BuildingControlSelect) {
        let packet = encode_building_control_select(
            frame,
            world,
            units,
            player.as_ref().map(EntityHandle::id),
            building,
            frame.services.net.server(),
        )?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn call_unit_building_control_select(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    unit: Option<&UnitRef>,
    building: Option<&BuildingRef>,
    controlled_type: Option<&mut Option<ContentId>>,
) -> io::Result<()> {
    if frame
        .services
        .net
        .invokes_locally(RpcId::UnitBuildingControlSelect)
    {
        unit_building_control_select(world, units, combat, frame, unit, building, controlled_type)?;
    }
    if frame
        .services
        .net
        .transmits(RpcId::UnitBuildingControlSelect)
    {
        let packet = encode_unit_building_control_select(frame, world, units, unit, building)?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn encode_building_control_select(
    _frame: &UnitFrameContext<'_, '_>,
    world: &World,
    units: &UnitWorld,
    player: Option<EntityId>,
    building: Option<&BuildingRef>,
    sending_server: bool,
) -> io::Result<RpcPacket> {
    RpcPacket::new(RpcId::BuildingControlSelect, |output| {
        if sending_server {
            output.write_i32(player.unwrap_or(-1))?;
        }
        output.write_i32(building.map_or(-1, |reference| {
            world.resolve_building_ref(units, reference, None).pos()
        }))
    })
}

pub fn encode_unit_building_control_select(
    frame: &UnitFrameContext<'_, '_>,
    world: &World,
    units: &UnitWorld,
    unit: Option<&UnitRef>,
    building: Option<&BuildingRef>,
) -> io::Result<RpcPacket> {
    RpcPacket::new(RpcId::UnitBuildingControlSelect, |output| {
        crate::io::player_serialization::write_unit_reference(
            output,
            unit,
            world,
            units,
            frame.services.player_units,
        )?;
        output.write_i32(building.map_or(-1, |reference| {
            world.resolve_building_ref(units, reference, None).pos()
        }))
    })
}

pub fn building_control_select(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    player: Option<EntityId>,
    building: Option<&BuildingRef>,
) -> io::Result<()> {
    let (Some(player), Some(building)) = (player, building) else {
        return Ok(());
    };
    let player = frame.players.player(player).reference.clone();
    if frame.players.resolve_handle(&player).dead(world, units) {
        return Ok(());
    }
    if frame.services.net.server()
        && ((!frame.state.rules.possession_allowed
            && frame
                .players
                .resolve_handle(&player)
                .best_core(frame.state, world, units)
                .as_ref()
                != Some(building))
            || !allow_action(
                world,
                frame,
                &player,
                ActionType::BuildSelect,
                None,
                Some(world.resolve_building_ref(units, building, None).pos()),
            )?)
    {
        return Err(ValidateException::io(
            player.id(),
            "Player cannot control a building.",
        ));
    }
    let actor = frame.players.resolve_handle(&player);
    let unit = actor.unit.as_ref().unwrap();
    if actor.team == world.resolve_building_ref(units, building, None).team
        && can_control_select(world, units, frame.state, building, unit)?
    {
        let before = unit.clone();
        call_unit_building_control_select(
            frame,
            world,
            units,
            combat,
            Some(&before),
            Some(building),
            None,
        )?;
        let previous = units.resolve_ref(world, &before, None);
        if !previous.dead && previous.spawned_by_core && !previous.is_player() {
            crate::net::call::unit_despawn_parts(world, units, combat, frame, Some(&before), None)?;
        }
    }
    Ok(())
}

pub fn unit_building_control_select(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    unit: Option<&UnitRef>,
    building: Option<&BuildingRef>,
    controlled_type: Option<&mut Option<ContentId>>,
) -> io::Result<()> {
    let Some(unit) = unit else {
        return Ok(());
    };
    let body = units.resolve_ref(world, unit, None);
    if body.dead {
        return Ok(());
    }
    let building = building.unwrap();
    if body.team == world.resolve_building_ref(units, building, None).team
        && (frame.services.net.client()
            || can_control_select(world, units, frame.state, building, unit)?)
    {
        let block = &world.resolve_building_ref(units, building, None).block;
        if world
            .logistics
            .definitions
            .get(&block.object_id())
            .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
        {
            CoreBlock::on_control_select(
                world,
                units,
                combat,
                frame,
                building,
                unit,
                controlled_type,
            )?;
        } else if world.payloads.definitions.contains_key(&block.object_id()) {
            units.control_select_unit_payload(world, combat, frame, unit, building)?;
        }
    }
    Ok(())
}

/// CallGenerator executes the source body before examining the sending side.
/// Player identity is retained through synchronous listeners that may rekey it.
pub fn call_unit_control(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    unit: Option<&UnitRef>,
) -> io::Result<()> {
    let player = player.map(|id| frame.players.player(id).reference.clone());
    if frame.services.net.invokes_locally(RpcId::UnitControl) {
        unit_control(
            world,
            units,
            combat,
            frame,
            player.as_ref().map(EntityHandle::id),
            unit,
        )?;
    }
    if frame.services.net.transmits(RpcId::UnitControl) {
        let packet = encode_unit_control(
            frame,
            world,
            units,
            player.as_ref().map(EntityHandle::id),
            unit,
            frame.services.net.server(),
        )?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn call_unit_clear(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
) -> io::Result<()> {
    let player = player.map(|id| frame.players.player(id).reference.clone());
    if frame.services.net.invokes_locally(RpcId::UnitClear) {
        unit_clear(
            world,
            units,
            combat,
            frame,
            player.as_ref().map(EntityHandle::id),
        )?;
    }
    if frame.services.net.transmits(RpcId::UnitClear) {
        let packet = encode_unit_clear(
            frame,
            world,
            units,
            player.as_ref().map(EntityHandle::id),
            frame.services.net.server(),
        )?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

/// Client packets omit the authoritative caller Player; forwarded/server packets
/// include it before TypeIO's nullable Unit tag and entity ID/tile position.
pub fn encode_unit_control(
    frame: &UnitFrameContext<'_, '_>,
    world: &World,
    units: &UnitWorld,
    player: Option<EntityId>,
    unit: Option<&UnitRef>,
    sending_server: bool,
) -> io::Result<RpcPacket> {
    RpcPacket::new(RpcId::UnitControl, |output| {
        if sending_server {
            output.write_i32(player.unwrap_or(-1))?;
        }
        crate::io::player_serialization::write_unit_reference(
            output,
            unit,
            world,
            units,
            frame.services.player_units,
        )
    })
}

pub fn encode_unit_clear(
    _frame: &UnitFrameContext<'_, '_>,
    _world: &World,
    _units: &UnitWorld,
    player: Option<EntityId>,
    sending_server: bool,
) -> io::Result<RpcPacket> {
    RpcPacket::new(RpcId::UnitClear, |output| {
        if sending_server {
            output.write_i32(player.unwrap_or(-1))?;
        }
        Ok(())
    })
}

pub fn unit_control(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    player: Option<EntityId>,
    unit: Option<&UnitRef>,
) -> io::Result<()> {
    let Some(player) = player else {
        return Ok(());
    };
    let player = frame.players.player(player).reference.clone();
    if frame.services.net.server()
        && (!frame.state.rules.possession_allowed
            || !allow_action(world, frame, &player, ActionType::Control, unit, None)?)
    {
        return Err(ValidateException::io(
            player.id(),
            "Player cannot control a unit.",
        ));
    }

    if let Some(reference) = unit {
        let target = units.resolve_ref(world, reference, None);
        if target.is_ai()
            && target.team == frame.players.resolve_handle(&player).team
            && !target.dead
            && player_controllable(world, units, reference)
        {
            if frame.services.net.client() && frame.players.resolve_handle(&player).local {
                frame
                    .players
                    .resolve_handle_mut(&player)
                    .mark_unit_switch(Some(reference.clone()));
            }
            let before = frame.players.resolve_handle(&player).unit.clone();
            frame.set_player_unit(world, units, &player, Some(reference.clone()))?;

            if let Some(before) = before {
                let previous = units.resolve_ref(world, &before, None);
                let transfer = if previous.spawned_by_core {
                    Some(previous.type_id)
                } else {
                    previous
                        .docked_type
                        .filter(|&type_id| units.unit_type(type_id).core_unit_dock)
                };
                if let Some(type_id) = transfer {
                    units.resolve_ref_mut(world, reference, None).docked_type = Some(type_id);
                }
                let previous = units.resolve_ref(world, &before, None);
                if previous.spawned_by_core && !previous.is_player() {
                    crate::net::call::unit_despawn_parts(
                        world,
                        units,
                        combat,
                        frame,
                        Some(&before),
                        None,
                    )?;
                }
            }

            let lifetime = frame.effects.find("unitSpirit").unwrap().lifetime;
            world.timers.run(
                lifetime,
                SimulationTask::UnitSpirit(UnitSpiritTask {
                    unit: reference.clone(),
                }),
            );
            let actor = frame.players.resolve_handle(&player);
            if !actor.dead(world, units) {
                let (x, y) = (actor.x, actor.y);
                emit_effect(
                    world,
                    units,
                    combat,
                    frame,
                    "unitSpirit",
                    x,
                    y,
                    Some(Rc::new(reference.clone())),
                    Some(reference.id()),
                );
            }
        } else if frame.services.net.server() {
            return Err(ValidateException::io(
                player.id(),
                "Player attempted to control invalid unit.",
            ));
        }
    } else {
        frame.set_player_unit(world, units, &player, None)?;
    }

    let mut event = UnitControlEvent::new(player, unit.cloned());
    frame.fire_combat_event(world, units, combat, &mut event, None, None, None)
}

pub fn unit_clear(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    player: Option<EntityId>,
) -> io::Result<()> {
    let Some(player) = player else {
        return Ok(());
    };
    let player = frame.players.player(player).reference.clone();
    if frame.services.net.server()
        && !allow_action(world, frame, &player, ActionType::Respawn, None, None)?
    {
        return Err(ValidateException::io(player.id(), "Player cannot respawn."));
    }

    let actor = frame.players.resolve_handle(&player);
    if !actor.dead(world, units) && !actor.unit(world, units).unwrap().spawned_by_core {
        let mut docked = actor.unit(world, units).unwrap().docked_type;
        if docked.is_none() {
            if let Some(core) = actor.best_core(frame.state, world, units) {
                let building = world.resolve_building_ref(units, &core, None);
                let definition = world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::Core(core) = &*definition else {
                    unreachable!();
                };
                docked = Some(core.unit_type);
            }
        }
        if let Some(docked) = docked.filter(|&type_id| units.unit_type(type_id).core_unit_dock) {
            let (x, y) = (actor.x, actor.y);
            frame.emit_position_effect(world, "spawn", x, y, 0.0, Color::WHITE);
            if !frame.services.net.client() {
                let actor = frame.players.resolve_handle(&player);
                let mut created =
                    units.create_detached(docked, actor.team, &frame.state.rules, world)?;
                let previous = actor.unit(world, units).unwrap();
                created.unit.x = previous.x;
                created.unit.y = previous.y;
                if previous.is_flying() && units.unit_type(created.unit.type_id).flying {
                    let length = previous.hit_size / 2.0 + created.unit.hit_size / 2.0;
                    created.unit.x += Angles::trnsx(previous.rotation + 180.0, length);
                    created.unit.y += Angles::trnsy(previous.rotation + 180.0, length);
                }
                created.unit.rotation = previous.rotation;
                // Unit.controller(player) assigns the new controller before
                // calling Player.unit; Player.unit must not save its old AI command.
                created.unit.controller =
                    crate::entities::units::UnitControllerKind::Player(player.clone());
                let reference = created.unit.unit_ref();
                drop(created.controller);
                units.retain_removed_with_controller(created.unit, None);
                frame.set_player_unit(world, units, &player, Some(reference.clone()))?;
                units
                    .resolve_ref_mut(world, &reference, None)
                    .spawned_by_core = true;
                units.add_retained(&reference, &mut UnitCreateContext { world, frame })?;
            }
            return Ok(());
        }
    }

    let actor = frame.players.resolve_handle(&player);
    let (x, y) = (actor.x, actor.y);
    frame.emit_position_effect(world, "spawn", x, y, 0.0, Color::WHITE);
    frame.set_player_unit(world, units, &player, None)?;
    frame.check_player_spawn(world, units, combat, &player)?;
    frame.players.resolve_handle_mut(&player).death_timer =
        crate::entities::comp::Player::DEATH_DELAY + 1.0;
    Ok(())
}

fn allow_action(
    world: &World,
    frame: &mut UnitFrameContext<'_, '_>,
    player: &EntityHandle,
    action_type: ActionType,
    unit: Option<&UnitRef>,
    tile: Option<TilePosition>,
) -> io::Result<bool> {
    let actor = frame.players.resolve_handle(player);
    let connection = frame
        .services
        .net
        .connections
        .values()
        .find(|connection| connection.player == Some(actor.id))
        .map(|connection| connection.id);
    let uuid = connection.map_or_else(|| "[LOCAL]".to_owned(), |id| {
        frame.services.net.connections.reference(id).borrow().uuid.clone()
    });
    let action = PlayerAction {
        player: Some(actor.id),
        action_type,
        tile,
        block: None,
        rotation: 0,
        config: None,
        item: None,
        item_amount: 0,
        unit: unit.map(UnitRef::id),
        payload: None,
        plans: None,
        unit_ids: None,
        unit_command: None,
        building_positions: None,
        ping_text: None,
        ping_x: 0.0,
        ping_y: 0.0,
    };
    let now = now_millis();
    match frame.services.net_server.admins.allow_action(
        &uuid,
        actor.local,
        &action,
        now,
        world.time,
        frame.services.settings,
    ) {
        ActionDecision::Allowed => Ok(true),
        ActionDecision::Denied { message, kick } => {
            if let Some(message) = message {
                frame.services.net.send_rpc_to(
                    connection.unwrap(),
                    &RpcPacket::new(RpcId::SendMessage2, |output| {
                        type_io::write_string(output, Some(&message))?;
                        type_io::write_string(output, None)?;
                        output.write_i32(-1)
                    })?,
                )?;
            }
            if let Some((reason, duration)) = kick {
                let id = connection.unwrap();
                let session = frame.services.net.connections.reference(id);
                let (kicked, uuid, address) = {
                    let session = session.borrow();
                    (session.kicked, session.uuid.clone(), session.address.clone())
                };
                if !kicked {
                    if duration > 0 {
                        frame.services.net_server.admins.handle_kicked(
                            &uuid,
                            &address,
                            duration,
                            now,
                        );
                    }
                    frame.services.net.kick_message(id, &reason)?;
                    frame.services.net_server.admins.save();
                }
            }
            Ok(false)
        }
    }
}

fn emit_effect(
    world: &World,
    units: &UnitWorld,
    combat: &CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    name: &str,
    x: f32,
    y: f32,
    data: Option<EffectData>,
    parent: Option<EntityId>,
) {
    if frame.services.headless {
        return;
    }
    let effect = frame.effects.find_or_register(name).unwrap().id;
    frame.effects.create(
        EffectSpawn {
            effect,
            x,
            y,
            rotation: 0.0,
            color: Color::WHITE,
            data,
            parent,
        },
        frame.services.effect_viewport.unwrap(),
        false,
        frame.services.settings.get_bool_or("effects", true),
        &world.timers,
        |id| crate::core::logic::effect_parent(world, units, combat, id),
    );
}
