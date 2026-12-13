// Source: core/src/mindustry/maps/planet/SerpuloPlanetGenerator.java
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand, Vec2, Vec3, geom::Geometry},
        util::noise::{Ridged, Simplex},
    },
    content::{Blocks, Liquids},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    game::{GameState, Team, Waves},
    maps::generators::{
        BasicGenerator, PlanetGenerator,
        base_generator::{
            BaseGenerator, BaseGeneratorCallbacks, GenerationEnvironment, GenerationRandom,
        },
    },
    type_::{ItemSeq, Planet, Sector, SectorId, SectorPreset, SectorRect},
    ui::fonts::{ContentIcons, icon_code},
    world::{Tile, TileGen, WorldParams},
};
use std::{
    collections::HashSet,
    io,
    sync::atomic::{AtomicBool, Ordering},
};

pub static INDIRECT_PATHS: AtomicBool = AtomicBool::new(false);
pub static GEN_LAKES: AtomicBool = AtomicBool::new(false);

pub struct SerpuloPlanetGenerator {
    pub base: PlanetGenerator,
    pub basegen: BaseGenerator,
    pub height_y_offset: f32,
    pub scale: f32,
    pub water_offset: f32,
    pub height_scale: f32,
    pub base_position: Vec3,
}

#[derive(Clone, Copy)]
struct SerpuloVisualSector {
    position: Vec3,
    enemy_base: bool,
    captured: bool,
    has_base: bool,
    difficulty: Option<f32>,
    light_coverage: f32,
}

/// Immutable inputs for Planet.reloadMeshAsync's background mesh sampling.
pub struct SerpuloVisualSnapshot {
    generator: SerpuloPlanetGenerator,
    sectors: Vec<SerpuloVisualSector>,
    colors: Vec<(Color, f32)>,
}

impl SerpuloVisualSnapshot {
    pub fn get_height(&self, position: Vec3) -> f32 {
        self.generator.get_height(position)
    }

    pub fn get_color(&self, position: Vec3, output: &mut Color) {
        let mut block = self.generator.visual_block(
            position,
            true,
            self.sectors
                .iter()
                .filter(|sector| sector.enemy_base)
                .map(|sector| sector.position),
        );
        if block == Blocks::SALT {
            block = Blocks::SAND;
        }
        let (color, albedo) = self.colors[block as usize];
        output.set(color).a(1.0 - albedo);
    }

    pub fn get_emissive_color(&self, position: Vec3, output: &mut Color) {
        self.generator
            .emissive_color(position, output, self.sectors.iter().copied());
    }
}

impl Default for SerpuloPlanetGenerator {
    fn default() -> Self {
        Self {
            base: PlanetGenerator::new(0),
            basegen: BaseGenerator::default(),
            height_y_offset: 42.7,
            scale: 5.0,
            water_offset: 0.04,
            height_scale: 1.01,
            base_position: Vec3::new(0.9341721, 0.0, 0.3568221),
        }
    }
}

impl SerpuloPlanetGenerator {
    pub const DEFAULT_LOADOUT: &'static str = "basicShard";
    pub const WATER: f32 = 2.0 / 13.0;
    pub const TERRAIN: [[ContentId; 13]; 13] = [
        [
            Blocks::WATER,
            Blocks::DARKSAND_WATER,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::DARKSAND_TAINTED_WATER,
            Blocks::STONE,
            Blocks::STONE,
        ],
        [
            Blocks::WATER,
            Blocks::DARKSAND_WATER,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::DARKSAND_TAINTED_WATER,
            Blocks::STONE,
            Blocks::STONE,
            Blocks::STONE,
        ],
        [
            Blocks::WATER,
            Blocks::DARKSAND_WATER,
            Blocks::DARKSAND,
            Blocks::SAND,
            Blocks::SALT,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::DARKSAND_TAINTED_WATER,
            Blocks::STONE,
            Blocks::STONE,
            Blocks::STONE,
        ],
        [
            Blocks::WATER,
            Blocks::SAND_WATER,
            Blocks::SAND,
            Blocks::SALT,
            Blocks::SALT,
            Blocks::SALT,
            Blocks::SAND,
            Blocks::STONE,
            Blocks::STONE,
            Blocks::STONE,
            Blocks::SNOW,
            Blocks::ICE_SNOW,
            Blocks::ICE,
        ],
        [
            Blocks::DEEPWATER,
            Blocks::WATER,
            Blocks::SAND_WATER,
            Blocks::SAND,
            Blocks::SALT,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::BASALT,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::ICE,
        ],
        [
            Blocks::DEEPWATER,
            Blocks::WATER,
            Blocks::SAND_WATER,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::MOSS,
            Blocks::ICE_SNOW,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::SNOW,
            Blocks::ICE,
        ],
        [
            Blocks::DEEPWATER,
            Blocks::SAND_WATER,
            Blocks::SAND,
            Blocks::SAND,
            Blocks::MOSS,
            Blocks::MOSS,
            Blocks::SNOW,
            Blocks::BASALT,
            Blocks::BASALT,
            Blocks::BASALT,
            Blocks::ICE,
            Blocks::SNOW,
            Blocks::ICE,
        ],
        [
            Blocks::DEEP_TAINTED_WATER,
            Blocks::DARKSAND_TAINTED_WATER,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::BASALT,
            Blocks::MOSS,
            Blocks::BASALT,
            Blocks::HOTROCK,
            Blocks::BASALT,
            Blocks::ICE,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::ICE,
        ],
        [
            Blocks::DARKSAND_WATER,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::MOSS,
            Blocks::SPORE_MOSS,
            Blocks::SNOW,
            Blocks::BASALT,
            Blocks::BASALT,
            Blocks::ICE,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::ICE,
        ],
        [
            Blocks::DARKSAND_WATER,
            Blocks::DARKSAND,
            Blocks::DARKSAND,
            Blocks::SPORE_MOSS,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
        ],
        [
            Blocks::DEEP_TAINTED_WATER,
            Blocks::DARKSAND_TAINTED_WATER,
            Blocks::DARKSAND,
            Blocks::SPORE_MOSS,
            Blocks::SPORE_MOSS,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
        ],
        [
            Blocks::TAINTED_WATER,
            Blocks::DARKSAND_TAINTED_WATER,
            Blocks::DARKSAND,
            Blocks::SPORE_MOSS,
            Blocks::MOSS,
            Blocks::SPORE_MOSS,
            Blocks::ICE_SNOW,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
        ],
        [
            Blocks::DARKSAND_WATER,
            Blocks::DARKSAND,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::ICE_SNOW,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::SNOW,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
            Blocks::ICE,
        ],
    ];

