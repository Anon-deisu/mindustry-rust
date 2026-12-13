// Source: core/src/mindustry/maps/generators/WorldGenerator.java
// Source: core/src/mindustry/type/Planet.java
// Concrete generator ownership/dispatch replacing the Java factory references.
use super::{BaseGeneratorCallbacks, GenerationEnvironment, PlanetGenerator};
use crate::{
    ContentId,
    ai::base_registry::BaseRegistry,
    content::{ContentRegistry, Loadouts},
    core::World,
    game::{GameState, Rules, SchematicHandle},
    maps::planet::{
        AsteroidGenerator, ErekirPlanetGenerator, SerpuloPlanetGenerator, TantrosPlanetGenerator,
    },
    type_::{PlanetGeneratorKind, Sector, Weather},
    world::WorldParams,
};
use std::{io, rc::Rc};

pub enum PlanetGeneratorRuntime {
    Serpulo(SerpuloPlanetGenerator),
    Erekir(ErekirPlanetGenerator),
    Tantros(TantrosPlanetGenerator),
    Asteroid(AsteroidGenerator),
}

impl PlanetGeneratorRuntime {
    pub fn from_kind(kind: &PlanetGeneratorKind) -> Self {
        match *kind {
            PlanetGeneratorKind::Serpulo => Self::Serpulo(SerpuloPlanetGenerator::new()),
            PlanetGeneratorKind::Erekir => Self::Erekir(ErekirPlanetGenerator::new()),
            PlanetGeneratorKind::Tantros => Self::Tantros(TantrosPlanetGenerator::new()),
            PlanetGeneratorKind::Asteroid {
                min,
                max,
                carbon_chance,
                ice_chance,
                beryl_chance,
                ferric_chance,
            } => {
                let mut generator = AsteroidGenerator::default();
                generator.min = min;
                generator.max = max;
                generator.carbon_chance = carbon_chance;
                generator.ice_chance = ice_chance;
                generator.beryl_chance = beryl_chance;
                generator.ferric_chance = ferric_chance;
                Self::Asteroid(generator)
            }
        }
    }

    pub fn sector_size(&self, sector: &Sector) -> i32 {
        match self {
            Self::Serpulo(generator) => generator.sector_size(sector),
            Self::Erekir(generator) => {
                PlanetGenerator::sector_size_with_scale(sector, generator.get_size_scl())
            }
            Self::Tantros(generator) => {
                PlanetGenerator::sector_size_with_scale(sector, generator.get_size_scl())
            }
            Self::Asteroid(generator) => generator.get_sector_size(sector),
        }
    }

    pub fn default_loadout(&self, loadouts: &Loadouts) -> SchematicHandle {
        match self {
            Self::Erekir(_) => Rc::clone(&loadouts.basic_bastion),
            Self::Serpulo(_) | Self::Tantros(_) | Self::Asteroid(_) => {
                Rc::clone(&loadouts.basic_shard)
            }
        }
    }

    /// Generates into the map-load world's actual tiles and buildings. Both
    /// placement callbacks must invoke the real configuration/lifecycle services.
    pub fn generate(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        environment: &GenerationEnvironment<'_>,
        bases: &mut BaseRegistry,
        sector: &mut Sector,
        planet_default_env: i32,
        has_enemy_base: bool,
        params: &WorldParams,
        registry: &ContentRegistry,
        unit_flags: impl Fn(ContentId) -> (bool, bool),
        darkness: &impl Fn(&World, i32, i32) -> f32,
        callbacks: &mut BaseGeneratorCallbacks<'_, io::Error>,
        place_launch_loadout: impl FnMut(i32, i32, &mut World, &mut GameState) -> io::Result<()>,
        count_ground_spawns: impl Fn(&World, &GameState) -> usize,
    ) -> io::Result<()> {
        match self {
            Self::Serpulo(generator) => generator.generate(
                world,
                state,
                environment,
                bases,
                sector,
                planet_default_env,
                has_enemy_base,
                params,
                registry,
                unit_flags,
                darkness,
                callbacks,
                place_launch_loadout,
                count_ground_spawns,
            ),
            Self::Erekir(generator) => generator.generate(
                world,
                sector,
                planet_default_env,
                state,
                params,
                darkness,
                place_launch_loadout,
            ),
            Self::Tantros(generator) => {
                generator.generate(world, sector, state, params, darkness, place_launch_loadout)
            }
            Self::Asteroid(generator) => generator.generate(
                world,
                sector,
                state,
                params,
                registry,
                unit_flags,
                place_launch_loadout,
            ),
        }
    }

    pub fn post_generate(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        sector: &Sector,
        has_enemy_base: bool,
        registry: &ContentRegistry,
        unit_flags: impl Fn(ContentId) -> (bool, bool),
        callbacks: &mut BaseGeneratorCallbacks<'_, io::Error>,
        count_ground_spawns: impl Fn(&World, &GameState) -> usize,
    ) -> io::Result<()> {
        if let Self::Serpulo(generator) = self {
            generator.post_generate(
                world,
                state,
                sector,
                has_enemy_base,
                registry,
                unit_flags,
                callbacks,
                count_ground_spawns,
            )?;
        }
        // WorldGenerator.postGenerate has no behavior for the other concrete classes.
        Ok(())
    }

    pub fn add_weather(
        &self,
        world: &mut World,
        rules: &mut Rules,
        weathers: &[Weather],
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) {
        if matches!(self, Self::Tantros(_) | Self::Asteroid(_)) {
            return;
        }
        // The source constructor uses Mathf.rand, not the concrete generator Rand.
        let entries = PlanetGenerator::weather_types(world, darkness);
        rules.weather.clear();
        for id in entries {
            rules.weather.push(crate::type_::WeatherEntry::for_duration(
                id,
                weathers[id as usize].duration,
                &mut world.rng,
            ));
        }
    }
}
