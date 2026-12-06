// Source: core/src/mindustry/maps/planet/TantrosPlanetGenerator.java
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec3, geom::Geometry},
        util::noise::Simplex,
    },
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    game::Rules,
    maps::generators::{BasicGenerator, PlanetGenerator},
    type_::{Sector, SectorId},
    world::{Tile, TileGen, WorldParams},
};
use std::io;

#[derive(Clone)]
pub struct TantrosPlanetGenerator {
    pub base: PlanetGenerator,
    pub c1: Color,
    pub c2: Color,
}

impl Default for TantrosPlanetGenerator {
    fn default() -> Self {
        Self {
            base: PlanetGenerator::new(1),
            c1: Color::rgba8888(0x5057a6ff),
            c2: Color::rgba8888(0x272766ff),
        }
    }
}

impl TantrosPlanetGenerator {
    pub const DEFAULT_LOADOUT: &'static str = "basicShard";

    pub fn new() -> Self {
        Self::default()
    }

    /// Tantros's source mesh has no height displacement.
    pub fn get_height(&self, _position: Vec3) -> f32 {
        0.0
    }

    pub fn get_color(&self, position: Vec3, output: &mut Color) {
        let depth = Simplex::noise3d(
            self.base.seed,
            2.0,
            0.56,
            1.7f32 as f64,
            position.x as f64,
            position.y as f64,
            position.z as f64,
        ) / 2.0;
        output
            .set(self.c1)
            .lerp(self.c2, Mathf::clamp(Mathf::round_step(depth, 0.15)))
            .a(1.0 - 0.2);
    }

    pub fn get_size_scl(&self) -> f32 {
        2000.0
    }

    /// The source deliberately leaves the existing weather entries unchanged.
    pub fn add_weather(&self, _sector: &Sector, _rules: &mut Rules) {}

    pub fn gen_tile(&mut self, world: &World, position: Vec3, tile: &mut TileGen) {
        tile.floor = world.block_ref(self.get_block(position));
        if tile.floor == world.block_ref(Blocks::REDMAT) && self.base.rand.chance(0.1) {
            tile.block = world.block_ref(Blocks::REDWEED);
        }
        if tile.floor == world.block_ref(Blocks::BLUEMAT) && self.base.rand.chance(0.03) {
            tile.block = world.block_ref(Blocks::PURBUSH);
        }
        if tile.floor == world.block_ref(Blocks::BLUEMAT) && self.base.rand.chance(0.002) {
            tile.block = world.block_ref(Blocks::YELLOW_CORAL);
        }
    }

    pub fn raw_height(&self, position: Vec3) -> f32 {
        Simplex::noise3d(
            self.base.seed,
            8.0,
            0.7f32 as f64,
            1.0,
            position.x as f64,
            position.y as f64,
            position.z as f64,
        )
    }

    pub fn get_block(&self, mut position: Vec3) -> ContentId {
        const TERRAIN: [[ContentId; 5]; 1] = [[
            Blocks::REDMAT,
            Blocks::REDMAT,
            Blocks::DARKSAND,
            Blocks::BLUEMAT,
            Blocks::BLUEMAT,
        ]];
        let height = Mathf::clamp(self.raw_height(position) * 1.2);
        position.scl(2.0);
        let temperature = Simplex::noise3d(
            self.base.seed,
            8.0,
            0.6,
            (1.0f32 / 2.0) as f64,
            position.x as f64,
            (position.y + 99.0) as f64,
            position.z as f64,
        );
        // Both clamps use the row width, exactly as the source does.
        TERRAIN[Mathf::clamp_int(
            (temperature * TERRAIN.len() as f32) as i32,
            0,
            TERRAIN[0].len() as i32 - 1,
        ) as usize][Mathf::clamp_int(
            (height * TERRAIN[0].len() as f32) as i32,
            0,
            TERRAIN[0].len() as i32 - 1,
        ) as usize]
    }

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
        let sector_borrow = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow();
        let sector = &*sector_borrow;
        self.base.prepare(sector, params);
        let (width, height) = (world.width(), world.height());
        let mut rect = sector.rect.clone();
        drop(sector_borrow);
        let mut generated = TileGen::new(&world.blocks);
        for y in 0..height {
            for x in 0..width {
                generated.reset(&world.blocks);
                let position = rect.project(x as f32 / width as f32, y as f32 / height as f32);
                self.gen_tile(world, position, &mut generated);
                world.tiles.set(
                    x,
                    y,
                    Tile::with_blocks(
                        x,
                        y,
                        generated.floor.clone(),
                        generated.overlay.clone(),
                        generated.block.clone(),
                    ),
                );
            }
        }
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile| {
                let mut maximum = 0.0f32;
                for offset in Geometry::D8 {
                    maximum = maximum.max(darkness(world, x + offset.x, y + offset.y));
                }
                if maximum > 0.0 {
                    tile.block = world.floor(&tile.floor).unwrap().wall.clone().unwrap();
                }
                // The original computes noise(x, y, 40, 1) here, but its only body is
                // a commented-out coral assignment. Pure noise has no side effects.
            },
        )?;
        place_launch_loadout(width / 2, height / 2, world, combat, access, frame)
    }
}
