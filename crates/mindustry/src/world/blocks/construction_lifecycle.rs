// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidVoid.java
//! Original synchronous construction virtual callbacks.
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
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
use std::{
    cell::{Ref, RefMut},
    io,
};

fn bridge_definition<'a>(world: &'a World, block: &ContentRef) -> Option<Ref<'a, ItemBridge>> {
    Ref::filter_map(
        world
            .logistics
            .definitions
            .get(&block.object_id())?
            .borrow(),
        |definition| match definition {
            LogisticsBlock::ItemBridge(v) => Some(v),
            LogisticsBlock::BufferedItemBridge(v) => Some(&v.bridge),
            LogisticsBlock::LiquidBridge(v) => Some(&v.bridge),
            _ => None,
        },
    )
    .ok()
}
fn bridge_definition_mut<'a>(world: &'a World, block: &ContentRef) -> RefMut<'a, ItemBridge> {
    RefMut::map(
        world.logistics.definitions[&block.object_id()].borrow_mut(),
        |definition| match definition {
            LogisticsBlock::ItemBridge(v) => v,
            LogisticsBlock::BufferedItemBridge(v) => &mut v.bridge,
            LogisticsBlock::LiquidBridge(v) => &mut v.bridge,
            _ => unreachable!(),
        },
    )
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
    block: &ContentRef,
    a: &TileRef,
    b: &TileRef,
    detached: Option<&Unit>,
) -> bool {
    let config = bridge_definition(world, block).unwrap();
    let a = world.resolve_tile(a);
    let b = world.resolve_tile(b);
    let ab = world.resolve_block(&a.block);
    let bb = world.resolve_block(&b.block);
    let ad = bridge_definition(world, &a.block);
    let bd = bridge_definition(world, &b.block);
    let range = if config.link_same_type {
        config.range
    } else {
        ad.as_ref()
            .map_or(config.range, |d| d.range)
            .max(bd.as_ref().map_or(config.range, |d| d.range))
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
        b.block == a.block && &a.block == block
    } else {
        ad.is_some() && bd.is_some()
    };
    if !(same_type || (ad.is_none() && &b.block == block)) {
        return false;
    }
    let team = |tile: &crate::world::Tile| {
        tile.build
            .as_ref()
            .map_or(crate::game::team::DERELICT, |reference| {
                resolve_building(world, access, reference, detached, None).team
            })
    };
    if team(a) != team(b) && &a.block == block {
        return false;
    }
    bridge_state(world, access, b.build.as_ref().unwrap(), detached).link != a.pos()
}

/// ItemBridge.findLink is shared by drawPlace and playerPlaced.
fn find_bridge_link(
    world: &World,
    access: &UnitCombatAccess<'_>,
    block: &ContentRef,
    definition: &ItemBridge,
    x: i32,
    y: i32,
    detached: Option<&Unit>,
) -> Option<TileRef> {
    let current = world.tile(x, y)?.object_ref();
    let last = definition.last_build.as_ref()?;
    let old_tile = resolve_building(world, access, last, detached, None).tile_ref();
    (bridge_link_valid(world, access, block, &current, old_tile, detached)
        && old_tile != &current
        && bridge_state(world, access, last, detached).link == -1)
        .then(|| old_tile.clone())
}

/// The held ItemBridge's range remains visible even without a link target.
pub fn bridge_placement(
    world: &World,
    access: &UnitCombatAccess<'_>,
    block: &ContentRef,
    x: i32,
    y: i32,
) -> Option<(i32, Option<TileRef>)> {
    let definition = bridge_definition(world, block)?;
    let link = find_bridge_link(world, access, block, &definition, x, y, None);
    Some((definition.range, link))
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
    let block = building.block.clone();
    let own_tile = building.tile_ref().clone();
    let Some(definition) = bridge_definition(world, &block) else {
        return Ok(());
    };
    let tile = world.resolve_tile(&own_tile);
    let link = find_bridge_link(
        world, access, &block, &definition, tile.x as i32, tile.y as i32, detached.as_deref(),
    );
    drop(definition);
    if let Some(link) = link {
        if bridge_link_valid(world, access, &block, &own_tile, &link, detached.as_deref()) {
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
    bridge_definition_mut(world, &block).last_build = Some(receiver.clone());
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
    let block = building.block.clone();
    let is_core = world
        .logistics
        .definitions
        .get(&block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)));
    let team = building.team;
    if is_core {
        frame
            .state
            .teams
            .register_core(team, receiver.clone(), &frame.state.rules.borrow());
    }
    if world.resolve_block(&block).subclass.as_deref() == Some("LiquidVoid") {
        crate::world::blocks::sandbox::LiquidVoid::placed(resolve_building_mut(
            world,
            access,
            receiver,
            detached.as_deref_mut(),
            None,
        ));
    }
    crate::world::blocks::defense::turrets::runtime::TurretRuntime::placed_ref(
        world,
        receiver,
        access,
        detached.as_deref_mut(),
    );
    crate::world::blocks::defense::runtime::DefenseRuntime::build_turret_placed_ref(
        world, receiver, access, detached.as_deref_mut(),
    );
    Ok(())
}

pub fn place_ended(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    block: &ContentRef,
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
