// Source: core/src/mindustry/net/NetworkIO.java
// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
//! The uncompressed world stream used by NetworkIO.writeWorld/loadWorld.
//! Transport framing and compression remain with NetServer/NetClient. Every
//! installed object belongs to the supplied canonical Logic; no SaveDocument or
//! replacement World is constructed to adapt the network stream to the save API.

use super::{
    building_save,
    data::{Reads, Writes},
    data_patches,
    entity_save::EntityWriter,
    json_io, json_reader,
    map_io::{self, MapReadState},
    player_serialization::{self, PlayerUnitResolver},
    save_file_reader::{read_string_map, write_string_map},
    save_legacy,
    save_runtime::{self, CustomChunks},
    save_version, world_entity_io,
};
use crate::{
    EntityId, TeamId,
    arc::math::geom::Geometry,
    content::ContentRegistry,
    core::{
        Logic,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::{ContentKey, ContentType, ContentValue},
    entities::{Unit, UnitCombatAccess},
    game::MapMarkers,
    maps::Map,
    modding::{
        data_asset_cache::DataAssetCache, data_manager::DataAssetRuntime,
        data_patcher::PatchContext,
    },
};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    path::Path,
};

/// Application-owned dependencies of the server's world stream.
pub struct NetworkWriteContext<'a> {
    pub registry: &'a ContentRegistry,
    pub asset_cache: &'a DataAssetCache,
    pub custom_chunks: &'a mut CustomChunks,
    pub entity_mapping: &'a BTreeMap<i16, String>,
    pub player_units: &'a dyn PlayerUnitResolver,
    /// Evaluates `c instanceof UnlockableContent u && u.unlocked() &&
    /// u.techNode != null` against the application's actual typed content.
    /// Called only in campaign, after rules.researched has been cleared.
    pub unlocked_with_tech_node: &'a dyn Fn(&Logic, ContentKey) -> bool,
}

/// The original mutable DataPatchLoadEvent and application UUID source.
/// Asset installation itself uses DataManager, not an application replacement.
pub trait NetworkReadHooks {
    fn block_post_init(&self, block: &mut crate::world::Block, items: &crate::type_::ItemStore);
    fn random_uuid(&mut self) -> String;
    fn with_patch_content(
        &mut self,
        action: &mut dyn for<'owners> FnMut(
            &'owners mut crate::content::Planets,
            &'owners mut crate::content::SectorPresets,
        ) -> io::Result<()>,
    ) -> io::Result<()>;
    /// Temporarily borrows the application's real synchronous event/network/
    /// renderer services after the data-asset installation phase has finished.
    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        resources: super::save_runtime::MapRuntimeResources<'_>,
        player_units: &mut dyn PlayerUnitResolver,
        local_player: EntityId,
        action: &mut dyn FnMut(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()>;
    /// Original WorldLoadEvent listeners, after world.context.end and before
    /// world entities are read. Native resources are short borrows of the same
    /// application atlas/minimap used during created().
    fn world_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        local_player: EntityId,
        resources: super::save_runtime::MapRuntimeResources<'_>,
        player_units: &mut dyn PlayerUnitResolver,
    ) -> io::Result<()>;
}

pub struct NetworkReadContext<'a> {
    pub registry: &'a mut ContentRegistry,
    pub waves: &'a mut crate::game::Waves,
    pub asset_cache: &'a mut DataAssetCache,
    pub asset_runtime: super::save_runtime::MapRuntimeAssets<'a>,
    pub custom_chunks: &'a mut CustomChunks,
    pub custom_map_directory: &'a Path,
    /// The same local Player survives Groups.clear and changes its network ID.
    pub local_player: &'a mut EntityId,
    pub player_units: &'a mut dyn PlayerUnitResolver,
    pub hooks: &'a mut dyn NetworkReadHooks,
    pub headless: bool,
}

fn data_patch_block_post_init(
    block: &mut crate::world::Block,
    items: &crate::type_::ItemStore,
    planets: &mut crate::content::Planets,
) {
    block.post_init(items, &planets.all, crate::content::Planets::SUN);
}

