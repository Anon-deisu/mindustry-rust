// Source: core/src/mindustry/maps/generators/FileMapGenerator.java
use crate::{
    ContentId,
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext, sector_loader::CampaignRuntimeHooks},
    entities::{CombatWorld, UnitCombatAccess},
    io::save_runtime::{MapRuntimeResources, SaveMapFilter, SaveRuntime},
    maps::Map,
    world::{WorldParams, meta::BlockFlag},
};
use std::{io, path::Path};

#[derive(Clone, Debug)]
pub struct FileMapGenerator {
    pub map: Option<Map>,
    pub preset: ContentId,
}
impl FileMapGenerator {
    pub fn new(
        map_name: &str,
        preset: ContentId,
        planet_name: &str,
        mod_name: Option<&str>,
        assets: Option<&Path>,
        build: i32,
    ) -> io::Result<Self> {
        let Some(assets) = assets else {
            return Ok(Self { map: None, preset });
        };
        Self::load(map_name, preset, planet_name, mod_name, build, |path| assets.join(path))
    }

    /// The same candidate lookup used by Vars.tree, including installed mod overrides.
    pub fn from_file_tree(
        map_name: &str,
        preset: ContentId,
        planet_name: &str,
        mod_name: Option<&str>,
        tree: &crate::core::FileTree,
        build: i32,
    ) -> io::Result<Self> {
        Self::load(map_name, preset, planet_name, mod_name, build, |path| tree.get(path))
    }

    fn load(
        map_name: &str,
        preset: ContentId,
        planet_name: &str,
        mod_name: Option<&str>,
        build: i32,
        resolve: impl Fn(&str) -> std::path::PathBuf,
    ) -> io::Result<Self> {
        let mut candidates = vec![format!("{planet_name}/{map_name}"), map_name.to_owned()];
        if let Some(mod_name) = mod_name {
            let base = &map_name[mod_name.len() + 1..];
            candidates.push(format!("{planet_name}/{base}"));
            candidates.push(base.to_owned());
        }
        let chosen = candidates
            .iter()
            .find(|name| resolve(&format!("maps/{name}.msav")).exists())
            .unwrap_or(&candidates[0]);
        let map = crate::io::map_io::create_map(
            &resolve(&format!("maps/{chosen}.msav")),
            false,
            build,
        )?;
        Ok(Self {
            map: Some(map),
            preset,
        })
    }
    pub fn from_map(map: Option<Map>, preset: ContentId) -> Self {
        Self { map, preset }
    }

