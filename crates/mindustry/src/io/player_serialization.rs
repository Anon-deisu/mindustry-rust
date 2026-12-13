// Source: annotations/src/main/java/mindustry/annotations/entity/EntityIO.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: annotations/src/main/resources/classids.properties
// Source: annotations/src/main/resources/revisions/PlayerComp/0.json
// Source: annotations/src/main/resources/revisions/PlayerComp/1.json
// Source: annotations/src/main/resources/revisions/PlayerComp/2.json
// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/entities/comp/PosComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/io/TypeIO.java
//! Generated Player serialization, separate from the generated Unit layouts.
//! The outer entity ID/class byte and PlayerWorld membership belong to the caller.

use super::{
    data::{Reads, Writes},
    type_io,
};
use crate::{
    ContentId, EntityId, TilePosition,
    arc::math::Mathf,
    content::ContentRegistry,
    core::World,
    ctype::ContentType,
    entities::{UnitWorld, comp::player_comp::Player, unit_ref::UnitRef},
    game::Rules,
    type_::UnitEntityKind,
};
use std::io::{self, Read, Write};

pub const PLAYER_CLASS_ID: u8 = 12;
pub const PLAYER_REVISION: i16 = 2;
pub const PLAYER_MANUAL_SYNC_FLOATS: usize = 2;

/// Object operations required by TypeIO's BlockUnit wire tag.
///
/// Implementations dispatch the canonical building's ControlBlock behavior;
/// `None` means the source's non-ControlBlock case, not an unported family.
/// No replacement Player, Unit, or building may be created by the codec.
pub trait PlayerUnitResolver {
    /// `((BlockUnitc) unit).tile().pos()`, including retained building objects.
    fn block_unit_tile(
        &self,
        world: &World,
        units: &UnitWorld,
        unit: &UnitRef,
    ) -> io::Result<TilePosition>;

    /// `building instanceof ControlBlock cont ? cont.unit() : null`.
    /// The building ID has already been resolved through `world.build(tilePos)`.
    fn control_block_unit(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        building: EntityId,
        rules: &Rules,
    ) -> io::Result<Option<UnitRef>>;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Admin,
    Boosting,
    Color,
    LastCommand,
    MouseX,
    MouseY,
    Name,
    SelectedBlock,
    SelectedRotation,
    Shooting,
    Team,
    Typing,
    Unit,
    X,
    Y,
}

// EntityIO sorts the non-transient fields by their Java names. Revision 1 adds
// lastCommand; revision 2 adds selectedBlock and selectedRotation in this order.
const FIELDS: [Field; 15] = [
    Field::Admin,
    Field::Boosting,
    Field::Color,
    Field::LastCommand,
    Field::MouseX,
    Field::MouseY,
    Field::Name,
    Field::SelectedBlock,
    Field::SelectedRotation,
    Field::Shooting,
    Field::Team,
    Field::Typing,
    Field::Unit,
    Field::X,
    Field::Y,
];

impl Field {
    fn present(self, revision: i16, sync: bool) -> bool {
        match self {
            Self::LastCommand => revision >= 1 && !sync,
            Self::SelectedBlock | Self::SelectedRotation => revision >= 2,
            _ => true,
        }
    }
}

/// Player.write: revision short followed by the latest generated field layout.
/// EntityComp.beforeWrite/afterRead have empty bodies for Player; write does not
/// call beforeWrite itself, just as the generated Java method does not.
pub fn write_player(
    player: &Player,
    world: &World,
    units: &UnitWorld,
    output: &mut dyn Write,
    resolver: &dyn PlayerUnitResolver,
) -> io::Result<()> {
    let mut output = Writes::new(output);
    output.write_i16(PLAYER_REVISION)?;
    write_fields(player, world, units, &mut output, resolver, false)
}

