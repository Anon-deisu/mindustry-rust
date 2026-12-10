// Source: core/src/mindustry/maps/planet/ErekirPlanetGenerator.java
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2, Vec3, geom::Geometry},
        util::noise::{Ridged, Simplex},
    },
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    maps::generators::{BasicGenerator, PlanetGenerator},
    type_::SectorId,
    world::{
        Tile, TileGen, WorldParams,
        blocks::environment::{EnvironmentBlock, SteamVent},
        meta::Attribute,
    },
};
use std::{
    collections::BTreeMap,
    io,
    sync::{OnceLock, RwLock},
};

/// Erekir's terrain parameters and the generator's canonical random state.
#[derive(Clone)]
pub struct ErekirPlanetGenerator {
    pub base: PlanetGenerator,
    pub height_scl: f32,
    pub octaves: f32,
    pub persistence: f32,
    pub height_pow: f32,
    pub height_mult: f32,
}

/// Immutable inputs for Planet.reloadMeshAsync's background mesh sampling.
pub struct ErekirVisualSnapshot {
    generator: ErekirPlanetGenerator,
    parameters: ErekirParameters,
    colors: BTreeMap<ContentId, (Color, f32)>,
}

impl ErekirVisualSnapshot {
    pub fn get_height(&self, position: Vec3) -> f32 {
        self.generator.get_height(position)
    }

    pub fn get_color(&self, position: Vec3, output: &mut Color) {
        let block = self.generator.color_block(position, &self.parameters);
        let (color, albedo) = self.colors[&block];
        output.set(color).a(1.0 - albedo);
    }
}

/// The source's static tuning fields are shared by all Erekir generators.
#[derive(Clone, Copy, Debug)]
pub struct ErekirParameters {
    pub ark_thresh: f32,
    pub ark_scl: f32,
    pub ark_seed: i32,
    pub ark_oct: i32,
    pub liq_thresh: f32,
    pub liq_scl: f32,
    pub red_thresh: f32,
    pub no_ark_thresh: f32,
    pub crystal_seed: i32,
    pub crystal_oct: i32,
    pub crystal_scl: f32,
    pub crystal_mag: f32,
    pub air_thresh: f32,
    pub air_scl: f32,
}

impl Default for ErekirPlanetGenerator {
    fn default() -> Self {
        Self {
            base: PlanetGenerator::new(2),
            height_scl: 0.9,
            octaves: 8.0,
            persistence: 0.7,
            height_pow: 3.0,
            height_mult: 1.6,
        }
    }
}

impl Default for ErekirParameters {
    fn default() -> Self {
        Self {
            ark_thresh: 0.28,
            ark_scl: 0.83,
            ark_seed: 7,
            ark_oct: 2,
            liq_thresh: 0.64,
            liq_scl: 87.0,
            red_thresh: 3.1,
            no_ark_thresh: 0.3,
            crystal_seed: 8,
            crystal_oct: 2,
            crystal_scl: 0.9,
            crystal_mag: 0.3,
            air_thresh: 0.13,
            air_scl: 14.0,
        }
    }
}

static PARAMETERS: OnceLock<RwLock<ErekirParameters>> = OnceLock::new();

pub fn parameters() -> &'static RwLock<ErekirParameters> {
    PARAMETERS.get_or_init(|| RwLock::new(ErekirParameters::default()))
}

impl ErekirPlanetGenerator {
    // Java Blocks fields retain the original objects when loader membership changes.
    fn builtin_block(world: &World, id: ContentId) -> ContentRef {
        world.processors.registry.block_builtin_reference(id)
    }

    pub const DEFAULT_LOADOUT: &'static str = "basicBastion";

    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_height(&self, position: Vec3) -> f32 {
        Mathf::pow(self.raw_height(position), self.height_pow) * self.height_mult
    }

    pub fn get_color(&self, position: Vec3, world: &World, output: &mut Color) {
        let block = self.color_block(position, &parameters().read().unwrap());
        let block = world.resolve_block(&Self::builtin_block(world, block));
        output.set(block.map_color).a(1.0 - block.albedo);
    }

    fn color_block(&self, position: Vec3, parameters: &ErekirParameters) -> ContentId {
        match self.get_block_with(position, parameters) {
            Blocks::CRYSTALLINE_STONE => Blocks::CRYSTAL_FLOOR,
            block => block,
        }
    }