/// Writes the body consumed by the stock NetworkIO.loadWorld, in source order.
pub fn write_world(
    logic: &mut Logic,
    player_id: EntityId,
    output: &mut dyn Write,
    context: &mut NetworkWriteContext<'_>,
) -> io::Result<()> {
    if logic.state.is_campaign() {
        logic.state.rules.borrow_mut().researched.clear();
        for kind in ContentType::ALL {
            for id in 0..context.registry.count(kind) {
                let key = ContentKey {
                    content_type: kind,
                    id: id as i16,
                };
                if (context.unlocked_with_tech_node)(logic, key) {
                    let content = if kind == ContentType::Block {
                        ContentValue::Block(context.registry.block_reference(key.id))
                    } else if kind == ContentType::Team {
                        ContentValue::TeamEntry(context.registry.team_entry_reference(key.id))
                    } else {
                        context.registry.value(key)
                    };
                    logic.state.rules.borrow_mut().researched.insert(content);
                }
            }
        }
    }

    let mut output = Writes::new(output);
    data_patches::write_data_patches(
        &mut output,
        &logic.state.data.borrow().assets,
        false,
        context.asset_cache,
    )?;
    output.write_utf(&json_io::write(&*logic.state.rules.borrow(), context.registry, &logic.world.blocks, &|reference| logic.world.resolve_building_ref(&logic.units, reference, None).tile).map_err(invalid)?)?;
    output.write_utf(&serde_json::to_string(&logic.state.map_locales).map_err(invalid)?)?;
    let tags = logic
        .state
        .map
        .tags
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    write_string_map(&mut output, &tags)?;
    output.write_i32(logic.state.wave)?;
    output.write_f32(logic.state.wavetime)?;
    output.write_f64(logic.state.tick)?;
    {
        let random = logic.world.processors.globals.random.borrow();
        output.write_i64(random.get_state(0))?;
        output.write_i64(random.get_state(1))?;
    }

    let player = logic.players.player(player_id);
    output.write_i32(player.id)?;
    player_serialization::write_player(
        player,
        &logic.world,
        &logic.units,
        &mut output,
        context.player_units,
    )?;
    let player_team = player.team;

    let header = save_runtime::content_header(context.registry);
    save_version::write_content_header(&mut output, &header)?;
    let writer = EntityWriter {
        world: &logic.world,
        units: &logic.units,
        registry: context.registry,
        fog: logic.state.rules.borrow().fog,
    };
    save_version::write_map(&mut output, &building_save::capture_map(&writer)?)?;

    let filter = |logic: &Logic, unit: &Unit| !unit_in_fog_to(logic, unit, player_team);
    let unit_filter = if logic.state.rules.borrow().fog {
        Some(&filter as &dyn Fn(&Logic, &Unit) -> bool)
    } else {
        None
    };
    world_entity_io::write_entities(
        &mut output,
        logic,
        context.registry,
        context.entity_mapping,
        unit_filter,
    )?;
    logic.state.markers.write(&mut output, context.registry, &logic.world.blocks,
        &|reference| logic.world.resolve_building_ref(&logic.units, reference, None).pos())?;
    context.custom_chunks.write(&mut output, logic, true)
}

