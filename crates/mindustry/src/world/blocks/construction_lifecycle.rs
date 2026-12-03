// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidVoid.java
//! Original synchronous construction virtual callbacks.
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, unit_ref::UnitRef},
    io::type_io::Object,
    world::{
        BuildingRef, TileRef,
        blocks::{
            defense::block_unit_world::{resolve_building, resolve_building_mut},
            distribution::{
                ItemBridge, ItemBridgeBuild,
                runtime::{LogisticsBlock, LogisticsState},
                state_refs,
            },
        },
    },
};
use std::io;

fn bridge_definition(world: &World, block: ContentId) -> Option<&ItemBridge> {
    match world.logistics.definitions.get(&block)? {
        LogisticsBlock::ItemBridge(v) => Some(v),
        LogisticsBlock::BufferedItemBridge(v) => Some(&v.bridge),
        LogisticsBlock::LiquidBridge(v) => Some(&v.bridge),
        _ => None,
    }
}
fn bridge_definition_mut(world: &mut World, block: ContentId) -> &mut ItemBridge {
    match world.logistics.definitions.get_mut(&block).unwrap() {
        LogisticsBlock::ItemBridge(v) => v,
        LogisticsBlock::BufferedItemBridge(v) => &mut v.bridge,
        LogisticsBlock::LiquidBridge(v) => &mut v.bridge,
        _ => unreachable!(),
    }
}
fn bridge_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached: Option<&'a Unit>,
) -> &'a ItemBridgeBuild {
    match state_refs::state(world, access, reference, detached, None).unwrap() {
        LogisticsState::ItemBridge(v) | LogisticsState::LiquidBridge(v) => v,
        LogisticsState::BufferedItemBridge(v) => &v.bridge,
        _ => unreachable!(),
    }
}
/// ItemBridge.linkValid operates on original Tile objects, not positions in the new grid.
fn bridge_link_valid(
    world: &World,
    access: &UnitCombatAccess<'_>,
    block: ContentId,
    a: &TileRef,
    b: &TileRef,
    detached: Option<&Unit>,
) -> bool {
    let config = bridge_definition(world, block).unwrap();
    let a = world.resolve_tile(a);
    let b = world.resolve_tile(b);
    let ab = world.block(a.block);
    let bb = world.block(b.block);
    let ad = bridge_definition(world, a.block);
    let bd = bridge_definition(world, b.block);
    let range = if config.link_same_type {
        config.range
    } else {
        ad.map_or(config.range, |d| d.range)
            .max(bd.map_or(config.range, |d| d.range))
    };
    if !ItemBridge::positions_valid(a.x as i32, a.y as i32, b.x as i32, b.y as i32, range) {
        return false;
    }
    if !config.link_same_type
        && !(ab.has_items && bb.has_items)
        && !(ab.has_liquids && bb.has_liquids)
    {
        return false;
    }
    let same_type = if config.link_same_type {
        b.block == a.block && a.block == block
    } else {
        ad.is_some() && bd.is_some()
    };
    if !(same_type || (ad.is_none() && b.block == block)) {
        return false;
    }
    let team = |tile: &crate::world::Tile| {
        tile.build
            .as_ref()
            .map_or(crate::game::team::DERELICT, |reference| {
                resolve_building(world, access, reference, detached, None).team
            })
    };
    if team(a) != team(b) && a.block == block {
        return false;
    }
    bridge_state(world, access, b.build.as_ref().unwrap(), detached).link != a.pos()
}

pub fn player_placed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    _config: Option<&Object>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    // Building.playerPlaced is empty in the original source.
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let block = building.block;
    let own_tile = building.tile_ref().clone();
    let Some(definition) = bridge_definition(world, block) else {
        return Ok(());
    };
    let last = definition.last_build.clone();
    let tile = world.resolve_tile(&own_tile);
    let current_tile = world
        .tile(tile.x as i32, tile.y as i32)
        .map(|t| t.object_ref());
    let link = if let (Some(current), Some(last)) = (current_tile, last) {
        let old_tile = resolve_building(world, access, &last, detached.as_deref(), None)
            .tile_ref()
            .clone();
        if bridge_link_valid(
            world,
            access,
            block,
            &current,
            &old_tile,
            detached.as_deref(),
        ) && old_tile != current
            && bridge_state(world, access, &last, detached.as_deref()).link == -1
        {
            Some(old_tile)
        } else {
            None
        }
    } else {
        None
    };
    if let Some(link) = link {
        if bridge_link_valid(world, access, block, &own_tile, &link, detached.as_deref()) {
            let target = world.tile_build_ref(&link).unwrap();
            let link_pos = world.resolve_tile(&link).pos();
            let building = resolve_building(world, access, receiver, detached.as_deref(), None);
            if bridge_state(world, access, receiver, detached.as_deref()).link != link_pos
                && !building.proximity.contains(&target)
            {
                let value = Object::Integer(world.resolve_tile(&own_tile).pos());
                crate::net::input_calls::building_configure_detached(
                    frame,
                    world,
                    access.world,
                    combat,
                    &target,
                    &value,
                    detached.as_deref_mut(),
                )?;
            }
        }
    }
    bridge_definition_mut(world, block).last_build = Some(receiver.clone());
    Ok(())
}

pub fn placed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    crate::world::blocks::power::placement_callbacks::placed(
        world,
        combat,
        access,
        frame,
        receiver,
        detached.as_deref_mut(),
    )?;
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let block = building.block;
    let is_core = matches!(
        world.logistics.definitions.get(&block),
        Some(LogisticsBlock::Core(_))
    );
    let team = building.team;
    if is_core {
        frame
            .state
            .teams
            .register_core(team, receiver.clone(), &frame.state.rules);
    }
    if world.block(block).subclass.as_deref() == Some("LiquidVoid") {
        crate::world::blocks::sandbox::LiquidVoid::placed(
            resolve_building_mut(world,access,receiver,detached.as_deref_mut(),None));
    }
    crate::world::blocks::defense::turrets::runtime::TurretRuntime::placed_ref(
        world,
        receiver,
        access,
        detached.as_deref_mut(),
    );
    Ok(())
}

pub fn place_ended(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    block: ContentId,
    tile: &TileRef,
    _builder: Option<&UnitRef>,
    rotation: i32,
    config: Option<&Object>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    let value = match config {
        Some(Object::Integer(value)) => Some(*value),
        _ => None,
    };
    crate::world::blocks::environment::runtime::EnvironmentRuntime::place_ended_ref(
        world,
        block,
        tile,
        rotation,
        value,
        combat,
        access,
        frame,
        detached.as_deref_mut(),
    )?;
    crate::world::blocks::defense::turrets::runtime::TurretRuntime::place_ended_ref(
        world,
        block,
        tile,
        access,
        detached.as_deref_mut(),
    );
    Ok(())
}
