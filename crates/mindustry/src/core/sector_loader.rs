// Source: core/src/mindustry/core/World.java (loadSector, setSectorRules)
use crate::{
    ContentId, EntityId,
    ai::BaseRegistry,
    arc::{math::geom::Point2, settings::Settings},
    content::{ContentRegistry, Loadouts},
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentKey, ContentType, ContentRef, ContentValue},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    game::{GameState, Schematics, Universe},
    io::{
        save_runtime::{MapRuntimeResources, SaveMapFilter, SaveRuntime, SaveRuntimeHooks},
        type_io::Object,
    },
    maps::{
        Map,
        generators::{
            BaseGeneratorCallbacks, GenerationEnvironment, PlanetGenerator, PlanetGeneratorRuntime,
        },
    },
    type_::{Planet, SectorId, SectorPreset, Weather, WeatherEntry},
    world::{
        WorldParams, blocks::logic::LogicBlock,
        building_configuration::BuildingConfigurationContext, meta::VisibilityContext,
    },
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    io,
    path::Path,
    rc::Rc,
};

/// Persistent concrete generator instances and original blueprint resources.
/// Planet/Sector gameplay state is always borrowed from the content registry.
pub struct SectorLoader {
    pub generators: BTreeMap<ContentId, PlanetGeneratorRuntime>,
    pub bases: Rc<RefCell<BaseRegistry>>,
    pub loadouts: Loadouts,
}

pub struct SectorLoadEnvironment<'a> {
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
}

/// The application's canonical campaign owners, borrowed for one load phase.
pub struct CampaignResources<'a> {
    pub planets: &'a mut [Planet],
    pub presets: &'a [SectorPreset],
    pub universe: &'a mut Universe,
    pub settings: &'a mut Settings,
}

/// Campaign loading uses the same borrowing root as SaveIO metadata/events.
/// Non-campaign SaveRuntime users do not need campaign storage.
pub trait CampaignRuntimeHooks: SaveRuntimeHooks {
    fn campaign_resources(&mut self) -> CampaignResources<'_>;
}

impl SectorLoader {
    pub fn new(planets: &[Planet], bases: Rc<RefCell<BaseRegistry>>, loadouts: Loadouts) -> Self {
        let generators = planets
            .iter()
            .filter_map(|planet| {
                planet
                    .generator
                    .as_ref()
                    .map(|kind| (planet.id, PlanetGeneratorRuntime::from_kind(kind)))
            })
            .collect();
        Self {
            generators,
            bases,
            loadouts,
        }
    }