    pub fn visual_snapshot(&self, world: &World) -> ErekirVisualSnapshot {
        ErekirVisualSnapshot {
            generator: self.clone(),
            parameters: *parameters().read().unwrap(),
            // color_block returns these built-in choices, not current loader slots.
            colors: [
                Blocks::REGOLITH,
                Blocks::YELLOW_STONE,
                Blocks::RHYOLITE,
                Blocks::CARBON_STONE,
                Blocks::CRYSTAL_FLOOR,
                Blocks::BERYLLIC_STONE,
                Blocks::RED_STONE,
            ]
            .into_iter()
            .map(|id| {
                let block = world.resolve_block(&Self::builtin_block(world, id));
                (id, (block.map_color, block.albedo))
            })
            .collect(),
        }
    }

    pub fn get_size_scl(&self) -> f32 {
        2000.0 * 1.07f32 * 6.0 / 5.0
    }

    pub fn raw_height(&self, position: Vec3) -> f32 {
        Simplex::noise3d(
            self.base.seed,
            self.octaves as f64,
            self.persistence as f64,
            (1.0f32 / self.height_scl) as f64,
            (10.0 + position.x) as f64,
            (10.0 + position.y) as f64,
            (10.0 + position.z) as f64,
        )
    }

    pub fn raw_temp(&self, position: Vec3) -> f32 {
        position.dst(Vec3::new(0.0, 0.0, 1.0)) * 2.2
            - Simplex::noise3d(
                self.base.seed,
                8.0,
                0.54f32 as f64,
                1.4f32 as f64,
                (10.0 + position.x) as f64,
                (10.0 + position.y) as f64,
                (10.0 + position.z) as f64,
            ) * 2.9
    }

    pub fn get_block(&self, position: Vec3) -> ContentId {
        self.get_block_with(position, &parameters().read().unwrap())
    }

    fn get_block_with(&self, position: Vec3, parameters: &ErekirParameters) -> ContentId {
        const TERRAIN: [ContentId; 8] = [
            Blocks::REGOLITH,
            Blocks::REGOLITH,
            Blocks::REGOLITH,
            Blocks::REGOLITH,
            Blocks::YELLOW_STONE,
            Blocks::RHYOLITE,
            Blocks::RHYOLITE,
            Blocks::CARBON_STONE,
        ];
        let ice = self.raw_temp(position);
        let height = Mathf::clamp(self.raw_height(position) * 1.2);
        let mut result = TERRAIN[Mathf::clamp_int(
            (height * TERRAIN.len() as f32) as i32,
            0,
            TERRAIN.len() as i32 - 1,
        ) as usize];
        let crystal = Ridged::noise3d(
            self.base.seed.wrapping_add(parameters.crystal_seed),
            (position.x + 4.0) as f64,
            (position.y + 8.0) as f64,
            (position.z + 1.0) as f64,
            parameters.crystal_oct,
            parameters.crystal_scl,
        );
        // The literal 0.3 is a Java double; the product remains a Java float.
        if (ice as f64) < 0.3 + (crystal.abs() * parameters.crystal_mag) as f64 {
            return Blocks::CRYSTALLINE_STONE;
        }
        if (ice as f64) < 0.6
            && matches!(
                result,
                Blocks::RHYOLITE | Blocks::YELLOW_STONE | Blocks::REGOLITH
            )
        {
            return Blocks::CARBON_STONE;
        }
        if ice < parameters.red_thresh - parameters.no_ark_thresh
            && Ridged::noise3d(
                self.base.seed.wrapping_add(parameters.ark_seed),
                (position.x + 2.0) as f64,
                (position.y + 8.0) as f64,
                (position.z + 1.0) as f64,
                parameters.ark_oct,
                parameters.ark_scl,
            ) > parameters.ark_thresh
        {
            result = Blocks::BERYLLIC_STONE;
        }
        if ice > parameters.red_thresh {
            result = Blocks::RED_STONE;
        } else if ice > parameters.red_thresh - 0.4 {
            result = Blocks::REGOLITH;
        }
        result
    }

    pub fn gen_tile(&mut self, position: Vec3, tile: &mut TileGen, world: &World) {
        self.gen_tile_with(position, tile, world, &parameters().read().unwrap());
    }

