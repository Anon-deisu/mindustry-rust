// Source: core/src/mindustry/game/Universe.java
use super::{GameState, Schematic, Stile};
use crate::{
    ContentId, TeamId,
    arc::{
        math::{Mathf, Vec3},
        settings::{SettingValue, Settings},
    },
    content::ContentRegistry,
    ctype::{ContentRef, ContentType},
    type_::{ItemSeq, Planet, Sector, SectorId, SectorPreset, SectorRef},
};
use std::{cell::RefCell, collections::HashMap, io, rc::Rc};

pub type SchematicHandle = Rc<RefCell<Schematic>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UniverseEvent {
    SectorInvasion(SectorRef),
    Turn,
    RulesChanged,
    ResetTeamControllers(TeamId),
}

/// Short borrows of the original campaign owners at a synchronous event point.
pub struct UniverseEventScope<'a> {
    pub universe: &'a mut Universe,
    pub planets: &'a mut [Planet],
    pub state: &'a mut GameState,
    pub world: &'a mut crate::core::World,
    pub units: &'a mut crate::entities::UnitWorld,
    pub settings: &'a mut Settings,
}

/// Persistent campaign clock and turn state. Planet/Sector objects remain in Planets.
pub struct Universe {
    seconds: i32,
    net_seconds: i32,
    second_counter: f32,
    turn: i32,
    turn_counter: f32,
    last_loadout: Option<SchematicHandle>,
    last_launch_resources: ItemSeq,
}

impl Universe {
    pub const TURN_DURATION: f32 = 2.0 * 60.0 * 60.0;
    pub const BASE_INVASION_CHANCE: f32 = 1.0 / 100.0;
    pub const INVASION_GRACE_PERIOD: f32 = 20.0;

    pub fn new(settings: &Settings, item_count: usize) -> Self {
        Self {
            seconds: settings.get_int("utimei"),
            net_seconds: 0,
            second_counter: 0.0,
            turn: settings.get_int("turn"),
            turn_counter: 0.0,
            last_loadout: None,
            last_launch_resources: ItemSeq::new(item_count),
        }
    }
    pub fn turn(&self) -> i32 {
        self.turn
    }
    pub fn update_net_seconds(&mut self, seconds: i32) {
        self.net_seconds = seconds;
    }
    pub fn seconds(&self, network_client: bool) -> i32 {
        if network_client {
            self.net_seconds
        } else {
            self.seconds
        }
    }
    pub fn secondsf(&self, network_client: bool) -> f32 {
        self.seconds(network_client) as f32 + self.second_counter
    }
    pub fn seconds_mod(&self, modulus: f32, scale: f32, network_client: bool) -> f32 {
        (self.seconds(network_client) as f32 / scale) % modulus
    }
    pub fn set_seconds(&mut self, seconds: f32, settings: &mut Settings) {
        self.seconds = seconds as i32;
        self.second_counter = seconds - self.seconds as f32;
        self.save(settings);
    }
    pub fn save(&self, settings: &mut Settings) {
        settings.put("utimei", SettingValue::Int(self.seconds));
        settings.put("turn", SettingValue::Int(self.turn));
    }
    pub fn clear_loadout_info(&mut self, settings: &mut Settings, item_count: usize) {
        self.last_loadout = None;
        self.last_launch_resources = ItemSeq::new(item_count);
        for key in [
            "launch-resources-seq",
            "lastloadout-core-shard",
            "lastloadout-core-nucleus",
            "lastloadout-core-foundation",
        ] {
            settings.remove(key);
        }
    }
    pub fn get_launch_resources(
        &mut self,
        settings: &Settings,
        item_defs: &crate::type_::ItemStore,
    ) -> Result<&ItemSeq, String> {
        self.last_launch_resources = settings.get_json_with(
            "launch-resources-seq",
            |value| {
                let mut items = ItemSeq::new(item_defs.len());
                items.read_json(&value, item_defs)?;
                Ok::<_, String>(items)
            },
            || ItemSeq::new(item_defs.len()),
        );
        Ok(&self.last_launch_resources)
    }
    pub fn update_launch_resources(
        &mut self,
        items: ItemSeq,
        settings: &mut Settings,
        item_defs: &crate::type_::ItemStore,
    ) -> io::Result<()> {
        self.last_launch_resources = items;
        settings.put_json(
            "launch-resources-seq",
            &self.last_launch_resources.to_json(item_defs),
        )
    }
    pub fn update_loadout_core(
        &mut self,
        core: ContentRef,
        core_size: i32,
        core_name: &str,
        settings: &mut Settings,
    ) {
        let schematic = Schematic::new(
            vec![Stile::new(core, 0, 0, crate::io::type_io::Object::Null, 0)],
            HashMap::new(),
            core_size,
            core_size,
        );
        self.update_loadout(core_name, Rc::new(RefCell::new(schematic)), settings);
    }
    pub fn update_loadout(
        &mut self,
        core_name: &str,
        schematic: SchematicHandle,
        settings: &mut Settings,
    ) {
        let file = schematic
            .borrow()
            .file
            .as_ref()
            .map(|file| file.file_stem().unwrap().to_string_lossy().into_owned())
            .unwrap_or_default();
        settings.put(
            format!("lastloadout-{core_name}"),
            SettingValue::String(file),
        );
        self.last_loadout = Some(schematic);
    }
    pub fn get_last_loadout(&mut self, default_loadout: SchematicHandle) -> SchematicHandle {
        Rc::clone(self.last_loadout.get_or_insert(default_loadout))
    }
    pub fn get_loadout(
        &self,
        core_name: &str,
        settings: &Settings,
        loadouts: Option<&[SchematicHandle]>,
        basic_shard: SchematicHandle,
    ) -> Option<SchematicHandle> {
        let Some(loadouts) = loadouts else {
            return Some(basic_shard);
        };
        let name = settings.get_string_or(&format!("lastloadout-{core_name}"), "");
        loadouts
            .iter()
            .find(|schematic| {
                schematic
                    .borrow()
                    .file
                    .as_ref()
                    .is_some_and(|file| file.file_stem().unwrap().to_string_lossy() == name)
            })
            .or_else(|| loadouts.first())
            .map(Rc::clone)
    }

