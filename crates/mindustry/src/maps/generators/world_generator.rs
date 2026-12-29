// Source: core/src/mindustry/maps/generators/WorldGenerator.java
// Source: core/src/mindustry/type/Planet.java
// Concrete generator ownership/dispatch replacing the Java factory references.
use super::{BaseGeneratorCallbacks, GenerationEnvironment, PlanetGenerator};
use crate::{
    ContentId,
    ai::base_registry::BaseRegistry,
    content::{ContentRegistry, Loadouts},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    game::{GameState, Rules, SchematicHandle, Waves},
    maps::planet::{
        AsteroidGenerator, ErekirPlanetGenerator, SerpuloPlanetGenerator, TantrosPlanetGenerator,
    },
    type_::{ItemSeq, Planet, PlanetGeneratorKind, Sector, SectorId, SectorPreset, Weather},
    world::WorldParams,
};
use std::{cell::RefCell, io, rc::Rc};

pub enum PlanetGeneratorRuntime {
    Serpulo(Rc<RefCell<SerpuloPlanetGenerator>>),
    Erekir(Rc<RefCell<ErekirPlanetGenerator>>),
    Tantros(Rc<RefCell<TantrosPlanetGenerator>>),
    Asteroid(AsteroidGenerator),
}

impl PlanetGeneratorRuntime {
    pub fn from_kind(kind: &PlanetGeneratorKind) -> Self {
        match *kind {
            PlanetGeneratorKind::Serpulo(ref generator) => Self::Serpulo(Rc::clone(generator)),
            PlanetGeneratorKind::Erekir(ref generator) => Self::Erekir(Rc::clone(generator)),
            PlanetGeneratorKind::Tantros(ref generator) => Self::Tantros(Rc::clone(generator)),
            PlanetGeneratorKind::Asteroid {
                base_seed,
                seed,
                min,
                max,
                octaves,
                foct,
                rad_min,
                rad_max,
                persistence,
                scale,
                mag,
                thresh,
                fmag,
                fscl,
                fper,
                stone_chance,
                thorium_scl,
                copper_scale,
                lead_scale,
                graphite_scale,
                beryllium_scale,
                carbon_chance,
                ice_chance,
                beryl_chance,
                ferric_chance,
            } => {
                let mut generator = AsteroidGenerator::default();
                generator.base.base_seed = base_seed;
                generator.base.seed = seed;
                generator.seed = seed;
                generator.min = min;
                generator.max = max;
                generator.octaves = octaves;
                generator.foct = foct;
                generator.rad_min = rad_min;
                generator.rad_max = rad_max;
                generator.persistence = persistence;
                generator.scale = scale;
                generator.mag = mag;
                generator.thresh = thresh;
                generator.fmag = fmag;
                generator.fscl = fscl;
                generator.fper = fper;
                generator.stone_chance = stone_chance;
                generator.carbon_chance = carbon_chance;
                generator.ice_chance = ice_chance;
                generator.beryl_chance = beryl_chance;
                generator.ferric_chance = ferric_chance;
                generator.thorium_scl = thorium_scl;
                generator.copper_scale = copper_scale;
                generator.lead_scale = lead_scale;
                generator.graphite_scale = graphite_scale;
                generator.beryllium_scale = beryllium_scale;
                Self::Asteroid(generator)
            }
        }
    }

    pub fn sector_size(&self, sector: &Sector) -> i32 {
        match self {
            Self::Serpulo(generator) => generator.borrow().sector_size(sector),
            Self::Erekir(generator) => {
                PlanetGenerator::sector_size_with_scale(sector, generator.borrow().get_size_scl())
            }
            Self::Tantros(generator) => {
                PlanetGenerator::sector_size_with_scale(sector, generator.borrow().get_size_scl())
            }
            Self::Asteroid(generator) => generator.get_sector_size(sector),
        }
    }

    pub fn default_loadout(&self, loadouts: &Loadouts) -> SchematicHandle {
        match self {
            Self::Erekir(_) => Rc::clone(&loadouts.basic_bastion),
            Self::Asteroid(_) => Rc::clone(&loadouts.basic_nucleus),
            Self::Serpulo(_) | Self::Tantros(_) => Rc::clone(&loadouts.basic_shard),
        }
    }