    pub fn new() -> Self {
        Self::default()
    }
    pub fn raw_height(&self, position: Vec3) -> f32 {
        (Mathf::pow(
            Simplex::noise3d(
                self.base.seed,
                7.0,
                0.5f32 as f64,
                (1.0f32 / 3.0) as f64,
                (position.x * self.scale) as f64,
                (position.y * self.scale + self.height_y_offset) as f64,
                (position.z * self.scale) as f64,
            ) * self.height_scale,
            2.3,
        ) + self.water_offset)
            / (1.0 + self.water_offset)
    }
    pub fn get_height(&self, position: Vec3) -> f32 {
        self.raw_height(position).max(Self::WATER)
    }
    pub fn size_scale(&self) -> f32 {
        3200.0
    }
    pub fn sector_size(&self, sector: &Sector) -> i32 {
        PlanetGenerator::sector_size_with_scale(sector, self.size_scale())
    }
    pub fn is_emissive(&self) -> bool {
        true
    }
    pub fn on_sector_captured(sector: &Sector, mut reload_planet_mesh: impl FnMut(ContentId)) {
        reload_planet_mesh(sector.key.planet);
    }
    pub fn on_sector_lost(sector: &Sector, mut reload_planet_mesh: impl FnMut(ContentId)) {
        reload_planet_mesh(sector.key.planet);
    }
    pub fn before_save_write(sector: &Sector, mut reload_planet_mesh: impl FnMut(ContentId)) {
        reload_planet_mesh(sector.key.planet);
    }
    pub fn noise(
        seed: i32,
        rect: &SectorRect,
        x: f32,
        y: f32,
        octaves: f64,
        falloff: f64,
        scale: f64,
        magnitude: f64,
    ) -> f32 {
        let mut position = rect.clone().project(x, y);
        position.scl(5.0);
        Simplex::noise3d(
            seed,
            octaves,
            falloff,
            1.0 / scale,
            position.x as f64,
            position.y as f64,
            position.z as f64,
        ) * magnitude as f32
    }
    fn terrain_block(&self, position: Vec3) -> (ContentId, bool) {
        let (px, py, pz) = (
            position.x * self.scale,
            position.y * self.scale,
            position.z * self.scale,
        );
        let mut temperature = (py * 2.0).abs() / self.scale;
        temperature = temperature.clamp(0.0, 1.0);
        let noise = Simplex::noise3d(
            self.base.seed,
            7.0,
            0.56,
            (1.0f32 / 3.0) as f64,
            px as f64,
            (py + 999.0 - 0.1) as f64,
            pz as f64,
        );
        temperature = Mathf::lerp(temperature, noise, 0.5);
        let height = (self.raw_height(position) * 1.2).clamp(0.0, 1.0);
        let tar = Simplex::noise3d(
            self.base.seed,
            4.0,
            0.55f32 as f64,
            0.5,
            px as f64,
            (py + 999.0) as f64,
            pz as f64,
        ) * 0.3
            + position.dst(Vec3::new(0.0, 0.0, 1.0)) * 0.2;
        let result = Self::TERRAIN[((temperature * 13.0) as i32).clamp(0, 12) as usize]
            [((height * 13.0) as i32).clamp(0, 12) as usize];
        if tar > 0.5 {
            return (
                if result == Blocks::SPORE_MOSS || result == Blocks::MOSS {
                    Blocks::SHALE
                } else {
                    result
                },
                true,
            );
        }
        (result, false)
    }
    pub fn get_block(
        &self,
        position: Vec3,
        visual_only: bool,
        planet: &Planet,
        state: &GameState,
        presets: &[SectorPreset],
    ) -> ContentId {
        self.visual_block(
            position,
            visual_only,
            planet
                .sectors
                .iter().map(crate::type_::SectorRef::borrow)
                .filter(|sector| {
                    sector.has_enemy_base(state, sector.preset.map(|id| &presets[id as usize]))
                })
                .map(|sector| sector.tile.v),
        )
    }

    fn visual_block(
        &self,
        position: Vec3,
        visual_only: bool,
        enemy_positions: impl IntoIterator<Item = Vec3>,
    ) -> ContentId {
        let (result, tar) = self.terrain_block(position);
        if tar {
            return result;
        }
        if visual_only && position.within(self.base_position, 0.65) {
            let mut distance = 999.0_f32;
            for enemy_position in enemy_positions {
                distance = distance.min(position.dst(enemy_position));
            }
            let base_distance = self.base_position.dst(position);
            if distance * 0.85
                + Simplex::noise3d(
                    self.base.seed,
                    3.0,
                    0.4,
                    5.5f32 as f64,
                    position.x as f64,
                    (position.y + 200.0) as f64,
                    position.z as f64,
                ) * 0.015
                + if base_distance % 0.05 < 0.05 / 2.0 {
                    0.07
                } else {
                    0.0
                }
                < 0.15
            {
                return if (base_distance + 0.01) % 0.07 < 0.07 * 0.65 {
                    Blocks::METAL_FLOOR
                } else {
                    Blocks::DARK_PANEL6
                };
            }
        }
        result
    }
    pub fn get_color(
        &self,
        position: Vec3,
        output: &mut Color,
        planet: &Planet,
        state: &GameState,
        presets: &[SectorPreset],
        world: &World,
    ) {
        let mut block = self.get_block(position, true, planet, state, presets);
        if block == Blocks::SALT {
            block = Blocks::SAND;
        }
        output
            .set(world.blocks[block as usize].map_color)
            .a(1.0 - world.blocks[block as usize].albedo);
    }
    pub fn gen_tile(&mut self, position: Vec3, tile: &mut TileGen, world: &World) {
        tile.floor = world.block_ref(self.terrain_block(position).0);
        if tile.floor == world.block_ref(Blocks::DARK_PANEL6) {
            tile.floor = world.block_ref(Blocks::DARK_PANEL3);
        }
        tile.block = world
            .floor(&tile.floor)
            .unwrap()
            .wall
            .as_ref()
            .unwrap()
            .clone();
        if Ridged::noise3d(
            self.base.seed.wrapping_add(1),
            position.x as f64,
            position.y as f64,
            position.z as f64,
            2,
            22.0,
        ) > 0.31
        {
            tile.block = world.block_ref(Blocks::AIR);
        }
    }
    pub fn allow_numbered_launch(
        sector: &Sector,
        state: &GameState,
        network_client: bool,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        sector.has_base(state)
            && !sector.is_attacked(state, network_client)
            && (world.resolve_block(&sector.info.borrow().best_core_type).size >= 4
                || sector.is_being_played(state, network_client)
                    && state
                        .teams
                        .cores(state.rules.borrow().default_team)
                        .iter()
                        .any(|reference| {
                            let building = world.resolve_building_ref(units, reference, None);
                            world.resolve_block(&building.block).size >= 4
                        }))
    }
    pub fn allow_landing(
        planet: &Planet,
        sector: &Sector,
        state: &GameState,
        network_client: bool,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        planet.allow_launch_to_numbered
            && (sector.has_base(state)
                || sector.near().iter().any(|neighbor| {
                    Self::allow_numbered_launch(
                        &planet.sectors[neighbor.id as usize].borrow(),
                        state,
                        network_client,
                        world,
                        units,
                    )
                }))
    }
    pub fn numbered_launch_candidate(
        planet: &Planet,
        destination: &Sector,
        selected: Option<SectorId>,
        state: &GameState,
        network_client: bool,
        world: &World,
        units: &UnitWorld,
    ) -> Option<SectorId> {
        if let Some(selected) = selected.filter(|key| key.planet == planet.id()) {
            let sector_borrow = planet.sectors[selected.id as usize].borrow();
            let sector = &*sector_borrow;
            if sector.is_near(destination)
                && Self::allow_numbered_launch(sector, state, network_client, world, units)
            {
                return Some(selected);
            }
        }
        destination.near().iter().copied().find(|key| {
            Self::allow_numbered_launch(
                &planet.sectors[key.id as usize].borrow(),
                state,
                network_client,
                world,
                units,
            )
        })
    }

