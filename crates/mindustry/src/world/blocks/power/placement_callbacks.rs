// Source: core/src/mindustry/world/blocks/power/PowerNode.java
use crate::ai::block_indexer::BuildingIndexContext;
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use crate::{
    TeamId,
    ctype::ContentRef,
    arc::math::Rect,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitWorld},
    io::type_io::Object,
    world::{
        BuildingRef, TILE_SIZE, TileRef,
        blocks::{
            defense::block_unit_world::resolve_building, distribution::runtime::LogisticsBlock,
        },
        edges,
    },
};
use std::{cell::{Ref, RefCell}, collections::BTreeSet, io};

// The original PowerNode static scratch is shared across nested callbacks. Each
// borrow ends before configureAny, so a reentrant placed call sees the same data.
#[derive(Default)]
struct PlacementScratch {
    max_range: f32,
    builds: Vec<BuildingRef>,
    graphs: BTreeSet<i32>,
    returned: i32,
}
thread_local! { static SCRATCH: RefCell<PlacementScratch> = RefCell::new(PlacementScratch::default()); }

/// PowerNode.graphs is an original static ObjectSet<PowerGraph>. Its current
/// integer projection still retains those exact graph bodies until next clear.
pub(crate) fn visit_retained_graphs(mut visit: impl FnMut(i32)) {
    SCRATCH.with(|scratch| {
        for &id in &scratch.borrow().graphs {
            visit(id);
        }
    });
}

/// PowerNodeBuild.created: called before Building.created, including loaded nodes.
pub fn created(world: &World, block: &ContentRef) {
    if let Some(node) = node_definition(world, block) {
        SCRATCH.with(|value| {
            let mut value = value.borrow_mut();
            if node.autolink && node.laser_range > value.max_range {
                value.max_range = node.laser_range;
            }
        });
    }
}

fn node_definition<'a>(world: &'a World, block: &ContentRef) -> Option<Ref<'a, super::PowerNode>> {
    let definition = world.logistics.definitions.get(&block.object_id())?;
    Ref::filter_map(definition.borrow(), LogisticsBlock::power_node).ok()
}

fn is_node(world: &World, block: &ContentRef) -> bool {
    node_definition(world, block).is_some()
}
fn overlaps(world: &World, x: f32, y: f32, tile: &TileRef, block: &ContentRef, range: f32) -> bool {
    let tile = world.resolve_tile(tile);
    let block = world.resolve_block(block);
    let cx = tile.worldx() + block.offset;
    let cy = tile.worldy() + block.offset;
    let width = block.size as f32 * TILE_SIZE;
    let half = width / 2.0;
    let left = cx - half;
    let bottom = cy - half;
    let mut nearest_x = x;
    let mut nearest_y = y;
    if x < left {
        nearest_x = left;
    } else if x > left + width {
        nearest_x = left + width;
    }
    if y < bottom {
        nearest_y = bottom;
    } else if y > bottom + width {
        nearest_y = bottom + width;
    }
    let dx = nearest_x - x;
    let dy = nearest_y - y;
    dx * dx + dy * dy < range * range
}
pub(crate) fn insulated(world: &World, a: &TileRef, b: &TileRef) -> bool {
    let a = world.resolve_tile(a);
    let b = world.resolve_tile(b);
    World::raycast(a.x as i32, a.y as i32, b.x as i32, b.y as i32, |x, y| {
        world
            .build(x, y)
            .is_some_and(|building| world.resolve_block(&building.block).insulated)
    })
}
fn adjacent(world: &World, tile: &TileRef, block: &ContentRef, other: &BuildingRef) -> bool {
    let tile = world.resolve_tile(tile);
    edges::get_edges(world.resolve_block(block).size).iter().any(|p| {
        world
            .tile(tile.x as i32 + p.x, tile.y as i32 + p.y)
            .is_some_and(|tile| tile.build.as_ref() == Some(other))
    })
}
fn valid(
    world: &World,
    units: &UnitWorld,
    tile: &TileRef,
    block: &ContentRef,
    team: TeamId,
    reference: &BuildingRef,
    potential: bool,
    detached: Option<&Unit>,
) -> bool {
    let other = world.resolve_building_ref_with_detached(units, reference, &[], detached.as_slice(), &[]);
    if other.tile_ref() == tile {
        return false;
    }
    let other_block = world.resolve_block(&other.block);
    let source = world.resolve_tile(tile);
    if potential {
        let node = node_definition(world, block).unwrap();
        if !other_block.connected_power
            || other.power.is_none()
            || !(other_block.outputs_power
                || other_block.consumes_power
                || is_node(world, &other.block))
            || !overlaps(
                world,
                source.worldx() + world.resolve_block(block).offset,
                source.worldy() + world.resolve_block(block).offset,
                other.tile_ref(),
                &world.resolve_tile(other.tile_ref()).block,
                node.laser_range * TILE_SIZE,
            )
            || other.team != team
        {
            return false;
        }
    } else {
        let Some(node) = node_definition(world, &other.block)
        else {
            return false;
        };
        if !node.autolink
            || other.power.as_ref().unwrap().links.len() as i32 >= node.max_nodes
            || !overlaps(
                world,
                other.x,
                other.y,
                tile,
                block,
                node.laser_range * TILE_SIZE,
            )
            || other.team != team
        {
            return false;
        }
    }
    if SCRATCH.with(|s| {
        s.borrow()
            .graphs
            .contains(&other.power.as_ref().unwrap().graph)
    }) || insulated(world, tile, other.tile_ref())
    {
        return false;
    }
    if potential {
        if let Some(node) = node_definition(world, &other.block)
        {
            if other.power.as_ref().unwrap().links.len() as i32 >= node.max_nodes {
                return false;
            }
        }
    }
    !adjacent(world, tile, block, reference)
}

