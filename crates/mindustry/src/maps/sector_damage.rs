// Source: core/src/mindustry/maps/SectorDamage.java
use std::{collections::VecDeque, io};

use crate::{
    EntityId,
    ai::Astar,
    arc::math::{Mathf, geom::Geometry},
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess, effect::Effect},
    game::{building_events::add_plan, team::DERELICT},
    graphics::{TextureRegion, draw::RegionSource},
    world::{BuildingRef, Tile, blocks::distribution::runtime::LogisticsBlock},
};

/// Offline sector damage, applied to the loaded canonical world before reentry.
pub struct SectorDamage;

impl SectorDamage {
    pub fn apply(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        fraction: f32,
    ) -> io::Result<()> {
        let (width, height) = (world.width(), world.height());
        let mut frontier = VecDeque::new();
        let mut values = vec![0.0_f32; (width * height) as usize];

        // Every source tile is enqueued, including linked enemy-core tiles.
        for tile in &world.tiles {
            if (is_core(world, &tile.block)
                && tile_team(world, tile) == frame.state.rules.wave_team)
                || tile.overlay == world.block_ref(Blocks::SPAWN)
            {
                frontier.push_back((tile.x as i32, tile.y as i32));
                values[tile.array(width)] = fraction * 24.0;
            }
        }

        let core = frame
            .state
            .teams
            .cores(frame.state.rules.default_team)
            .first()
            .cloned();
        if let Some(core) = core.filter(|_| !frontier.is_empty()) {
            let mut astar = Astar::default();
            for &(sx, sy) in &frontier {
                let core = world.resolve_building_ref(access.world, &core, None);
                let end = (core.tile_x(), core.tile_y());
                let path: Vec<_> = astar
                    .pathfind(
                        &world.tiles,
                        (sx, sy),
                        end,
                        |_, tile| Self::cost(world, tile),
                        |tile| {
                            !(world.resolve_block(&tile.block).is_static()
                                && world.solid(tile.x as i32, tile.y as i32))
                        },
                    )
                    .into_iter()
                    .map(|tile| (tile.x as i32, tile.y as i32))
                    .collect();
                let mut removal: Vec<BuildingRef> = Vec::new();
                let radius = 3;
                let total_health = if fraction >= 1.0 {
                    1.0
                } else {
                    let mut total = 0.0_f32;
                    for &(x, y) in &path {
                        let mut sum = 0.0_f32;
                        for dx in -radius..=radius {
                            for dy in -radius..=radius {
                                let (wx, wy) = (x + dx, y + dy);
                                if wx >= 0
                                    && wy >= 0
                                    && wx < world.width()
                                    && wy < world.height()
                                    && dx * dx + dy * dy < radius * radius
                                {
                                    let other = world.tiles.getn(wx, wy);
                                    if !is_core(world, &other.block) {
                                        sum += if tile_team(world, other)
                                            == frame.state.rules.default_team
                                        {
                                            let size = world.resolve_block(&other.block).size;
                                            world.buildings[&other.build_id().unwrap()].health
                                                / (size * size) as f32
                                        } else {
                                            0.0
                                        };
                                    }
                                }
                            }
                        }
                        total += sum;
                    }
                    total
                };
                let target_health = total_health * fraction;
                let mut health_count = 0.0_f32;
                'path: for &(x, y) in &path {
                    if !(health_count < target_health || fraction >= 1.0) {
                        break;
                    }
                    for dx in -radius..=radius {
                        for dy in -radius..=radius {
                            let (wx, wy) = (x + dx, y + dy);
                            if wx >= 0
                                && wy >= 0
                                && wx < world.width()
                                && wy < world.height()
                                && dx * dx + dy * dy < radius * radius
                            {
                                let other = world.tiles.getn(wx, wy);
                                if let Some(id) = other.build_id() {
                                    if tile_team(world, other) == frame.state.rules.default_team
                                        && !is_core(world, &other.block)
                                    {
                                        rubble(world, frame, wx, wy, id);
                                        let building = &world.buildings[&id];
                                        health_count += building.health;
                                        // Source intentionally keeps duplicate objects until removal.
                                        removal.push(building.object_ref());
                                        if health_count >= target_health && fraction < 0.999 {
                                            break 'path;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                for reference in removal {
                    let building = world.resolve_building_ref(access.world, &reference, None);
                    let (x, y) = (building.tile_x(), building.tile_y());
                    if world
                        .tiles
                        .getn(x, y)
                        .build
                        .as_ref()
                        .is_some_and(|occupant| *occupant == reference)
                    {
                        let id = building.id;
                        record_plan(world, frame, id)?;
                        world.set_block_ref(
                            x,
                            y,
                            world.block_ref(Blocks::AIR),
                            DERELICT,
                            0,
                            combat,
                            access,
                            frame,
                        )?;
                    }
                }
            }
        }

        if fraction >= 1.0 {
            let cores = frame
                .state
                .teams
                .cores(frame.state.rules.default_team)
                .to_vec();
            for reference in cores {
                let core = world.resolve_building_ref(access.world, &reference, None);
                let (x, y) = (core.tile_x(), core.tile_y());
                world.set_block_ref(
                    x,
                    y,
                    world.block_ref(Blocks::AIR),
                    DERELICT,
                    0,
                    combat,
                    access,
                    frame,
                )?;
            }
        }

        let falloff = fraction / (width.max(height) as f32 * std::f32::consts::SQRT_2);
        if fraction > 0.15 {
            while let Some((x, y)) = frontier.pop_front() {
                let current_damage = values[(x + y * width) as usize] - falloff;
                for point in Geometry::D4 {
                    let (cx, cy) = (x + point.x, y + point.y);
                    if !world.tiles.in_bounds(cx, cy) {
                        continue;
                    }
                    let index = (cx + cy * width) as usize;
                    if values[index] < current_damage {
                        let other = world.tiles.getn(cx, cy);
                        let mut result_damage = current_damage;
                        if other.build.is_some()
                            && tile_team(world, other) == frame.state.rules.default_team
                        {
                            let id = other.build_id().unwrap();
                            let core = is_core(world, &other.block);
                            let building = world.buildings.get_mut(&id).unwrap();
                            result_damage -= building.health;
                            // SectorDamage intentionally bypasses combat damage/armor/death:
                            // source mutates health, then invokes Tile.remove rather than kill.
                            building.health -= current_damage;
                            if core {
                                building.health = building.health.max(1.0);
                            }
                            if building.health < 0.0 {
                                rubble(world, frame, cx, cy, id);
                                record_plan(world, frame, id)?;
                                world.set_block_ref(
                                    cx,
                                    cy,
                                    world.block_ref(Blocks::AIR),
                                    DERELICT,
                                    0,
                                    combat,
                                    access,
                                    frame,
                                )?;
                            } else {
                                world
                                    .block_indexer
                                    .notify_health_changed(&world.buildings[&id]);
                            }
                        } else if world.solid(cx, cy)
                            && !world.resolve_block(&other.block).synthetic()
                        {
                            continue;
                        }
                        if result_damage > 0.0 && values[index] < result_damage {
                            frontier.push_back((cx, cy));
                            values[index] = result_damage;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn cost(world: &World, tile: &Tile) -> f32 {
        1.0 + if world.resolve_block(&tile.block).is_static()
            && world.solid(tile.x as i32, tile.y as i32)
        {
            200.0
        } else {
            0.0
        } + tile.build_id().map_or(0.0, |id| {
            let building = &world.buildings[&id];
            let size = world.resolve_block(&building.block).size;
            building.health / (size * size) as f32 / 20.0
        }) + if world.floor(&tile.floor).unwrap().is_liquid {
            10.0
        } else {
            0.0
        }
    }
}

fn is_core(world: &World, block: &ContentRef) -> bool {
    world
        .logistics
        .definitions
        .get(&block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
}

fn tile_team(world: &World, tile: &Tile) -> crate::TeamId {
    tile.build_id()
        .map_or(DERELICT, |id| world.buildings[&id].team)
}

fn record_plan(world: &World, frame: &UnitFrameContext<'_, '_>, id: EntityId) -> io::Result<()> {
    let visibility = crate::core::logic::frame_build_visibility(world, frame);
    let environment = crate::core::logic::frame_build_environment(world, frame, &visibility);
    add_plan(world, &environment, id, false, false).map_err(io::Error::other)
}

fn rubble(world: &mut World, frame: &UnitFrameContext<'_, '_>, x: i32, y: i32, id: EntityId) {
    let floor = &world.tiles.getn(x, y).floor;
    let dry = !world.resolve_block(floor).solid && !world.floor(floor).unwrap().is_liquid;
    if dry && Mathf::chance(&mut world.rng, 0.4) {
        // The chance above also consumes Mathf.rand in the headless source branch.
        if !frame.services.headless {
            let building = &world.buildings[&id];
            let (x, y, size) = (
                building.x,
                building.y,
                world.resolve_block(&building.block).size,
            );
            Effect::rubble(
                world,
                &BorrowedRegions(frame.services.regions.unwrap()),
                false,
                x,
                y,
                size,
            );
        }
    }
}

struct BorrowedRegions<'a>(&'a dyn RegionSource);
impl RegionSource for BorrowedRegions<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        self.0.region(name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.0.has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.0.is_found(region)
    }
}