    pub fn find_launch_candidate(
        planet: &Planet,
        destination: &Sector,
        selected: Option<SectorId>,
        state: &GameState,
        network_client: bool,
        world: &World,
        preset: Option<&SectorPreset>,
        required_loadout: Option<&ItemSeq>,
        items: impl FnMut(&Sector) -> ItemSeq,
        units: &UnitWorld,
    ) -> Option<SectorId> {
        if preset.is_none_or(|preset| !preset.require_unlock) {
            Self::numbered_launch_candidate(
                planet,
                destination,
                selected,
                state,
                network_client,
                world,
                units,
            )
        } else {
            PlanetGenerator::find_launch_candidate(
                planet,
                destination,
                selected,
                state,
                network_client,
                required_loadout,
                items,
            )
        }
    }

    pub fn get_locked_text(
        planet: &Planet,
        hovered: &Sector,
        state: &GameState,
        network_client: bool,
        preset: Option<&SectorPreset>,
        is_captured: impl Fn(SectorId) -> bool,
        content_icons: &ContentIcons,
        output: &mut String,
        mut bundle: impl FnMut(&str) -> String,
    ) {
        if preset.is_none_or(|preset| !preset.require_unlock)
            && hovered
                .near()
                .iter()
                .any(|neighbor| planet.sectors[neighbor.id as usize].borrow().has_base(state))
        {
            output.push_str("[red]");
            if hovered.is_shielded(state, network_client, preset, is_captured) {
                output.push(icon_code("defense").unwrap());
                output.push_str("[]");
                output.push_str(&bundle("sector.shielded"));
            } else {
                output.push(icon_code("cancel").unwrap());
                output.push_str("[]");
                output.push_str(content_icons.unicode_str("core-foundation"));
                output.push_str(&bundle("sector.foundationrequired"));
            }
        } else {
            PlanetGenerator::get_locked_text(output, bundle);
        }
    }

    pub fn get_emissive_color(
        &self,
        position: Vec3,
        output: &mut Color,
        planet: &Planet,
        state: &GameState,
        network_client: bool,
        presets: &[SectorPreset],
    ) {
        self.emissive_color(
            position,
            output,
            planet
                .sectors
                .iter().map(crate::type_::SectorRef::borrow)
                .map(|sector| Self::visual_sector(&sector, state, network_client, presets)),
        );
    }

    fn visual_sector(
        sector: &Sector,
        state: &GameState,
        network_client: bool,
        presets: &[SectorPreset],
    ) -> SerpuloVisualSector {
        let preset = sector.preset.map(|id| &presets[id as usize]);
        SerpuloVisualSector {
            position: sector.tile.v,
            enemy_base: sector.has_enemy_base(state, preset),
            captured: sector.is_captured(state, network_client),
            has_base: sector.has_base(state),
            difficulty: preset.map(|preset| preset.difficulty),
            light_coverage: sector.info.borrow().light_coverage,
        }
    }

    pub fn visual_snapshot(
        &self,
        planet: &Planet,
        state: &GameState,
        network_client: bool,
        presets: &[SectorPreset],
        world: &World,
    ) -> SerpuloVisualSnapshot {
        SerpuloVisualSnapshot {
            generator: Self {
                base: self.base.clone(),
                basegen: BaseGenerator::new(),
                height_y_offset: self.height_y_offset,
                scale: self.scale,
                water_offset: self.water_offset,
                height_scale: self.height_scale,
                base_position: self.base_position,
            },
            sectors: planet
                .sectors
                .iter().map(crate::type_::SectorRef::borrow)
                .map(|sector| Self::visual_sector(&sector, state, network_client, presets))
                .collect(),
            colors: world
                .blocks
                .iter()
                .map(|block| (block.map_color, block.albedo))
                .collect(),
        }
    }

    fn emissive_color(
        &self,
        position: Vec3,
        output: &mut Color,
        sectors: impl IntoIterator<Item = SerpuloVisualSector>,
    ) {
        let (mut distance, mut capture_distance, mut light_scale) = (999.0_f32, 999.0_f32, 0.0_f32);
        for sector in sectors {
            if sector.enemy_base && !sector.captured {
                distance = distance.min(
                    position.dst(sector.position)
                        - sector
                            .difficulty
                            .map_or(0.0, |difficulty| difficulty / 10.0 * 0.03 - 0.03),
                );
            } else if sector.has_base {
                let current = position.dst(sector.position);
                if current < capture_distance {
                    capture_distance = current;
                    light_scale = sector.light_coverage;
                }
            }
        }
        light_scale = (light_scale / 50000.0).min(1.3);
        if light_scale < 1.0 {
            light_scale = crate::arc::math::interp::Interp::POW5_OUT.apply(light_scale);
        }
        let base_distance = self.base_position.dst(position);
        let glow = if base_distance < 0.3 {
            distance as f64 * 0.25
                + (Simplex::noise3d(
                    self.base.seed.wrapping_add(1),
                    3.0,
                    0.4,
                    5.5,
                    position.x as f64,
                    (position.y + 200.0) as f64,
                    position.z as f64,
                ) * 0.08) as f64
                + if base_distance % 0.05 < 0.05 / 2.0 {
                    0.07f32 as f64
                } else {
                    0.0
                }
                < 0.08f32 as f64
        } else {
            distance as f64 * 0.25
                + ((Simplex::noise3d(
                    self.base.seed,
                    3.0,
                    0.4,
                    9.0,
                    position.x as f64,
                    (position.y + 370.0) as f64,
                    position.z as f64,
                ) * 0.06) as f64)
                < 0.045
        };
        if glow {
            output
                .set(Team::get(2).color)
                .mul(
                    0.8 + Simplex::noise3d(
                        self.base.seed,
                        1.0,
                        1.0,
                        9.0,
                        position.x as f64,
                        (position.y + 99.0) as f64,
                        position.z as f64,
                    ) * 0.4,
                )
                .lerp(
                    Team::get(1).color,
                    0.2 * Simplex::noise3d(
                        self.base.seed,
                        1.0,
                        1.0,
                        9.0,
                        position.x as f64,
                        (position.y + 999.0) as f64,
                        position.z as f64,
                    ),
                );
        } else if capture_distance as f64 * 0.25
            + ((Simplex::noise3d(
                self.base.seed,
                3.0,
                0.4,
                9.0,
                position.x as f64,
                (position.y + 600.0) as f64,
                position.z as f64,
            ) * 0.07) as f64)
            < 0.05 * light_scale as f64
        {
            output
                .set(Team::get(1).color)
                .mul(
                    0.7 + Simplex::noise3d(
                        self.base.seed,
                        1.0,
                        1.0,
                        9.0,
                        position.x as f64,
                        (position.y + 99.0) as f64,
                        position.z as f64,
                    ) * 0.4,
                )
                .lerp(
                    Team::get(2).color,
                    0.3 * Simplex::noise3d(
                        self.base.seed,
                        1.0,
                        1.0,
                        9.0,
                        position.x as f64,
                        (position.y + 999.0) as f64,
                        position.z as f64,
                    ),
                );
        }
    }
}