    pub fn load_sector<H: CampaignRuntimeHooks>(
        &mut self,
        runtime: &mut SaveRuntime<'_, H>,
        key: SectorId,
        params: &WorldParams,
        environment: &SectorLoadEnvironment<'_>,
        apply_filters: &mut SaveMapFilter<'_, H>,
    ) -> io::Result<()> {
        let planet_index = key.planet as usize;
        let sector_index = key.id as usize;
        let (preset_id, size, default_env, has_enemy_base, geometry, default_loadout) = {
            let resources = runtime.hooks.campaign_resources();
            self.set_sector_rules(
                &mut runtime.logic.world,
                &mut runtime.logic.state,
                &mut runtime.logic.units,
                resources.planets,
                resources.presets,
                key,
                params.save_info,
                runtime.registry,
                &runtime.logic.weather.definitions,
                resources.settings,
                runtime.custom_map_directory,
            )?;
            let planet = &resources.planets[planet_index];
            let sector = &planet.sectors[sector_index];
            let size = sector.get_size(planet);
            let preset_id = sector.preset;
            let has_enemy_base = sector.has_enemy_base(
                &runtime.logic.state,
                preset_id.map(|id| &resources.presets[id as usize]),
            );
            let default_loadout = self.generators.get(&key.planet)
                .map(|generator| generator.default_loadout(&self.loadouts))
                .ok_or_else(|| io::Error::other(format!(
                    "Sector {} on planet {} has no generator or preset defined. Provide a planet generator or preset map.", key.id, planet.name)))?;
            (
                preset_id,
                size,
                planet.default_env,
                has_enemy_base,
                (sector.rect.rotation, sector.tile.corners.len(), size),
                default_loadout,
            )
        };
        // Generation changes no map-boundary settings. The boundary provider
        // captures only those scalar rule values, never another gameplay state.
        let boundary_rules = crate::core::world::WorldMapBounds::from(&runtime.logic.state.rules);
        let darkness = |world: &World, x: i32, y: i32| {
            if preset_id.is_none() {
                world.get_darkness_polygon_bounds(
                    x,
                    y,
                    &boundary_rules,
                    geometry.0,
                    geometry.1,
                    geometry.2,
                )
            } else {
                world.get_darkness_bounds(x, y, &boundary_rules)
            }
        };
        let processor_ids: HashSet<_> = runtime
            .logic
            .world
            .processors
            .definitions
            .iter()
            .filter_map(|(&id, definition)| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::logic::runtime::LogicDefinition::Processor(_)
                )
                .then_some(id)
            })
            .collect();
        let mut point_config =
            |block: &ContentRef, config: &Object, transform: &mut dyn FnMut(&mut Point2)| {
                if processor_ids.contains(&block.object_id()) {
                    LogicBlock::point_config(config, transform).map_err(io::Error::other)
                } else {
                    Ok(config.clone())
                }
            };
        let mut placed = |world: &mut World, id: EntityId| {
            let position = world.buildings[&id].tile;
            world.auto_link_power(position);
            Ok(())
        };
        runtime.logic.world.begin_map_load();
        runtime.logic.world.resize(size, size);
        if let Some(preset_id) = preset_id {
            let generator = {
                let resources = runtime.hooks.campaign_resources();
                resources.presets[preset_id as usize]
                    .generator
                    .as_ref()
                    .ok_or_else(|| io::Error::other("Sector preset has no map generator"))?
                    .clone()
            };
            generator.generate(
                runtime,
                params,
                apply_filters,
                |x, y, world, combat, access, frame| {
                    Self::place_launch(&default_loadout, world, combat, access, frame, x, y)
                },
            )?;
            let resources = runtime.hooks.campaign_resources();
            resources.presets[preset_id as usize].apply_rules(&mut runtime.logic.state.rules);
        } else {
            with_frame(runtime, |world, combat, access, frame| {
                let generation_environment = GenerationEnvironment {
                    visibility: environment.visibility,
                    advanced_launch_pad_unlocked: environment.advanced_launch_pad_unlocked,
                    sun_id: environment.sun_id,
                    planet_id: key.planet,
                };
                let mut configure = Self::configure;
                let mut callbacks = BaseGeneratorCallbacks {
                    point_config: &mut point_config,
                    configure: &mut configure,
                    placed: &mut placed,
                };
                let registry = frame.services.registry;
                self.generators.get_mut(&key.planet).unwrap().generate(
                    world,
                    combat,
                    access,
                    frame,
                    key,
                    &generation_environment,
                    &mut self.bases.borrow_mut(),
                    default_env,
                    has_enemy_base,
                    params,
                    registry,
                    |id, access| {
                        let unit = access.unit_type(id);
                        (unit.flying, unit.naval)
                    },
                    &darkness,
                    &mut callbacks,
                    |x, y, world, combat, access, frame| {
                        Self::place_launch(&default_loadout, world, combat, access, frame, x, y)
                    },
                    count_ground_spawns,
                )
            })?;
        }
        runtime.logic.state.rules.sector = Some(key);
        runtime.finish_world_load()?;
        if params.save_info && runtime.logic.state.rules.waves {
            runtime.hooks.campaign_resources().planets[planet_index].sectors[sector_index]
                .info
                .waves = true;
        }
        if preset_id.is_none() {
            with_frame(runtime, |world, _combat, access, frame| {
                let mut configure = Self::configure;
                let mut callbacks = BaseGeneratorCallbacks {
                    point_config: &mut point_config,
                    configure: &mut configure,
                    placed: &mut placed,
                };
                let registry = frame.services.registry;
                self.generators.get_mut(&key.planet).unwrap().post_generate(
                    world,
                    access,
                    frame,
                    key,
                    has_enemy_base,
                    registry,
                    |id, access| {
                        let unit = access.unit_type(id);
                        (unit.flying, unit.naval)
                    },
                    &mut callbacks,
                    count_ground_spawns,
                )
            })?;
        }
        let resources = runtime.hooks.campaign_resources();
        self.set_sector_rules(
            &mut runtime.logic.world,
            &mut runtime.logic.state,
            &mut runtime.logic.units,
            resources.planets,
            resources.presets,
            key,
            params.save_info,
            runtime.registry,
            &runtime.logic.weather.definitions,
            resources.settings,
            runtime.custom_map_directory,
        )?;
        if let Some(core) = runtime
            .logic
            .state
            .teams
            .cores(runtime.logic.state.rules.default_team)
            .first()
        {
            let position = runtime
                .logic
                .world
                .resolve_building_ref(&runtime.logic.units, core, None)
                .tile;
            resources.planets[planet_index].sectors[sector_index]
                .info
                .spawn_position = position;
        }
        Ok(())
    }

    fn configure(
        world: &mut World,
        id: EntityId,
        value: &Object,
        access: &UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let visibility = crate::core::logic::frame_build_visibility(world, frame);
        let advanced_launch_pad_unlocked = crate::core::logic::advanced_launch_pad_unlocked_for(
            world,
            frame.state,
            frame.services.net.client(),
        );
        world
            .configure_any(
                id,
                value,
                &BuildingConfigurationContext {
                    rules: &frame.state.rules,
                    unit_types: &access.unit_types,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked,
                    planet: frame.state.rules.sector.map(|key| key.planet),
                    sun_id: crate::content::Planets::SUN,
                },
            )
            .map_err(io::Error::other)
    }

    fn place_launch(
        default_loadout: &crate::game::SchematicHandle,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        x: i32,
        y: i32,
    ) -> io::Result<()> {
        let loadout = frame
            .services
            .universe
            .get_last_loadout(Rc::clone(default_loadout));
        Schematics::place_launch_loadout(
            &loadout,
            world,
            combat,
            access,
            frame,
            x,
            y,
            Self::configure,
        )
    }

    pub fn set_sector_rules(
        &self,
        world: &mut World,
        state: &mut GameState,
        units: &mut UnitWorld,
        planets: &mut [Planet],
        presets: &[SectorPreset],
        key: SectorId,
        save_info: bool,
        registry: &ContentRegistry,
        weathers: &[Weather],
        settings: &mut Settings,
        custom_map_directory: &Path,
    ) -> io::Result<()> {
        let planet = &planets[key.planet as usize];
        let sector = &planet.sectors[key.id as usize];
        let name = sector.preset.map_or_else(
            || format!("{}; Sector {}", planet.localized_name, key.id),
            |id| presets[id as usize].localized_name.clone(),
        );
        state.map = Map::from_tags(HashMap::from([("name".into(), name)]), custom_map_directory);
        state.rules.sector = Some(key);
        let runtime = self
            .generators
            .get(&key.planet)
            .ok_or_else(|| io::Error::other("Sector planet has no generator"))?;
        if !matches!(
            runtime,
            PlanetGeneratorRuntime::Tantros(_) | PlanetGeneratorRuntime::Asteroid(_)
        ) {
            let entries = PlanetGenerator::weather_types(world, &|world, x, y| {
                world.get_darkness_sector(x, y, &state.rules, sector, planet)
            });
            state.rules.weather.clear();
            for weather in entries {
                state.rules.weather.push(WeatherEntry::for_duration(
                    weather,
                    weathers[weather as usize].duration,
                    &mut world.rng,
                ));
            }
        }
        let border = state.rules.limit_map_area;
        state.rules.limit_map_area = false;
        let mut resources = HashSet::new();
        for tile in &world.tiles {
            if world.get_darkness_sector(tile.x as i32, tile.y as i32, &state.rules, sector, planet)
                >= 3.0
            {
                continue;
            }
            let static_block = world.resolve_block(&tile.block).is_static();
            let floor = world.floor(&tile.floor).unwrap();
            let overlay = world.floor(&tile.overlay).unwrap();
            if !static_block {
                for item in [
                    world.resolve_block(&tile.floor).item_drop,
                    world.resolve_block(&tile.overlay).item_drop,
                ]
                .into_iter()
                .flatten()
                {
                    resources.insert(ContentKey {
                        content_type: ContentType::Item,
                        id: item,
                    });
                }
                if let Some(liquid) = floor.liquid_drop {
                    resources.insert(ContentKey {
                        content_type: ContentType::Liquid,
                        id: liquid,
                    });
                }
            }
            let block = world.resolve_block(&tile.block);
            if block.solid {
                let item = block.item_drop.or_else(|| {
                    (overlay.wall_ore && !block.synthetic())
                        .then_some(world.resolve_block(&tile.overlay).item_drop)
                        .flatten()
                });
                if let Some(item) = item {
                    resources.insert(ContentKey {
                        content_type: ContentType::Item,
                        id: item,
                    });
                }
            }
        }
        state.rules.limit_map_area = border;
        state.rules.cloud_color = planet.land_cloud_color;
        state.rules.env = planet.default_env;
        state.rules.planet = planet.id;
        let is_game = state.is_game();
        let mut reset_team = None;
        planet.apply_rules(&mut state.rules, !save_info, is_game, |team| {
            reset_team = Some(team)
        });
        if let Some(team) = reset_team {
            for id in units.unit_group.copy() {
                let unit = units.units.get_mut(&id).unwrap();
                if unit.team == team && !unit.is_player() {
                    let definition = &units.unit_types[&unit.type_id];
                    units
                        .ai
                        .reset_unit_controller(
                            unit,
                            definition,
                            &state.rules,
                            world.time,
                            &mut world.rng,
                        )
                        .map_err(io::Error::other)?;
                }
            }
        }
        let planet_name = planet.name.clone();
        let sector = &mut planets[key.planet as usize].sectors[key.id as usize];
        sector.info.resources = resources.into_iter().map(ContentValue::Other).collect();
        sector
            .info
            .resources
            .sort_by_key(|content| (content.key().content_type as u8, content.key().id));
        if save_info {
            sector.save_info(&planet_name, settings, registry, &world.blocks)?;
        }
        Ok(())
    }
}

fn count_ground_spawns(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
) -> usize {
    frame.spawner.count_ground_spawns(
        world,
        frame.state,
        |building| crate::ai::wave_spawner::core_command_position(world, access.world, building),
        access.world,
    )
}

fn with_frame<H: SaveRuntimeHooks>(
    runtime: &mut SaveRuntime<'_, H>,
    mut action: impl FnMut(
        &mut World,
        &mut CombatWorld,
        &mut UnitCombatAccess<'_>,
        &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()>,
) -> io::Result<()> {
    let mut run = |resources: MapRuntimeResources<'_>| {
        runtime.hooks.with_runtime_services(
            runtime.logic,
            runtime.registry,
            resources,
            &mut |logic, services| {
                let mut access = UnitCombatAccess::new(&mut logic.units);
                let mut frame = UnitFrameContext {
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                action(&mut logic.world, &mut logic.combat, &mut access, &mut frame)
            },
        )
    };
    match runtime.asset_runtime.as_mut() {
        Some(assets) => {
            assets.with_map_resources(&mut |regions, minimap, announcement_text| run(Some((regions, minimap, announcement_text))))
        }
        None => run(None),
    }
}
