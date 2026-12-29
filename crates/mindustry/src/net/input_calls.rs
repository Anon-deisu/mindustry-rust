// Source: core/src/mindustry/input/InputHandler.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
// Source: core/src/mindustry/entities/Units.java:canInteract
//! The generated input calls share one decoder, local body and forwarding path.

use crate::{
    ContentId, EntityId, TilePosition,
    ai::{
        UnitStance,
        types::{
            ControllerState, QueuedCommand, command_ai::CommandPosition,
            command_target::CommandTarget,
        },
        unit_command::UnitCommand,
    },
    arc::{
        graphics::Color,
        math::{Vec2, geom::Point2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatEvent, CombatWorld, PlayerWorld, UnitRef, UnitWorld, entity_pool::EntityHandle},
    game::{
        Teams,
        event_type::{BuildRotateEvent, BuildingCommandEvent, ConfigEvent, TapEvent, Trigger},
    },
    io::{
        data::{Reads, Writes},
        player_serialization,
        type_io::{self, Object},
    },
    net::{
        administration::{ActionDecision, ActionType, PlayerAction},
        arc_net_provider::ConnectionId,
        net::now_millis,
        rpc::RpcPacket,
        rpc_schema::{RpcId, RpcType},
        validate_exception::ValidateException,
    },
    type_::{ItemStack, LiquidStack},
    world::{BuildingRef, command_building::CommandPositionRef},
};
use std::{cell::RefCell, io, rc::Rc};

/// Only decoded arguments live here; entities remain canonical strong references.
pub enum InputCall {
    TileConfig {
        build: Option<BuildingRef>,
        value: Object,
    },
    TileTap {
        tile: Option<TilePosition>,
    },
    RotateBlock {
        build: Option<BuildingRef>,
        direction: bool,
    },
    UnitControl {
        unit: Option<UnitRef>,
    },
    UnitClear,
    DropItem {
        angle: f32,
    },
    CommandUnits {
        unit_ids: Vec<i32>,
        build_target: Option<BuildingRef>,
        unit_target: Option<UnitRef>,
        pos_target: Option<Vec2>,
        queue_command: bool,
        final_batch: bool,
    },
    CommandBuilding {
        buildings: Vec<i32>,
        target: Option<CommandPositionRef>,
    },
    SetUnitCommand {
        unit_ids: Vec<i32>,
        command: Option<ContentId>,
    },
    SetUnitStance {
        unit_ids: Vec<i32>,
        stance: Option<ContentId>,
        enable: bool,
    },
    DeletePlans {
        positions: Vec<i32>,
    },
    AutoDoorToggle {
        tile: Option<TilePosition>,
        open: bool,
    },
    RemoveQueueBlock {
        x: i32,
        y: i32,
        breaking: bool,
    },
    SetItem {
        build: Option<BuildingRef>,
        item: Option<ContentId>,
        amount: i32,
    },
    SetItems {
        build: Option<BuildingRef>,
        items: Vec<ItemStack>,
    },
    SetTileItems {
        item: Option<ContentId>,
        amount: i32,
        positions: Vec<i32>,
    },
    ClearItems {
        build: Option<BuildingRef>,
    },
    SetLiquid {
        build: Option<BuildingRef>,
        liquid: Option<ContentId>,
        amount: f32,
    },
    SetLiquids {
        build: Option<BuildingRef>,
        liquids: Vec<LiquidStack>,
    },
    SetTileLiquids {
        liquid: Option<ContentId>,
        amount: f32,
        positions: Vec<i32>,
    },
    ClearLiquids {
        build: Option<BuildingRef>,
    },
}
impl InputCall {
    pub fn id(&self) -> RpcId {
        match self {
            Self::TileConfig { .. } => RpcId::TileConfig,
            Self::TileTap { .. } => RpcId::TileTap,
            Self::RotateBlock { .. } => RpcId::RotateBlock,
            Self::UnitControl { .. } => RpcId::UnitControl,
            Self::UnitClear => RpcId::UnitClear,
            Self::DropItem { .. } => RpcId::DropItem,
            Self::CommandUnits { .. } => RpcId::CommandUnits,
            Self::CommandBuilding { .. } => RpcId::CommandBuilding,
            Self::SetUnitCommand { .. } => RpcId::SetUnitCommand,
            Self::SetUnitStance { .. } => RpcId::SetUnitStance,
            Self::DeletePlans { .. } => RpcId::DeletePlans,
            Self::AutoDoorToggle { .. } => RpcId::AutoDoorToggle,
            Self::RemoveQueueBlock { .. } => RpcId::RemoveQueueBlock,
            Self::SetItem { .. } => RpcId::SetItem,
            Self::SetItems { .. } => RpcId::SetItems,
            Self::SetTileItems { .. } => RpcId::SetTileItems,
            Self::ClearItems { .. } => RpcId::ClearItems,
            Self::SetLiquid { .. } => RpcId::SetLiquid,
            Self::SetLiquids { .. } => RpcId::SetLiquids,
            Self::SetTileLiquids { .. } => RpcId::SetTileLiquids,
            Self::ClearLiquids { .. } => RpcId::ClearLiquids,
        }
    }
}

pub fn handles(id: RpcId) -> bool {
    matches!(
        id,
        RpcId::TileConfig
            | RpcId::TileTap
            | RpcId::RotateBlock
            | RpcId::UnitControl
            | RpcId::UnitClear
            | RpcId::DropItem
            | RpcId::CommandUnits
            | RpcId::CommandBuilding
            | RpcId::SetUnitCommand
            | RpcId::SetUnitStance
            | RpcId::DeletePlans
            | RpcId::AutoDoorToggle
            | RpcId::RemoveQueueBlock
            | RpcId::SetItem
            | RpcId::SetItems
            | RpcId::SetTileItems
            | RpcId::ClearItems
            | RpcId::SetLiquid
            | RpcId::SetLiquids
            | RpcId::SetTileLiquids
            | RpcId::ClearLiquids
    )
}

pub fn read_input_call(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
    tech_node_exists: &impl Fn(
        crate::ctype::ContentKey,
        &World,
        &UnitWorld,
        &UnitFrameContext<'_, '_>,
    ) -> io::Result<bool>,
) -> io::Result<()> {
    let (player, call) = packet.read(|input| {
        let player = if !has_caller(packet.id) {
            None
        } else {
            match connection {
                Some(connection) => frame.services.net.connections.get(&connection).unwrap().player,
                None => {
                    let id = input.read_i32()?;
                    frame.players.player_group.contains(id).then_some(id)
                }
            }
        };
        let call = match packet.id {
            RpcId::TileConfig => InputCall::TileConfig {
                build: read_building(input, world)?,
                value: read_config(input, world, units, frame, tech_node_exists)?,
            },
            RpcId::TileTap => InputCall::TileTap {
                tile: world.tile_at(input.read_i32()?).map(|tile| tile.pos()),
            },
            RpcId::RotateBlock => InputCall::RotateBlock {
                build: read_building(input, world)?,
                direction: input.read_bool()?,
            },
            RpcId::UnitControl => InputCall::UnitControl {
                unit: player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules,
                    frame.services.player_units,
                )?,
            },
            RpcId::UnitClear => InputCall::UnitClear,
            RpcId::DropItem => InputCall::DropItem {
                angle: input.read_f32()?,
            },
            RpcId::CommandUnits => InputCall::CommandUnits {
                unit_ids: type_io::read_ints(input)?,
                build_target: read_building(input, world)?,
                unit_target: player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules,
                    frame.services.player_units,
                )?,
                pos_target: Some(type_io::read_vec2(input)?),
                queue_command: input.read_bool()?,
                final_batch: input.read_bool()?,
            },
            RpcId::CommandBuilding => InputCall::CommandBuilding {
                buildings: type_io::read_ints(input)?,
                target: Some(std::rc::Rc::new(std::cell::RefCell::new(
                    type_io::read_vec2(input)?,
                ))),
            },
            RpcId::SetUnitCommand => InputCall::SetUnitCommand {
                unit_ids: type_io::read_ints(input)?,
                // TypeIO.readCommand is a single unsigned byte; 255 is the
                // null sentinel (and does not consume a second byte).
                command: {
                    let id = input.read_u8()?;
                    (id != 255)
                        .then(|| world.unit_commands.get(id as usize).map(|command| command.id))
                        .flatten()
                },
            },
            RpcId::SetUnitStance => InputCall::SetUnitStance {
                unit_ids: type_io::read_ints(input)?,
                // TypeIO.readStance also uses one byte, mapping null and
                // out-of-range values to the built-in stop stance.
                stance: {
                    let id = input.read_u8()? as usize;
                    let id = if id == 255 || id >= world.unit_stances.all.len() {
                        crate::ai::UnitStance::STOP as usize
                    } else {
                        id
                    };
                    world.unit_stances.all.get(id).map(|stance| stance.id)
                },
                enable: input.read_bool()?,
            },
            RpcId::DeletePlans => InputCall::DeletePlans {
                positions: type_io::read_ints(input)?,
            },
            RpcId::AutoDoorToggle => InputCall::AutoDoorToggle {
                tile: world.tile_at(input.read_i32()?).map(|tile| tile.pos()),
                open: input.read_bool()?,
            },
            RpcId::RemoveQueueBlock => InputCall::RemoveQueueBlock {
                x: input.read_i32()?,
                y: input.read_i32()?,
                breaking: input.read_bool()?,
            },
            RpcId::SetItem => InputCall::SetItem {
                build: read_building(input, world)?,
                item: world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.id),
                amount: input.read_i32()?,
            },
            RpcId::SetItems => InputCall::SetItems {
                build: read_building(input, world)?,
                items: type_io::read_item_stacks(input)?,
            },
            RpcId::SetTileItems => InputCall::SetTileItems {
                item: world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.id),
                amount: input.read_i32()?,
                positions: type_io::read_ints(input)?,
            },
            RpcId::ClearItems => InputCall::ClearItems {
                build: read_building(input, world)?,
            },
            RpcId::SetLiquid => InputCall::SetLiquid {
                build: read_building(input, world)?,
                liquid: world
                    .liquids
                    .get(input.read_i16()? as usize)
                    .map(|liquid| liquid.id),
                amount: input.read_f32()?,
            },
            RpcId::SetLiquids => InputCall::SetLiquids {
                build: read_building(input, world)?,
                liquids: type_io::read_liquid_stacks(input)?,
            },
            RpcId::SetTileLiquids => InputCall::SetTileLiquids {
                liquid: world
                    .liquids
                    .get(input.read_i16()? as usize)
                    .map(|liquid| liquid.id),
                amount: input.read_f32()?,
                positions: type_io::read_ints(input)?,
            },
            RpcId::ClearLiquids => InputCall::ClearLiquids {
                build: read_building(input, world)?,
            },
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{} is not an input call", packet.schema().name),
                ));
            }
        };
        Ok((player, call))
    })?;
    let player_reference = player.map(|player| frame.players.player(player).reference.clone());
    input_body(frame, world, units, combat, player, &call)?;
    if let Some(connection) = connection {
        if packet.schema().forward {
            let forwarded = encode_call(
                frame,
                world,
                units,
                player_reference.as_ref().map(|player| player.id()),
                &call,
                true,
            )?;
            frame.services.net.forward_rpc(connection, &forwarded)?;
        }
    }
    Ok(())
}