/// Player.read: revisions 0, 1 and 2. Fields absent from an older revision keep
/// their current values. Reading does not invoke Player.afterSync or set_unit.
pub fn read_player(
    player: &mut Player,
    world: &mut World,
    units: &mut UnitWorld,
    input: &mut dyn Read,
    rules: &Rules,
    resolver: &mut dyn PlayerUnitResolver,
) -> io::Result<()> {
    read_player_mapped(player, world, units, input, rules, resolver, None)
}

// NetworkIO reads its local Player before the content header. A Player in an
// entity chunk instead uses the same temporary content mapping as a Unit.
pub(super) fn read_player_mapped(
    player: &mut Player,
    world: &mut World,
    units: &mut UnitWorld,
    input: &mut dyn Read,
    rules: &Rules,
    resolver: &mut dyn PlayerUnitResolver,
    content: Option<(&super::save_version::ContentHeader, &ContentRegistry)>,
) -> io::Result<()> {
    let mut input = Reads::new(input);
    let revision = input.read_i16()?;
    match revision {
        0..=PLAYER_REVISION => read_fields(
            player, world, units, &mut input, rules, resolver, revision, false, content,
        ),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unknown revision '{revision}' for entity type 'PlayerComp'"),
        )),
    }
}

/// Player.writeSync: no revision and no @NoSync lastCommand field.
pub fn write_player_sync(
    player: &Player,
    world: &World,
    units: &UnitWorld,
    output: &mut dyn Write,
    resolver: &dyn PlayerUnitResolver,
) -> io::Result<()> {
    write_fields(
        player,
        world,
        units,
        &mut Writes::new(output),
        resolver,
        true,
    )
}

/// Player.readSync: consumes local-only fields without replacing local state,
/// records interpolation targets, then executes PlayerComp.afterSync.
pub fn read_player_sync(
    reference: &crate::entities::entity_pool::EntityHandle,
    logic: &mut crate::core::Logic,
    input: &mut dyn Read,
    now_millis: i64,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
) -> io::Result<()> {
    let player = logic.players.resolve_handle_mut(reference);
    begin_sync(player, now_millis);
    read_fields(
        player,
        &mut logic.world,
        &mut logic.units,
        &mut Reads::new(input),
        &logic.state.rules.borrow(),
        services.player_units,
        PLAYER_REVISION,
        true,
        None,
    )?;
    let mut frame = crate::core::runtime_context::UnitFrameContext {
        event_owners: crate::core::simulation_events::EventOwners::default(),
        detached_turrets: Vec::new(),
        weather: &mut logic.weather,
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    };
    Player::after_sync(
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        &mut frame,
        reference,
    )
}

fn write_fields(
    player: &Player,
    world: &World,
    units: &UnitWorld,
    output: &mut Writes<&mut dyn Write>,
    resolver: &dyn PlayerUnitResolver,
    sync: bool,
) -> io::Result<()> {
    for field in FIELDS {
        if !field.present(PLAYER_REVISION, sync) {
            continue;
        }
        match field {
            Field::Admin => output.write_bool(player.admin)?,
            Field::Boosting => output.write_bool(player.boosting)?,
            Field::Color => type_io::write_color(output, player.color)?,
            Field::LastCommand => {
                output.write_u8(player.last_command.map_or(255, |id| id as u8))?;
            }
            Field::MouseX => output.write_f32(player.mouse_x)?,
            Field::MouseY => output.write_f32(player.mouse_y)?,
            Field::Name => type_io::write_string(output, player.name.as_deref())?,
            Field::SelectedBlock => output.write_i16(player.selected_block.as_ref().map_or(-1, |block| block.id()))?,
            Field::SelectedRotation => output.write_i32(player.selected_rotation)?,
            Field::Shooting => output.write_bool(player.shooting)?,
            Field::Team => output.write_u8(player.team)?,
            Field::Typing => output.write_bool(player.typing)?,
            Field::Unit => {
                write_unit_reference(output, player.unit.as_ref(), world, units, resolver)?
            }
            Field::X => output.write_f32(player.x)?,
            Field::Y => output.write_f32(player.y)?,
        }
    }
    Ok(())
}