    pub fn update_global(&self, planets: &mut [Planet], network_client: bool) {
        let seconds = self.secondsf(network_client);
        for index in 0..planets.len() {
            if planets[index].parent.is_none() {
                update_planet(index, planets, seconds);
            }
        }
    }
    pub fn sector_captured(
        &self,
        state: &GameState,
        network_client: bool,
        planets: &mut [Planet],
        presets: &[SectorPreset],
    ) {
        if !network_client && state.is_campaign() {
            planets[state.get_planet() as usize].update_base_coverage(state, presets);
        }
    }

    pub fn update(
        &mut self,
        delta: f32,
        planets: &mut [Planet],
        presets: &[SectorPreset],
        state: &mut GameState,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        settings: &mut Settings,
        registry: &ContentRegistry,
        network_client: bool,
        network_server: bool,
        mut event: impl FnMut(UniverseEvent, UniverseEventScope<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        if !network_client {
            self.second_counter += delta / 60.0;
            self.turn_counter += delta;
            if self.turn_counter >= Self::TURN_DURATION {
                self.turn_counter = 0.0;
                self.run_turn(
                    planets,
                    presets,
                    state,
                    world,
                    units,
                    settings,
                    registry,
                    network_client,
                    network_server,
                    &mut event,
                )?;
            }
            if self.second_counter >= 1.0 {
                self.seconds = self.seconds.wrapping_add(self.second_counter as i32);
                self.second_counter %= 1.0;
                if self.seconds % 10 == 1 {
                    self.save(settings);
                }
            }
        }
        let current_sector = state.rules.borrow().sector;
        if let Some(key) = current_sector {
            let planet = &planets[key.planet as usize];
            let sector_borrow = planet.sectors[key.id as usize].borrow();
            let sector = &*sector_borrow;
            let no_lighting = sector
                .preset
                .is_some_and(|id| presets[id as usize].no_lighting);
            if planet.update_lighting && !no_lighting {
                let light = sector.get_light(
                    planet,
                    planets[planet.solar_system as usize].position,
                    self.secondsf(network_client),
                );
                let alpha = Mathf::clamp(
                    (light - planet.light_src_from) / (planet.light_src_to - planet.light_src_from)
                        * (planet.light_dst_to - planet.light_dst_from)
                        + planet.light_dst_from,
                );
                state.rules.borrow_mut().ambient_light.a = 1.0 - alpha;
                state.rules.borrow_mut().lighting = !Mathf::equal(alpha, 1.0);
            }
        }
        Ok(())
    }

    pub fn run_turn(
        &mut self,
        planets: &mut [Planet],
        presets: &[SectorPreset],
        state: &mut GameState,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        settings: &mut Settings,
        registry: &ContentRegistry,
        network_client: bool,
        network_server: bool,
        mut event: impl FnMut(UniverseEvent, UniverseEventScope<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        self.turn = self.turn.wrapping_add(1);
        let new_seconds_passed = (Self::TURN_DURATION / 60.0) as i32;
        let current = state.get_planet();
        for planet_id in 0..planets.len() {
            let id = planet_id as ContentId;
            if current != id
                && !planets[current as usize].update_group.contains(&id)
                && !planets[planet_id].update_group.contains(&current)
            {
                continue;
            }
            let legacy = planets[planet_id].campaign_rules.legacy_launch_pads;
            if legacy {
                for sector in &mut planets[planet_id].sectors {
                let sector = &mut *sector.borrow_mut();
                    if sector.has_base(state) && !sector.is_being_played(state, network_client) {
                        sector.info.borrow().last_imported.borrow_mut().clear();
                    }
                }
                for source_id in 0..planets[planet_id].sectors.len() {
                    let source_borrow = planets[planet_id].sectors[source_id].borrow();
                    let source = &*source_borrow;
                    if !source.has_base(state)
                        || source.is_being_played(state, network_client)
                        || source.is_attacked(state, network_client)
                    {
                        continue;
                    }
                    let Some(destination) = source.info.borrow().destination else {
                        continue;
                    };
                    if destination.planet != id
                        || !planets[planet_id].sectors[destination.id as usize].borrow().has_base(state)
                    {
                        continue;
                    }
                    let mut items = ItemSeq::new(registry.count(ContentType::Item));
                    for (item, stat) in &*source.info.borrow().export.borrow() {
                        items.add(item.id(), (stat.borrow().mean * new_seconds_passed as f32) as i32);
                    }
                    drop(source_borrow);
                    let mut destination_borrow = planets[planet_id].sectors[destination.id as usize].borrow_mut();
                    let destination = &mut *destination_borrow;
                    add_sector_items(
                        destination,
                        &items,
                        state,
                        world,
                        units,
                        network_client,
                        settings,
                        registry,
                    )?;
                    destination.info.borrow().last_imported.borrow_mut().add_seq(&items, &world.items);
                }
            }
            for index in 0..planets[planet_id].sectors.len() {
                if !planets[planet_id].sectors[index].borrow().has_base(state) {
                    continue;
                }
                if planets[planet_id].sectors[index].borrow()
                    .info.borrow()
                    .import_rate_cache
                    .is_some()
                {
                    let key = planets[planet_id].sectors[index].borrow().key;
                    super::SectorInfo::refresh_sector_import_rates(
                        key,
                        planets,
                        state,
                        registry.count(ContentType::Item),
                    );
                }
                let mut sector_borrow = planets[planet_id].sectors[index].borrow_mut();
                let sector = &mut *sector_borrow;
                if sector.is_attacked(state, network_client) {
                    sector.info.borrow_mut().minutes_captured = 0.0;
                    continue;
                }
                sector.info.borrow_mut().minutes_captured += Self::TURN_DURATION / 60.0 / 60.0;
                if !sector.is_being_played(state, network_client) {
                    let info = sector.info.borrow();
                    for (item, stat) in &*info.production.borrow() {
                        let amount = (stat.borrow().mean * new_seconds_passed as f32) as i32;
                        let mut stored = info.items.borrow_mut();
                        let available = info.storage_capacity.wrapping_sub(stored.get(item.id()));
                        stored.add(item.id(), amount.min(available));
                    }
                    if legacy {
                        for (item, stat) in &*info.export.borrow() {
                            if info.items.borrow().get(item.id()) <= 0 {
                                // The Java get(key, provider) may read the same
                                // map being traversed by export.each.
                                let existing = info.production.borrow().get(item).cloned();
                                let produced = match existing {
                                    Some(value) => value,
                                    None => info.production.borrow_mut().entry(item.clone())
                                        .or_insert_with(super::ExportStatRef::default).clone(),
                                };
                                if produced.borrow().mean < 0.0 && stat.borrow().mean > 0.0 {
                                    let imported = info.last_imported.borrow().get(item.id()) as f32;
                                    let mut stat = stat.borrow_mut();
                                    stat.mean = (imported / new_seconds_passed as f32).min(stat.mean);
                                }
                            }
                        }
                    }
                    info.items.borrow_mut().check_negative();
                    drop(info);
                    save_info(sector, registry, settings, &world.blocks, &world.items)?;
                }
                drop(sector_borrow);
                if planets[planet_id].campaign_rules.sector_invasion
                    && planets[planet_id].sectors[index].borrow().info.borrow().minutes_captured
                        > Self::INVASION_GRACE_PERIOD
                    && planets[planet_id].sectors[index].borrow().info.borrow().has_spawns
                {
                    let sector_reference = planets[planet_id].sectors[index].clone();
                    let sector_borrow = sector_reference.borrow();
                    let sector = &*sector_borrow;
                    let count = sector
                        .near()
                        .iter()
                        .filter(|near| {
                            let near_borrow = planets[near.planet as usize].sectors[near.id as usize].borrow();
                            let near = &*near_borrow;
                            let preset = near.preset.map(|id| &presets[id as usize]);
                            near.has_enemy_base(state, preset)
                                && !near.has_base(state)
                                && preset.is_none_or(|preset| !preset.require_unlock)
                        })
                        .count();
                    if count > 0
                        && Mathf::chance(
                            &mut world.rng,
                            (Self::BASE_INVASION_CHANCE * (0.8 + (count - 1) as f32 * 0.3)) as f64,
                        )
                    {
                        let playing = sector.is_being_played(state, network_client);
                        let wave_max = sector
                            .info.borrow()
                            .win_wave
                            .max(if playing {
                                state.wave
                            } else {
                                sector.info.borrow().wave
                            })
                            .wrapping_add(world.rng.random_int(2, 4) * 5);
                        drop(sector_borrow);
                        if playing {
                            state.rules.borrow_mut().win_wave = wave_max;
                            state.rules.borrow_mut().waves = true;
                            state.rules.borrow_mut().attack_mode = false;
                            let is_game = state.is_game();
                            let reset_team = planets[planet_id]
                                .campaign_rules
                                .apply_before_controller_reset(
                                    planets[planet_id].show_rts_ai_rule,
                                    &mut state.rules.borrow_mut(),
                                    is_game,
                                );
                            if let Some(team) = reset_team {
                                event(
                                    UniverseEvent::ResetTeamControllers(team),
                                    UniverseEventScope {
                                        universe: self,
                                        planets,
                                        state,
                                        world,
                                        units,
                                        settings,
                                    },
                                )?;
                            }
                            planets[planet_id]
                                .campaign_rules
                                .apply_after_controller_reset(&mut state.rules.borrow_mut());
                            if network_server {
                                event(
                                    UniverseEvent::RulesChanged,
                                    UniverseEventScope {
                                        universe: self,
                                        planets,
                                        state,
                                        world,
                                        units,
                                        settings,
                                    },
                                )?;
                            }
                        } else {
                            let mut sector_borrow = planets[planet_id].sectors[index].borrow_mut();
                            let sector = &mut *sector_borrow;
                            {
                                let mut info = sector.info.borrow_mut();
                                info.win_wave = wave_max;
                                info.waves = true;
                                info.attack = false;
                            }
                            save_info(sector, registry, settings, &world.blocks, &world.items)?;
                        }
                        event(
                            UniverseEvent::SectorInvasion(sector_reference.clone()),
                            UniverseEventScope {
                                universe: self,
                                planets,
                                state,
                                world,
                                units,
                                settings,
                            },
                        )?;
                    }
                }
            }
        }
        event(
            UniverseEvent::Turn,
            UniverseEventScope {
                universe: self,
                planets,
                state,
                world,
                units,
                settings,
            },
        )?;
        self.save(settings);
        Ok(())
    }
}

fn update_planet(index: usize, planets: &mut [Planet], seconds: f32) {
    let mut position = Vec3::default();
    planets[index].add_parent_offset(&mut position, seconds);
    if let Some(parent) = planets[index].parent {
        position.add(planets[parent as usize].position);
    }
    planets[index].position = position;
    let children = planets[index].children.clone();
    for child in children {
        update_planet(child as usize, planets, seconds);
    }
}
fn add_sector_items(
    sector: &mut Sector,
    items: &ItemSeq,
    state: &GameState,
    world: &mut crate::core::World,
    units: &mut crate::entities::UnitWorld,
    network_client: bool,
    settings: &mut Settings,
    registry: &ContentRegistry,
) -> io::Result<()> {
    let reference = if sector.is_being_played(state, network_client) {
        state.teams.cores(state.rules.borrow().default_team).first()
    } else {
        None
    };
    let core = match reference {
        Some(reference) => {
            let capacity = super::sector_info::core_storage_capacity(world, units, reference);
            let building = crate::world::building_ref::BuildingRefPartsMut {
                buildings: &mut world.buildings,
                retired_buildings: &mut world.retired_buildings,
                payloads: &mut world.payloads.states,
                units: &mut units.units,
                block_units: &mut units.block_units,
                retired_units: &mut units.retired_units,
            }
            .resolve(reference, None);
            Some((building.items.as_mut().unwrap(), capacity))
        }
        None => None,
    };
    let planet_name = registry
        .name(ContentType::Planet, sector.key.planet)
        .ok_or_else(|| io::Error::other("Sector planet is not registered"))?;
    sector.add_items(
        items,
        state,
        network_client,
        core,
        planet_name,
        settings,
        registry,
        &world.blocks,
        &world.items,
    )
}
fn save_info(
    sector: &Sector,
    registry: &ContentRegistry,
    settings: &mut Settings,
    blocks: &crate::world::BlockStore,
    item_defs: &crate::type_::ItemStore,
) -> io::Result<()> {
    let planet_name = registry
        .name(ContentType::Planet, sector.key.planet)
        .ok_or_else(|| io::Error::other("Sector planet is not registered"))?;
    sector.save_info(planet_name, settings, registry, blocks, item_defs)
}