/// Generated Call order: local body first, then direction-specific serialization.
pub fn call_input(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    call: InputCall,
) -> io::Result<()> {
    call_input_detached(frame, world, units, combat, player, call, None)
}

/// MobileInput.tap sends a textless location ping. A client presents the
/// marker only on receipt of the server's forwarded PingLocation.
pub fn call_ping_location(
    frame: &mut UnitFrameContext<'_, '_>,
    actor: EntityId,
    x: f32,
    y: f32,
) -> io::Result<()> {
    if frame.services.net.server() {
        let mut decision = action(Some(actor), ActionType::PingLocation);
        decision.ping_x = x;
        decision.ping_y = y;
        if !allow_action(frame, &decision)? {
            return Err(ValidateException::io(
                actor,
                "Player was not allowed to ping a location.",
            ));
        }
    }
    if frame.services.net.invokes_locally(RpcId::PingLocation)
        && let Some(local) = frame.services.local_player_id
        && frame.players.player(actor).team == frame.players.player(local).team
    {
        let player = frame.players.player_mut(actor);
        player.ping_x = x;
        player.ping_y = y;
        player.ping_time = 1.0;
        player.ping_text = None;
    }
    if frame.services.net.transmits(RpcId::PingLocation) {
        let packet = RpcPacket::new(RpcId::PingLocation, |output| {
            if frame.services.net.server() {
                output.write_i32(actor)?;
            }
            output.write_f32(x)?;
            output.write_f32(y)?;
            type_io::write_string(output, None)
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

fn call_input_detached(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    call: InputCall,
    mut detached_unit: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    let player_reference = player.map(|player| frame.players.player(player).reference.clone());
    if frame.services.net.invokes_locally(call.id()) {
        if let InputCall::TileConfig { build, value } = &call {
            tile_config_body_detached(
                frame,
                world,
                units,
                combat,
                player,
                build.as_ref(),
                value,
                detached_unit.as_deref_mut(),
            )?;
        } else {
            input_body(frame, world, units, combat, player, &call)?;
        }
    }
    if frame.services.net.transmits(call.id()) {
        let packet = encode_call_detached(
            frame,
            world,
            units,
            player_reference.as_ref().map(|player| player.id()),
            &call,
            frame.services.net.server(),
            detached_unit.as_deref(),
        )?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn tile_config(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    build: Option<&BuildingRef>,
    value: &Object,
) -> io::Result<()> {
    tile_config_detached(frame, world, units, combat, player, build, value, None)
}

/// The generated TileConfig call while the original builder is being updated.
/// Its receiver may be in that builder's payload; it is never inserted into live maps.
pub fn tile_config_detached(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    build: Option<&BuildingRef>,
    value: &Object,
    detached_unit: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    call_input_detached(
        frame,
        world,
        units,
        combat,
        player,
        InputCall::TileConfig {
            build: build.cloned(),
            value: value.clone(),
        },
        detached_unit,
    )
}

/// Building.configure stores the last selected configuration before invoking Call.
pub fn building_configure(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    build: &BuildingRef,
    value: &Object,
) -> io::Result<()> {
    building_configure_detached(frame, world, units, combat, build, value, None)
}

pub fn building_configure_detached(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    build: &BuildingRef,
    value: &Object,
    detached_unit: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    let block = world
        .resolve_building_ref_with_detached(
            units,
            build,
            &[],
            detached_unit.as_deref().as_slice(),
            &[],
        )
        .block
        .clone();
    world.resolve_block_mut(&block).last_config =
        (!matches!(value, Object::Null)).then(|| std::rc::Rc::new(value.clone()));
    let player = frame.services.local_player_id;
    tile_config_detached(
        frame,
        world,
        units,
        combat,
        player,
        Some(build),
        value,
        detached_unit,
    )
}

/// Building.configureAny does not change lastConfig and passes a null player.
pub fn building_configure_any(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    build: &BuildingRef,
    value: &Object,
) -> io::Result<()> {
    building_configure_any_detached(frame, world, units, combat, build, value, None)
}

pub fn building_configure_any_detached(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    build: &BuildingRef,
    value: &Object,
    detached_unit: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    tile_config_detached(
        frame,
        world,
        units,
        combat,
        None,
        Some(build),
        value,
        detached_unit,
    )
}

pub fn call_unit_control(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    unit: Option<&UnitRef>,
) -> io::Result<()> {
    crate::input::remote_control::call_unit_control(frame, world, units, combat, player, unit)
}

pub fn call_unit_clear(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
) -> io::Result<()> {
    crate::input::remote_control::call_unit_clear(frame, world, units, combat, player)
}

fn read_building(input: &mut Reads<&[u8]>, world: &World) -> io::Result<Option<BuildingRef>> {
    Ok(world
        .build_at(input.read_i32()?)
        .map(|build| build.object_ref()))
}

/// TypeIO.readObject resolves configuration values as the packet is decoded.
/// The application supplies lookup of the actual UnlockableContent.techNode;
/// it is not inferred from registration or from a second research-node cache.
fn read_config(
    input: &mut Reads<&[u8]>,
    world: &World,
    units: &UnitWorld,
    frame: &UnitFrameContext<'_, '_>,
    tech_node_exists: &impl Fn(
        crate::ctype::ContentKey,
        &World,
        &UnitWorld,
        &UnitFrameContext<'_, '_>,
    ) -> io::Result<bool>,
) -> io::Result<Object> {
    type_io::read_object_net(input, world, units, frame.services.registry, &|key| {
        tech_node_exists(key, world, units, frame)
    })
}

fn has_caller(id: RpcId) -> bool {
    id.schema()
        .fields
        .first()
        .is_some_and(|field| field.type_ == RpcType::Player)
}

fn write_building(
    output: &mut Writes<Vec<u8>>,
    world: &World,
    units: &UnitWorld,
    build: Option<&BuildingRef>,
) -> io::Result<()> {
    output.write_i32(build.map_or(-1, |build| {
        world.resolve_building_ref(units, build, None).tile
    }))
}

fn encode_call(
    frame: &UnitFrameContext<'_, '_>,
    world: &World,
    units: &UnitWorld,
    player: Option<EntityId>,
    call: &InputCall,
    sending_server: bool,
) -> io::Result<RpcPacket> {
    encode_call_detached(frame, world, units, player, call, sending_server, None)
}

fn encode_call_detached(
    frame: &UnitFrameContext<'_, '_>,
    world: &World,
    units: &UnitWorld,
    player: Option<EntityId>,
    call: &InputCall,
    sending_server: bool,
    detached_unit: Option<&crate::entities::Unit>,
) -> io::Result<RpcPacket> {
    if let InputCall::UnitControl { unit } = call {
        return crate::input::remote_control::encode_unit_control(
            frame,
            world,
            units,
            player,
            unit.as_ref(),
            sending_server,
        );
    }
    if let InputCall::UnitClear = call {
        return crate::input::remote_control::encode_unit_clear(
            frame,
            world,
            units,
            player,
            sending_server,
        );
    }
    RpcPacket::new(call.id(), |output| {
        if sending_server && has_caller(call.id()) {
            output.write_i32(player.unwrap_or(-1))?;
        }
        match call {
            InputCall::TileConfig { build, value } => {
                output.write_i32(build.as_ref().map_or(-1, |reference| {
                    world
                        .resolve_building_ref_with_detached(
                            units,
                            reference,
                            &[],
                            detached_unit.as_slice(),
                            &[],
                        )
                        .tile
                }))?;
                type_io::write_object(output, value, &|reference| {
                    world
                        .resolve_building_ref_with_detached(
                            units,
                            reference,
                            &[],
                            detached_unit.as_slice(),
                            &[],
                        )
                        .tile
                })
            }
            InputCall::TileTap { tile } => output.write_i32(tile.unwrap_or(-1)),
            InputCall::RotateBlock { build, direction } => {
                write_building(output, world, units, build.as_ref())?;
                output.write_bool(*direction)
            }
            InputCall::UnitControl { .. } | InputCall::UnitClear => unreachable!(),
            InputCall::DropItem { angle } => output.write_f32(*angle),
            InputCall::CommandUnits {
                unit_ids,
                build_target,
                unit_target,
                pos_target,
                queue_command,
                final_batch,
            } => {
                type_io::write_ints(output, unit_ids)?;
                output.write_i32(build_target.as_ref().map_or(-1, |reference| {
                    world
                        .resolve_building_ref_with_detached(
                            units,
                            reference,
                            &[],
                            detached_unit.as_slice(),
                            &[],
                        )
                        .tile
                }))?;
                player_serialization::write_unit_reference_with_detached(
                    output,
                    unit_target.as_ref(),
                    world,
                    units,
                    frame.services.player_units,
                    detached_unit,
                )?;
                type_io::write_vec2(output, *pos_target)?;
                output.write_bool(*queue_command)?;
                output.write_bool(*final_batch)
            }
            InputCall::CommandBuilding { buildings, target } => {
                type_io::write_ints(output, buildings)?;
                type_io::write_vec2(output, target.as_ref().map(|target| *target.borrow()))
            }
            InputCall::SetUnitCommand { unit_ids, command } => {
                type_io::write_ints(output, unit_ids)?;
                output.write_u8(command.map_or(255, |id| id as u8))
            }
            InputCall::SetUnitStance {
                unit_ids,
                stance,
                enable,
            } => {
                type_io::write_ints(output, unit_ids)?;
                output.write_u8(stance.map_or(255, |id| id as u8))?;
                output.write_bool(*enable)
            }
            InputCall::DeletePlans { positions } => type_io::write_ints(output, positions),
            InputCall::AutoDoorToggle { tile, open } => {
                output.write_i32(tile.unwrap_or(-1))?;
                output.write_bool(*open)
            }
            InputCall::RemoveQueueBlock { x, y, breaking } => {
                output.write_i32(*x)?;
                output.write_i32(*y)?;
                output.write_bool(*breaking)
            }
            InputCall::SetItem {
                build,
                item,
                amount,
            } => {
                write_building(output, world, units, build.as_ref())?;
                type_io::write_content_id(output, *item)?;
                output.write_i32(*amount)
            }
            InputCall::SetItems { build, items } => {
                write_building(output, world, units, build.as_ref())?;
                type_io::write_item_stacks(output, items)
            }
            InputCall::SetTileItems {
                item,
                amount,
                positions,
            } => {
                type_io::write_content_id(output, *item)?;
                output.write_i32(*amount)?;
                type_io::write_ints(output, positions)
            }
            InputCall::ClearItems { build } | InputCall::ClearLiquids { build } => {
                write_building(output, world, units, build.as_ref())
            }
            InputCall::SetLiquid {
                build,
                liquid,
                amount,
            } => {
                write_building(output, world, units, build.as_ref())?;
                type_io::write_content_id(output, *liquid)?;
                output.write_f32(*amount)
            }
            InputCall::SetLiquids { build, liquids } => {
                write_building(output, world, units, build.as_ref())?;
                type_io::write_liquid_stacks(output, liquids)
            }
            InputCall::SetTileLiquids {
                liquid,
                amount,
                positions,
            } => {
                type_io::write_content_id(output, *liquid)?;
                output.write_f32(*amount)?;
                type_io::write_ints(output, positions)
            }
        }
    })
}

fn input_body(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    call: &InputCall,
) -> io::Result<()> {
    match call {
        InputCall::TileConfig { build, value } => {
            tile_config_body(frame, world, units, combat, player, build.as_ref(), value)
        }
        InputCall::TileTap { tile } => {
            if let Some(tile) = tile {
                frame.fire_combat_event(
                    world,
                    units,
                    combat,
                    &mut TapEvent {
                        player,
                        tile: *tile,
                    },
                    None,
                    None,
                    None,
                )?;
            }
            Ok(())
        }
        InputCall::RotateBlock { build, direction } => rotate_block_body(
            frame,
            world,
            units,
            combat,
            player,
            build.as_ref(),
            *direction,
        ),
        InputCall::UnitControl { unit } => crate::input::remote_control::unit_control(
            world,
            units,
            combat,
            frame,
            player,
            unit.as_ref(),
        ),
        InputCall::UnitClear => {
            crate::input::remote_control::unit_clear(world, units, combat, frame, player)
        }
        InputCall::DropItem { angle } => {
            let Some(player) = player else {
                return Ok(());
            };
            let player = frame.players.player(player);
            let Some(reference) = &player.unit else {
                return Ok(());
            };
            let unit = units.resolve_ref(world, reference, None);
            if frame.services.net.server() && unit.stack.amount <= 0 {
                return Err(ValidateException::io(
                    player.id,
                    "Player cannot drop an item.",
                ));
            }
            if !frame.services.headless {
                let effect = frame.effects.find("dropItem").unwrap().id;
                frame.effects.create(
                    crate::entities::effect::EffectSpawn {
                        effect,
                        x: unit.x,
                        y: unit.y,
                        rotation: *angle,
                        color: Color::WHITE,
                        data: Some(std::rc::Rc::new(crate::entities::effect::ItemEffectData {
                            item: unit.stack.item,
                        })),
                        parent: None,
                    },
                    frame.services.effect_viewport.unwrap(),
                    false,
                    frame.services.settings.get_bool_or("effects", true),
                    &world.timers,
                    |_| None,
                );
            }
            units.resolve_ref_mut(world, reference, None).clear_item();
            Ok(())
        }
        InputCall::CommandUnits {
            unit_ids,
            build_target,
            unit_target,
            pos_target,
            queue_command,
            final_batch,
        } => command_units_body(
            frame,
            world,
            units,
            player,
            unit_ids,
            build_target.as_ref(),
            unit_target.as_ref(),
            *pos_target,
            *queue_command,
            *final_batch,
        ),
        InputCall::CommandBuilding { buildings, target } => command_building_body(
            frame,
            world,
            units,
            combat,
            player,
            buildings,
            target.as_ref(),
        ),
        InputCall::SetUnitCommand { unit_ids, command } => {
            set_unit_command_body(frame, world, units, player, unit_ids, *command)
        }
        InputCall::SetUnitStance {
            unit_ids,
            stance,
            enable,
        } => set_unit_stance_body(frame, world, units, player, unit_ids, *stance, *enable),
        InputCall::DeletePlans { positions } => {
            if frame.services.net.server() {
                let mut action = action(player, ActionType::RemovePlanned);
                action.plans = Some(positions);
                if !allow_action(frame, &action)? {
                    return Err(ValidateException::io(player, "Player cannot remove plans."));
                }
            }
            if let Some(player) = player {
                let team = frame.players.player(player).team;
                frame
                    .state
                    .teams
                    .get_mut(team)
                    .plans
                    .borrow_mut()
                    .retain(|plan| {
                        let mut plan = plan.borrow_mut();
                        if positions.iter().any(|position| {
                            Point2::unpack(*position) == Point2::new(plan.x as i32, plan.y as i32)
                        }) {
                            plan.removed = true;
                            false
                        } else {
                            true
                        }
                    });
            }
            Ok(())
        }
        InputCall::AutoDoorToggle { tile, open } => {
            crate::world::blocks::defense::runtime::DefenseRuntime::auto_door_toggle(
                world, units, combat, frame, *tile, *open,
            )
        }
        InputCall::RemoveQueueBlock { x, y, breaking } => {
            let player = frame
                .players
                .player(frame.services.local_player_id.unwrap());
            if !player.dead(world, units) {
                player
                    .unit_mut(world, units)
                    .unwrap()
                    .remove_build(*x, *y, *breaking);
            }
            Ok(())
        }
        InputCall::SetItem {
            build,
            item,
            amount,
        } => {
            if let Some(build) = build {
                if let Some(items) = &mut world.resolve_building_ref_mut(units, build, None).items {
                    items.set(item.unwrap(), *amount);
                }
            }
            Ok(())
        }
        InputCall::SetItems { build, items } => {
            if let Some(build) = build {
                if let Some(module) = &mut world.resolve_building_ref_mut(units, build, None).items
                {
                    for stack in items {
                        module.set(stack.item, stack.amount);
                    }
                }
            }
            Ok(())
        }
        InputCall::SetTileItems {
            item,
            amount,
            positions,
        } => {
            for &position in positions {
                if let Some(build) = world.build_at_mut(position) {
                    if let Some(items) = &mut build.items {
                        items.set(item.unwrap(), *amount);
                    }
                }
            }
            Ok(())
        }
        InputCall::ClearItems { build } => {
            if let Some(build) = build {
                if let Some(items) = &mut world.resolve_building_ref_mut(units, build, None).items {
                    items.clear();
                }
            }
            Ok(())
        }
        InputCall::SetLiquid {
            build,
            liquid,
            amount,
        } => {
            if let Some(build) = build {
                if let Some(liquids) =
                    &mut world.resolve_building_ref_mut(units, build, None).liquids
                {
                    liquids.set(liquid.unwrap(), *amount);
                }
            }
            Ok(())
        }
        InputCall::SetLiquids { build, liquids } => {
            if let Some(build) = build {
                if let Some(module) =
                    &mut world.resolve_building_ref_mut(units, build, None).liquids
                {
                    for stack in liquids {
                        module.set(stack.liquid, stack.amount);
                    }
                }
            }
            Ok(())
        }
        InputCall::SetTileLiquids {
            liquid,
            amount,
            positions,
        } => {
            for &position in positions {
                if let Some(build) = world.build_at_mut(position) {
                    if let Some(liquids) = &mut build.liquids {
                        liquids.set(liquid.unwrap(), *amount);
                    }
                }
            }
            Ok(())
        }
        InputCall::ClearLiquids { build } => {
            if let Some(build) = build {
                if let Some(liquids) =
                    &mut world.resolve_building_ref_mut(units, build, None).liquids
                {
                    liquids.clear();
                }
            }
            Ok(())
        }
    }
}

fn action<'a>(player: Option<EntityId>, action_type: ActionType) -> PlayerAction<'a> {
    PlayerAction {
        player,
        action_type,
        tile: None,
        block: None,
        rotation: 0,
        config: None,
        item: None,
        item_amount: 0,
        unit: None,
        payload: None,
        plans: None,
        unit_ids: None,
        unit_command: None,
        building_positions: None,
        ping_text: None,
        ping_x: 0.0,
        ping_y: 0.0,
    }
}

fn allow_action(
    frame: &mut UnitFrameContext<'_, '_>,
    action: &PlayerAction<'_>,
) -> io::Result<bool> {
    let connection = action.player.and_then(|player| {
        frame
            .services
            .net
            .connections
            .values()
            .find(|session| session.player == Some(player))
            .map(|session| session.id)
    });
    let local = action
        .player
        .is_none_or(|player| frame.players.player(player).local);
    let uuid = connection
        .map(|id| frame.services.net.connections.reference(id).borrow().uuid.clone())
        .unwrap_or_default();
    match frame.services.net_server.admins.allow_action(
        &uuid,
        local,
        action,
        now_millis(),
        frame.state.tick as f32,
        frame.services.settings,
    ) {
        ActionDecision::Allowed => Ok(true),
        ActionDecision::Denied { message, kick } => {
            if let Some(connection) = connection {
                if let Some(message) = message {
                    frame.services.net.send_rpc_to(
                        connection,
                        &RpcPacket::new(RpcId::SendMessage, |output| {
                            type_io::write_string(output, Some(&message))
                        })?,
                    )?;
                }
                if let Some((message, duration)) = kick {
                    let session = frame.services.net.connections.reference(connection);
                    let (uuid, address) = {
                        let session = session.borrow();
                        (session.uuid.clone(), session.address.clone())
                    };
                    frame.services.net_server.admins.handle_kicked(
                        &uuid,
                        &address,
                        duration,
                        now_millis(),
                    );
                    frame.services.net.kick_message(connection, &message)?;
                    frame.services.net_server.admins.save();
                }
            }
            Ok(false)
        }
    }
}

fn can_interact(
    frame: &UnitFrameContext<'_, '_>,
    world: &World,
    units: &UnitWorld,
    player: Option<EntityId>,
    build: &BuildingRef,
) -> bool {
    can_interact_detached(frame, world, units, player, build, None)
}

fn can_interact_detached(
    frame: &UnitFrameContext<'_, '_>,
    world: &World,
    units: &UnitWorld,
    player: Option<EntityId>,
    build: &BuildingRef,
    detached_unit: Option<&crate::entities::Unit>,
) -> bool {
    player.is_none_or(|player| {
        Teams::can_interact(
            frame.players.player(player).team,
            world
                .resolve_building_ref_with_detached(
                    units,
                    build,
                    &[],
                    detached_unit.as_slice(),
                    &[],
                )
                .team,
        )
    }) || frame.state.rules.editor
}

fn tile_config_body(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    build: Option<&BuildingRef>,
    value: &Object,
) -> io::Result<()> {
    tile_config_body_detached(frame, world, units, combat, player, build, value, None)
}

fn tile_config_body_detached(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    build: Option<&BuildingRef>,
    value: &Object,
    mut detached_unit: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    let Some(build) = build else {
        if frame.services.net.server() {
            return Err(ValidateException::io(player, "building is null"));
        }
        return Ok(());
    };
    if frame.services.net.server() {
        let mut action = action(player, ActionType::Configure);
        action.tile = Some(
            world
                .resolve_building_ref_with_detached(
                    units,
                    build,
                    &[],
                    detached_unit.as_deref().as_slice(),
                    &[],
                )
                .tile,
        );
        action.config = (!matches!(value, Object::Null)).then_some(value);
        if !can_interact_detached(frame, world, units, player, build, detached_unit.as_deref())
            || !allow_action(frame, &action)?
        {
            let player = player.unwrap();
            let connection = frame
                .services
                .net
                .connections
                .values()
                .find(|connection| connection.player == Some(player))
                .map(|connection| connection.id);
            if let Some(connection) = connection {
                let value =
                    crate::world::building_configuration::configuration_for_reference_detached(
                        world,
                        units,
                        build,
                        &[],
                        detached_unit.as_deref().as_slice(),
                    )?;
                let undo = encode_call_detached(
                    frame,
                    world,
                    units,
                    Some(player),
                    &InputCall::TileConfig {
                        build: Some(build.clone()),
                        value,
                    },
                    true,
                    detached_unit.as_deref(),
                )?;
                frame.services.net.send_rpc_to(connection, &undo)?;
            }
            if !frame.players.player(player).local {
                return Err(ValidateException::io(
                    player,
                    "Player cannot configure a tile.",
                ));
            }
            return Ok(());
        }
    }
    if let Some(player) = player {
        world
            .resolve_building_ref_mut_with_detached(
                units,
                build,
                None,
                detached_unit.as_deref_mut(),
                None,
            )
            .update_last_access(frame.players.player(player));
    }
    let by = player.and_then(|player| {
        let player = frame.players.player(player);
        if player.unit.as_ref().is_none_or(|reference| {
            !units
                .resolve_ref(world, reference, detached_unit.as_deref())
                .is_valid()
        }) {
            None
        } else {
            player.unit.clone()
        }
    });
    crate::world::building_configuration::configured_parts_detached(
        world,
        units,
        combat,
        frame,
        build,
        by.as_ref(),
        value,
        detached_unit.as_deref_mut(),
    )?;
    frame.fire_combat_event(
        world,
        units,
        combat,
        &mut ConfigEvent {
            tile: build.id(),
            player,
            value: value.clone(),
        },
        detached_unit,
        None,
        None,
    )
}

fn rotate_block_body(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    build: Option<&BuildingRef>,
    direction: bool,
) -> io::Result<()> {
    let Some(build) = build else {
        return Ok(());
    };
    let next = (world.resolve_building_ref(units, build, None).rotation
        + if direction { 1 } else { -1 })
    .rem_euclid(4);
    if frame.services.net.server() {
        let mut action = action(player, ActionType::Rotate);
        action.tile = Some(world.resolve_building_ref(units, build, None).tile);
        action.rotation = next;
        if !can_interact(frame, world, units, player, build) || !allow_action(frame, &action)? {
            return Err(ValidateException::io(
                player,
                "Player cannot rotate a block.",
            ));
        }
    }
    let building = world.resolve_building_ref_mut(units, build, None);
    if let Some(player) = player {
        building.update_last_access(frame.players.player(player));
    }
    let previous = building.rotation;
    building.rotation = next;
    crate::world::building_configuration::update_proximity_parts(
        world, units, combat, frame, build,
    )?;
    let building = world.resolve_building_ref_mut(units, build, None);
    building.no_sleep();
    let (x, y, block) = (building.x, building.y, building.block.clone());
    frame.emit_position_effect(
        world,
        "rotateBlock",
        x,
        y,
        world.resolve_block(&block).size as f32,
        Color::WHITE,
    );
    if !frame.services.headless {
        combat.events.push(CombatEvent::Sound {
            name: "blockRotate".into(),
            x,
            y,
            pitch: 1.0 + world.rng.range(0.1),
            volume: 1.0,
        });
    }
    let unit = player.and_then(|player| frame.players.player(player).unit_id());
    frame.fire_combat_event(
        world,
        units,
        combat,
        &mut BuildRotateEvent {
            build: build.id(),
            unit,
            previous,
        },
        None,
        None,
        None,
    )
}

fn command_building_body(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: Option<EntityId>,
    positions: &[i32],
    target: Option<&CommandPositionRef>,
) -> io::Result<()> {
    let (Some(player), Some(target)) = (player, target) else {
        return Ok(());
    };
    let player_reference = frame.players.player(player).reference.clone();
    if frame.services.net.server() {
        let mut action = action(Some(player), ActionType::CommandBuilding);
        action.building_positions = Some(positions);
        if !allow_action(frame, &action)? {
            return Err(ValidateException::io(
                player,
                "Player cannot command buildings.",
            ));
        }
    }
    for &position in positions {
        let Some(reference) = world.tile_at(position).and_then(|tile| tile.build.clone()) else {
            continue;
        };
        let building = world.resolve_building_ref(units, &reference, None);
        if building.team != frame.players.resolve_handle(&player_reference).team
            || !crate::input::command_selection_queries::is_commandable_building(
                world,
                building,
                &frame.state.rules,
            )
        {
            continue;
        }
        crate::world::command_building::on_command(world, units, &reference, target);
        world
            .resolve_building_ref_mut_with_detached(units, &reference, None, None, None)
            .update_last_access(frame.players.resolve_handle(&player_reference));
        let local = frame
            .services
            .local_player_id
            .is_some_and(|id| frame.players.player(id).reference.ptr_eq(&player_reference));
        if !frame.state.is_paused() && local {
            let position = *target.borrow();
            frame.emit_position_effect(
                world,
                "moveCommand",
                position.x,
                position.y,
                0.0,
                Color::WHITE,
            );
        }
        frame.fire_combat_event(
            world,
            units,
            combat,
            &mut BuildingCommandEvent {
                player: player_reference.clone(),
                building: reference,
                position: target.clone(),
            },
            None,
            None,
            None,
        )?;
    }
    Ok(())
}

fn command_units_body(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    player: Option<EntityId>,
    ids: &[i32],
    build_target: Option<&BuildingRef>,
    unit_target: Option<&UnitRef>,
    pos_target: Option<Vec2>,
    queue_command: bool,
    final_batch: bool,
) -> io::Result<()> {
    let Some(player) = player else {
        return Ok(());
    };
    let player_reference = frame.players.player(player).reference.clone();
    if frame.services.net.server() {
        let mut action = action(Some(player), ActionType::CommandUnits);
        action.unit_ids = Some(ids);
        if !allow_action(frame, &action)? {
            return Err(ValidateException::io(
                player,
                "Player cannot command units.",
            ));
        }
    }
    let team_target = match build_target {
        Some(build) => Some(CommandTarget::Building(build.clone())),
        None => unit_target.map(|unit| CommandTarget::Unit(unit.clone())),
    };
    let target_as_vec = match &team_target {
        Some(CommandTarget::Building(reference)) => {
            let build = world.resolve_building_ref(units, reference, None);
            Vec2::new(build.x, build.y)
        }
        Some(CommandTarget::Unit(reference)) => {
            let unit = units.resolve_ref(world, reference, None);
            Vec2::new(unit.x, unit.y)
        }
        None => pos_target.unwrap(),
    };
    let queued = queued_command(units, frame.players, &player_reference, target_as_vec);
    let mut any_commanded_target = false;
    frame.fire_trigger(
        world,
        units,
        if team_target.is_some() {
            Trigger::UnitCommandAttack
        } else {
            Trigger::UnitCommandPosition
        },
    )?;

    for &id in ids {
        let Some(reference) = units.unit_ref(id) else {
            continue;
        };
        let player_team = frame.players.resolve_handle(&player_reference).team;
        let unit = units.resolve_ref(world, &reference, None);
        if unit.team != player_team || queued.borrow().ids.contains(&id) {
            continue;
        }
        let Some(ControllerState::Command(ai)) = units.controller_ref(world, &reference) else {
            continue;
        };
        let move_command = ai.command.is_none()
            || world.unit_commands[ai.current_command() as usize].switch_to_move;
        let definition = units.unit_type_ref(unit.type_id);
        let mut controller = units.take_controller_ref(world, &reference).unwrap();
        let ControllerState::Command(ai) = &mut *controller else {
            unreachable!()
        };
        if move_command {
            ai.command(
                UnitCommand::MOVE,
                units.resolve_ref_mut(world, &reference, None),
                &definition,
            );
        }
        let can_target = match &team_target {
            Some(CommandTarget::Building(target)) => {
                world.resolve_building_ref(units, target, None).team != player_team
                    && definition.target_ground
            }
            Some(CommandTarget::Unit(target)) => {
                let target = units.resolve_ref(world, target, None);
                target.team != player_team
                    && target.check_target(definition.target_air, definition.target_ground)
            }
            None => false,
        };
        if can_target {
            any_commanded_target = true;
            let target = team_target.as_ref().unwrap().clone();
            if queue_command {
                ai.queue_world(
                    CommandPosition::Target(target),
                    units.resolve_ref(world, &reference, None),
                    world,
                    &world.unit_commands,
                );
            } else {
                ai.command_queue.clear();
                ai.command_target_forwarded(target);
            }
        } else if let Some(position) = pos_target {
            if queue_command {
                ai.queue_world(
                    CommandPosition::Position(position),
                    units.resolve_ref(world, &reference, None),
                    world,
                    &world.unit_commands,
                );
            } else {
                ai.command_queue.clear();
                ai.command_position_forwarded_world(
                    position,
                    units.resolve_ref(world, &reference, None),
                    world,
                    &world.unit_commands,
                );
            }
        }
        units
            .resolve_ref_mut(world, &reference, None)
            .last_commanded = Some(
            frame
                .players
                .resolve_handle(&player_reference)
                .colored_name(),
        );
        if ai.command_queue.is_empty() {
            ai.group = None;
        }
        units.put_controller_ref(world, &reference, controller);
        let mut batch = queued.borrow_mut();
        batch.ids.insert(id);
        batch.units.push(reference);
    }

    if final_batch {
        let mut groups = [None; crate::asyncs::physics_process::LAYERS];
        let commanded = units.ai.queued_commands.remove(&player_reference).unwrap();
        for reference in &commanded.borrow().units {
            let Some(ControllerState::Command(ai)) = units.controller_ref(world, reference) else {
                continue;
            };
            if ai.command_queue.is_empty() && ids.len() > 1 {
                let unit = units.resolve_ref(world, reference, None);
                let layer = unit.collision_layer(units.unit_type(unit.type_id));
                let layer = if layer == -1 { 0 } else { layer as usize };
                let group = *groups[layer].get_or_insert_with(|| {
                    let index = units.ai.groups.len();
                    units.ai.groups.push(crate::ai::UnitGroup::default());
                    index
                });
                units.ai.groups[group].units.push(reference.clone());
                let Some(ControllerState::Command(ai)) =
                    units.controller_ref_mut(world, reference, None)
                else {
                    unreachable!()
                };
                ai.group = Some(group);
            }
        }
        for (layer, group) in groups.into_iter().enumerate() {
            if let Some(index) = group {
                let mut group = units.ai.groups.remove(index);
                group.calculate_formation(target_as_vec, layer as i32, world, units);
                units.ai.groups.insert(index, group);
            }
        }
    }

    let local = frame
        .services
        .local_player_id
        .is_some_and(|id| frame.players.player(id).reference.ptr_eq(&player_reference));
    if !ids.is_empty() && local && !frame.state.is_paused() {
        let (effect, position) = if any_commanded_target {
            let position = match team_target.as_ref().unwrap() {
                CommandTarget::Building(reference) => {
                    let build = world.resolve_building_ref(units, reference, None);
                    Vec2::new(build.x, build.y)
                }
                CommandTarget::Unit(reference) => {
                    let unit = units.resolve_ref(world, reference, None);
                    Vec2::new(unit.x, unit.y)
                }
            };
            ("attackCommand", position)
        } else {
            ("moveCommand", pos_target.unwrap())
        };
        frame.emit_position_effect(world, effect, position.x, position.y, 0.0, Color::WHITE);
    }
    Ok(())
}

fn queued_command(
    units: &mut UnitWorld,
    players: &PlayerWorld,
    player: &EntityHandle,
    target: Vec2,
) -> Rc<RefCell<QueuedCommand>> {
    let batches = &mut units.ai.queued_commands;
    if !batches.contains_key(player) {
        batches.retain(|owner, _| players.resolve_handle(owner).added);
    }
    let queued = batches.entry(player.clone()).or_default();
    let mut batch = queued.borrow_mut();
    if batch.target != target {
        batch.target = target;
        batch.units.clear();
        batch.ids.clear();
    }
    queued.clone()
}

fn set_unit_stance_body(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    player: Option<EntityId>,
    ids: &[i32],
    stance: Option<ContentId>,
    enable: bool,
) -> io::Result<()> {
    let (Some(player), Some(stance)) = (player, stance) else {
        return Ok(());
    };
    if frame.services.net.server() {
        let mut action = action(Some(player), ActionType::CommandUnits);
        action.unit_ids = Some(ids);
        if !allow_action(frame, &action)? {
            return Err(ValidateException::io(
                player,
                "Player cannot command units.",
            ));
        }
    }
    let player = frame.players.player(player);
    for &id in ids {
        let Some(reference) = units.unit_ref(id) else {
            continue;
        };
        let unit = units.resolve_ref(world, &reference, None);
        if unit.team != player.team {
            continue;
        }
        let Some(ControllerState::Command(ai)) = units.controller_ref(world, &reference) else {
            continue;
        };
        let definition = units.unit_type(unit.type_id);
        let allowed = definition.allow_stance(
            unit,
            Some(&world.unit_commands[ai.current_command() as usize]),
            world,
            stance,
        );
        let Some(mut controller) = units.take_controller_ref(world, &reference) else {
            unreachable!()
        };
        let ControllerState::Command(ai) = &mut *controller else {
            unreachable!()
        };
        let stance = &world.unit_stances.all[stance as usize];
        let toggle = stance.toggle;
        if stance.id == UnitStance::STOP {
            ai.clear_commands();
        } else if allowed {
            ai.set_stance_enabled(stance, !toggle || enable);
        }
        units.put_controller_ref(world, &reference, controller);
        units
            .resolve_ref_mut(world, &reference, None)
            .last_commanded = Some(player.colored_name());
    }
    Ok(())
}

fn set_unit_command_body(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    player: Option<EntityId>,
    ids: &[i32],
    command: Option<ContentId>,
) -> io::Result<()> {
    let (Some(player), Some(command)) = (player, command) else {
        return Ok(());
    };
    if frame.services.net.server() {
        let mut action = action(Some(player), ActionType::CommandUnits);
        action.unit_ids = Some(ids);
        action.unit_command = Some(command);
        if !allow_action(frame, &action)? {
            return Err(ValidateException::io(
                player,
                "Player cannot command units.",
            ));
        }
    }
    let player = frame.players.player(player);
    for &id in ids {
        let Some(reference) = units.unit_ref(id) else {
            continue;
        };
        let unit = units.resolve_ref(world, &reference, None);
        let definition = units.unit_type_ref(unit.type_id);
        if unit.team != player.team || !definition.allow_command(command) {
            continue;
        }
        let Some(ControllerState::Command(ai)) = units.controller_ref(world, &reference) else {
            continue;
        };
        let reset = world.unit_commands[command as usize].reset_target
            || world.unit_commands[ai.current_command() as usize].reset_target;
        let Some(mut controller) = units.take_controller_ref(world, &reference) else {
            unreachable!()
        };
        let ControllerState::Command(ai) = &mut *controller else {
            unreachable!()
        };
        let unit = units.resolve_ref_mut(world, &reference, None);
        ai.command(command, unit, &definition);
        if reset {
            ai.target_pos = None;
            ai.attack_target = None;
        }
        unit.last_commanded = Some(player.colored_name());
        let mut available = Vec::new();
        definition.get_unit_stances(
            units.resolve_ref(world, &reference, None),
            Some(&world.unit_commands[ai.current_command() as usize]),
            world,
            &mut available,
        );
        for stance in &world.unit_stances.all {
            if ai.has_stance(Some(stance.id)) && !available.contains(&stance.id) {
                ai.disable_stance(stance.id);
            }
        }
        units.put_controller_ref(world, &reference, controller);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::{math::Rand, settings::Settings},
        core::{
            Logic,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
        },
        entities::Unit,
        game::{Universe, team::{CRUX, SHARDED}},
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::UnitType,
        world::{Block, BlockClass, BlockStore},
    };

    fn simulation() -> Logic {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        Logic::new(World::new(blocks, 0, 0), vec![], 1)
    }

    #[test]
    fn command_units_batches_isolate_players_and_skip_repeated_ids_before_queueing() -> io::Result<()> {
        let mut logic = simulation();
        let mut settings = Settings::new();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut Net::default(),
            net_server: &mut NetServer::new(Administration::load(&settings)?, true),
            net_client: None,
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &Default::default(),
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let frame = &mut UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };
        let world = &mut logic.world;
        let units = &mut logic.units;
        world.resize(16, 16);
        world.unit_commands = UnitCommand::load_all(&mut Default::default()).unwrap();
        let first = frame.players.create();
        let second = frame.players.create();
        frame.players.add(first);
        frame.players.add(second);
        let second_handle = frame.players.player(second).reference.clone();
        let mut definition = UnitType::new(0, "unit");
        definition.commands.push(UnitCommand::MOVE);
        let mut random = Rand::new(0);
        for id in 1..=6 {
            let mut unit = Unit::new(id, &definition, if id == 6 { CRUX } else { SHARDED });
            unit.added = true;
            unit.x = id as f32 * 8.0;
            units.ai.command_mut(&mut unit, &definition, 0.0, &mut random);
            units.unit_group.add(unit.unit_ref());
            units.units.insert(id, unit);
        }
        units.unit_types.insert(0, definition.into());
        let target = units.units[&6].unit_ref();
        let order = |frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
                     owner, ids: &[i32], last| {
            command_units_body(
                frame, world, units, Some(owner), ids, None, Some(&target),
                Some(Vec2::new(50.0, 4.0)), true, last,
            )
        };
        order(frame, world, units, first, &[3, 3, 6, 99, 1], false)?;
        order(frame, world, units, second, &[4], false)?;
        order(frame, world, units, first, &[1, 2], true)?;
        assert_eq!(units.ai.queued_commands.len(), 1);
        assert_eq!(units.ai.queued_commands[&second_handle].borrow().units, [units.units[&4].unit_ref()]);
        assert_eq!(units.ai.groups.len(), 1);
        assert_eq!(units.ai.groups[0].units, [3, 1, 2].map(|id| units.units[&id].unit_ref()));
        for id in [3, 1, 2] {
            let ControllerState::Command(ai) = &units.ai.controllers[&id] else {
                unreachable!()
            };
            assert!(ai.command_queue.is_empty());
            assert_eq!(ai.attack_target, Some(CommandTarget::Unit(target.clone())));
        }

        // The live target moved between chunks; the original tap is unchanged.
        units.units.get_mut(&6).unwrap().x += 8.0;
        order(frame, world, units, second, &[5, 4], true)?;
        assert!(units.ai.queued_commands.is_empty());
        assert_eq!(units.ai.groups[1].units, [units.units[&5].unit_ref()]);
        let ControllerState::Command(ai) = &units.ai.controllers[&4] else {
            unreachable!()
        };
        assert_eq!(ai.command_queue, [CommandPosition::Target(CommandTarget::Unit(target))]);
        Ok(())
    }

    #[test]
    fn command_units_batches_survive_reset_and_prune_departed_players_on_new_owner() {
        let mut logic = simulation();
        let id = logic.players.create();
        logic.players.add(id);
        let owner = logic.players.player(id).reference.clone();
        let peer = logic.players.create();
        logic.players.add(peer);
        let other = logic.players.player(peer).reference.clone();
        let target = Vec2::new(40.0, 24.0);
        let unit = Unit::new(17, &UnitType::new(0, "unit"), SHARDED);
        let object = unit.object_id;
        {
            let batch = queued_command(&mut logic.units, &logic.players, &owner, target);
            batch.borrow_mut().units.push(unit.unit_ref());
            batch.borrow_mut().ids.insert(unit.id);
        }
        logic.units.retain_removed(unit);
        queued_command(&mut logic.units, &logic.players, &other, target);
        logic.reset_with_unload(
            |logic| {
                logic.players.remove(id, &mut logic.world, &mut logic.units, &logic.state.rules)
                    .map_err(io::Error::other)
            },
            |_| Ok(()),
            |_| Ok(()),
            |_, _| Ok(()),
        ).unwrap();
        let replacement = logic.players.create_pending(id);
        logic.players.add_pending(&replacement);
        logic.players.collect_retired();
        queued_command(&mut logic.units, &logic.players, &other, Vec2::ZERO);
        assert!(logic.units.ai.queued_commands.contains_key(&owner));
        crate::world::retained_objects::collect(&mut logic.world, &mut logic.units);
        assert!(logic.units.retired_units.contains_key(&object));
        let fresh = queued_command(&mut logic.units, &logic.players, &replacement, target);
        assert!(fresh.borrow().ids.is_empty());
        assert!(!logic.units.ai.queued_commands.contains_key(&owner));
        assert!(logic.units.ai.queued_commands.contains_key(&other));
        crate::world::retained_objects::collect(&mut logic.world, &mut logic.units);
        assert!(!logic.units.retired_units.contains_key(&object));
    }
}
