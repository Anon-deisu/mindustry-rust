// Source: core/src/mindustry/graphics/MenuRenderer.java
//! Original menu terrain generation, draw caches, camera and flyer trajectories.
//! UnitType draw/shadow is deliberately delegated to the live unit renderer.
use super::{
    BlockRenderer, FloorRenderer, Layer, Viewport,
    draw::{DrawList, RegionSource},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Vec2},
        util::noise::{Ridged, Simplex},
    },
    content::Blocks,
    core::World,
    world::Tile,
};

pub struct MenuRenderer {
    pub width: i32,
    pub height: i32,
    pub time: f32,
    pub flyer_rotation: f32,
    pub flyers: i32,
    pub flyer_type: &'static str,
    pub shadow_pixels: Vec<u8>,
    floor_cache: DrawList,
    wall_cache: DrawList,
}

impl MenuRenderer {
    pub const DARKNESS: f32 = 0.3;
    pub const SHADOW_REGION: &'static str = "menu-shadows";
    pub const FLYER_TYPES: [&'static str; 9] = [
        "flare", "horizon", "zenith", "mono", "poly", "mega", "alpha", "beta", "gamma",
    ];
    pub fn generate(world: &mut World, random: &mut Rand, mobile: bool) -> Self {
        let width = if mobile { 60 } else { 100 };
        let height = if mobile { 40 } else { 50 };
        let flyers = if chance(random, 0.2) {
            random.random_int_max(35)
        } else {
            random.random_int_max(15)
        };
        let flyer_type = Self::FLYER_TYPES[random.random_int_max(8) as usize];
        let mut result = Self {
            width,
            height,
            time: 0.0,
            flyer_rotation: 45.0,
            flyers,
            flyer_type,
            shadow_pixels: vec![0; (width * height * 4) as usize],
            floor_cache: DrawList::new(),
            wall_cache: DrawList::new(),
        };
        result.generate_terrain(world, random);
        result
    }
    fn generate_terrain(&mut self, world: &mut World, random: &mut Rand) {
        world.resize(self.width, self.height);
        let mut ores = vec![
            Blocks::ORE_COPPER,
            Blocks::ORE_LEAD,
            Blocks::ORE_SCRAP,
            Blocks::ORE_COAL,
            Blocks::ORE_TITANIUM,
            Blocks::ORE_THORIUM,
        ];
        let offset = random.random_int_max(100000);
        let s1 = offset;
        let s2 = offset + 1;
        let s3 = offset + 2;
        let choices = [
            [Blocks::SAND, Blocks::SAND_WALL],
            [Blocks::SHALE, Blocks::SHALE_WALL],
            [Blocks::ICE, Blocks::ICE_WALL],
            [Blocks::SAND, Blocks::SAND_WALL],
            [Blocks::SHALE, Blocks::SHALE_WALL],
            [Blocks::ICE, Blocks::ICE_WALL],
            [Blocks::MOSS, Blocks::SPORE_PINE],
            [Blocks::DIRT, Blocks::DIRT_WALL],
            [Blocks::DACITE, Blocks::DACITE_WALL],
        ];
        let choices2 = [
            [Blocks::BASALT, Blocks::DUNE_WALL],
            [Blocks::BASALT, Blocks::DUNE_WALL],
            [Blocks::STONE, Blocks::STONE_WALL],
            [Blocks::STONE, Blocks::STONE_WALL],
            [Blocks::MOSS, Blocks::SPORE_WALL],
            [Blocks::SALT, Blocks::SALT_WALL],
        ];
        let selected = choices[random.random_int_max(8) as usize];
        let selected2 = choices2[random.random_int_max(5) as usize];
        let ore1 = ores.remove(random.random_int_max(5) as usize);
        let ore2 = ores[random.random_int_max(4) as usize];
        let tr1 = random.random(0.65, 0.85) as f64;
        let tr2 = random.random(0.65, 0.85) as f64;
        let do_heat = chance(random, 0.25);
        let tendrils = chance(random, 0.25);
        let tech = chance(random, 0.25);
        for x in 0..self.width {
            for y in 0..self.height {
                let mut floor = selected[0];
                let mut ore = Blocks::AIR;
                let mut wall = Blocks::AIR;
                if Simplex::noise2d(s1, 3.0, 0.5, 1.0 / 20.0, x as f64, y as f64) > 0.5 {
                    wall = selected[1];
                }
                if Simplex::noise2d(s3, 3.0, 0.5, 1.0 / 20.0, x as f64, y as f64) > 0.5 {
                    floor = selected2[0];
                    if wall != Blocks::AIR {
                        wall = selected2[1];
                    }
                }
                if Simplex::noise2d(s2, 3.0, 0.3, 1.0 / 30.0, x as f64, y as f64) as f64 > tr1 {
                    ore = ore1;
                }
                if Simplex::noise2d(s2, 2.0, 0.2, 1.0 / 15.0, x as f64, (y + 99999) as f64) as f64
                    > tr2
                {
                    ore = ore2;
                }
                if do_heat {
                    let heat =
                        Simplex::noise2d(s3, 4.0, 0.6, 1.0 / 50.0, x as f64, (y + 9999) as f64)
                            as f64;
                    let base = 0.65;
                    if heat > base {
                        ore = Blocks::AIR;
                        wall = Blocks::AIR;
                        floor = Blocks::BASALT;
                        if heat > base + 0.1 {
                            floor = Blocks::HOTROCK;
                            if heat > base + 0.15 {
                                floor = Blocks::MAGMAROCK;
                            }
                        }
                    }
                }
                if tech {
                    let mx = x % 10;
                    let my = y % 10;
                    if Simplex::noise2d(
                        s1,
                        2.0,
                        (1.0f32 / 10.0) as f64,
                        0.5,
                        (x / 10) as f64,
                        (y / 10) as f64,
                    ) > 0.4
                        && (mx == 0 || my == 0 || mx == 9 || my == 9)
                    {
                        floor = Blocks::DARK_PANEL3;
                        if (((mx - 5) * (mx - 5) + (my - 5) * (my - 5)) as f32).sqrt() > 6.0 {
                            floor = Blocks::DARK_PANEL4;
                        }
                        if wall != Blocks::AIR && chance(random, 0.7) {
                            wall = Blocks::DARK_METAL;
                        }
                    }
                }
                if tendrils
                    && Ridged::noise2d(
                        1 + offset,
                        x as f64,
                        y as f64,
                        1,
                        0.5,
                        (1.0f32 / 17.0) as f64,
                    ) > 0.0
                {
                    floor = if chance(random, 0.2) {
                        Blocks::SPORE_MOSS
                    } else {
                        Blocks::MOSS
                    };
                    if wall != Blocks::AIR {
                        wall = Blocks::SPORE_WALL;
                    }
                }
                let tile = Tile::with_blocks(
                    x, y, world.block_ref(floor), world.block_ref(ore), world.block_ref(wall),
                );
                world.tiles.set(x, y, tile);
                if wall != Blocks::AIR {
                    let index = (((self.height - 1 - y) * self.width + x) * 4) as usize;
                    self.shadow_pixels[index + 3] = 255;
                }
            }
        }
    }
    /// Called after generated edge regions have been uploaded for this world.
    pub fn cache(&mut self, world: &World, regions: &impl RegionSource) {
        self.floor_cache.commands.clear();
        self.wall_cache.commands.clear();
        self.floor_cache.z = Layer::BACKGROUND;
        for tile in &world.tiles {
            FloorRenderer::draw_base(
                world,
                world.resolve_block(&tile.floor),
                &world.floor(&tile.floor).unwrap(),
                tile,
                regions,
                &mut self.floor_cache,
            );
        }
        for tile in &world.tiles {
            if !world.resolve_block(&tile.overlay).is_air() {
                FloorRenderer::draw_base(
                    world,
                    world.resolve_block(&tile.overlay),
                    &world.floor(&tile.overlay).unwrap(),
                    tile,
                    regions,
                    &mut self.floor_cache,
                );
            }
        }
        self.wall_cache.z = Layer::BACKGROUND + 0.2;
        for tile in &world.tiles {
            if !world.resolve_block(&tile.block).is_air() {
                BlockRenderer::draw_default_tile(world, tile, regions, &mut self.wall_cache);
            }
        }
    }
    pub fn scaling(&self, screen_width: f32, screen_height: f32, ui_scale: f32) -> f32 {
        (4.0 * ui_scale).max(
            (screen_width / ((self.width as f32 - 1.0) * 8.0))
                .max(screen_height / ((self.height as f32 - 1.0) * 8.0)),
        )
    }
    pub fn view(&self, screen_width: f32, screen_height: f32, ui_scale: f32) -> Viewport {
        let scale = self.scaling(screen_width, screen_height, ui_scale);
        Viewport {
            x: self.width as f32 * 4.0,
            y: self.height as f32 * 4.0,
            width: screen_width / scale,
            height: screen_height / scale,
        }
    }
    /// Adds world-coordinate cached terrain. Call flyers next, project, and add
    /// draw_darkness last, matching the source projection save/restore ordering.
    pub fn draw_background(&mut self, delta: f32, draw: &mut DrawList) {
        self.time += delta;
        draw.commands
            .extend(self.floor_cache.commands.iter().cloned());
        draw.z = Layer::BACKGROUND + 0.1;
        draw.color = Color::WHITE;
        draw.sprite(
            Self::SHADOW_REGION,
            self.width as f32 * 4.0 - 4.0,
            self.height as f32 * 4.0 - 4.0,
            self.width as f32 * 8.0,
            self.height as f32 * 8.0,
            0.0,
        );
        draw.commands
            .extend(self.wall_cache.commands.iter().cloned());
        draw.z = Layer::BACKGROUND + 0.3;
    }
    pub fn flyer_positions(&self, speed: f32) -> Vec<[f32; 2]> {
        let tw = self.width as f32 * 8.0 + 8.0;
        let th = self.height as f32 * 8.0 + 8.0;
        let mut movement = Vec2::ZERO;
        movement.trns(self.flyer_rotation, self.time * speed);
        (0..self.flyers)
            .map(|i| {
                [
                    (Mathf::random_seed_range(i as i64, 500.0)
                        + movement.x
                        + Mathf::absin(
                            self.time + Mathf::random_seed_range((i + 2) as i64, 500.0),
                            10.0,
                            3.4,
                        )
                        - 100.0)
                        % (tw + Mathf::random_seed_int((i + 5) as i64, 0, 500) as f32),
                    (Mathf::random_seed_range((i + 1) as i64, 500.0)
                        + movement.y
                        + Mathf::absin(
                            self.time + Mathf::random_seed_range((i + 3) as i64, 500.0),
                            10.0,
                            3.4,
                        )
                        - 100.0)
                        % th,
                ]
            })
            .collect()
    }
    pub fn draw_darkness(&self, screen_width: f32, screen_height: f32, draw: &mut DrawList) {
        draw.z = Layer::BACKGROUND + 0.4;
        draw.color = Color {
            a: Self::DARKNESS,
            ..Color::BLACK
        };
        draw.rect(0.0, 0.0, screen_width, screen_height);
        draw.reset();
    }
}

fn chance(random: &mut Rand, chance: f64) -> bool {
    chance >= 1.0 || (random.next_float() as f64) < chance
}