fn read_fields(
    player: &mut Player,
    world: &mut World,
    units: &mut UnitWorld,
    input: &mut Reads<&mut dyn Read>,
    rules: &Rules,
    resolver: &mut dyn PlayerUnitResolver,
    revision: i16,
    sync: bool,
    content: Option<(&super::save_version::ContentHeader, &ContentRegistry)>,
) -> io::Result<()> {
    let map = |kind: ContentType, id: ContentId| match content {
        Some((header, registry)) => header.map_id(registry, kind, id),
        None => Some(id),
    };
    let local = sync && player.local;
    for field in FIELDS {
        if !field.present(revision, sync) {
            continue;
        }
        match field {
            Field::Admin => player.admin = input.read_bool()?,
            Field::Boosting => {
                let value = input.read_bool()?;
                if !local {
                    player.boosting = value;
                }
            }
            Field::Color => player.color = type_io::read_color(input)?,
            Field::LastCommand => {
                let id = input.read_u8()?;
                player.last_command = if id == 255 {
                    None
                } else {
                    map(ContentType::UnitCommand, id as i16)
                        .and_then(|id| world.unit_commands.get(id as usize).map(|_| id))
                };
            }
            Field::MouseX => {
                let value = input.read_f32()?;
                if !local {
                    player.mouse_x = value;
                }
            }
            Field::MouseY => {
                let value = input.read_f32()?;
                if !local {
                    player.mouse_y = value;
                }
            }
            Field::Name => player.name = type_io::read_string(input)?,
            Field::SelectedBlock => {
                let id = input.read_i16()?;
                let value = map(ContentType::Block, id)
                    .and_then(|id| world.blocks.get(id as usize)).map(|block| block.reference());
                if !local {
                    player.selected_block = value;
                }
            }
            Field::SelectedRotation => {
                let value = input.read_i32()?;
                if !local {
                    player.selected_rotation = value;
                }
            }
            Field::Shooting => {
                let value = input.read_bool()?;
                if !local {
                    player.shooting = value;
                }
            }
            Field::Team => player.team = input.read_u8()?,
            Field::Typing => {
                let value = input.read_bool()?;
                if !local {
                    player.typing = value;
                }
            }
            Field::Unit => {
                player.unit = read_unit_reference(input, world, units, rules, resolver)?;
            }
            Field::X => {
                if !sync {
                    player.x = input.read_f32()?;
                } else if !local {
                    player.x_last = player.x;
                    player.x_target = input.read_f32()?;
                } else {
                    input.read_f32()?;
                    player.x_last = player.x;
                    player.x_target = player.x;
                }
            }
            Field::Y => {
                if !sync {
                    player.y = input.read_f32()?;
                } else if !local {
                    player.y_last = player.y;
                    player.y_target = input.read_f32()?;
                } else {
                    input.read_f32()?;
                    player.y_last = player.y;
                    player.y_target = player.y;
                }
            }
        }
    }
    Ok(())
}

/// TypeIO.writeUnit, shared by generated Player fields and Unit-valued RPCs.
pub fn write_unit_reference<W: Write>(
    output: &mut Writes<W>,
    reference: Option<&UnitRef>,
    world: &World,
    units: &UnitWorld,
    resolver: &dyn PlayerUnitResolver,
) -> io::Result<()> {
    write_unit_reference_with_detached(output, reference, world, units, resolver, None)
}

