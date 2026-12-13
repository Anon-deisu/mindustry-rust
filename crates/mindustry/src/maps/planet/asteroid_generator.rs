// Source: core/src/mindustry/maps/planet/AsteroidGenerator.java
// Source: core/src/mindustry/maps/generators/BlankPlanetGenerator.java
use crate::{
    arc::{
        math::{Mathf, Rand, Vec3, geom::Geometry},
        util::noise::{Ridged, Simplex},
    },
    content::{Blocks, ContentRegistry, Loadouts},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    game::{SchematicHandle, Waves},
    graphics::g3d::PlanetParams,
    maps::generators::{BasicGenerator, PlanetGenerator},
    type_::{Sector, SectorId},
    world::WorldParams,
};
use std::{cell::RefCell, io, rc::Rc};

pub type AsteroidGeneratorRef = Rc<RefCell<AsteroidGenerator>>;

/// Built-in choices refer to Loadouts. A parsed schematic retains its own handle.
#[derive(Clone, Debug)]
pub enum AsteroidLoadout {
    Shard,
    Foundation,
    Nucleus,
    Bastion,
    Schematic(SchematicHandle),
}

impl AsteroidLoadout {
    pub fn resolve(&self, loadouts: &Loadouts) -> SchematicHandle {
        Rc::clone(match self {
            Self::Shard => &loadouts.basic_shard,
            Self::Foundation => &loadouts.basic_foundation,
            Self::Nucleus => &loadouts.basic_nucleus,
            Self::Bastion => &loadouts.basic_bastion,
            Self::Schematic(schematic) => schematic,
        })
    }
}

#[derive(Debug)]
pub struct AsteroidGenerator {
    pub base: PlanetGenerator,
    pub default_loadout: AsteroidLoadout,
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
    /// Stored by the parser. Stone is selected after the four chance checks.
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
            default_loadout: AsteroidLoadout::Nucleus,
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
    pub const SECTOR_SIZE: i32 = 500;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_sector_size(&self, _sector: &Sector) -> i32 {
        Self::SECTOR_SIZE
    }