fn prepare_links(
    world: &World,
    units: &UnitWorld,
    tile: &TileRef,
    block: &ContentRef,
    team: TeamId,
    potential: bool,
    detached: Option<&Unit>,
) -> bool {
    if potential {
        let node = node_definition(world, block).unwrap();
        if !node.autolink {
            return false;
        }
    }
    SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        s.builds.clear();
        s.graphs.clear();
    });
    let source = world.resolve_tile(tile);
    let (x, y) = (source.x as i32, source.y as i32);
    let source_block = world.resolve_block(block);
    for edge in edges::get_edges(source_block.size) {
        if let Some(other) = world
            .tile(x + edge.x, y + edge.y)
            .and_then(|t| t.build.as_ref())
        {
            let other = world.resolve_building_ref_with_detached(units, other, &[], detached.as_slice(), &[]);
            if other.team == team {
                if let Some(power) = &other.power {
                    let other_block = world.resolve_block(&other.block);
                    if potential
                        || !(source_block.consumes_power
                            && other_block.consumes_power
                            && !source_block.outputs_power
                            && !other_block.outputs_power)
                    {
                        SCRATCH.with(|s| {
                            s.borrow_mut().graphs.insert(power.graph);
                        });
                    }
                }
            }
        }
    }
    if let Some(other) = world.tile_build_ref(tile) {
        if let Some(power) =
            &world.resolve_building_ref_with_detached(units, &other, &[], detached.as_slice(), &[]).power
        {
            SCRATCH.with(|s| {
                s.borrow_mut().graphs.insert(power.graph);
            });
        }
    }
    let range = if potential {
        let node = node_definition(world, block).unwrap();
        node.laser_range
    } else {
        SCRATCH.with(|s| s.borrow().max_range)
    } * TILE_SIZE;
    let candidates = world.block_indexer.intersect_team_buildings(
        world,
        &BuildingIndexContext::new(world, units).with_detached(&[], detached.as_slice(), &[]),
        team,
        Rect::new(
            x as f32 * TILE_SIZE - range,
            y as f32 * TILE_SIZE - range,
            range * 2.0,
            range * 2.0,
        ),
    );
    for other in candidates {
        if valid(
            world,
            units,
            tile,
            block,
            team,
            &other,
            potential,
            detached.as_deref(),
        ) {
            SCRATCH.with(|s| {
                let mut s = s.borrow_mut();
                if !s.builds.contains(&other) {
                    s.builds.push(other);
                }
            });
        }
    }
    SCRATCH.with(|s| {
        s.borrow_mut().builds.sort_by(|a, b| {
            let a = world.resolve_building_ref_with_detached(units, a, &[], detached.as_slice(), &[]);
            let b = world.resolve_building_ref_with_detached(units, b, &[], detached.as_slice(), &[]);
            is_node(world, &b.block)
                .cmp(&is_node(world, &a.block))
                .then_with(|| {
                    let tile = world.resolve_tile(tile);
                    let (x, y) = (tile.worldx(), tile.worldy());
                    let da = (a.x - x) * (a.x - x) + (a.y - y) * (a.y - y);
                    let db = (b.x - x) * (b.x - x) + (b.y - y) * (b.y - y);
                    let da = if da.is_nan() { f32::NAN } else { da };
                    let db = if db.is_nan() { f32::NAN } else { db };
                    da.total_cmp(&db)
                })
        })
    });
    if potential {
        SCRATCH.with(|s| s.borrow_mut().returned = 0);
    }
    true
}

