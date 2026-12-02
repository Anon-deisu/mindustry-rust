// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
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
}
impl Default for BlockRenderer {
    fn default() -> Self {
        Self {
            floor: FloorRenderer::new(),
            lod: Lod::default(),
            random: Rand::new(0),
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
                world.production.draw(
                    world,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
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
    pub fn draw_default_tile(
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let block = world.block(tile.block);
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