    pub fn on_sector_captured(&self, sector: &Sector, reload_planet_mesh: impl FnMut(ContentId)) {
        if let Self::Serpulo(_) = self {
            SerpuloPlanetGenerator::on_sector_captured(sector, reload_planet_mesh);
        }
    }

    pub fn on_sector_lost(&self, sector: &Sector, reload_planet_mesh: impl FnMut(ContentId)) {
        if let Self::Serpulo(_) = self {
            SerpuloPlanetGenerator::on_sector_lost(sector, reload_planet_mesh);
        }
    }

    pub fn before_save_write(&self, sector: &Sector, reload_planet_mesh: impl FnMut(ContentId)) {
        if let Self::Serpulo(_) = self {
            SerpuloPlanetGenerator::before_save_write(sector, reload_planet_mesh);
        }
    }

    /// Lifecycle hooks read no generator RNG/state. SaveIO can dispatch from the
    /// canonical planet's factory identity without borrowing its live generator.
    pub fn before_save_write_kind(
        kind: &PlanetGeneratorKind,
        sector: &Sector,
        reload_planet_mesh: impl FnMut(ContentId),
    ) {
        if matches!(kind, PlanetGeneratorKind::Serpulo(_)) {
            SerpuloPlanetGenerator::before_save_write(sector, reload_planet_mesh);
        }
    }

    pub fn allow_landing(
        &self,
        planet: &Planet,
        sector: &Sector,
        state: &GameState,
        network_client: bool,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        match self {
            Self::Serpulo(_) => SerpuloPlanetGenerator::allow_landing(
                planet,
                sector,
                state,
                network_client,
                world,
                units,
            ),
            _ => PlanetGenerator::allow_landing(planet, sector, state),
        }
    }

    pub fn find_launch_candidate(
        &self,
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
        match self {
            Self::Serpulo(_) => SerpuloPlanetGenerator::find_launch_candidate(
                planet,
                destination,
                selected,
                state,
                network_client,
                world,
                preset,
                required_loadout,
                items,
                units,
            ),
            _ => PlanetGenerator::find_launch_candidate(
                planet,
                destination,
                selected,
                state,
                network_client,
                required_loadout,
                items,
            ),
        }
    }

    pub fn get_locked_text(
        &self,
        planet: &Planet,
        hovered: &Sector,
        state: &GameState,
        network_client: bool,
        preset: Option<&SectorPreset>,
        is_captured: impl Fn(SectorId) -> bool,
        content_icons: &crate::ui::fonts::ContentIcons,
        output: &mut String,
        bundle: impl FnMut(&str) -> String,
    ) {
        match self {
            Self::Serpulo(_) => SerpuloPlanetGenerator::get_locked_text(
                planet,
                hovered,
                state,
                network_client,
                preset,
                is_captured,
                content_icons,
                output,
                bundle,
            ),
            _ => PlanetGenerator::get_locked_text(output, bundle),
        }
    }

    /// UI selection reads the canonical factory identity and never instantiates a
    /// second generator (and therefore never disturbs either generation RNG).
    pub fn allow_landing_kind(
        kind: &PlanetGeneratorKind,
        planet: &Planet,
        sector: &Sector,
        state: &GameState,
        network_client: bool,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        if matches!(kind, PlanetGeneratorKind::Serpulo(_)) {
            SerpuloPlanetGenerator::allow_landing(
                planet,
                sector,
                state,
                network_client,
                world,
                units,
            )
        } else {
            PlanetGenerator::allow_landing(planet, sector, state)
        }
    }