    /// Executes the original SaveIO lifecycle against the application's canonical Logic.
    /// FilterContext.end applies filters before entity regions, without closing outer map generation.
    pub fn generate<H: CampaignRuntimeHooks>(
        &self,
        runtime: &mut SaveRuntime<'_, H>,
        params: &WorldParams,
        apply_filters: &mut SaveMapFilter<'_, H>,
        mut place_launch_loadout: impl FnMut(
            i32,
            i32,
            &mut World,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        let map = self
            .map
            .as_ref()
            .ok_or_else(|| io::Error::other("Generator has null map, cannot be used."))?;
        let sector = runtime.logic.state.rules.borrow().sector;
        runtime.context_sector = sector;
        runtime.is_map = true;
        runtime.finish_map_load = false;
        runtime.logic.world.set_generating(false);
        runtime.load_with_filter(&map.file, &mut |_, logic, registry, hooks, resources| {
            apply_filters(map, logic, registry, hooks, resources)
        })?;
        let logic = &mut *runtime.logic;
        logic.world.set_generating(true);
        if sector.is_some() {
            logic.state.rules.borrow_mut().sector = sector;
        }
        let default_team = logic.state.rules.borrow().default_team;
        let (core_type, allow_loadout, add_starting_items) = {
            let resources = runtime.hooks.campaign_resources();
            let preset = &resources.presets[self.preset as usize];
            let planet = &resources.planets[preset.planet.unwrap() as usize];
            let core_type = match logic.state.teams.cores(default_team).first() {
                Some(core) => {
                    logic
                        .world
                        .resolve_building_ref(&logic.units, core, None)
                        .block
                        .clone()
                }
                None => resources.planets[sector.unwrap().planet as usize].default_core.clone(),
            };
            let allow_loadout = sector.is_some_and(|key| {
                let planet = &resources.planets[key.planet as usize];
                let sector_borrow = planet.sectors[key.id as usize].borrow();
                let sector = &*sector_borrow;
                sector.allow_launch_loadout(
                    planet,
                    sector.preset.map(|id| &resources.presets[id as usize]),
                )
            });
            (
                core_type,
                allow_loadout,
                preset.add_starting_items || !planet.allow_launch_loadout,
            )
        };
        let mut generate = |resources: MapRuntimeResources<'_>| {
            runtime.hooks.with_runtime_services(
                logic,
                runtime.registry,
                resources,
                &mut |logic, services| {
                    let world = &mut logic.world;
                    let combat = &mut logic.combat;
                    let mut access = UnitCombatAccess::new(&mut logic.units);
                    let mut frame = UnitFrameContext {
                        event_owners: crate::core::simulation_events::EventOwners::default(),
                        weather: &mut logic.weather,
                        detached_turrets: Vec::new(),
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    let mut any_cores = false;
                    for index in 0..world.tiles.array.len() {
                        let tile = world.tiles.geti(index).object_ref();
                        if world.resolve_tile(&tile).overlay == world.block_ref(Blocks::SPAWN) {
                            // Preserve the captured tile, not the source circle callback coordinates.
                            for x in (tile.x() as i32 - 10).max(0)
                                ..=(tile.x() as i32 + 10).min(world.width() - 1)
                            {
                                for y in (tile.y() as i32 - 10).max(0)
                                    ..=(tile.y() as i32 + 10).min(world.height() - 1)
                                {
                                    if (x - tile.x() as i32).pow(2) + (y - tile.y() as i32).pow(2)
                                        <= 100
                                    {
                                        let current_overlay = &world.resolve_tile(&tile).overlay;
                                        if world.resolve_block(current_overlay)
                                            .item_drop
                                            .is_some()
                                        {
                                            world.set_overlay_on_tile(
                                                &tile,
                                                world.block_ref(Blocks::AIR),
                                                &mut access,
                                                combat,
                                                &mut frame,
                                                None,
                                            )?;
                                        }
                                    }
                                }
                            }
                        }
                        if params.core_position_override != 0 && sector.is_some() {
                            if tile.pos() == params.core_position_override {
                                if allow_loadout {
                                    place_launch_loadout(
                                        tile.x() as i32,
                                        tile.y() as i32,
                                        world,
                                        combat,
                                        &mut access,
                                        &mut frame,
                                    )?;
                                } else {
                                    world.set_block_ref(
                                        tile.x() as i32,
                                        tile.y() as i32,
                                        core_type.clone(),
                                        default_team,
                                        0,
                                        combat,
                                        &mut access,
                                        &mut frame,
                                    )?;
                                }
                                any_cores = true;
                                if add_starting_items {
                                    let id = world.resolve_tile(&tile).build_id().unwrap();
                                    let items = world
                                        .buildings
                                        .get_mut(&id)
                                        .unwrap()
                                        .items
                                        .as_mut()
                                        .unwrap();
                                    items.clear();
                                    for stack in &frame.state.rules.borrow().loadout {
                                        let stack = stack.borrow();
                                        items.add(stack.item.as_ref().unwrap(), stack.amount);
                                    }
                                }
                            } else if let Some(id) = world.resolve_tile(&tile).build_id() {
                                let building = &world.buildings[&id];
                                if world.resolve_block(&building.block)
                                    .flags
                                    .contains(&BlockFlag::Core)
                                    && building.team == default_team
                                    && building.tile != params.core_position_override
                                {
                                    world.set_block(
                                        tile.x() as i32,
                                        tile.y() as i32,
                                        Blocks::AIR,
                                        0,
                                        0,
                                        combat,
                                        &mut access,
                                        &mut frame,
                                    )?;
                                }
                            }
                        } else if let Some(id) = world.resolve_tile(&tile).build_id() {
                            let building = &world.buildings[&id];
                            if building.tile == tile.pos()
                                && world.resolve_block(&world.resolve_tile(&tile).block)
                                    .flags
                                    .contains(&BlockFlag::Core)
                                && building.team == default_team
                                && !any_cores
                            {
                                if allow_loadout {
                                    place_launch_loadout(
                                        tile.x() as i32,
                                        tile.y() as i32,
                                        world,
                                        combat,
                                        &mut access,
                                        &mut frame,
                                    )?;
                                }
                                any_cores = true;
                                if add_starting_items {
                                    let id = world.resolve_tile(&tile).build_id().unwrap();
                                    let items = world
                                        .buildings
                                        .get_mut(&id)
                                        .unwrap()
                                        .items
                                        .as_mut()
                                        .unwrap();
                                    items.clear();
                                    for stack in &frame.state.rules.borrow().loadout {
                                        let stack = stack.borrow();
                                        items.add(stack.item.as_ref().unwrap(), stack.amount);
                                    }
                                }
                            }
                        }
                    }
                    if !any_cores {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "All maps must have a core.",
                        ));
                    }
                    frame.state.map = map.clone();
                    Ok(())
                },
            )
        };
        runtime.asset_runtime.with_map_resources(&mut generate)
    }
}