    pub fn asteroid(
        &mut self,
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        ax: i32,
        ay: i32,
        radius: i32,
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
        let floor = frame.services.registry.block_builtin_reference(floor);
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
                    world.set_floor_ref(x, y, floor.clone(), access, combat, frame)?;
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
        unit_flags: impl Fn(&crate::ctype::ContentRef, &UnitCombatAccess<'_>) -> (bool, bool),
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

        let planet = frame.state.rules.borrow().sector
            .expect("Asteroid generation requires a campaign sector")
            .planet;
        self.seed = frame.services.planets[planet as usize].id() as i32;
        self.rand = Some(Rand::new(self.seed as i64));
        let (width, height) = (world.width(), world.height());
        let (sx, sy) = (width / 2, height / 2);
        let background = registry.block_builtin_reference(Blocks::EMPTY);
        let stone = registry.block_builtin_reference(Blocks::STONE);
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            world.set_floor_ref(tile.x as i32, tile.y as i32, background.clone(), access, combat, frame)?;
        }
        let radius = self.rand.as_mut().unwrap().random_int(30, 50);
        self.asteroid(world, access, combat, frame, sx, sy, radius)?;

        let amount = self.rand.as_mut().unwrap().random_int(self.min, self.max);
        for _ in 0..amount {
            let random = self.rand.as_mut().unwrap();
            let radius = random.random(self.rad_min, self.rad_max);
            let ax = random.random(radius, width as f32 - radius);
            let ay = random.random(radius, height as f32 - radius);
            self.asteroid(world, access, combat, frame, ax as i32, ay as i32, radius as i32)?;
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
            self.asteroid(world, access, combat, frame, ax as i32, ay as i32, radius as i32)?;
        }

        let (seed, floor_octaves, floor_persistence, floor_scale, floor_magnitude) =
            (self.seed, self.foct, self.fper, self.fscl, self.fmag);
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |_, _, x, y, tile| {
                if tile.floor != background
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
                    tile.floor = stone.clone();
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
                if tile.floor == background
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
                            && world.tiles.getn(dx, dy).floor == background
                        {
                            return;
                        }
                    }
                }
                tile.block = world.floor(&tile.floor).unwrap().wall.clone().unwrap();
            },
        )?;
        let ferric_stone = registry.block_builtin_reference(Blocks::FERRIC_STONE);
        let ferric_craters = registry.block_builtin_reference(Blocks::FERRIC_CRATERS);
        let craters = registry.block_builtin_reference(Blocks::CRATERS);
        let random = self.rand.as_mut().unwrap();
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |_, _, _, _, tile| {
                if tile.floor == ferric_stone && random.chance(0.02) {
                    tile.floor = ferric_craters.clone();
                }
                if tile.floor == stone && random.chance(0.02) {
                    tile.floor = craters.clone();
                }
            },
        )?;
        BasicGenerator::decoration(world, combat, access, frame, &mut self.base.rand, 0.017)?;

        let rect = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow()
            .rect
            .clone();
        let noise = |x, y, octaves, falloff, scale, magnitude| {
            PlanetGenerator::noise(&rect, x, y, octaves, falloff, scale, magnitude)
        };
        let ore_lead = registry.block_builtin_reference(Blocks::ORE_LEAD);
        let stone_wall = registry.block_builtin_reference(Blocks::STONE_WALL);
        let ore_copper = registry.block_builtin_reference(Blocks::ORE_COPPER);
        let ore_thorium = registry.block_builtin_reference(Blocks::ORE_THORIUM);
        let beryllic_stone = registry.block_builtin_reference(Blocks::BERYLLIC_STONE);
        let carbon_stone = registry.block_builtin_reference(Blocks::CARBON_STONE);
        let carbon_wall = registry.block_builtin_reference(Blocks::CARBON_WALL);
        let graphitic_wall = registry.block_builtin_reference(Blocks::GRAPHITIC_WALL);
        let beryllic_stone_wall = registry.block_builtin_reference(Blocks::BERYLLIC_STONE_WALL);
        let wall_ore_beryllium = registry.block_builtin_reference(Blocks::WALL_ORE_BERYLLIUM);
        BasicGenerator::ore_around(
            world,
            access,
            combat,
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
            access,
            combat,
            frame,
            &ore_copper,
            &ferric_stone,
            5.0,
            0.8 * self.copper_scale,
            &noise,
        )?;
        BasicGenerator::ore(
            world,
            access,
            combat,
            frame,
            &ore_thorium,
            &beryllic_stone,
            4.0,
            0.9 * self.thorium_scl,
            &noise,
        )?;
        BasicGenerator::ore(
            world,
            access,
            combat,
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
            |_, _, x, y, tile| {
                if tile.floor != stone {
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
                    tile.overlay = registry.block_builtin_reference(Blocks::ORE_TITANIUM);
                }
            },
        )?;
        let spawn_side = self.rand.as_mut().unwrap().random_int_max(3) as usize;
        let size_offset = width / 2 - 1;
        let edge = Geometry::D8_EDGE[spawn_side];
        world.set_overlay_ref(
            size_offset * edge.x + width / 2,
            size_offset * edge.y + height / 2,
            registry.block_builtin_reference(Blocks::SPAWN),
            access,
            combat,
            frame,
        )?;
        place_launch_loadout(sx, sy, world, combat, access, frame)?;

        frame.state.rules.borrow_mut().planet_background = Some(PlanetParams {
            planet: key.planet,
            zoom: 1.0,
            cam_pos: Vec3::new(1.2388899, 1.6047299, 2.4758825),
            ..PlanetParams::default()
        });
        frame.state.rules.borrow_mut().drag_multiplier = 0.7;
        frame.state.rules.borrow_mut().border_darkness = false;
        frame.state.rules.borrow_mut().waves = true;
        frame.state.rules.borrow_mut().hide_spawns = false;
        frame.state.rules.borrow_mut().spawns = Waves::generate(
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