/// TypeIO.writeUnit during an update that temporarily holds the canonical Unit
/// outside its owning store. The detached value is the same object, not a copy.
pub fn write_unit_reference_with_detached<W: Write>(
    output: &mut Writes<W>,
    reference: Option<&UnitRef>,
    world: &World,
    units: &UnitWorld,
    resolver: &dyn PlayerUnitResolver,
    detached: Option<&crate::entities::Unit>,
) -> io::Result<()> {
    match reference {
        None => {
            output.write_u8(0)?;
            output.write_i32(0)
        }
        Some(reference) => {
            let unit = units.resolve_ref(world, reference, detached);
            if unit.entity_kind == UnitEntityKind::Block {
                output.write_u8(1)?;
                output.write_i32(resolver.block_unit_tile(world, units, reference)?)
            } else {
                output.write_u8(2)?;
                output.write_i32(unit.id)
            }
        }
    }
}

/// TypeIO.readUnit. Network IDs resolve only through the live unit group;
/// BlockUnit references are resolved through the actual ControlBlock provider.
pub fn read_unit_reference<R: Read>(
    input: &mut Reads<R>,
    world: &mut World,
    units: &mut UnitWorld,
    rules: &Rules,
    resolver: &mut dyn PlayerUnitResolver,
) -> io::Result<Option<UnitRef>> {
    let tag = input.read_u8()?;
    let id = input.read_i32()?;
    match tag {
        2 => Ok(units.unit_ref(id)),
        1 => {
            let building = world.build_at(id).map(|building| building.id);
            match building {
                Some(building) => resolver.control_block_unit(world, units, building, rules),
                None => Ok(None),
            }
        }
        // TypeIO.readUnit returns null both for tag 0 and for unknown tags,
        // after consuming the int in every case.
        _ => Ok(None),
    }
}

fn begin_sync(player: &mut Player, now_millis: i64) {
    if player.last_updated != 0 {
        player.update_spacing = now_millis.wrapping_sub(player.last_updated);
    }
    player.last_updated = now_millis;
}

/// Two FloatBuffer elements in the generated, alphabetically sorted order x/y.
/// The caller owns its FloatBuffer cursor; no revision or other fields appear.
pub fn write_player_sync_manual(player: &Player, buffer: &mut [f32; PLAYER_MANUAL_SYNC_FLOATS]) {
    buffer[0] = player.x;
    buffer[1] = player.y;
}

/// Manual synchronization does not apply SyncLocal and does not call afterSync.
pub fn read_player_sync_manual(
    player: &mut Player,
    buffer: &[f32; PLAYER_MANUAL_SYNC_FLOATS],
    now_millis: i64,
) {
    begin_sync(player, now_millis);
    player.x_last = player.x;
    player.x_target = buffer[0];
    player.y_last = player.y;
    player.y_target = buffer[1];
}

/// EntityIO.writeInterpolate for PosComp's unclamped linear x/y SyncFields.
pub fn interpolate_player(player: &mut Player, now_millis: i64) {
    if player.last_updated != 0 && player.update_spacing != 0 {
        let time_since_update = now_millis.wrapping_sub(player.last_updated) as f32;
        let alpha = Mathf::min(time_since_update / player.update_spacing as f32, 2.0);
        player.x = Mathf::lerp(player.x_last, player.x_target, alpha);
        player.y = Mathf::lerp(player.y_last, player.y_target, alpha);
    } else if player.last_updated != 0 {
        player.x = player.x_target;
        player.y = player.y_target;
    }
}

/// EntityProcess.snapSync resets last/current positions to the received targets.
pub fn snap_player_sync(player: &mut Player, now_millis: i64) {
    player.update_spacing = 16;
    player.last_updated = now_millis;
    player.x_last = player.x_target;
    player.x = player.x_target;
    player.y_last = player.y_target;
    player.y = player.y_target;
}

/// EntityProcess.snapInterpolation resets last/target positions to current ones.
pub fn snap_player_interpolation(player: &mut Player, now_millis: i64) {
    player.update_spacing = 16;
    player.last_updated = now_millis;
    player.x_last = player.x;
    player.x_target = player.x;
    player.y_last = player.y;
    player.y_target = player.y;
}
