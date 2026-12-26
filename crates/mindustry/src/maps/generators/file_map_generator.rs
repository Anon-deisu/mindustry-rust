// Source: core/src/mindustry/maps/generators/FileMapGenerator.java
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::World,
    game::GameState,
    maps::Map,
    type_::{Planet, SectorPreset},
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
        let mut candidates = vec![format!("{planet_name}/{map_name}"), map_name.to_owned()];
        if let Some(mod_name) = mod_name {
            let base = &map_name[mod_name.len() + 1..];
            candidates.push(format!("{planet_name}/{base}"));
            candidates.push(base.to_owned());
        }
        let chosen = candidates
            .iter()
            .find(|name| assets.join("maps").join(format!("{name}.msav")).exists())
            .unwrap_or(&candidates[0]);
        let map = crate::io::map_io::create_map(
            &assets.join("maps").join(format!("{chosen}.msav")),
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

    /// The callbacks are the actual logic-filter executor and Schematics.placeLaunchLoadout service.
    /// MapIO owns binary decoding and FilterContext end suppression.
    pub fn generate(
        &self,
        world: &mut World,
        state: &mut GameState,
        registry: &ContentRegistry,
        planets: &[Planet],
        presets: &[SectorPreset],
        params: &WorldParams,
        mut run_logic: impl FnMut(&crate::maps::filters::LogicFilter, &mut World) -> Result<(), String>,
        mut place_launch_loadout: impl FnMut(i32, i32, &mut World, &mut GameState) -> io::Result<()>,
    ) -> io::Result<()> {
        let map = self
            .map
            .as_ref()
            .ok_or_else(|| io::Error::other("Generator has null map, cannot be used."))?;
        let sector = state.rules.sector;
        let default_team = state.rules.default_team;
        let wave_team = state.rules.wave_team;
        world.set_generating(false);
        crate::io::map_io::load_map_context(
            &map.file,
            world,
            registry,
            Some(&mut |map: &Map, world: &mut World| {
                map.apply_filters(world, registry, default_team, wave_team, &mut run_logic)
                    .map_err(io::Error::other)
            }),
            false,
        )?;
        world.set_generating(true);
        if sector.is_some() {
            state.rules.sector = sector;
        }
        let preset = &presets[self.preset as usize];
        let planet = &planets[preset.planet.unwrap() as usize];
        let core_type = world
            .buildings
            .values()
            .find(|building| {
                building.team == default_team
                    && world.blocks[building.block as usize]
                        .flags
                        .contains(&BlockFlag::Core)
            })
            .map(|building| building.block)
            .unwrap_or_else(|| planets[sector.unwrap().planet as usize].default_core);
        let allow_loadout = sector.is_some_and(|key| {
            let planet = &planets[key.planet as usize];
            let sector = &planet.sectors[key.id as usize];
            sector.allow_launch_loadout(planet, sector.preset.map(|id| &presets[id as usize]))
        });
        let mut any_cores = false;
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index).clone();
            if tile.overlay == Blocks::SPAWN {
                // Preserve the source's use of the captured tile, not the circle callback coordinates.
                for x in (tile.x as i32 - 10).max(0)..=(tile.x as i32 + 10).min(world.width() - 1) {
                    for y in
                        (tile.y as i32 - 10).max(0)..=(tile.y as i32 + 10).min(world.height() - 1)
                    {
                        if (x - tile.x as i32).pow(2) + (y - tile.y as i32).pow(2) <= 100 {
                            let current_overlay = world.tiles.geti(index).overlay;
                            if world.blocks[current_overlay as usize].item_drop.is_some() {
                                world.set_overlay(tile.x as i32, tile.y as i32, Blocks::AIR);
                            }
                        }
                    }
                }
            }
            if params.core_position_override != 0 && sector.is_some() {
                if tile.pos() == params.core_position_override {
                    if allow_loadout {
                        place_launch_loadout(tile.x as i32, tile.y as i32, world, state)?;
                    } else {
                        world.set_block(tile.x as i32, tile.y as i32, core_type, default_team, 0);
                    }
                    any_cores = true;
                    if preset.add_starting_items || !planet.allow_launch_loadout {
                        let id = world.tiles.geti(index).build.unwrap();
                        let items = world
                            .buildings
                            .get_mut(&id)
                            .unwrap()
                            .items
                            .as_mut()
                            .unwrap();
                        items.clear();
                        items.add_stacks(&state.rules.loadout);
                    }
                } else if let Some(id) = tile.build {
                    let building = &world.buildings[&id];
                    if world.blocks[building.block as usize]
                        .flags
                        .contains(&BlockFlag::Core)
                        && building.team == default_team
                        && building.tile != params.core_position_override
                    {
                        world.remove_building(id);
                    }
                }
            } else if let Some(id) = tile.build {
                let building = &world.buildings[&id];
                if building.tile == tile.pos()
                    && world.blocks[tile.block as usize]
                        .flags
                        .contains(&BlockFlag::Core)
                    && building.team == default_team
                    && !any_cores
                {
                    if allow_loadout {
                        place_launch_loadout(tile.x as i32, tile.y as i32, world, state)?;
                    }
                    any_cores = true;
                    if preset.add_starting_items || !planet.allow_launch_loadout {
                        let id = world.tiles.geti(index).build.unwrap();
                        let items = world
                            .buildings
                            .get_mut(&id)
                            .unwrap()
                            .items
                            .as_mut()
                            .unwrap();
                        items.clear();
                        items.add_stacks(&state.rules.loadout);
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
        state.map = map.clone();
        Ok(())
    }
}