/// Validity is evaluated again between each source callback; placed callbacks
/// can synchronously merge graphs or replace the original scratch candidates.
fn next_link(
    world: &World,
    units: &UnitWorld,
    tile: &TileRef,
    block: &ContentRef,
    team: TeamId,
    potential: bool,
    detached: Option<&Unit>,
    index: &mut usize,
) -> Option<BuildingRef> {
    loop {
        let other = SCRATCH.with(|s| s.borrow().builds.get(*index).cloned())?;
        *index += 1;
        if !valid(
            world,
            units,
            tile,
            block,
            team,
            &other,
            potential,
            detached.as_deref(),
        ) {
            continue;
        }
        if potential {
            let node = node_definition(world, block).unwrap();
            let accept = SCRATCH.with(|s| {
                let mut s = s.borrow_mut();
                let before = s.returned;
                s.returned = s.returned.wrapping_add(1);
                before < node.max_nodes
            });
            if !accept {
                continue;
            }
        }
        let other_build = world.resolve_building_ref_with_detached(units, &other, &[], detached.as_slice(), &[]);
        let graph = other_build.power.as_ref().unwrap().graph;
        SCRATCH.with(|s| {
            s.borrow_mut().graphs.insert(graph);
        });
        return Some(other);
    }
}

/// PowerNode.drawPlace and the node double-tap share getPotentialLinks with placed.
/// Each callback receives the original candidate reference in source order.
pub fn preview_links(
    world: &World,
    units: &UnitWorld,
    tile: &TileRef,
    block: &ContentRef,
    team: TeamId,
    mut each: impl FnMut(&BuildingRef),
) {
    if !prepare_links(world, units, tile, block, team, true, None) {
        return;
    }
    let mut index = 0;
    while let Some(other) = next_link(world, units, tile, block, team, true, None, &mut index) {
        each(&other);
    }
}

/// Block.drawPotentialLinks previews PowerNode.getNodeLinks before the
/// beam-node pass. Use the same candidate order and per-graph filtering as placed.
pub(super) fn preview_node_links(
    world: &World,
    units: &UnitWorld,
    tile: &TileRef,
    block: &ContentRef,
    team: TeamId,
    mut each: impl FnMut(&BuildingRef),
) {
    prepare_links(world, units, tile, block, team, false, None);
    let mut index = 0;
    while let Some(other) = next_link(world, units, tile, block, team, false, None, &mut index) {
        each(&other);
    }
}

fn links(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    tile: &TileRef,
    block: &ContentRef,
    team: TeamId,
    potential: bool,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if !prepare_links(world, access, tile, block, team, potential, detached.as_deref()) {
        return Ok(());
    }
    let mut index = 0;
    while let Some(other) = next_link(
        world, access, tile, block, team, potential, detached.as_deref(), &mut index,
    ) {
        let other_pos = resolve_building(world, access, &other, detached.as_deref(), None).tile;
        if potential {
            if !resolve_building(world, access, receiver, detached.as_deref(), None)
                .power
                .as_ref()
                .unwrap()
                .links
                .contains(&other_pos)
            {
                crate::net::input_calls::building_configure_any_detached(
                    frame,
                    world,
                    access.world,
                    combat,
                    receiver,
                    &Object::Integer(other_pos),
                    detached.as_deref_mut(),
                )?;
            }
        } else {
            let source_pos =
                resolve_building(world, access, receiver, detached.as_deref(), None).tile;
            if !resolve_building(world, access, &other, detached.as_deref(), None)
                .power
                .as_ref()
                .unwrap()
                .links
                .contains(&source_pos)
            {
                crate::net::input_calls::building_configure_any_detached(
                    frame,
                    world,
                    access.world,
                    combat,
                    &other,
                    &Object::Integer(source_pos),
                    detached.as_deref_mut(),
                )?;
            }
        }
    }
    Ok(())
}

/// Complete original PowerNode override followed by Building.placed.
pub fn placed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let block = building.block.clone();
    if is_node(world, &block) {
        if frame.services.net.client() || !building.power.as_ref().unwrap().links.is_empty() {
            return Ok(());
        }
        let (tile, team) = (building.tile_ref().clone(), building.team);
        links(
            world,
            combat,
            access,
            frame,
            receiver,
            &tile,
            &block,
            team,
            true,
            detached.as_deref_mut(),
        )?;
    }
    if frame.services.net.client() {
        return Ok(());
    }
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let block = world.resolve_block(&building.block);
    if (block.consumes_power || block.outputs_power) && block.has_power && block.connected_power {
        let (tile, block, team) = (building.tile_ref().clone(), building.block.clone(), building.team);
        links(
            world, combat, access, frame, receiver, &tile, &block, team, false, detached,
        )?;
    }
    Ok(())
}