/// Loads directly into the existing Logic and local Player. NetClient calls
/// addRemovedEntity for Groups.all/Groups.unit immediately after this succeeds,
/// before enabling queued packets or sending connectConfirm; it owns that set.
pub fn read_world(
    logic: &mut Logic,
    input: &mut dyn Read,
    context: &mut NetworkReadContext<'_>,
) -> io::Result<()> {
    let mut input = Reads::new(input);
    // Arc Time.clear cancels pending tasks, not the simulation clock.
    logic.world.timers.clear();
    read_patches(logic, &mut input, context)?;

    let rules_json = input.read_utf()?;
    context.asset_runtime.with_map_resources(&mut |resources| {
        logic.state.rules = crate::game::RulesRef::new(json_io::read(&rules_json, context.registry, &crate::io::json_io::JsonReadContext { building: &|position| logic.world.current_build_ref(position), marker_textures: resources.marker_textures, unit_internal: &|reference| logic.units.resolve_unit_type(reference).internal }).map_err(invalid)?);
        logic.units.rules = logic.state.rules.clone();
        logic.world.processors.rules = logic.state.rules.clone();
        Ok(())
    })?;
    let locales =
        json_reader::parse(&input.read_utf()?.replace("io.anuke.", "")).map_err(invalid)?;
    logic.state.map_locales = serde_json::from_value(locales).map_err(invalid)?;
    let tags = read_string_map(&mut input)?;
    logic.state.map = Map::from_tags(tags.into_iter().collect(), context.custom_map_directory);
    logic.state.wave = input.read_i32()?;
    logic.state.wavetime = input.read_f32()?;
    logic.state.tick = input.read_f64()?;
    {
        // GlobalVars.rand is shared by all LExecutor instances, unlike World.rng.
        let mut random = logic.world.processors.globals.random.borrow_mut();
        let seed0 = input.read_i64()?;
        let seed1 = input.read_i64()?;
        random.set_state(seed0, seed1);
    }

    let mut clear_groups =
        |logic: &mut Logic, services: &mut RuntimeServices<'_>| logic.clear_groups(services);
    context.asset_runtime.with_map_resources(&mut |resources| {
                context.hooks.with_runtime_services(
                    logic,
                    context.registry,
                    resources,
                    context.player_units,
                    *context.local_player,
                    &mut clear_groups,
                )
            })?;
    let id = input.read_i32()?;
    let previous_id = *context.local_player;
    let mut player = logic.players.player_mut(previous_id);
    player
        .reset(&mut logic.world, &mut logic.units, &logic.state.rules.borrow())
        .map_err(io::Error::other)?;
    player_serialization::read_player(
        &mut player,
        &mut logic.world,
        &mut logic.units,
        &mut input,
        &logic.state.rules.borrow(),
        context.player_units,
    )?;
    drop(player);
    logic.players.rekey_removed_player(previous_id, id);
    *context.local_player = id;
    logic.players.add(id);
    logic.player_team = logic.players.player(id).team;
    logic.units.rules = logic.state.rules.clone();

    // ContentHeader is the scoped equivalent of the temporary content mapper.
    // It is created after Player.read and is dropped on both success and error.
    let mut header = save_version::read_content_header(&mut input)?;
    header.install_mapper(context.registry);
    let stored = save_version::read_map(&mut input)?;
    let was_generating = logic.world.is_generating();
    let mut read_buildings = Vec::new();
    let registry = &*context.registry;
    let mut install = |logic: &mut Logic, services: &mut RuntimeServices<'_>| {
        let time = logic.time.time;
        let delta = logic.time.delta;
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
        map_io::install_stored_map(
            &mut logic.world,
            registry,
            &header,
            &stored,
            13,
            None,
            true,
            Some(MapReadState {
                header: &header,
                time,
                delta,
                read_buildings: &mut read_buildings,
            }),
            &mut logic.combat,
            &mut access,
            &mut frame,
        )
    };
    let map_result = context.asset_runtime.with_map_resources(&mut |resources| {
            context.hooks.with_runtime_services(
                logic,
                registry,
                resources,
                context.player_units,
                *context.local_player,
                &mut install,
            )
        });
    if !was_generating {
        logic.on_world_load();
        context.asset_runtime.with_map_resources(&mut |resources| {
                    context.hooks.world_load_event(
                        logic,
                        registry,
                        *context.local_player,
                        resources,
                        context.player_units,
                    )
                })?;
    }
    map_result?;

    let mut install_entities = |logic: &mut Logic, services: &mut RuntimeServices<'_>| {
        let entities = save_legacy::read_entities(&mut input, 13, &|key| {
            let Some(id) = header.map_id(registry, key.content_type, key.id) else {
                return Ok(None);
            };
            crate::content::runtime_context::read_tech_node(
                &logic.world,
                &logic.units,
                &logic.weather.definitions,
                services.planets,
                services.presets,
                crate::ctype::ContentKey { content_type: key.content_type, id },
            )
        })?;
        world_entity_io::install_entities(
            logic,
            registry,
            &header,
            entities,
            &read_buildings,
            services,
        )
    };
    context.asset_runtime.with_map_resources(&mut |resources| {
                context.hooks.with_runtime_services(
                    logic,
                    registry,
                    resources,
                    context.player_units,
                    *context.local_player,
                    &mut install_entities,
                )
            })?;
    logic.refresh_team_stats();
    context.asset_runtime.with_map_resources(&mut |resources| {
        logic.state.markers = MapMarkers::read(
            &mut input, context.registry, &|position| logic.world.current_build_ref(position), resources.marker_textures,
        )?;
        Ok(())
    })?;
    context.custom_chunks.read(&mut input, logic)
}