    fn gen_tile_with(
        &mut self,
        position: Vec3,
        tile: &mut TileGen,
        world: &World,
        parameters: &ErekirParameters,
    ) {
        tile.floor = Self::builtin_block(world, self.get_block_with(position, parameters));
        if tile.floor == Self::builtin_block(world, Blocks::RHYOLITE) && self.base.rand.chance(0.01) {
            tile.floor = Self::builtin_block(world, Blocks::RHYOLITE_CRATER);
        }
        tile.block = world.floor(&tile.floor).unwrap().wall.clone().unwrap();
        if Ridged::noise3d(
            self.base.seed.wrapping_add(1),
            position.x as f64,
            position.y as f64,
            position.z as f64,
            2,
            parameters.air_scl,
        ) > parameters.air_thresh
        {
            tile.block = Self::builtin_block(world, Blocks::AIR);
        }
        if (Ridged::noise3d(
            self.base.seed.wrapping_add(2),
            position.x as f64,
            (position.y + 4.0) as f64,
            position.z as f64,
            3,
            6.0,
        ) as f64)
            > 0.6
        {
            // The existing wall intentionally remains from the previous floor.
            tile.floor = Self::builtin_block(world, Blocks::CARBON_STONE);
        }
    }

    /// Runs the complete procedural terrain pipeline and then places the actual
    /// launch schematic through the campaign's Schematics provider.
    pub fn generate(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        key: SectorId,
        params: &WorldParams,
        darkness: &impl Fn(&World, i32, i32) -> f32,
        mut place_launch_loadout: impl FnMut(
            i32,
            i32,
            &mut World,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        // Bind the generator's original built-in choices before any tile callbacks.
        let air = Self::builtin_block(world, Blocks::AIR);
        let stone = Self::builtin_block(world, Blocks::STONE);
        let arkycite_floor = Self::builtin_block(world, Blocks::ARKYCITE_FLOOR);
        let arkyic_stone = Self::builtin_block(world, Blocks::ARKYIC_STONE);
        let arkyic_vent = Self::builtin_block(world, Blocks::ARKYIC_VENT);
        let arkyic_wall = Self::builtin_block(world, Blocks::ARKYIC_WALL);
        let beryllic_stone = Self::builtin_block(world, Blocks::BERYLLIC_STONE);
        let carbon_stone = Self::builtin_block(world, Blocks::CARBON_STONE);
        let carbon_vent = Self::builtin_block(world, Blocks::CARBON_VENT);
        let carbon_wall = Self::builtin_block(world, Blocks::CARBON_WALL);
        let crystalline_stone = Self::builtin_block(world, Blocks::CRYSTALLINE_STONE);
        let crystal_blocks = Self::builtin_block(world, Blocks::CRYSTAL_BLOCKS);
        let crystal_cluster = Self::builtin_block(world, Blocks::CRYSTAL_CLUSTER);
        let crystal_floor = Self::builtin_block(world, Blocks::CRYSTAL_FLOOR);
        let crystal_orbs = Self::builtin_block(world, Blocks::CRYSTAL_ORBS);
        let dense_red_stone = Self::builtin_block(world, Blocks::DENSE_RED_STONE);
        let graphitic_wall = Self::builtin_block(world, Blocks::GRAPHITIC_WALL);
        let ore_crystal_thorium = Self::builtin_block(world, Blocks::ORE_CRYSTAL_THORIUM);
        let ore_tungsten = Self::builtin_block(world, Blocks::ORE_TUNGSTEN);
        let red_ice = Self::builtin_block(world, Blocks::RED_ICE);
        let red_stone = Self::builtin_block(world, Blocks::RED_STONE);
        let red_stone_vent = Self::builtin_block(world, Blocks::RED_STONE_VENT);
        let red_stone_wall = Self::builtin_block(world, Blocks::RED_STONE_WALL);
        let regolith = Self::builtin_block(world, Blocks::REGOLITH);
        let regolith_wall = Self::builtin_block(world, Blocks::REGOLITH_WALL);
        let rhyolite = Self::builtin_block(world, Blocks::RHYOLITE);
        let rhyolite_crater = Self::builtin_block(world, Blocks::RHYOLITE_CRATER);
        let rhyolite_vent = Self::builtin_block(world, Blocks::RHYOLITE_VENT);
        let rough_rhyolite = Self::builtin_block(world, Blocks::ROUGH_RHYOLITE);
        let slag = Self::builtin_block(world, Blocks::SLAG);
        let spawn = Self::builtin_block(world, Blocks::SPAWN);
        let vibrant_crystal_cluster = Self::builtin_block(world, Blocks::VIBRANT_CRYSTAL_CLUSTER);
        let wall_ore_beryllium = Self::builtin_block(world, Blocks::WALL_ORE_BERYLLIUM);
        let yellow_stone = Self::builtin_block(world, Blocks::YELLOW_STONE);
        let yellow_stone_plates = Self::builtin_block(world, Blocks::YELLOW_STONE_PLATES);
        let yellow_stone_vent = Self::builtin_block(world, Blocks::YELLOW_STONE_VENT);
        let yellow_stone_wall = Self::builtin_block(world, Blocks::YELLOW_STONE_WALL);
        let sector_borrow = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow();
        let sector = &*sector_borrow;
        self.base.prepare(sector, params);
        let parameters = *parameters().read().unwrap();
        let (width, height) = (world.width(), world.height());
        let mut rect = sector.rect.clone();
        let sector_position = sector.tile.v;
        drop(sector_borrow);
        for y in 0..height {
            for x in 0..width {
                let mut generated = TileGen {
                    floor: stone.clone(),
                    block: air.clone(),
                    overlay: air.clone(),
                };
                let position = rect.project(x as f32 / width as f32, y as f32 / height as f32);
                self.gen_tile_with(position, &mut generated, world, &parameters);
                world.tiles.set(
                    x,
                    y,
                    Tile::with_blocks(x, y, generated.floor, generated.overlay, generated.block),
                );
            }
        }

        let noise = |x, y, octaves, falloff, scale, magnitude| {
            PlanetGenerator::noise(&rect, x, y, octaves, falloff, scale, magnitude)
        };
        if (self.raw_temp(sector_position) as f64) > 0.7 {
            BasicGenerator::pass(
                world,
                combat,
                access,
                frame,
                &mut self.base.rand,
                |_, _, x, y, tile| {
                    if tile.floor != red_ice {
                        let value =
                            noise((x + 782) as f32, y as f32, 7.0, 0.8f32 as f64, 280.0, 1.0);
                        if value > 0.62 {
                            tile.floor = if value > 0.635 {
                                slag.clone()
                            } else {
                                yellow_stone.clone()
                            };
                            tile.overlay = air.clone();
                        }
                        if value > 0.55 && tile.floor == beryllic_stone {
                            tile.floor = yellow_stone.clone();
                        }
                    }
                },
            )?;
        }
        BasicGenerator::cells(world, combat, access, frame, 4, 16, 16, 3)?;
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |_, _, x, y, tile| {
                if tile.floor == regolith
                    && noise(x as f32, y as f32, 3.0, 0.4f32 as f64, 13.0, 1.0) > 0.59
                {
                    tile.block = regolith_wall.clone();
                }
            },
        )?;

        let length = width as f32 / 2.6;
        let mut translation = Vec2::ZERO;
        translation.trns(self.base.rand.random_max(360.0), length);
        let (spawn_x, spawn_y) = (
            (translation.x + width as f32 / 2.0) as i32,
            (translation.y + height as f32 / 2.0) as i32,
        );
        let (end_x, end_y) = (
            (-translation.x + width as f32 / 2.0) as i32,
            (-translation.y + height as f32 / 2.0) as i32,
        );
        let max_distance = Mathf::dst(width as f32 / 2.0, height as f32 / 2.0, 0.0, 0.0);
        BasicGenerator::erase(world, combat, access, frame, spawn_x, spawn_y, 15)?;
        let path = BasicGenerator::pathfind(
            world,
            (spawn_x, spawn_y),
            (end_x, end_y),
            |tile| {
                let block = world.resolve_block(&tile.block);
                let solid = world.solid(tile.x as i32, tile.y as i32);
                // Tile implements Position through drawx/drawy, not tile coordinates.
                (if solid { 300.0 } else { 0.0 }) + max_distance
                    - Mathf::dst(
                        tile.drawx(block),
                        tile.drawy(block),
                        width as f32 / 2.0,
                        height as f32 / 2.0,
                    ) / 10.0
            },
            darkness,
        );
        BasicGenerator::brush(world, combat, access, frame, &path, 9)?;
        BasicGenerator::erase(world, combat, access, frame, end_x, end_y, 15)?;

        let (liquid_scale, liquid_threshold) = (parameters.liq_scl, parameters.liq_thresh);
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile| {
                if tile.floor != beryllic_stone {
                    return;
                }
                if (noise(x as f32, y as f32 + 500.0, 5.0, 0.6f32 as f64, 40.0, 1.0) - 0.5).abs()
                    < 0.09
                {
                    tile.floor = arkyic_stone.clone();
                }
                if BasicGenerator::near_wall(world, x, y) {
                    return;
                }
                if noise(
                    (x + 300) as f32,
                    y as f32 - x as f32 * 1.6 + 100.0,
                    4.0,
                    0.8f32 as f64,
                    liquid_scale as f64,
                    1.0,
                ) > liquid_threshold
                {
                    tile.floor = arkycite_floor.clone();
                }
            },
        )?;
        BasicGenerator::median(world, combat, access, frame, 2, 0.6, Some(&arkycite_floor))?;
        BasicGenerator::blend(world, access, combat, frame, &arkycite_floor, &arkyic_stone, 4.0)?;
        BasicGenerator::blend(world, access, combat, frame, &slag, &yellow_stone_plates, 4.0)?;
        BasicGenerator::distort(world, combat, access, frame, 10.0, 12.0, &noise)?;
        BasicGenerator::distort(world, combat, access, frame, 5.0, 7.0, &noise)?;
        BasicGenerator::median(world, combat, access, frame, 2, 0.6, Some(&arkycite_floor))?;
        BasicGenerator::median(world, combat, access, frame, 3, 0.6, Some(&slag))?;

        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile| {
                if noise(
                    x as f32,
                    (y + 600 + x) as f32,
                    5.0,
                    0.86f32 as f64,
                    60.0,
                    1.0,
                ) < 0.41
                    && tile.floor == rhyolite
                {
                    tile.floor = rough_rhyolite.clone();
                }
                if tile.floor == slag
                    && Mathf::within(
                        x as f32,
                        y as f32,
                        spawn_x as f32,
                        spawn_y as f32,
                        30.0 + noise(x as f32, y as f32, 2.0, 0.8f32 as f64, 9.0, 15.0),
                    )
                {
                    tile.floor = yellow_stone_plates.clone();
                }
                if (tile.floor == arkycite_floor || tile.floor == arkyic_stone)
                    && world.resolve_block(&tile.block).is_static()
                {
                    tile.block = arkyic_wall.clone();
                }
                let mut maximum = 0.0f32;
                for point in Geometry::D8 {
                    maximum = maximum.max(darkness(world, x + point.x, y + point.y));
                }
                if maximum > 0.0 {
                    tile.block = world.floor(&tile.floor).unwrap().wall.clone().unwrap();
                    if tile.block == air {
                        tile.block = yellow_stone_wall.clone();
                    }
                }
                if tile.floor == yellow_stone_plates
                    && noise((x + 78 + y) as f32, y as f32, 3.0, 0.8f32 as f64, 6.0, 1.0) > 0.44
                {
                    tile.floor = yellow_stone.clone();
                }
                if tile.floor == red_stone
                    && noise(
                        (x + 78 - y) as f32,
                        y as f32,
                        4.0,
                        0.73f32 as f64,
                        19.0,
                        1.0,
                    ) > 0.63
                {
                    tile.floor = dense_red_stone.clone();
                }
            },
        )?;
        BasicGenerator::inverse_flood_fill(world, combat, access, frame, (spawn_x, spawn_y))?;
        BasicGenerator::blend(world, access, combat, frame, &red_stone_wall, &dense_red_stone, 4.0)?;
        BasicGenerator::erase(world, combat, access, frame, end_x, end_y, 6)?;
        world.set_overlay_ref(end_x, end_y, spawn.clone(), access, combat, frame)?;

        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, random, x, y, tile| {
                if tile.block != air {
                    if BasicGenerator::near_air(world, x, y) {
                        if tile.block == carbon_wall
                            && noise((x + 78) as f32, y as f32, 4.0, 0.7f32 as f64, 33.0, 1.0)
                                > 0.52
                        {
                            tile.block = graphitic_wall.clone();
                        } else if tile.block != carbon_wall
                            && noise((x + 782) as f32, y as f32, 4.0, 0.8f32 as f64, 38.0, 1.0)
                                > 0.665
                        {
                            tile.overlay = wall_ore_beryllium.clone();
                        }
                    }
                } else if !BasicGenerator::near_wall(world, x, y) {
                    if noise(
                        (x + 150) as f32,
                        (y + x * 2 + 100) as f32,
                        4.0,
                        0.8f32 as f64,
                        55.0,
                        1.0,
                    ) > 0.76
                    {
                        tile.overlay = ore_tungsten.clone();
                    }
                    if noise(
                        (x + 999) as f32,
                        (y + 600 - x) as f32,
                        4.0,
                        0.63f32 as f64,
                        45.0,
                        1.0,
                    ) < 0.27
                        && tile.floor == crystalline_stone
                    {
                        tile.overlay = ore_crystal_thorium.clone();
                    }
                }
                if noise(
                    (x + 999) as f32,
                    (y + 600 - x) as f32,
                    5.0,
                    0.8f32 as f64,
                    45.0,
                    1.0,
                ) < 0.44
                    && tile.floor == crystalline_stone
                {
                    tile.floor = crystal_floor.clone();
                }
                if tile.block == air
                    && (tile.floor == crystalline_stone || tile.floor == crystal_floor)
                    && random.chance(0.09)
                    && BasicGenerator::near_wall(world, x, y)
                    && !BasicGenerator::near(world, x, y, 4, &crystal_cluster)
                    && !BasicGenerator::near(world, x, y, 4, &vibrant_crystal_cluster)
                {
                    tile.block = if tile.floor == crystal_floor {
                        vibrant_crystal_cluster.clone()
                    } else {
                        crystal_cluster.clone()
                    };
                    tile.overlay = air.clone();
                }
                if tile.block == arkyic_wall
                    && random.chance(0.23)
                    && BasicGenerator::near_air(world, x, y)
                    && !BasicGenerator::near(world, x, y, 3, &crystal_orbs)
                {
                    tile.block = crystal_orbs.clone();
                    tile.overlay = air.clone();
                }
                if tile.block == regolith_wall
                    && random.chance(0.3)
                    && BasicGenerator::near_air(world, x, y)
                    && !BasicGenerator::near(world, x, y, 3, &crystal_blocks)
                {
                    tile.block = crystal_blocks.clone();
                    tile.overlay = air.clone();
                }
            },
        )?;
        BasicGenerator::pass_with_context(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile, combat, access, frame| {
                if world.floor(&tile.overlay).unwrap().wall_ore
                    || world.resolve_block(&tile.block).item_drop.is_some()
                    || (tile.block == air && tile.overlay != air)
                {
                    BasicGenerator::remove_wall(
                        world, combat, access, frame, x, y, 3,
                        |world, block| {
                            world.environment.definitions.get(&block.object_id()).is_some_and(|definition| {
                                matches!(&*definition.borrow(), EnvironmentBlock::TallBlock(_))
                            })
                        },
                    )?;
                }
                Ok(())
            },
        )?;
        BasicGenerator::trim_dark(world, combat, access, frame, darkness)?;

        let minimum_vents = self.base.rand.random_int(6, 9);
        let mut vent_count = 0;
        'natural_vents: for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            let (x, y, floor) = (tile.x as i32, tile.y as i32, tile.floor.clone());
            if (floor == rhyolite || floor == rough_rhyolite) && self.base.rand.chance(0.002) {
                for dx in -2..=2 {
                    for dy in -2..=2 {
                        let Some(other) = world.tile(x + dx, y + dy) else {
                            continue 'natural_vents;
                        };
                        if other.floor != rhyolite && other.floor != rough_rhyolite
                            || world.resolve_block(&other.block).solid
                        {
                            continue 'natural_vents;
                        }
                    }
                }
                vent_count += 1;
                for (dx, dy) in SteamVent::OFFSETS {
                    world.set_floor_ref(x + dx + 1, y + dy + 1, rhyolite_vent.clone(), access, combat, frame)?;
                }
            }
        }
        let mut iterations = 0;
        // The five bounded passes are part of the original algorithm.
        while vent_count < minimum_vents && iterations < 5 {
            iterations += 1;
            'additional_vents: for index in 0..world.tiles.array.len() {
                let tile = world.tiles.geti(index);
                let (x, y) = (tile.x as i32, tile.y as i32);
                if self.base.rand.chance(0.00018 * (1 + iterations) as f64)
                    && !Mathf::within(x as f32, y as f32, spawn_x as f32, spawn_y as f32, 5.0)
                {
                    if (tile.floor == crystalline_stone || tile.floor == crystal_floor) {
                        continue;
                    }
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            let Some(other) = world.tile(x + dx, y + dy) else {
                                continue 'additional_vents;
                            };
                            if world.resolve_block(&other.block).solid
                                || world
                                    .resolve_block(&other.floor)
                                    .attributes
                                    .get(Attribute::STEAM)
                                    != 0.0
                                || (other.floor == slag || other.floor == arkycite_floor)
                            {
                                continue 'additional_vents;
                            }
                        }
                    }
                    let (floor, second_floor, vent, x_direction) =
                        if tile.floor == beryllic_stone || tile.floor == arkyic_stone {
                            (&arkyic_stone, &arkyic_stone, &arkyic_vent, 1)
                        } else if tile.floor == yellow_stone
                            || tile.floor == yellow_stone_plates
                            || tile.floor == regolith
                        {
                            (&yellow_stone, &yellow_stone_plates, &yellow_stone_vent, 1)
                        } else if tile.floor == red_stone || tile.floor == dense_red_stone {
                            (&dense_red_stone, &red_stone, &red_stone_vent, -1)
                        } else if tile.floor == carbon_stone {
                            (&carbon_stone, &carbon_stone, &carbon_vent, 1)
                        } else {
                            (&rhyolite, &rhyolite_crater, &rhyolite_vent, 1)
                        };
                    vent_count += 1;
                    for (dx, dy) in SteamVent::OFFSETS {
                        world.set_floor_ref(x + dx + 1, y + dy + 1, vent.clone(), access, combat, frame)?;
                    }
                    let radius = self.base.rand.random_int(6, 14);
                    let radius_squared = radius * radius;
                    for cx in -radius..=radius {
                        for cy in -radius..=radius {
                            let (rx, ry) = (cx + x, cy + y);
                            let skewed_y = cy as f32 + cx as f32 * 0.9;
                            if (cx * cx) as f32 + skewed_y * skewed_y
                                <= radius_squared as f32
                                    - noise(
                                        rx as f32,
                                        ry as f32 + rx as f32 * 2.0 * x_direction as f32,
                                        2.0,
                                        0.7f32 as f64,
                                        8.0,
                                        (radius_squared as f32 * 1.1) as f64,
                                    )
                            {
                                if let Some(destination) = world.tile(rx, ry) {
                                    if world
                                        .resolve_block(&destination.floor)
                                        .attributes
                                        .get(Attribute::STEAM)
                                        == 0.0
                                        && destination.floor != rough_rhyolite
                                        && destination.floor != arkycite_floor
                                        && destination.floor != slag
                                    {
                                        let target = if self.base.rand.chance(0.08) {
                                            second_floor
                                        } else {
                                            floor
                                        };
                                        let destination = destination.object_ref();
                                        world.set_floor_on_tile(
                                            &destination, target.clone(), access, combat, frame, None,
                                        )?;
                                        if world
                                            .resolve_block(&world.resolve_tile(&destination).block)
                                            .is_static()
                                        {
                                            let wall =
                                                world.floor(floor).unwrap().wall.clone().unwrap();
                                            world.set_block_on_tile(
                                                &destination, wall, 0, 0, combat, access, frame, None,
                                            )?;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if world.floor(&tile.overlay).unwrap().needs_surface
                && !world
                    .floor(&tile.floor)
                    .unwrap()
                    .has_surface(world.resolve_block(&tile.floor))
            {
                let (x, y) = (tile.x as i32, tile.y as i32);
                world.set_overlay_ref(x, y, air.clone(), access, combat, frame)?;
            }
        }
        BasicGenerator::decoration(world, combat, access, frame, &mut self.base.rand, 0.017)?;
        frame.state.rules.borrow_mut().env = frame.services.planets[key.planet as usize].default_env;
        frame.state.rules.borrow_mut().place_range_check = true;
        place_launch_loadout(spawn_x, spawn_y, world, combat, access, frame)?;
        frame.state.rules.borrow_mut().waves = false;
        frame.state.rules.borrow_mut().hide_spawns = false;
        Ok(())
    }
}
