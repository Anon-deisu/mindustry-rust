// Source: core/src/mindustry/input/InputHandler.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
// Source: core/src/mindustry/entities/Units.java:canInteract
//! The generated input calls share one decoder, local body and forwarding path.

use crate::{
    ContentId, EntityId, TilePosition,
    ai::{
        UnitStance,
        types::{ControllerState, command_ai::CommandPosition, command_target::CommandTarget},
        unit_command::UnitCommand,
    },
    arc::{graphics::Color, math::{Vec2, geom::Point2}},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitRef, UnitWorld},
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
    type_::{ItemStackArrayRef, LiquidRef, LiquidStack},
    world::{BuildingRef, command_building::CommandPositionRef},
};
use std::io;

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
    SetPlayerTeamEditor { team: crate::TeamId },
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
    RequestItem {
        build: Option<BuildingRef>,
        item: Option<crate::ctype::ContentRef>,
        amount: i32,
    },
    TransferInventory {
        build: Option<BuildingRef>,
    },
    TransferItemEffect {
        item: Option<crate::ctype::ContentRef>,
        x: f32,
        y: f32,
        to: Option<UnitRef>,
    },
    TransferItemToUnit {
        item: Option<crate::ctype::ContentRef>,
        x: f32,
        y: f32,
        to: Option<UnitRef>,
    },
    SetItem {
        build: Option<BuildingRef>,
        item: Option<crate::ctype::ContentRef>,
        amount: i32,
    },
    SetItems {
        build: Option<BuildingRef>,
        items: ItemStackArrayRef,
    },
    SetTileItems {
        item: Option<crate::ctype::ContentRef>,
        amount: i32,
        positions: Vec<i32>,
    },
    ClearItems {
        build: Option<BuildingRef>,
    },
    SetLiquid {
        build: Option<BuildingRef>,
        liquid: Option<LiquidRef>,
        amount: f32,
    },
    SetLiquids {
        build: Option<BuildingRef>,
        liquids: Vec<LiquidStack>,
    },
    SetTileLiquids {
        liquid: Option<LiquidRef>,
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
            Self::SetPlayerTeamEditor { .. } => RpcId::SetPlayerTeamEditor,
            Self::DropItem { .. } => RpcId::DropItem,
            Self::CommandUnits { .. } => RpcId::CommandUnits,
            Self::CommandBuilding { .. } => RpcId::CommandBuilding,
            Self::SetUnitCommand { .. } => RpcId::SetUnitCommand,
            Self::SetUnitStance { .. } => RpcId::SetUnitStance,
            Self::DeletePlans { .. } => RpcId::DeletePlans,
            Self::AutoDoorToggle { .. } => RpcId::AutoDoorToggle,
            Self::RemoveQueueBlock { .. } => RpcId::RemoveQueueBlock,
            Self::RequestItem { .. } => RpcId::RequestItem,
            Self::TransferInventory { .. } => RpcId::TransferInventory,
            Self::TransferItemEffect { .. } => RpcId::TransferItemEffect,
            Self::TransferItemToUnit { .. } => RpcId::TransferItemToUnit,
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
    crate::input::remote_payload::handles(id) || matches!(
        id,
        RpcId::TileConfig
            | RpcId::TileTap
            | RpcId::RotateBlock
            | RpcId::UnitControl
            | RpcId::UnitClear
            | RpcId::SetPlayerTeamEditor
            | RpcId::DropItem
            | RpcId::CommandUnits
            | RpcId::CommandBuilding
            | RpcId::SetUnitCommand
            | RpcId::SetUnitStance
            | RpcId::DeletePlans
            | RpcId::AutoDoorToggle
            | RpcId::RemoveQueueBlock
            | RpcId::RequestItem
            | RpcId::TransferInventory
            | RpcId::TransferItemEffect
            | RpcId::TransferItemToUnit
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
    tech_node_ref: &impl Fn(
        crate::ctype::ContentKey,
        &World,
        &UnitWorld,
        &UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<crate::content::TechNodeRef>>,
) -> io::Result<()> {
    if crate::input::remote_payload::handles(packet.id) {
        return crate::input::remote_payload::read_call(frame, world, units, combat, connection, packet);
    }
    let (player_reference, call) = packet.read(|input| {
        let player = if !has_caller(packet.id) {
            None
        } else {
            match connection {
                Some(connection) => frame.services.net.connections.get(&connection).unwrap().player
                    .map(|id| frame.players.player(id).reference.clone()),
                None if matches!(packet.id, RpcId::RequestItem | RpcId::TransferInventory) => {
                    match world.sync_entities.get_by_id(input.read_i32()?) {
                        Some(crate::entities::sync_group::SyncEntity::Player(actor)) => Some(actor),
                        None => None,
                        Some(_) => return Err(io::Error::new(io::ErrorKind::InvalidData,
                            "Item request caller is not a Player")),
                    }
                }
                None => {
                    let id = input.read_i32()?;
                    frame.players.player_group.contains(id).then(|| frame.players.player(id).reference.clone())
                }
            }
        };
        let call = match packet.id {
            RpcId::TileConfig => InputCall::TileConfig {
                build: read_building(input, world)?,
                value: read_config(input, world, units, frame, tech_node_ref)?,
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
                    &frame.state.rules.borrow(),
                    frame.services.player_units,
                )?,
            },
            RpcId::UnitClear => InputCall::UnitClear,
            RpcId::SetPlayerTeamEditor => InputCall::SetPlayerTeamEditor {
                team: crate::game::Team::get(i32::from(input.read_i8()?)).id,
            },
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
                    &frame.state.rules.borrow(),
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
            RpcId::SetUnitCommand => {
                let unit_ids = type_io::read_ints(input)?;
                let command_id = input.read_u8()?;
                InputCall::SetUnitCommand {
                    unit_ids,
                command: (command_id != u8::MAX)
                    .then(|| world.unit_commands.get(command_id as usize).map(|command| command.id()))
                    .flatten(),
                }
            }
            RpcId::SetUnitStance => {
                let unit_ids = type_io::read_ints(input)?;
                let stance_id = input.read_u8()?;
                InputCall::SetUnitStance {
                    unit_ids,
                    // TypeIO.readStance maps null and unknown IDs to the stop stance.
                    stance: Some(
                        world
                            .unit_stances
                            .all
                            .get(stance_id as usize)
                            .map(|stance| stance.id())
                            .unwrap_or(crate::ai::unit_stance::UnitStance::STOP),
                    ),
                    enable: input.read_bool()?,
                }
            }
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
            RpcId::RequestItem => InputCall::RequestItem {
                build: read_building(input, world)?,
                item: world.items.get(input.read_i16()? as usize).map(|item| item.reference()),
                amount: input.read_i32()?,
            },
            RpcId::TransferInventory => InputCall::TransferInventory {
                build: read_building(input, world)?,
            },
            RpcId::TransferItemEffect | RpcId::TransferItemToUnit => {
                let item = world.items.get(input.read_i16()? as usize).map(|item| item.reference());
                let x = input.read_f32()?;
                let y = input.read_f32()?;
                // Itemsc uses TypeIO.readEntity (Groups.sync), a single int without a Unit tag.
                let to = match world.sync_entities.get_by_id(input.read_i32()?) {
                    Some(crate::entities::sync_group::SyncEntity::Unit(unit)) => Some(unit),
                    None => None,
                    Some(_) => return Err(io::Error::new(io::ErrorKind::InvalidData,
                        "Item transfer target does not implement Itemsc")),
                };
                if packet.id == RpcId::TransferItemEffect {
                    InputCall::TransferItemEffect { item, x, y, to }
                } else {
                    InputCall::TransferItemToUnit { item, x, y, to }
                }
            }
            RpcId::SetItem => InputCall::SetItem {
                build: read_building(input, world)?,
                item: world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.reference()),
                amount: input.read_i32()?,
            },
            RpcId::SetItems => InputCall::SetItems {
                build: read_building(input, world)?,
                items: type_io::read_item_stacks(input, |id| world.items.get(id as usize).map(|item| item.reference()), &world.processors.registry.item_builtin_reference(crate::content::Items::COPPER))?,
            },
            RpcId::SetTileItems => InputCall::SetTileItems {
                item: world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.reference()),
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
                    .map(|liquid| liquid.reference()),
                amount: input.read_f32()?,
            },
            RpcId::SetLiquids => InputCall::SetLiquids {
                build: read_building(input, world)?,
                liquids: type_io::read_liquid_stacks(input, frame.services.registry)?,
            },
            RpcId::SetTileLiquids => InputCall::SetTileLiquids {
                liquid: world
                    .liquids
                    .get(input.read_i16()? as usize)
                    .map(|liquid| liquid.reference()),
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
    input_body(frame, world, units, combat, player_reference.as_ref(), &call)?;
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
            tile_config_body_detached(frame, world, units, combat, player,
                build.as_ref(), value, detached_unit.as_deref_mut())?;
        } else {
            input_body(frame, world, units, combat, player_reference.as_ref(), &call)?;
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
    call_input_detached(frame, world, units, combat, player,
        InputCall::TileConfig { build: build.cloned(), value: value.clone() }, detached_unit)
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
    let block = world.resolve_building_ref_with_detached(units, build, &[],
        detached_unit.as_deref().as_slice(), &[]).block.clone();
    world.resolve_block_mut(&block).last_config =
        (!matches!(value, Object::Null)).then(|| std::rc::Rc::new(value.clone()));
    let player = frame.services.local_player_id;
    tile_config_detached(frame, world, units, combat, player, Some(build), value, detached_unit)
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
    tile_config_detached(frame, world, units, combat, None, Some(build), value, detached_unit)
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
    tech_node_ref: &impl Fn(
        crate::ctype::ContentKey,
        &World,
        &UnitWorld,
        &UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<crate::content::TechNodeRef>>,
) -> io::Result<Object> {
    type_io::read_object_net(input, world, units, frame.services.registry, &|key| {
        tech_node_ref(key, world, units, frame)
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
                    world.resolve_building_ref_with_detached(units, reference, &[],
                        detached_unit.as_slice(), &[]).tile
                }))?;
                type_io::write_object(output, value, &|reference| {
                    world.resolve_building_ref_with_detached(
                        units, reference, &[], detached_unit.as_slice(), &[],
                    ).tile
                })
            }
            InputCall::TileTap { tile } => output.write_i32(tile.unwrap_or(-1)),
            InputCall::RotateBlock { build, direction } => {
                write_building(output, world, units, build.as_ref())?;
                output.write_bool(*direction)
            }
            InputCall::UnitControl { .. } | InputCall::UnitClear => unreachable!(),
            InputCall::SetPlayerTeamEditor { team } => output.write_u8(*team),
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
                    world.resolve_building_ref_with_detached(
                        units, reference, &[], detached_unit.as_slice(), &[],
                    ).tile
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
                output.write_u8(command.map_or(u8::MAX, |command| command as u8))
            }
            InputCall::SetUnitStance {
                unit_ids,
                stance,
                enable,
            } => {
                type_io::write_ints(output, unit_ids)?;
                output.write_u8(stance.map_or(u8::MAX, |stance| stance as u8))?;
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
            InputCall::TransferItemEffect { item, x, y, to }
            | InputCall::TransferItemToUnit { item, x, y, to } => {
                type_io::write_content_id(output, item.as_ref().map(|item| item.id()))?;
                output.write_f32(*x)?;
                output.write_f32(*y)?;
                output.write_i32(to.as_ref().map_or(-1, UnitRef::id))
            }
            InputCall::RequestItem { build, item, amount }
            | InputCall::SetItem { build, item, amount } => {
                write_building(output, world, units, build.as_ref())?;
                type_io::write_content_id(output, item.as_ref().map(|item| world.items.resolve(item).id()))?;
                output.write_i32(*amount)
            }
            InputCall::SetItems { build, items } => {
                write_building(output, world, units, build.as_ref())?;
                type_io::write_item_stacks(output, items, |item| world.items.resolve(item).id())
            }
            InputCall::SetTileItems {
                item,
                amount,
                positions,
            } => {
                type_io::write_content_id(output, item.as_ref().map(|item| world.items.resolve(item).id()))?;
                output.write_i32(*amount)?;
                type_io::write_ints(output, positions)
            }
            InputCall::TransferInventory { build }
            | InputCall::ClearItems { build } | InputCall::ClearLiquids { build } => {
                write_building(output, world, units, build.as_ref())
            }
            InputCall::SetLiquid {
                build,
                liquid,
                amount,
            } => {
                write_building(output, world, units, build.as_ref())?;
                type_io::write_content_id(output, liquid.as_ref().map(|liquid| liquid.id()))?;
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
                type_io::write_content_id(output, liquid.as_ref().map(|liquid| liquid.id()))?;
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
    caller: Option<&crate::entities::entity_pool::EntityHandle>,
    call: &InputCall,
) -> io::Result<()> {
    let player = caller.map(|actor| actor.id());
    match call {
        InputCall::TileConfig { build, value } => {
            tile_config_body(frame, world, units, combat, player, build.as_ref(), value)
        }
        InputCall::TileTap { tile } => {
            if let Some(tile) = tile {
                let mut event = TapEvent::new(
                    player.map(|id| frame.players.player(id).reference.clone()),
                    world.tile_at(*tile).unwrap().object_ref(),
                );
                frame.fire_combat_event(
                    world,
                    units,
                    combat,
                    &mut event,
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
        // HudFragment.setPlayerTeamEditor -> PlayerComp.team -> Unitc.team.
        InputCall::SetPlayerTeamEditor { team } => {
            let Some(id) = player.filter(|_| frame.state.is_editor()) else {
                return Ok(());
            };
            let actor = frame.players.player_mut(id);
            // BlockUnitComp.team only propagates a change from a bound proxy.
            // Keep the proxy registered while Building.changeTeam fires events.
            let building = match actor.unit(world, units) {
                Some(unit) if unit.entity_kind == crate::type_::UnitEntityKind::Block => {
                    let Some(tile) = units.unit_block_building(&unit.reference) else {
                        actor.team = *team;
                        return Ok(());
                    };
                    (unit.team != *team && world.resolve_building_ref(units, &tile, None).team != *team)
                        .then_some(tile)
                }
                _ => None,
            };
            actor.set_team(*team, world, units);
            if let Some(building) = building {
                crate::world::blocks::defense::block_unit_world::change_team(
                    world, combat, units, frame, &building, *team, true, None, None,
                )?;
            }
            Ok(())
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
            if frame.services.net.server() && unit.stack.borrow().amount <= 0 {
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
                            item: world.items.resolve(unit.stack.borrow().item.as_ref().unwrap()).id(),
                        })),
                        parent: None,
                    },
                    frame.services.effect_viewport.unwrap(),
                    false,
                    frame.services.settings.get_bool_or("effects", true),
                    &world.timers,
                    |_| None,
                    |random, sound, x, y, pitch, volume| {
                        frame.services.logic_sound_at(random, sound, x, y, pitch, volume, true);
                    },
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
            combat,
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
        InputCall::RequestItem { build, item, amount } => {
            let (Some(player_ref), Some(build)) = (caller, build) else { return Ok(()) };
            let actor = frame.players.resolve_handle(player_ref);
            let target = world.resolve_building_ref(units, build, None);
            if !Teams::can_interact(actor.team, target.team)
                || !crate::arc::math::Mathf::within(actor.x, actor.y, target.x, target.y,
                    crate::input::InputHandler::ITEM_TRANSFER_RANGE)
                || actor.dead(world, units) || *amount <= 0
            {
                return Ok(());
            }
            if frame.services.net.server() {
                let mut request = action(player, ActionType::WithdrawItem);
                request.tile = Some(target.tile);
                request.item = item.as_ref().map(|item| item.id());
                request.item_amount = *amount;
                if !can_interact(frame, world, units, player, build) || !allow_action(frame, &request)? {
                    return Err(ValidateException::io(player, "Player cannot request items."));
                }
            }
            let item = item.as_ref().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "requestItem requires an item")
            })?;
            let unit = frame.players.resolve_handle(player_ref).unit(world, units).unwrap();
            let accepted = unit.max_accepted(item, units.resolve_unit_type(unit.type_ref())).min(*amount);
            let to = unit.unit_ref();
            super::item_transfer_calls::take_items_ref(
                world, units, frame, build, item.clone(), accepted, &to, None,
            )?;
            let mut event = crate::game::event_type::WithdrawEvent::new(
                build.clone(), player_ref.clone(), item.clone(), *amount,
            );
            frame.fire_event(world, units, combat, &mut event, None, None)
        }
        InputCall::TransferInventory { build } => {
            let (Some(player_ref), Some(build)) = (caller, build) else { return Ok(()) };
            let actor = frame.players.resolve_handle(player_ref);
            let target = world.resolve_building_ref(units, build, None);
            if !crate::arc::math::Mathf::within(actor.x, actor.y, target.x, target.y,
                crate::input::InputHandler::ITEM_TRANSFER_RANGE)
                || target.items.is_none() || actor.dead(world, units)
                || !crate::world::blocks::distribution::stack_refs::allow_deposit(
                    world, target, &frame.state.rules.borrow(),
                )
            {
                return Ok(());
            }
            if frame.services.net.server() {
                let local = actor.local;
                let unit = actor.unit(world, units).unwrap();
                let mut deposit = action(player, ActionType::DepositItem);
                deposit.tile = Some(target.tile);
                deposit.item_amount = unit.stack.amount();
                deposit.item = unit.stack.borrow().item.as_ref().map(|item| item.id());
                let spacing = (frame.state.rules.borrow().item_deposit_cooldown * 1000.0 * 2.0) as i64;
                if deposit.item_amount <= 0 || !can_interact(frame, world, units, player, build)
                    || (!local && !frame.players.resolve_handle_mut(player_ref)
                        .item_deposit_rate.allow(now_millis(), spacing, 2))
                    || !allow_action(frame, &deposit)?
                {
                    return Err(ValidateException::io(player, "Player cannot transfer an item."));
                }
            }
            let unit = frame.players.resolve_handle(player_ref).unit(world, units).unwrap();
            let item = unit.stack.borrow().item.as_ref().unwrap().clone();
            let source = unit.unit_ref();
            let (amount, team, x, y) = (unit.stack.amount(), unit.team, unit.x, unit.y);
            let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                world, &crate::entities::UnitCombatAccess::new(units), frame, build,
                &item, amount, Some(team), None, None,
            );
            super::item_transfer_calls::transfer_item_to_ref(
                world, units, combat, frame, &source, item.clone(), accepted, x, y, build, None,
            )?;
            let mut event = crate::game::event_type::DepositEvent::new(
                build.clone(), player_ref.clone(), item, accepted,
            );
            frame.fire_event(world, units, combat, &mut event, None, None)
        }
        InputCall::TransferItemEffect { item, x, y, to }
        | InputCall::TransferItemToUnit { item, x, y, to } => {
            let Some(to) = to else { return Ok(()) };
            let item = item.as_ref().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "Item transfer requires an item")
            })?;
            crate::entities::comp::miner_comp::transfer_unit_item(
                world, units, frame, item.clone(), *x, *y, to.clone(),
                matches!(call, InputCall::TransferItemToUnit { .. }), None,
            );
            Ok(())
        }
        InputCall::SetItem {
            build,
            item,
            amount,
        } => {
            if let Some(build) = build {
                if let Some(items) = &mut world.resolve_building_ref_mut(units, build, None).items {
                    items.set(item.as_ref().unwrap(), *amount);
                }
            }
            Ok(())
        }
        InputCall::SetItems { build, items } => {
            if let Some(build) = build {
                if let Some(module) = &mut world.resolve_building_ref_mut(units, build, None).items
                {
                    for stack in items {
                        module.set(stack.borrow().item.as_ref().unwrap(), stack.amount());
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
                        items.set(item.as_ref().unwrap(), *amount);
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
                    liquids.set(liquid.as_ref().unwrap(), *amount);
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
                        module.set(&stack.liquid, stack.amount);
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
                        liquids.set(liquid.as_ref().unwrap(), *amount);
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

pub(crate) fn allow_action(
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
        .map(|id| frame.services.net.connections.get(&id).unwrap().uuid.clone())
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
                    let session = frame.services.net.connections.get(&connection).unwrap();
                    frame.services.net_server.admins.handle_kicked(
                        &session.uuid,
                        &session.address,
                        duration,
                        now_millis(),
                    );
                    drop(session);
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
            world.resolve_building_ref_with_detached(units, build, &[], detached_unit.as_slice(), &[]).team,
        )
    }) || frame.state.rules.borrow().editor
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
    let event_player = player.map(|id| frame.players.player(id).reference.clone());
    let Some(build) = build else {
        if frame.services.net.server() {
            return Err(ValidateException::io(player, "building is null"));
        }
        return Ok(());
    };
    if frame.services.net.server() {
        let mut action = action(player, ActionType::Configure);
        action.tile = Some(world.resolve_building_ref_with_detached(units, build, &[], detached_unit.as_deref().as_slice(), &[]).tile);
        action.config = (!matches!(value, Object::Null)).then_some(value);
        if !can_interact_detached(frame, world, units, player, build, detached_unit.as_deref()) || !allow_action(frame, &action)? {
            let player = player.unwrap();
            let connection = frame
                .services
                .net
                .connections
                .values()
                .find(|connection| connection.player == Some(player))
                .map(|connection| connection.id);
            if let Some(connection) = connection {
                let value = crate::world::building_configuration::configuration_for_reference_detached(
                    world, units, build, &[], detached_unit.as_deref().as_slice(),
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
            .resolve_building_ref_mut_with_detached(units, build, None, detached_unit.as_deref_mut(), None)
            .update_last_access(frame.players.player(player));
    }
    let by = player.and_then(|player| {
        let player = frame.players.player(player);
        if player.unit.as_ref().is_none_or(|reference| !units.resolve_ref(world, reference, detached_unit.as_deref()).is_valid()) {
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
        &mut ConfigEvent::new(build.clone(), event_player, value.clone()),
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
    let event_player = player.map(|id| frame.players.player(id).reference.clone());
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
        let pitch = 1.0 + world.rng.range(0.1);
        frame.services.sound_at(&mut world.rng, "blockRotate", x, y, pitch, 1.0);
    }
    let unit = event_player.as_ref().and_then(|player| frame.players.resolve_handle(player).unit.clone());
    frame.fire_combat_event(
        world,
        units,
        combat,
        &mut BuildRotateEvent::new(build.clone(), unit, previous),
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
            return Err(ValidateException::io(player, "Player cannot command buildings."));
        }
    }
    for &position in positions {
        let Some(reference) = world.tile_at(position).and_then(|tile| tile.build.clone()) else {
            continue;
        };
        let building = world.resolve_building_ref(units, &reference, None);
        if building.team != frame.players.resolve_handle(&player_reference).team
            || !crate::input::command_selection_queries::is_commandable_building(
                world, building, &frame.state.rules.borrow(),
            )
        {
            continue;
        }
        crate::world::command_building::on_command(world, units, &reference, target);
        world.resolve_building_ref_mut_with_detached(units, &reference, None, None, None)
            .update_last_access(frame.players.resolve_handle(&player_reference));
        let local = frame.services.local_player_id.is_some_and(|id| {
            frame.players.player(id).reference.ptr_eq(&player_reference)
        });
        if !frame.state.is_paused() && local {
            let position = *target.borrow();
            frame.emit_position_effect(
                world, "moveCommand", position.x, position.y, 0.0, Color::WHITE,
            );
        }
        frame.fire_combat_event(
            world,
            units,
            combat,
            &mut BuildingCommandEvent::new(player_reference.clone(), reference, target.clone()),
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
    combat: &mut CombatWorld,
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
            return Err(ValidateException::io(player, "Player cannot command units."));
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
    let bits = |value: f32| {
        if value.is_nan() { 0x7fc00000 } else { value.to_bits() }
    };
    let key = (bits(target_as_vec.x), bits(target_as_vec.y));
    let to_add = units.ai.queued_commands.entry(key).or_default().clone();
    let mut any_commanded_target = false;
    frame.fire_trigger(
        world,
        units,
        combat,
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
        if unit.team != player_team {
            continue;
        }
        let Some(ControllerState::Command(ai)) = units.controller_ref(world, &reference) else {
            continue;
        };
        let move_command = ai.command.is_none()
            || world.unit_commands[ai.current_command() as usize].switch_to_move;
        let mut controller = units.take_controller_ref(world, &reference).unwrap();
        let ControllerState::Command(ai) = &mut *controller else {
            unreachable!()
        };
        if move_command {
            units.with_unit_type_mut(world, &reference, None, |unit, definition| {
                ai.command(UnitCommand::MOVE, unit, definition);
            });
        }
        let unit = units.resolve_ref(world, &reference, None);
        let definition = units.resolve_unit_type(unit.type_ref());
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
        units.resolve_ref_mut(world, &reference, None).last_commanded =
            Some(frame.players.resolve_handle(&player_reference).colored_name());
        if ai.command_queue.is_empty() {
            ai.group = None;
        }
        units.put_controller_ref(world, &reference, controller);
        to_add.borrow_mut().push(reference);
    }

    if final_batch {
        let mut groups = [None; crate::asyncs::physics_process::LAYERS];
        let commanded = units.ai.queued_commands.remove(&key).unwrap();
        for reference in commanded.borrow().iter() {
            let Some(ControllerState::Command(ai)) = units.controller_ref(world, reference) else {
                continue;
            };
            if ai.command_queue.is_empty() && ids.len() > 1 {
                let unit = units.resolve_ref(world, reference, None);
                let layer = unit.collision_layer(units.resolve_unit_type(unit.type_ref()));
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

    let local = frame.services.local_player_id.is_some_and(|id| {
        frame.players.player(id).reference.ptr_eq(&player_reference)
    });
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
        let definition = units.resolve_unit_type(unit.type_ref());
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
        if stance.id() == UnitStance::STOP {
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
        let definition = units.resolve_unit_type(unit.type_ref());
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
        units.with_unit_type_mut(world, &reference, None, |unit, definition| {
            ai.command(command, unit, definition);
        });
        if reset {
            ai.target_pos = None;
            ai.attack_target = None;
        }
        units.resolve_ref_mut(world, &reference, None).last_commanded = Some(player.colored_name());
        let unit = units.resolve_ref(world, &reference, None);
        let definition = units.resolve_unit_type(unit.type_ref());
        let mut available = Vec::new();
        definition.get_unit_stances(
            units.resolve_ref(world, &reference, None),
            Some(&world.unit_commands[ai.current_command() as usize]),
            world,
            &mut available,
        );
        for stance in &world.unit_stances.all {
            if ai.has_stance(Some(stance.id())) && !available.contains(&stance.id()) {
                ai.disable_stance(stance.id());
            }
        }
        units.put_controller_ref(world, &reference, controller);
    }
    Ok(())
}