    pub fn find_launch_candidate_kind(
        kind: &PlanetGeneratorKind,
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
        if matches!(kind, PlanetGeneratorKind::Serpulo(_)) {
            SerpuloPlanetGenerator::find_launch_candidate(
                planet,
                destination,
                selected,
                state,
                network_client,
                world,
                preset,
                required_loadout,
                items,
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

    pub fn get_locked_text_kind(
        kind: &PlanetGeneratorKind,
        planet: &Planet,
        hovered: &Sector,
        state: &GameState,
        network_client: bool,
        preset: Option<&SectorPreset>,
        is_captured: impl Fn(SectorId) -> bool,
        content_icons: &crate::ui::fonts::ContentIcons,
        output: &mut String,
        bundle: impl FnMut(&str) -> String,
    ) {
        if matches!(kind, PlanetGeneratorKind::Serpulo(_)) {
            SerpuloPlanetGenerator::get_locked_text(
                planet,
                hovered,
                state,
                network_client,
                preset,
                is_captured,
                content_icons,
                output,
                bundle,
            );
        } else {
            PlanetGenerator::get_locked_text(output, bundle);
        }
    }

    /// PlanetGenerator.findLaunchCandidate obtains this from the preset's actual
    /// map rules and ignores items that do not exist on the destination planet.
    pub fn required_loadout(
        planet: &Planet,
        destination: &Sector,
        preset: Option<&SectorPreset>,
        world: &World,
        registry: &ContentRegistry,
        waves: &mut Waves,
        sun_id: ContentId,
    ) -> Result<Option<ItemSeq>, String> {
        if destination.allow_launch_loadout(planet, preset) || preset.is_none() {
            return Ok(None);
        }
        let map = preset
            .unwrap()
            .generator
            .as_ref()
            .ok_or("Sector preset has no map generator")?
            .map
            .as_ref()
            .ok_or("Generator has null map, cannot be used.")?;
        let rules = map.rules(registry, waves)?;
        let mut required = ItemSeq::new(world.item_count);
        for stack in &rules.loadout {
            if world.items[stack.item as usize].is_on_planet(Some(planet.id), sun_id) {
                required.add(stack.item, stack.amount);
            }
        }
        Ok(Some(required))
    }

    /// Generates into the map-load world's actual tiles and buildings. Both
    /// placement callbacks must invoke the real configuration/lifecycle services.
    pub fn generate(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        key: SectorId,
        environment: &GenerationEnvironment<'_>,
        bases: &mut BaseRegistry,
        planet_default_env: i32,
        has_enemy_base: bool,
        params: &WorldParams,
        registry: &ContentRegistry,
        unit_flags: impl Fn(ContentId, &UnitCombatAccess<'_>) -> (bool, bool),
        darkness: &impl Fn(&World, i32, i32) -> f32,
        callbacks: &mut BaseGeneratorCallbacks<'_, io::Error>,
        place_launch_loadout: impl FnMut(
            i32,
            i32,
            &mut World,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<()>,
        count_ground_spawns: impl Fn(&World, &UnitCombatAccess<'_>, &UnitFrameContext<'_, '_>) -> usize,
    ) -> io::Result<()> {
        match self {
            Self::Serpulo(generator) => generator.borrow_mut().generate(
                world,
                combat,
                access,
                frame,
                key,
                environment,
                bases,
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
            Self::Erekir(generator) => generator.borrow_mut().generate(
                world,
                combat,
                access,
                frame,
                key,
                planet_default_env,
                params,
                darkness,
                place_launch_loadout,
            ),
            Self::Tantros(generator) => generator.borrow_mut().generate(
                world,
                combat,
                access,
                frame,
                key,
                params,
                darkness,
                place_launch_loadout,
            ),
            Self::Asteroid(generator) => generator.generate(
                world,
                combat,
                access,
                frame,
                key,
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
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        key: SectorId,
        has_enemy_base: bool,
        registry: &ContentRegistry,
        unit_flags: impl Fn(ContentId, &UnitCombatAccess<'_>) -> (bool, bool),
        callbacks: &mut BaseGeneratorCallbacks<'_, io::Error>,
        count_ground_spawns: impl Fn(&World, &UnitCombatAccess<'_>, &UnitFrameContext<'_, '_>) -> usize,
    ) -> io::Result<()> {
        if let Self::Serpulo(generator) = self {
            generator.borrow_mut().post_generate(
                world,
                combat,
                access,
                frame,
                key,
                has_enemy_base,
                registry,
                unit_flags,
                callbacks,
                count_ground_spawns,
            )?;
        }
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
