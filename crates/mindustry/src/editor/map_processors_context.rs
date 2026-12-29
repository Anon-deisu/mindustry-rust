// Source: core/src/mindustry/editor/MapProcessorsDialog.java
// Source: core/src/mindustry/world/Tile.java (setNet)
//! The dialog retains original LogicBuild references, including between callbacks.
use crate::{
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    game::team,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    ui::dialogs::building_view,
    world::{BuildingRef, TileRef, blocks::logic::runtime::LogicState},
};
use std::io;

pub struct ProcessorInfo {
    pub building: BuildingRef,
    pub tag: Option<String>,
    pub icon_tag: u16,
    pub x: i32,
    pub y: i32,
}

pub fn processors(world: &World, units: &UnitWorld) -> Vec<BuildingRef> {
    let processor_block = world.block_ref(Blocks::WORLD_PROCESSOR);
    world
        .tiles
        .iter()
        .filter_map(|tile| {
            if tile.block != processor_block {
                return None;
            }
            let reference = tile.build.as_ref().unwrap();
            let building = world.resolve_building_ref(units, reference, None);
            (building.tile_ref() == &tile.object_ref()).then(|| reference.clone())
        })
        .collect()
}

pub fn processor_info(world: &World, units: &UnitWorld, reference: &BuildingRef) -> ProcessorInfo {
    let building = world.resolve_building_ref(units, reference, None);
    let LogicState::Processor(processor) = building_view::logic_state(world, units, reference)
    else {
        unreachable!("MapProcessorsDialog retains LogicBuild objects")
    };
    ProcessorInfo {
        building: reference.clone(),
        tag: processor.tag.as_deref().map(String::from_utf16_lossy),
        icon_tag: processor.icon_tag,
        x: building.tile_ref().x(),
        y: building.tile_ref().y(),
    }
}

pub fn set_icon(world: &mut World, units: &mut UnitWorld, reference: &BuildingRef, icon: u16) {
    use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
    with_building_ref(world, units, reference, |target, world, _| {
        let state = match target {
            BuildingRefTarget::Live(id) => world.processors.states.get_mut(&id).unwrap(),
            BuildingRefTarget::Payload(payload) => payload.logic.as_deref_mut().unwrap(),
        };
        let LogicState::Processor(processor) = state else {
            unreachable!("MapProcessorsDialog retains LogicBuild objects")
        };
        processor.icon_tag = icon;
    });
}

pub fn first_free_tile(world: &World) -> Option<TileRef> {
    // Tiles.array is the same y-major sequence as the original nested y/x loops.
    world
        .tiles
        .iter()
        .find(|tile| !world.resolve_block(&tile.block).synthetic())
        .map(|tile| tile.object_ref())
}

pub fn deletion_tile(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
) -> (TileRef, ContentRef) {
    let tile_ref = world
        .resolve_building_ref(units, reference, None)
        .tile_ref()
        .clone();
    let surrounded = [(1, 0), (0, 1), (-1, 0), (0, -1)]
        .into_iter()
        .all(
            |(dx, dy)| match world.tile(tile_ref.x() + dx, tile_ref.y() + dy) {
                Some(other) => {
                    let block = world.resolve_block(&other.block);
                    block.privileged || block.is_static()
                }
                None => true,
            },
        );
    let replacement = if surrounded {
        let floor = &world.resolve_tile(&tile_ref).floor;
        let wall = world.environment.floor(floor).unwrap().wall.clone();
        match wall {
            Some(wall) if world.environment.static_wall(&wall).is_some() => wall,
            _ => world.block_ref(Blocks::STONE_WALL),
        }
    } else {
        world.block_ref(Blocks::AIR)
    };
    (tile_ref, replacement)
}

/// Generated Call.setTile semantics: invoke the actual local Tile lifecycle, then encode.
pub fn set_net_tile(
    editor: &mut super::MapEditor,
    world: &mut World,
    tile: &TileRef,
    block: ContentRef,
    team: crate::TeamId,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::SetTile) {
        crate::net::tile_calls::apply_set_tile(
            editor,
            world,
            Some(tile),
            Some(block.clone()),
            team,
            0,
            combat,
            access,
            frame,
        )?;
    }
    if frame.services.net.transmits(RpcId::SetTile) {
        frame
            .services
            .net
            .send_rpc(&RpcPacket::new(RpcId::SetTile, |output| {
                output.write_i32(tile.pos())?;
                output.write_i16(world.resolve_block(&block).id)?;
                output.write_u8(team)?;
                output.write_i32(0)
            })?)?;
    }
    Ok(())
}

pub const ADD_TEAM: crate::TeamId = team::SHARDED;
pub const DELETE_TEAM: crate::TeamId = team::DERELICT;
