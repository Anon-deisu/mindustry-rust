// Source: core/src/mindustry/maps/planet/AsteroidGenerator.java
// Source: core/src/mindustry/maps/generators/BlankPlanetGenerator.java
use crate::{
    ContentId,
    arc::{
        math::{Mathf, Rand, Vec3, geom::Geometry},
        util::noise::{Ridged, Simplex},
    },
    content::{Blocks, ContentRegistry},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    game::Waves,
    graphics::g3d::PlanetParams,
    maps::generators::{BasicGenerator, PlanetGenerator},
    type_::{Sector, SectorId},
    world::WorldParams,
};
use std::io;

pub struct AsteroidGenerator {
    pub base: PlanetGenerator,
    pub min: i32,
    pub max: i32,
    pub octaves: i32,
    pub foct: i32,
    pub rad_min: f32,
    pub rad_max: f32,
    pub persistence: f32,
    pub scale: f32,
    pub mag: f32,
    pub thresh: f32,
    pub fmag: f32,
    pub fscl: f32,
    pub fper: f32,
    pub stone_chance: f32,
    pub ice_chance: f32,
    pub carbon_chance: f32,
    pub beryl_chance: f32,
    pub ferric_chance: f32,
    pub thorium_scl: f32,
    pub copper_scale: f32,
    pub lead_scale: f32,
    pub graphite_scale: f32,
    pub beryllium_scale: f32,
    /// These two fields intentionally shadow the inherited PlanetGenerator
    /// fields in Java; terrain decoration still uses base.rand.
    pub rand: Option<Rand>,
    pub seed: i32,
}

impl Default for AsteroidGenerator {
    fn default() -> Self {
        Self {
            base: PlanetGenerator::new(0),
            min: 20,
            max: 30,
            octaves: 2,
            foct: 3,
            rad_min: 12.0,
            rad_max: 60.0,
            persistence: 0.4,
            scale: 30.0,
            mag: 0.46,
            thresh: 1.0,
            fmag: 0.5,
            fscl: 50.0,
            fper: 0.6,
            stone_chance: 0.0,
            ice_chance: 0.0,
            carbon_chance: 0.0,
            beryl_chance: 0.0,
            ferric_chance: 1.0,
            thorium_scl: 1.0,
            copper_scale: 1.0,
            lead_scale: 1.0,
            graphite_scale: 1.0,
            beryllium_scale: 1.0,
            rand: None,
            seed: 0,
        }
    }
}

impl AsteroidGenerator {
    pub const DEFAULT_LOADOUT: &'static str = "basicNucleus";

    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_sector_size(&self, _sector: &Sector) -> i32 {
        500
    }

    pub fn asteroid(
        &mut self,
        world: &mut World,
        ax: i32,
        ay: i32,
        radius: i32,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let random = self
            .rand
            .as_mut()
            .expect("AsteroidGenerator.generate initializes its random stream");
        let floor = if random.chance(self.ice_chance as f64) {
            Blocks::ICE
        } else if random.chance(self.carbon_chance as f64) {
            Blocks::CARBON_STONE
        } else if random.chance(self.beryl_chance as f64) {
            Blocks::BERYLLIC_STONE
        } else if random.chance(self.ferric_chance as f64) {
            Blocks::FERRIC_STONE
        } else {
            Blocks::STONE
        };
        let floor = world.block_ref(floor);
        for x in ax - radius..=ax + radius {
            for y in ay - radius..=ay + radius {
                if world.tiles.in_bounds(x, y)
                    && Mathf::dst(x as f32, y as f32, ax as f32, ay as f32) / radius as f32
                        + Simplex::noise2d(
                            self.seed,
                            self.octaves as f64,
                            self.persistence as f64,
                            (1.0f32 / self.scale) as f64,
                            x as f64,
                            y as f64,
                        ) * self.mag
                        < self.thresh
                {
                    world.set_floor_ref_with_context(x, y, floor.clone(), access, frame)?;
                }
            }
        }
        Ok(())
    }