#[derive(Clone)]
struct Room {
    x: i32,
    y: i32,
    radius: i32,
    connected: HashSet<usize>,
}
impl Room {
    fn new(id: usize, x: i32, y: i32, radius: i32) -> Self {
        Self {
            x,
            y,
            radius,
            connected: HashSet::from([id]),
        }
    }
    fn join(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        start: (i32, i32),
        end: (i32, i32),
        liquid: bool,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) -> io::Result<()> {
        let scale = random.random(100.0, 140.0) * 6.0;
        let radius = if liquid {
            random.random_int(7, 11)
        } else {
            random.random_int(3, 9)
        };
        let path = BasicGenerator::pathfind(
            world,
            start,
            end,
            |tile| {
                let obstructed = world.solid(tile.x as i32, tile.y as i32)
                    || (liquid && !world.floor(&tile.floor).unwrap().is_liquid);
                (if obstructed {
                    if liquid { 70.0 } else { 50.0 }
                } else {
                    0.0
                }) + noise(
                    tile.x as f32,
                    tile.y as f32,
                    2.0,
                    0.4f32 as f64,
                    (1.0f32 / scale) as f64,
                    1.0,
                ) * 500.0
            },
            darkness,
        );
        if !liquid {
            BasicGenerator::brush(world, combat, access, frame, &path, radius)?;
            return Ok(());
        }
        let avoid = 2 + radius;
        for (tx, ty) in path {
            if Mathf::dst2(tx as f32, ty as f32, end.0 as f32, end.1 as f32)
                <= (avoid * avoid) as f32
            {
                continue;
            }
            for x in -radius..=radius {
                for y in -radius..=radius {
                    let (wx, wy) = (tx + x, ty + y);
                    if world.tiles.in_bounds(wx, wy)
                        && Mathf::within(x as f32, y as f32, 0.0, 0.0, radius as f32)
                    {
                        let air = world.block_ref(Blocks::AIR);
                        let other = world.tiles.getn(wx, wy).object_ref();
                        world.set_block_on_tile(&other, air, 0, 0, combat, access, frame, None)?;
                        let floor = world.resolve_tile(&other).floor.clone();
                        if Mathf::within(x as f32, y as f32, 0.0, 0.0, (radius - 1) as f32)
                            && !world.floor(&floor).unwrap().is_liquid
                        {
                            let target = world.block_ref(
                                if floor == world.block_ref(Blocks::SAND)
                                    || floor == world.block_ref(Blocks::SALT)
                                {
                                    Blocks::SAND_WATER
                                } else {
                                    Blocks::DARKSAND_TAINTED_WATER
                                },
                            );
                            world.set_floor_on_tile(&other, target, access, combat, frame, None)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn connect(
        rooms: &mut [Self],
        from: usize,
        to: usize,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        random: &mut Rand,
        liquid: bool,
        indirect: bool,
        noise: &impl Fn(f32, f32, f64, f64, f64, f64) -> f32,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) -> io::Result<()> {
        if (!liquid && !rooms[from].connected.insert(to)) || to == from {
            return Ok(());
        }
        let (x, y, tx, ty) = (rooms[from].x, rooms[from].y, rooms[to].x, rooms[to].y);
        let mut midpoint = Vec2::new(tx as f32, ty as f32);
        midpoint.add_xy(x as f32, y as f32).scl(0.5);
        random.next_float();
        let mut offset = Vec2::ZERO;
        if !liquid && indirect {
            offset
                .set(1.0, 0.0)
                .set_angle(
                    Angles::angle_between(tx as f32, ty as f32, x as f32, y as f32)
                        + 90.0 * if random.chance(0.5) { 1.0 } else { -1.0 },
                )
                .scl(midpoint.dst_xy(x as f32, y as f32) * 2.0);
        } else {
            offset
                .set_to_random_direction(random)
                .scl(midpoint.dst_xy(x as f32, y as f32));
        }
        midpoint
            .add(offset)
            .sub_xy(world.width() as f32 / 2.0, world.height() as f32 / 2.0)
            .limit(world.width() as f32 / 2.0 / Mathf::SQRT3)
            .add_xy(world.width() as f32 / 2.0, world.height() as f32 / 2.0);
        let middle = (midpoint.x as i32, midpoint.y as i32);
        Self::join(
            world,
            combat,
            access,
            frame,
            random,
            (x, y),
            middle,
            liquid,
            noise,
            darkness,
        )?;
        Self::join(
            world,
            combat,
            access,
            frame,
            random,
            middle,
            (tx, ty),
            liquid,
            noise,
            darkness,
        )?;
        Ok(())
    }
}

impl SerpuloPlanetGenerator {
    pub fn generate(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        key: SectorId,
        environment: &GenerationEnvironment<'_>,
        bases: &mut crate::ai::base_registry::BaseRegistry,
        params: &WorldParams,
        registry: &crate::content::ContentRegistry,
        unit_flags: impl Fn(&crate::ctype::ContentRef, &UnitCombatAccess<'_>) -> (bool, bool),
        darkness: &impl Fn(&World, i32, i32) -> f32,
        callbacks: &mut BaseGeneratorCallbacks<'_, io::Error>,
        mut place_launch_loadout: impl FnMut(
            i32,
            i32,
            &mut World,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<()>,
        count_ground_spawns: impl Fn(&World, &UnitCombatAccess<'_>, &UnitFrameContext<'_, '_>) -> usize,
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
                self.gen_tile(
                    rect.project(x as f32 / width as f32, y as f32 / height as f32),
                    &mut generated,
                    world,
                );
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
        let seed = self.base.seed;
        let noise = |x, y, octaves, falloff, scale, magnitude| {
            Self::noise(seed, &rect, x, y, octaves, falloff, scale, magnitude)
        };
        BasicGenerator::cells(world, combat, access, frame, 4, 16, 16, 3)?;
        BasicGenerator::distort(world, combat, access, frame, 10.0, 12.0, &noise)?;
        let radius = width as f32 / 2.0 / Mathf::SQRT3;
        let rooms_count = self.base.rand.random_int(2, 5);
        let mut rooms = Vec::new();
        for _ in 0..rooms_count {
            let mut vector = Vec2::ZERO;
            vector.trns(
                self.base.rand.random_max(360.0),
                self.base.rand.random_max(radius / 1.3),
            );
            let max_radius = radius - vector.len();
            let room_radius = self.base.rand.random(9.0, max_radius / 2.0).min(30.0);
            rooms.push(Room::new(
                rooms.len(),
                (width as f32 / 2.0 + vector.x) as i32,
                (height as f32 / 2.0 + vector.y) as i32,
                room_radius as i32,
            ));
        }
        let mut enemies = Vec::new();
        let threat = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow().threat;
        let enemy_spawns = self.base.rand.random_int(1, ((threat * 4.0) as i32).max(1));
        let offset = self.base.rand.next_int_bound(360);
        let length = width as f32 / 2.55 - self.base.rand.random_int(13, 23) as f32;
        let mut spawn_index = None;
        for angle_offset in (0..360).step_by(5) {
            let angle = offset + angle_offset;
            let cx = ((width / 2) as f32 + Angles::trnsx(angle as f32, length)) as i32;
            let cy = ((height / 2) as f32 + Angles::trnsy(angle as f32, length)) as i32;
            let mut water_tiles = 0;
            for rx in -5..=5 {
                for ry in -5..=5 {
                    if world
                        .tile(cx + rx, cy + ry)
                        .is_none_or(|tile| world.floor(&tile.floor).unwrap().liquid_drop.is_some())
                    {
                        water_tiles += 1;
                    }
                }
            }
            if water_tiles <= 4 || angle_offset + 5 >= 360 {
                spawn_index = Some(rooms.len());
                rooms.push(Room::new(
                    rooms.len(),
                    cx,
                    cy,
                    self.base.rand.random_int(8, 15),
                ));
                for _ in 0..enemy_spawns {
                    let enemy_offset = self.base.rand.range(60.0);
                    let mut vector = Vec2::new((cx - width / 2) as f32, (cy - height / 2) as f32);
                    vector
                        .rotate(180.0 + enemy_offset)
                        .add_xy((width / 2) as f32, (height / 2) as f32);
                    enemies.push(rooms.len());
                    rooms.push(Room::new(
                        rooms.len(),
                        vector.x as i32,
                        vector.y as i32,
                        self.base.rand.random_int(8, 16),
                    ));
                }
                break;
            }
        }
        let spawn_index = spawn_index.unwrap();
        let spawn = rooms[spawn_index].clone();
        for room in &rooms {
            BasicGenerator::erase(world, combat, access, frame, room.x, room.y, room.radius)?;
        }
        let connections = self
            .base
            .rand
            .random_int((rooms_count - 1).max(1), rooms_count + 3);
        let indirect = INDIRECT_PATHS.load(Ordering::Relaxed);
        for _ in 0..connections {
            let from = self.base.rand.random_int_max(rooms.len() as i32 - 1) as usize;
            let to = self.base.rand.random_int_max(rooms.len() as i32 - 1) as usize;
            Room::connect(
                &mut rooms,
                from,
                to,
                world,
                combat,
                access,
                frame,
                &mut self.base.rand,
                false,
                indirect,
                &noise,
                darkness,
            )?;
        }
        for to in 0..rooms.len() {
            Room::connect(
                &mut rooms,
                spawn_index,
                to,
                world,
                combat,
                access,
                frame,
                &mut self.base.rand,
                false,
                indirect,
                &noise,
                darkness,
            )?;
        }
        BasicGenerator::cells(world, combat, access, frame, 1, 16, 16, 3)?;
        let (mut total, mut waters) = (0, 0);
        for tile in &world.tiles {
            if tile.block == world.block_ref(Blocks::AIR) {
                total += 1;
                if world.floor(&tile.floor).unwrap().liquid_drop.as_ref() == Some(&world.processors.registry.liquid_builtin_reference(Liquids::WATER)) {
                    waters += 1;
                }
            }
        }
        let naval = waters as f32 / total as f32 >= 0.19;
        if naval {
            for &from in &enemies {
                Room::connect(
                    &mut rooms,
                    from,
                    spawn_index,
                    world,
                    combat,
                    access,
                    frame,
                    &mut self.base.rand,
                    true,
                    false,
                    &noise,
                    darkness,
                )?;
            }
        }
        BasicGenerator::distort(world, combat, access, frame, 10.0, 6.0, &noise)?;

        // Rivers preserve existing liquid and frozen terrain.
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, _, x, y, tile| {
                if world.resolve_block(&tile.block).solid {
                    return;
                }
                let position = rect.clone().project(x as f32, y as f32);
                let rr = Simplex::noise2d(
                    key.id,
                    2.0,
                    0.6f32 as f64,
                    (1.0f32 / 7.0) as f64,
                    x as f64,
                    y as f64,
                ) * 0.1;
                let value = Ridged::noise3d(
                    2,
                    position.x as f64,
                    position.y as f64,
                    position.z as f64,
                    1,
                    1.0 / 55.0,
                ) + rr;
                let river_scale = rr * 44.0 - 2.0;
                if value > 0.17
                    && !Mathf::within(
                        x as f32,
                        y as f32,
                        spawn.x as f32,
                        spawn.y as f32,
                        12.0 + river_scale,
                    )
                {
                    let deep = value > 0.17 + 0.1
                        && !Mathf::within(
                            x as f32,
                            y as f32,
                            spawn.x as f32,
                            spawn.y as f32,
                            15.0 + river_scale,
                        );
                    let spore = tile.floor != world.block_ref(Blocks::SAND)
                        && tile.floor != world.block_ref(Blocks::SALT);
                    if ![Blocks::ICE, Blocks::ICE_SNOW, Blocks::SNOW]
                        .into_iter()
                        .any(|block| tile.floor == world.block_ref(block))
                        && !world.floor(&tile.floor).unwrap().is_liquid
                    {
                        tile.floor = if spore {
                            if deep {
                                world.block_ref(Blocks::TAINTED_WATER)
                            } else {
                                world.block_ref(Blocks::DARKSAND_TAINTED_WATER)
                            }
                        } else if deep {
                            world.block_ref(Blocks::WATER)
                        } else if tile.floor == world.block_ref(Blocks::SAND)
                            || tile.floor == world.block_ref(Blocks::SALT)
                        {
                            world.block_ref(Blocks::SAND_WATER)
                        } else {
                            world.block_ref(Blocks::DARKSAND_WATER)
                        };
                    }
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
                if world.floor(&tile.floor).unwrap().is_liquid
                    && world.floor(&tile.floor).unwrap().shallow
                {
                    for cx in -3..=3 {
                        for cy in -3..=3 {
                            if cx * cx + cy * cy <= 9
                                && world.tile(x + cx, y + cy).is_some_and(|tile| {
                                    !world.floor(&tile.floor).unwrap().is_liquid
                                        || tile.block != world.block_ref(Blocks::AIR)
                                })
                            {
                                return;
                            }
                        }
                    }
                    tile.floor = if tile.floor == world.block_ref(Blocks::DARKSAND_TAINTED_WATER) {
                        world.block_ref(Blocks::TAINTED_WATER)
                    } else {
                        world.block_ref(Blocks::WATER)
                    };
                }
            },
        )?;
        if naval {
            BasicGenerator::pass(
                world,
                combat,
                access,
                frame,
                &mut self.base.rand,
                |world, _, x, y, tile| {
                    let floor = &world.floor(&tile.floor).unwrap();
                    if floor.is_liquid && !floor.is_deep() && !floor.shallow {
                        for cx in -2..=2 {
                            for cy in -2..=2 {
                                if cx * cx + cy * cy <= 4
                                    && world.tile(x + cx, y + cy).is_some_and(|tile| {
                                        world.floor(&tile.floor).unwrap().shallow
                                            || !world.floor(&tile.floor).unwrap().is_liquid
                                    })
                                {
                                    return;
                                }
                            }
                        }
                        tile.floor = if tile.floor == world.block_ref(Blocks::WATER) {
                            world.block_ref(Blocks::DEEPWATER)
                        } else {
                            world.block_ref(Blocks::TAINTED_WATER)
                        };
                    }
                },
            )?;
        }
        let mut ores = vec![
            world.block_ref(Blocks::ORE_COPPER),
            world.block_ref(Blocks::ORE_LEAD),
        ];
        let sector_position =
            frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow().tile.v;
        let poles = sector_position.y.abs();
        let v = sector_position;
        if Simplex::noise3d(seed, 2.0, 0.5, 1.0, v.x as f64, v.y as f64, v.z as f64) * 0.5 + poles
            > 0.25 * 1.3
        {
            ores.push(world.block_ref(Blocks::ORE_COAL));
        }
        if Simplex::noise3d(
            seed,
            2.0,
            0.5,
            1.0,
            (v.x + 1.0) as f64,
            v.y as f64,
            v.z as f64,
        ) * 0.5
            + poles
            > 0.5 * 1.3
        {
            ores.push(world.block_ref(Blocks::ORE_TITANIUM));
        }
        if Simplex::noise3d(
            seed,
            2.0,
            0.5,
            1.0,
            (v.x + 2.0) as f64,
            v.y as f64,
            v.z as f64,
        ) * 0.5
            + poles
            > 0.7 * 1.3
            && key.id != 218
        {
            ores.push(world.block_ref(Blocks::ORE_THORIUM));
        }
        if self.base.rand.chance(0.25) {
            ores.push(world.block_ref(Blocks::ORE_SCRAP));
        }
        let frequencies: Vec<_> = (0..ores.len())
            .map(|i| self.base.rand.random(-0.1, 0.01) - i as f32 * 0.01 + poles * 0.04)
            .collect();
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, random, x, y, tile| {
                if !world
                    .floor(&tile.floor)
                    .unwrap()
                    .has_surface(world.resolve_block(&tile.floor))
                {
                    return;
                }
                let (ox, oy) = (x - 4, y + 23);
                for i in (0..ores.len()).rev() {
                    if (0.5
                        - noise(
                            ox as f32,
                            (oy + i as i32 * 999) as f32,
                            2.0,
                            0.7,
                            (40 + i * 2) as f64,
                            1.0,
                        ))
                    .abs() as f64
                        > 0.22f32 as f64 + i as f64 * 0.01
                        && (0.5
                            - noise(
                                ox as f32,
                                (oy - i as i32 * 999) as f32,
                                1.0,
                                1.0,
                                (30 + i * 4) as f64,
                                1.0,
                            ))
                        .abs()
                            > 0.37 + frequencies[i]
                    {
                        tile.overlay = ores[i].clone();
                        break;
                    }
                }
                if tile.overlay == world.block_ref(Blocks::ORE_SCRAP) && random.chance(0.33) {
                    tile.floor = world.block_ref(Blocks::METAL_FLOOR_DAMAGED);
                }
            },
        )?;
        BasicGenerator::trim_dark(world, combat, access, frame, darkness)?;
        BasicGenerator::median(world, combat, access, frame, 2, 0.5, None)?;
        BasicGenerator::inverse_flood_fill(world, combat, access, frame, (spawn.x, spawn.y))?;
        let dark_panel3 = world.block_ref(Blocks::DARK_PANEL3);
        let dark_panel4 = world.block_ref(Blocks::DARK_PANEL4);
        let dark_metal = world.block_ref(Blocks::DARK_METAL);
        BasicGenerator::tech(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            &dark_panel3,
            &dark_panel4,
            &dark_metal,
            &noise,
        )?;
        let lakes = GEN_LAKES.load(Ordering::Relaxed);
        BasicGenerator::pass(
            world,
            combat,
            access,
            frame,
            &mut self.base.rand,
            |world, random, x, y, tile| {
                if tile.floor == world.block_ref(Blocks::SPORE_MOSS)
                    && (0.5 - noise((x - 90) as f32, y as f32, 4.0, 0.8, 65.0, 1.0)).abs() as f64
                        > 0.02
                {
                    tile.floor = world.block_ref(Blocks::MOSS);
                }
                if tile.floor == world.block_ref(Blocks::DARKSAND)
                    && (0.5 - noise((x - 40) as f32, y as f32, 2.0, 0.7, 80.0, 1.0)).abs() > 0.25
                    && (0.5 - noise(x as f32, (y + key.id * 10) as f32, 1.0, 1.0, 60.0, 1.0)).abs()
                        > 0.41
                    && !rooms.iter().any(|room| {
                        Mathf::within(x as f32, y as f32, room.x as f32, room.y as f32, 30.0)
                    })
                {
                    tile.floor = world.block_ref(Blocks::TAR);
                }
                if tile.floor == world.block_ref(Blocks::HOTROCK) {
                    if (0.5 - noise((x - 90) as f32, y as f32, 4.0, 0.8, 80.0, 1.0)).abs() as f64
                        > 0.035
                    {
                        tile.floor = world.block_ref(Blocks::BASALT);
                    } else {
                        tile.overlay = world.block_ref(Blocks::AIR);
                        if Geometry::D4.iter().all(|p| {
                            world.tile(x + p.x, y + p.y).is_some_and(|other| {
                                [Blocks::HOTROCK, Blocks::MAGMAROCK]
                                    .into_iter()
                                    .any(|block| other.floor == world.block_ref(block))
                            })
                        }) {
                            tile.floor = world.block_ref(Blocks::MAGMAROCK);
                        }
                    }
                } else if lakes
                    && tile.floor != world.block_ref(Blocks::BASALT)
                    && tile.floor != world.block_ref(Blocks::ICE)
                    && world
                        .floor(&tile.floor)
                        .unwrap()
                        .has_surface(world.resolve_block(&tile.floor))
                {
                    let value = noise((x + 782) as f32, y as f32, 5.0, 0.75f32 as f64, 260.0, 1.0);
                    if value > 0.67
                        && !rooms.iter().any(|room| {
                            Mathf::within(x as f32, y as f32, room.x as f32, room.y as f32, 14.0)
                        })
                    {
                        tile.floor = if value > 0.72 {
                            if value > 0.78 {
                                world.block_ref(Blocks::TAINTED_WATER)
                            } else if tile.floor == world.block_ref(Blocks::SAND) {
                                world.block_ref(Blocks::SAND_WATER)
                            } else {
                                world.block_ref(Blocks::DARKSAND_TAINTED_WATER)
                            }
                        } else if tile.floor == world.block_ref(Blocks::SAND) {
                            tile.floor.clone()
                        } else {
                            world.block_ref(Blocks::DARKSAND)
                        };
                    }
                }
                if random.chance(0.0075) {
                    let mut any = false;
                    let mut all = true;
                    for p in Geometry::D4 {
                        if world
                            .tile(x + p.x, y + p.y)
                            .is_some_and(|other| other.block == world.block_ref(Blocks::AIR))
                        {
                            any = true;
                        } else {
                            all = false;
                        }
                    }
                    if any
                        && ([Blocks::SNOW_WALL, Blocks::ICE_WALL]
                            .into_iter()
                            .any(|block| tile.block == world.block_ref(block))
                            || (all
                                && tile.block == world.block_ref(Blocks::AIR)
                                && tile.floor == world.block_ref(Blocks::SNOW)
                                && random.chance(0.03)))
                    {
                        tile.block = if random.chance(0.5) {
                            world.block_ref(Blocks::WHITE_TREE)
                        } else {
                            world.block_ref(Blocks::WHITE_TREE_DEAD)
                        };
                    }
                }
                if !Geometry::D4.iter().any(|p| {
                    world
                        .tile(x + p.x, y + p.y)
                        .is_some_and(|other| other.block != world.block_ref(Blocks::AIR))
                }) && random.chance(0.01)
                    && world
                        .floor(&tile.floor)
                        .unwrap()
                        .has_surface(world.resolve_block(&tile.floor))
                    && tile.block == world.block_ref(Blocks::AIR)
                {
                    tile.block = if tile.floor == world.block_ref(Blocks::SPORE_MOSS)
                        || tile.floor == world.block_ref(Blocks::MOSS)
                    {
                        world.block_ref(Blocks::SPORE_CLUSTER)
                    } else if tile.floor == world.block_ref(Blocks::TAINTED_WATER) {
                        world.block_ref(Blocks::WATER)
                    } else if tile.floor == world.block_ref(Blocks::DARKSAND_TAINTED_WATER) {
                        world.block_ref(Blocks::DARKSAND_WATER)
                    } else {
                        world
                            .floor(&tile.floor)
                            .unwrap()
                            .decoration
                            .as_ref()
                            .expect("Floor decoration is initialized")
                            .clone()
                    };
                }
            },
        )?;

        let difficulty = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow().threat;
        self.generate_ruins(
            world,
            combat,
            access,
            frame,
            environment,
            bases,
            (spawn.x, spawn.y),
            difficulty,
            darkness,
            callbacks,
        )?;
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if world.floor(&tile.overlay).unwrap().needs_surface
                && !world
                    .floor(&tile.floor)
                    .unwrap()
                    .has_surface(world.resolve_block(&tile.floor))
            {
                world.set_overlay(tile.x as i32, tile.y as i32, Blocks::AIR, access, combat, frame)?;
            }
        }
        place_launch_loadout(spawn.x, spawn.y, world, combat, access, frame)?;
        let enemy_positions: Vec<_> = enemies
            .iter()
            .map(|&index| (rooms[index].x, rooms[index].y))
            .collect();
        for &(x, y) in &enemy_positions {
            world.set_overlay(x, y, Blocks::SPAWN, access, combat, frame)?;
        }
        let has_enemy_base = {
            let sector_borrow = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow();
            let sector = &*sector_borrow;
            sector.has_enemy_base(
                frame.state,
                sector.preset.map(|id| &frame.services.presets[id as usize]),
            )
        };
        if has_enemy_base {
            let wave_team = frame.state.rules.borrow().wave_team;
            self.basegen.generate(
                world,
                combat,
                access,
                frame,
                environment,
                bases,
                &enemy_positions,
                (spawn.x, spawn.y),
                wave_team,
                key,
                difficulty,
                darkness,
                callbacks,
            )?;
            frame.state.rules.borrow_mut().attack_mode = true;
            frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow()
                .info.borrow_mut()
                .attack = true;
        } else {
            frame.state.rules.borrow_mut().win_wave = 10 + 5 * (difficulty * 10.0).max(1.0) as i32;
            frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow()
                .info.borrow_mut()
                .win_wave = frame.state.rules.borrow().win_wave;
        }
        frame.state.rules.borrow_mut().wave_spacing = Mathf::lerp(
            (60 * 65 * 2) as f32,
            60.0 * 60.0,
            (difficulty - 0.4).max(0.0),
        );
        frame.state.rules.borrow_mut().waves = true;
        frame.state.rules.borrow_mut().env = frame.services.planets[key.planet as usize].default_env;
        frame.state.rules.borrow_mut().enemy_core_build_radius = 600.0;
        let attack_mode = frame.state.rules.borrow().attack_mode;
        frame.state.rules.borrow_mut().spawns = Waves::generate(
            difficulty,
            &mut Rand::new(key.id as i64),
            attack_mode,
            attack_mode && count_ground_spawns(world, access, frame) == 0,
            naval,
            registry,
            |id| unit_flags(id, access),
        )
        .map_err(io::Error::other)?;
        Ok(())
    }

    fn generate_ruins(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        environment: &GenerationEnvironment<'_>,
        bases: &mut crate::ai::base_registry::BaseRegistry,
        spawn: (i32, i32),
        difficulty: f32,
        darkness: &impl Fn(&World, i32, i32) -> f32,
        callbacks: &mut BaseGeneratorCallbacks<'_, io::Error>,
    ) -> io::Result<()> {
        use crate::ctype::ContentValue;
        let ruin_count = self.base.rand.random_int(-2, 4);
        if ruin_count <= 0 {
            return Ok(());
        }
        let mut locations = Vec::new();
        for x in 25..world.width() - 25 {
            for y in 25..world.height() - 25 {
                let tile = world.tiles.getn(x, y);
                let drop = if tile.overlay == world.block_ref(Blocks::AIR)
                    || world.resolve_block(&tile.overlay).item_drop.is_none()
                {
                    world.resolve_block(&tile.floor).item_drop.clone()
                } else {
                    world.resolve_block(&tile.overlay).item_drop.clone()
                };
                if !world.solid(x, y)
                    && (drop.is_some() || world.floor(&tile.floor).unwrap().liquid_drop.is_some())
                {
                    locations.push((x, y));
                }
            }
        }
        for i in (0..locations.len()).rev() {
            let j = self.base.rand.next_int_bound(i as i32 + 1) as usize;
            locations.swap(i, j);
        }
        let mut placed = 0;
        for (x, y) in locations {
            if placed >= ruin_count {
                break;
            }
            if Mathf::within(x as f32, y as f32, spawn.0 as f32, spawn.1 as f32, 18.0) {
                continue;
            }
            let fraction = difficulty + self.base.rand.random_max(0.4);
            let tile = world.tiles.getn(x, y);
            let part = if let Some(item) = &world.resolve_block(&tile.overlay).item_drop {
                part_fraction(
                    bases.for_resource(ContentValue::Item(item.clone())),
                    fraction,
                )
            } else if let Some(liquid) = world
                .floor(&tile.floor)
                .unwrap()
                .liquid_drop.as_ref()
                .filter(|_| self.base.rand.chance(0.05))
            {
                part_fraction(
                    bases.for_resource(ContentValue::Liquid(liquid.clone())),
                    fraction,
                )
            } else if self.base.rand.chance(0.05) {
                part_fraction(&bases.parts, fraction)
            } else {
                None
            };
            if let Some(part) = part {
                let mut random = GenerationRandom::Local(&mut self.base.rand);
                let mut ore_callback =
                    |world: &mut World,
                     random: &mut GenerationRandom<'_>,
                     cx: i32,
                     cy: i32,
                     access: &mut UnitCombatAccess<'_>,
                     combat: &mut CombatWorld,
                     frame: &mut UnitFrameContext<'_, '_>| -> io::Result<()> {
                        let floor = world.tiles.getn(cx, cy).floor.clone();
                        if world
                            .floor(&floor)
                            .unwrap()
                            .has_surface(world.resolve_block(&floor))
                        {
                            world.set_overlay(cx, cy, Blocks::ORE_SCRAP, access, combat, frame)?;
                            for distance in 1..=2 {
                                for point in Geometry::D8 {
                                    let (x, y) = (cx + point.x * distance, cy + point.y * distance);
                                    if world.tile(x, y).is_some_and(|tile| {
                                        world
                                            .floor(&tile.floor)
                                            .unwrap()
                                            .has_surface(world.resolve_block(&tile.floor))
                                    }) && random
                                        .chance(world, if distance == 1 { 0.4 } else { 0.2 })
                                    {
                                        world.set_overlay(x, y, Blocks::ORE_SCRAP, access, combat, frame)?;
                                    }
                                }
                            }
                        }
                        Ok(())
                    };
                if BaseGenerator::try_place(
                    world,
                    combat,
                    access,
                    frame,
                    environment,
                    bases,
                    &part,
                    x,
                    y,
                    0,
                    &mut random,
                    darkness,
                    callbacks,
                    Some(&mut ore_callback),
                )? {
                    placed += 1;
                    let schematic = part.schematic.borrow();
                    let radius = schematic.width.max(schematic.height) / 2 + 3;
                    let mut circle = Vec::new();
                    Geometry::circle_bounded(
                        x,
                        y,
                        world.width(),
                        world.height(),
                        radius,
                        |cx, cy| circle.push((cx, cy)),
                    );
                    for (cx, cy) in circle {
                        let distance = Mathf::dst(cx as f32, cy as f32, x as f32, y as f32);
                        let remove_chance = Mathf::lerp(0.05, 0.5, distance / radius as f32);
                        let tile = world.tiles.getn(cx, cy);
                        if let Some(id) = tile.build_id() {
                            let building = &world.buildings[&id];
                            if building.tile == tile.pos() {
                                if building.team == 0 && self.base.rand.chance(remove_chance as f64)
                                {
                                    world.set_block(
                                        cx,
                                        cy,
                                        Blocks::AIR,
                                        0,
                                        0,
                                        combat,
                                        access,
                                        frame,
                                    )?;
                                } else if self.base.rand.chance(0.5) {
                                    let building = world.buildings.get_mut(&id).unwrap();
                                    building.health -=
                                        self.base.rand.random_max(building.health * 0.9);
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn post_generate(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        key: SectorId,
        registry: &crate::content::ContentRegistry,
        unit_flags: impl Fn(&crate::ctype::ContentRef, &UnitCombatAccess<'_>) -> (bool, bool),
        count_ground_spawns: impl Fn(&World, &UnitCombatAccess<'_>, &UnitFrameContext<'_, '_>) -> usize,
    ) -> io::Result<()> {
        let sector_borrow = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow();
        let sector = &*sector_borrow;
        let has_enemy_base = sector.has_enemy_base(
            frame.state,
            sector.preset.map(|id| &frame.services.presets[id as usize]),
        );
        drop(sector_borrow);
        if has_enemy_base {
            self.basegen
                .post_generate(world, combat, access, frame)?;
            if count_ground_spawns(world, access, frame) == 0 {
                let attack_mode = frame.state.rules.borrow().attack_mode;
                let threat = frame.services.planets[key.planet as usize].sectors[key.id as usize].borrow().threat;
                let spawns = Waves::generate(
                    threat,
                    &mut Rand::new(key.id as i64),
                    attack_mode,
                    true,
                    false,
                    registry,
                    |id| unit_flags(id, access),
                )
                .map_err(io::Error::other)?;
                frame.state.rules.borrow_mut().spawns = spawns;
            }
        }
        Ok(())
    }
}

fn part_fraction(
    parts: &[std::rc::Rc<crate::ai::base_registry::BasePart>],
    fraction: f32,
) -> Option<std::rc::Rc<crate::ai::base_registry::BasePart>> {
    if parts.is_empty() {
        None
    } else {
        Some(std::rc::Rc::clone(
            &parts[((fraction * parts.len() as f32) as i32).clamp(0, parts.len() as i32 - 1)
                as usize],
        ))
    }
}