fn read_patches(
    logic: &mut Logic,
    input: &mut Reads<&mut dyn Read>,
    context: &mut NetworkReadContext<'_>,
) -> io::Result<()> {
    let assets = data_patches::read_data_patches(input, 13, context.asset_cache, || {
        context.hooks.random_uuid()
    })?;
    context.asset_runtime.with_map_resources(&mut |resources| {
        context.hooks.with_runtime_services(
            logic,
            context.registry,
            resources,
            context.player_units,
            *context.local_player,
            &mut |logic, services| save_runtime::fire_data_patch_load(logic, services, &assets),
        )
    })?;
    let planet = context
        .registry
        .name(ContentType::Planet, logic.state.rules.borrow().planet)
        .map(str::to_owned);
    let data = logic.state.data.clone();
    if let Some(runtime) = context.asset_runtime.as_native() {
        runtime.bind_owner(data.clone());
    }
    let mut report = None;
    let mut load_error = None;
    let mut load = |planets: &mut crate::content::Planets, presets: &mut crate::content::SectorPresets| {
        let weather = std::cell::RefCell::new(&mut logic.weather);
        let effects = std::cell::RefCell::new(&mut logic.effects);
        let effect_reader = |value: &crate::io::json_reader::Jval, sounds: &crate::modding::declared_assets::EffectSoundContext<'_>, warnings: &mut Vec<String>| {
            crate::modding::content_parser::ContentParser::read_effect(
                value, &mut **effects.borrow_mut(), sounds, warnings, false,
            )
        };
        let mut block_post_init = data_patch_block_post_init;
        let mut patch_context = PatchContext {
            world: &mut logic.world,
            units: Some(&mut logic.units),
            combat: Some(&mut logic.combat),
            planets,
            sector_presets: presets,
            weather: &weather,
            effects: &effects,
            waves: context.waves,
            registry: context.registry,
            headless: context.headless,
            editor: false,
            planet: planet.as_deref(),
            block_post_init: &mut block_post_init,
            effect_reader: &effect_reader,
            sounds: logic.declared_sounds.clone(),
            world_lifecycle: None,
            content_array_fix: data.borrow().content_array_fix.clone(),
        };
        let current = match context.asset_runtime.as_native() {
            Some(runtime) => data.borrow_mut().load(
                assets.clone(), &mut patch_context, context.asset_cache, Some(&mut *runtime),
            ),
            None => data.borrow_mut().load(
                assets.clone(), &mut patch_context, context.asset_cache, None,
            ),
        }.map_err(invalid)?;
        if !current.unimplemented.is_empty() {
            let unload = match context.asset_runtime.as_native() {
                Some(runtime) => data.borrow_mut().unload(&mut patch_context, Some(&mut *runtime)),
                None => data.borrow_mut().unload(&mut patch_context, None),
            };
            if let Err(error) = unload.map_err(invalid) {
                load_error = Some(error);
            }
        }
        report = Some(current);
        Ok(())
    };
    context.hooks.with_patch_content(&mut load)?;
    let report = report.unwrap();
    if let Some(error) = load_error {
        return Err(error);
    }
    if !report.unimplemented.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            report.unimplemented.join("; "),
        ));
    }
    // SaveReadState.ruleString is null in NetworkIO, so readRules is a no-op.
    // The explicit rules string follows this phase in the network stream.
    Ok(())
}

/// UnitComp.inFogTo, including its perimeter test for hit sizes above 16.
pub(crate) fn unit_in_fog_to(logic: &Logic, unit: &Unit, viewer: TeamId) -> bool {
    if unit.team == viewer || !logic.state.rules.borrow().fog {
        return false;
    }
    let visible = |x, y| {
        logic.fog.is_visible(
            Some(viewer),
            x,
            y,
            &logic.state.rules.borrow(),
            logic.state.is_campaign(),
        )
    };
    if unit.hit_size <= 16.0 {
        !visible(unit.x, unit.y)
    } else {
        let translation = unit.hit_size / 2.0;
        !Geometry::D8.iter().any(|point| {
            visible(
                unit.x + point.x as f32 * translation,
                unit.y + point.y as f32 * translation,
            )
        })
    }
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