    pub fn generate(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        key: SectorId,
        params: &WorldParams,
        registry: &ContentRegistry,
        unit_flags: impl Fn(ContentId, &UnitCombatAccess<'_>) -> (bool, bool),
        mut place_launch_loadout: impl FnMut(
            i32,
            i32,
            &mut World,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        // BlankPlanetGenerator initializes only the inherited RNG, not its seed.
        self.base.rand.set_seed(
            key.id
                .wrapping_add(params.seed_offset)
                .wrapping_add(self.base.base_seed) as i64,
        );
        world.tiles.fill();

        self.seed = frame
            .state
            .rules
            .sector
            .expect("Asteroid generation requires a campaign sector")
            .planet as i32;
        self.rand = Some(Rand::new(self.seed as i64));
        let (width, height) = (world.width(), world.height());
        let (sx, sy) = (width / 2, height / 2);
        let background = world.block_ref(Blocks::EMPTY);
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index).object_ref();
            world.set_floor_on_tile_with_context(&tile, background.clone(), access, frame)?;
        }
        let radius = self.rand.as_mut().unwrap().random_int(30, 50);
        self.asteroid(world, sx, sy, radius, access, frame)?;

        let amount = self.rand.as_mut().unwrap().random_int(self.min, self.max);
        for _ in 0..amount {
            let random = self.rand.as_mut().unwrap();
            let radius = random.random(self.rad_min, self.rad_max);
            let ax = random.random(radius, width as f32 - radius);
            let ay = random.random(radius, height as f32 - radius);
            self.asteroid(world, ax as i32, ay as i32, radius as i32, access, frame)?;
        }
        let smalls = self
            .rand
            .as_mut()
            .unwrap()
            .random_int(self.min, self.max)
            .wrapping_mul(3);
        for _ in 0..smalls {
            let random = self.rand.as_mut().unwrap();
            // random(1, 8) selects the integer overload before conversion to float.
            let radius = random.random_int(1, 8) as f32;
            let ax = random.random(radius, width as f32 - radius);
            let ay = random.random(radius, height as f32 - radius);
            self.asteroid(world, ax as i32, ay as i32, radius as i32, access, frame)?;
        }

        let (seed, floor_octaves, floor_persistence, floor_scale, floor_magnitude) =
            (self.seed, self.foct, self.fper, self.fscl, self.fmag);
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile| {
                if tile.floor != world.block_ref(Blocks::EMPTY)
                    && Ridged::noise2d(
                        seed,
                        x as f64,
                        y as f64,
                        floor_octaves,
                        floor_persistence as f64,
                        (1.0f32 / floor_scale) as f64,
                    ) - Ridged::noise2d(seed, x as f64, y as f64, 1, 1.0, 5.0) / 2.7
                        > floor_magnitude
                {
                    tile.floor = world.block_ref(Blocks::STONE);
                }
            },
        )?;
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile| {
                if tile.floor == world.block_ref(Blocks::EMPTY)
                    || Ridged::noise2d(
                        seed.wrapping_add(1),
                        x as f64,
                        y as f64,
                        4,
                        0.7f32 as f64,
                        (1.0f32 / 60.0) as f64,
                    ) > 0.45
                    || Mathf::within(
                        x as f32,
                        y as f32,
                        sx as f32,
                        sy as f32,
                        20.0 + Ridged::noise2d(
                            seed,
                            x as f64,
                            y as f64,
                            3,
                            0.5f32 as f64,
                            (1.0f32 / 30.0) as f64,
                        ) * 6.0,
                    )
                {
                    return;
                }
                for dx in x - 6..=x + 6 {
                    for dy in y - 6..=y + 6 {
                        if Mathf::within(dx as f32, dy as f32, x as f32, y as f32, 6.0 + 0.0001)
                            && world.tiles.in_bounds(dx, dy)
                            && world.tiles.getn(dx, dy).floor == world.block_ref(Blocks::EMPTY)
                        {
                            return;
                        }
                    }
                }
                tile.block = world.floor(&tile.floor).unwrap().wall.clone().unwrap();
            },
        )?;
        let random = self.rand.as_mut().unwrap();
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, _, _, tile| {
                if tile.floor == world.block_ref(Blocks::FERRIC_STONE) && random.chance(0.02) {
                    tile.floor = world.block_ref(Blocks::FERRIC_CRATERS);
                }
                if tile.floor == world.block_ref(Blocks::STONE) && random.chance(0.02) {
                    tile.floor = world.block_ref(Blocks::CRATERS);
                }
            },
        )?;
        BasicGenerator::decoration(world, combat, access, frame, &mut self.base.rand, 0.017)?;

        let rect = frame.services.planets[key.planet as usize].sectors[key.id as usize]
            .rect
            .clone();
        let noise = |x, y, octaves, falloff, scale, magnitude| {
            PlanetGenerator::noise(&rect, x, y, octaves, falloff, scale, magnitude)
        };
        let ore_lead = world.block_ref(Blocks::ORE_LEAD);
        let stone_wall = world.block_ref(Blocks::STONE_WALL);
        let ore_copper = world.block_ref(Blocks::ORE_COPPER);
        let ferric_stone = world.block_ref(Blocks::FERRIC_STONE);
        let ore_thorium = world.block_ref(Blocks::ORE_THORIUM);
        let beryllic_stone = world.block_ref(Blocks::BERYLLIC_STONE);
        let carbon_stone = world.block_ref(Blocks::CARBON_STONE);
        let carbon_wall = world.block_ref(Blocks::CARBON_WALL);
        let graphitic_wall = world.block_ref(Blocks::GRAPHITIC_WALL);
        let beryllic_stone_wall = world.block_ref(Blocks::BERYLLIC_STONE_WALL);
        let wall_ore_beryllium = world.block_ref(Blocks::WALL_ORE_BERYLLIUM);
        BasicGenerator::ore_around(
            world,
            access,
            frame,
            &ore_lead,
            &stone_wall,
            3,
            70.0,
            0.6 * self.lead_scale,
            &noise,
        )?;
        BasicGenerator::ore(
            world,
            combat,
            access,
            frame,
            &ore_copper,
            &ferric_stone,
            5.0,
            0.8 * self.copper_scale,
            &noise,
        )?;
        BasicGenerator::ore(
            world,
            combat,
            access,
            frame,
            &ore_thorium,
            &beryllic_stone,
            4.0,
            0.9 * self.thorium_scl,
            &noise,
        )?;
        BasicGenerator::ore(
            world,
            combat,
            access,
            frame,
            &ore_thorium,
            &carbon_stone,
            4.0,
            0.9 * self.thorium_scl,
            &noise,
        )?;
        BasicGenerator::wall_ore(
            world,
            combat,
            access,
            frame,
            &carbon_wall,
            &graphitic_wall,
            35.0,
            0.57 * self.graphite_scale,
            &noise,
        )?;
        BasicGenerator::wall_ore(
            world,
            combat,
            access,
            frame,
            &beryllic_stone_wall,
            &wall_ore_beryllium,
            50.0,
            0.62 * self.beryllium_scale,
            &noise,
        )?;
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile| {
                if tile.floor != world.block_ref(Blocks::STONE) {
                    return;
                }
                let i = 4;
                if (0.5
                    - noise(
                        x as f32,
                        (y + i * 999) as f32 - x as f32 * 1.5,
                        2.0,
                        0.65,
                        (60 + i * 2) as f64,
                        1.0,
                    ))
                .abs()
                    > 0.26 * 1.0
                {
                    tile.overlay = world.block_ref(Blocks::ORE_TITANIUM);
                }
            },
        )?;
        let spawn_side = self.rand.as_mut().unwrap().random_int_max(3) as usize;
        let size_offset = width / 2 - 1;
        let edge = Geometry::D8_EDGE[spawn_side];
        world.set_overlay_ref_with_context(
            size_offset * edge.x + width / 2,
            size_offset * edge.y + height / 2,
            world.block_ref(Blocks::SPAWN),
            access,
            frame,
        )?;
        place_launch_loadout(sx, sy, world, combat, access, frame)?;

        frame.state.rules.planet_background = Some(PlanetParams {
            planet: key.planet,
            zoom: 1.0,
            cam_pos: Vec3::new(1.2388899, 1.6047299, 2.4758825),
            ..PlanetParams::default()
        });
        frame.state.rules.drag_multiplier = 0.7;
        frame.state.rules.border_darkness = false;
        frame.state.rules.waves = true;
        frame.state.rules.hide_spawns = false;
        frame.state.rules.spawns = Waves::generate(
            0.5,
            self.rand.as_mut().unwrap(),
            false,
            true,
            false,
            registry,
            |id| unit_flags(id, access),
        )
        .map_err(io::Error::other)?;
        Ok(())
    }
}
