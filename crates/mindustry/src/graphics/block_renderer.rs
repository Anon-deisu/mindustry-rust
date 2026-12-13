// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/environment/StaticWall.java
//! Shared default block drawing and world wiring. Subclass draw dispatch, fog,
//! shadow framebuffer, destroyed plans and cached building meshes remain.
use super::{
    Layer, Lod,
    cache_layer::CacheLayer,
    draw::{DrawList, RegionSource},
    floor_renderer::{FloorRenderer, Viewport},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    core::World,
    game::{Rules, Team, fog_control::FogControl},
    world::{Block, Building, Tile},
};

pub struct BlockRenderer {
    pub floor: FloorRenderer,
    pub lod: Lod,
    pub random: Rand,
    pub laser_opacity: f32,
    pub bridge_opacity: f32,
}
impl Default for BlockRenderer {
    fn default() -> Self {
        Self {
            floor: FloorRenderer::new(),
            lod: Lod::default(),
            random: Rand::new(0),
            laser_opacity: 0.5,
            bridge_opacity: 0.75,
        }
    }
}

impl BlockRenderer {
    pub const CRACK_REGIONS: i32 = 8;
    pub const MAX_CRACK_SIZE: i32 = 7;
    pub const CHUNK_SIZE: i32 = 30;
    pub const MAX_SPRITES_PER_CACHE_TILE: i32 = 6;
    pub const SHADOW_COLOR: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.71,
    };
    pub const BLEND_SHADOW_COLOR: Color = Color {
        r: 0.29,
        g: 0.29,
        b: 0.29,
        a: 1.0,
    };
    pub fn new() -> Self {
        Self::default()
    }
    pub fn reload(&mut self, world: &World, regions: &impl RegionSource) {
        self.floor.reload(world, regions, false);
    }
    pub fn draw_world(
        &mut self,
        world: &World,
        regions: &impl RegionSource,
        view: Viewport,
        draw: &mut DrawList,
    ) {
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_blocks(world, regions, view, draw);
    }
    pub fn draw_world_fog(
        &mut self,
        world: &World,
        regions: &impl RegionSource,
        view: Viewport,
        draw: &mut DrawList,
        fog: &FogControl,
        rules: &Rules,
        player_team: crate::TeamId,
        campaign: bool,
    ) {
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_blocks_visible(world, regions, view, draw, |build| {
            !fog.building_in_fog(build, player_team, world, rules, campaign) || build.was_visible
        });
    }
    pub fn draw_blocks(
        &mut self,
        world: &World,
        regions: &impl RegionSource,
        view: Viewport,
        draw: &mut DrawList,
    ) {
        self.draw_blocks_visible(world, regions, view, draw, |_| true);
    }
    fn draw_blocks_visible(
        &mut self,
        world: &World,
        regions: &impl RegionSource,
        view: Viewport,
        draw: &mut DrawList,
        visible: impl Fn(&Building) -> bool,
    ) {
        for tile in &world.tiles {
            if tile.block == 0 {
                continue;
            }
            let block = world.block(tile.block);
            if block.cache_layer == CacheLayer::WALLS {
                continue;
            }
            if let Some(id) = tile.build {
                if world.buildings[&id].tile != tile.pos() {
                    continue;
                }
                if !visible(&world.buildings[&id]) {
                    continue;
                }
            }
            let x = tile.drawx(block);
            let y = tile.drawy(block);
            let clip = block.clip_size / 2.0;
            if x + clip < view.x - view.width / 2.0
                || x - clip > view.x + view.width / 2.0
                || y + clip < view.y - view.height / 2.0
                || y - clip > view.y + view.height / 2.0
            {
                continue;
            }
            draw.z = Layer::BLOCK;
            let handled = tile.build.is_some_and(|id| {
                if let Some(state) = world.construction.states.get(&id) {
                    let icons = Self::generated_icons(world, state.current, regions);
                    return world.construction.draw(
                        world,
                        &world.buildings[&id],
                        regions,
                        &icons,
                        draw,
                    );
                }
                crate::world::blocks::defense::turrets::runtime::TurretRuntime::draw_building(
                    world,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    self.lod,
                ) || world.production.draw(
                    world,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
                ) || crate::world::blocks::distribution::runtime::LogisticsRuntime::draw_item_bridge(world,&world.buildings[&id],regions,draw,&self.lod,self.bridge_opacity) || crate::world::blocks::distribution::runtime::LogisticsRuntime::draw(
                    world,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
                    self.laser_opacity,
                )
            });
            if !handled {
                Self::draw_default_tile(world, tile, regions, draw);
            }
            if block.custom_shadow {
                draw.z = Layer::BLOCK - 1.0;
                draw.color = Self::SHADOW_COLOR;
                let name = if block.variants == 0 {
                    format!("{}-shadow", block.name)
                } else {
                    format!("{}-shadow{}", block.name, variant(tile, block) + 1)
                };
                sprite(regions, draw, &name, x, y, 0.0);
                draw.reset();
            }
            if let Some(id) = tile.build {
                let building = &world.buildings[&id];
                if building.health < building.max_health
                    && !world.production.draws_own_cracks(building.block)
                {
                    draw.z = Layer::BLOCK_CRACKS;
                    Self::draw_cracks(building, block, regions, draw);
                }
            }
            draw.reset();
            draw.z = Layer::BLOCK;
        }
    }
    /// Source Block.getGeneratedIcons dispatch, preserving subclass layer order.
    pub fn generated_icons(
        world: &World,
        id: crate::ContentId,
        regions: &impl RegionSource,
    ) -> Vec<super::draw::TextureRegion> {
        let block = world.block(id);
        if let Some(config) = world.defense.turrets.point_blocks.get(&id) {
            return config.icons(regions);
        }
        if let Some(config) = world.defense.turrets.blocks.get(&id) {
            return config.drawer.final_icons(block, regions);
        }
        if let Some(mut drawer) = Self::content_turret_drawer(block) {
            drawer.load(&mut block.clone(), regions);
            return drawer.final_icons(block, regions);
        }
        if let Some(icons) = world.production.generated_icons(id, regions) {
            return icons;
        }
        if let Some(icons) =
            crate::world::blocks::distribution::runtime::LogisticsRuntime::generated_icons(
                world, id, regions,
            )
        {
            return icons;
        }
        let name = if block.variants > 0 {
            format!("{}1", block.name)
        } else {
            block.name.clone()
        };
        let mut result = vec![regions.region(&name)];
        let team = format!("{}-team", block.name);
        if regions.has_region(&team) {
            let sharded = format!("{}-team-sharded", block.name);
            result.push(regions.region(if regions.has_region(&sharded) {
                &sharded
            } else {
                &team
            }));
        }
        result
    }
    /// Source getRegionsToOutline uses the same canonical drawer as icons(),
    /// including content whose combat subclass is not registered yet.
    pub fn outline_regions(
        world: &World,
        id: crate::ContentId,
        regions: &impl RegionSource,
    ) -> Vec<super::draw::TextureRegion> {
        let block = world.block(id);
        let mut outlines = world.production.outline_regions(id, regions);
        if let Some(config) = world.defense.turrets.blocks.get(&id) {
            outlines.extend(config.drawer.outline_regions(block, regions));
        } else if let Some(mut drawer) = Self::content_turret_drawer(block) {
            drawer.load(&mut block.clone(), regions);
            outlines.extend(drawer.outline_regions(block, regions));
        }
        outlines
    }
    fn content_turret_drawer(block: &Block) -> Option<crate::world::draw::Drawer> {
        match block.subclass.as_deref() {
            Some(
                "ItemTurret"
                | "LiquidTurret"
                | "PowerTurret"
                | "LaserTurret"
                | "ContinuousTurret"
                | "ContinuousLiquidTurret",
            ) => Some(
                crate::content::turret_drawers::drawer(block.id).unwrap_or_else(|| {
                    panic!("Missing canonical Turret.drawer for {}", block.name)
                }),
            ),
            _ => None,
        }
    }
    pub fn draw_default_tile(
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if world
            .environment
            .draw(world, tile, tile.block, regions, draw)
        {
            return;
        }
        let block = world.block(tile.block);
        if let Some(wall) = world.static_walls.get(&tile.block) {
            Self::draw_static_wall(world, wall, tile, regions, draw);
            return;
        }
        let name = if block.variants == 0 {
            block.name.clone()
        } else {
            format!("{}{}", block.name, variant(tile, block) + 1)
        };
        if let Some(id) = tile.build {
            let building = &world.buildings[&id];
            let name = world.defense.wall_region(world, building).unwrap_or(name);
            let rotation = if block.rotate && block.rotate_draw {
                building.rotation as f32 * 90.0
            } else {
                0.0
            };
            sprite(regions, draw, &name, building.x, building.y, rotation);
            Self::draw_team_top(building, block, regions, draw);
        } else {
            sprite(
                regions,
                draw,
                &name,
                tile.drawx(block),
                tile.drawy(block),
                0.0,
            );
        }
    }
    pub fn draw_static_wall(
        world: &World,
        wall: &crate::world::blocks::environment::StaticWall,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let block = &wall.prop.block;
        if wall.autotile {
            let mut bits = 0;
            for (i, [dx, dy]) in [
                [1, 0],
                [1, 1],
                [0, 1],
                [-1, 1],
                [-1, 0],
                [-1, -1],
                [0, -1],
                [1, -1],
            ]
            .into_iter()
            .enumerate()
            {
                if world
                    .tile(tile.x as i32 + dx, tile.y as i32 + dy)
                    .is_some_and(|other| other.block == block.id)
                {
                    bits |= 1 << i;
                }
            }
            let bit = crate::world::blocks::tile_bitmask::TileBitmask::VALUES[bits];
            let name = if bit == 13 && wall.autotile_mid_variants > 1 {
                let index = wall.variant(tile.x as i32, tile.y as i32, wall.autotile_mid_variants);
                if index == 0 {
                    format!("{}-13", block.name)
                } else {
                    format!("{}-mid-{}", block.name, index + 1)
                }
            } else {
                format!("{}-{bit}", block.name)
            };
            sprite(regions, draw, &name, tile.worldx(), tile.worldy(), 0.0);
        } else {
            let rx = tile.x as i32 / 2 * 2;
            let ry = tile.y as i32 / 2 * 2;
            let large = format!("{}-large", block.name);
            let equal = wall.large_region_matches(rx, ry, world.width(), world.height(), |x, y| {
                world.raw_tile(x, y).block
            });
            if regions.has_region(&large)
                && equal
                && Mathf::random_seed((((rx as i16 as i32) << 16) | (ry as u16 as i32)) as i64)
                    < 0.5
            {
                let region = regions.region(&large);
                let size = (region.width as i32 / 2) as f32;
                if size > 0.0 && region.width / size >= 2.0 && region.height / size >= 2.0 {
                    let base_name = if block.variants > 0 {
                        format!("{}1", block.name)
                    } else {
                        block.name.clone()
                    };
                    let scale = regions.region(&base_name).scale;
                    draw.sprite_slice(
                        large,
                        [
                            (tile.x % 2) as f32 * size,
                            (1 - tile.y % 2) as f32 * size,
                            size,
                            size,
                        ],
                        [tile.worldx(), tile.worldy()],
                        [size * scale, size * scale],
                        0.0,
                    );
                } else {
                    Self::draw_static_variant(block, tile, regions, draw);
                }
            } else {
                Self::draw_static_variant(block, tile, regions, draw);
            }
        }
        if tile.overlay != 0 && world.floors[&tile.overlay].wall_ore {
            FloorRenderer::draw_base(world, &world.floors[&tile.overlay], tile, regions, draw);
        }
    }
    fn draw_static_variant(
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let name = if block.variants > 0 {
            format!("{}{}", block.name, variant(tile, block) + 1)
        } else {
            block.name.clone()
        };
        sprite(regions, draw, &name, tile.worldx(), tile.worldy(), 0.0);
    }
    pub fn draw_team_top(
        building: &Building,
        block: &Block,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let basic = format!("{}-team", block.name);
        if regions.has_region(&basic) {
            let team = Team::get(building.team as i32);
            let tinted = format!("{}-team-{}", block.name, team.name);
            let name = if team.has_palette && regions.has_region(&tinted) {
                tinted
            } else {
                draw.color = team.color;
                basic
            };
            sprite(regions, draw, &name, building.x, building.y, 0.0);
            draw.reset();
        }
    }
    pub fn draw_team(
        building: &Building,
        block: &Block,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.color = Team::get(building.team as i32).color;
        sprite(
            regions,
            draw,
            "block-border",
            building.x - block.size as f32 * 8.0 / 2.0 + 4.0,
            building.y - block.size as f32 * 8.0 / 2.0 + 4.0,
            0.0,
        );
        draw.reset();
    }
    pub fn draw_cracks(
        building: &Building,
        block: &Block,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if !block.draw_cracks
            || building.health >= building.max_health
            || block.size > Self::MAX_CRACK_SIZE
        {
            return;
        }
        let health = building.health / building.max_health;
        let crack = ((1.0 - health) * 8.0) as i32;
        let crack = crack.clamp(0, 7);
        draw.color = Color {
            r: 0.2,
            g: 0.2,
            b: 0.2,
            a: 0.1 + (1.0 - health) * 0.6,
        };
        sprite(
            regions,
            draw,
            &format!("cracks-{}-{crack}", block.size),
            building.x,
            building.y,
            (building.tile % 4) as f32 * 90.0,
        );
        draw.reset();
    }
}
fn variant(tile: &Tile, block: &Block) -> i32 {
    Mathf::random_seed_int(tile.pos() as i64, 0, (block.variants - 1).max(0))
}
fn sprite(
    regions: &impl RegionSource,
    draw: &mut DrawList,
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
) {
    let r = regions.region(name);
    draw.sprite(name, x, y, r.width * r.scale, r.height * r.scale, rotation);
}
