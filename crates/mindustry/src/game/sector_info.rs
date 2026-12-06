// Source: core/src/mindustry/game/SectorInfo.java
use crate::{
    ContentId, TilePosition,
    arc::{math::windowed_mean::WindowedMean, util::interval::Interval},
    content::{Blocks, ContentRegistry},
    ctype::{ContentRef, ContentType, ContentValue},
    type_::{ItemRef, ItemSeq, ItemSeqRef, ItemStackRef, ItemStore, SectorId},
    world::BlockStore,
};
use std::collections::HashMap;
use super::{ExportStatRef, SectorStatMap};

#[derive(Clone, Debug)]
pub struct ExportStat {
    pub counter: f32,
    pub means: WindowedMean,
    pub loaded: bool,
    pub mean: f32,
}
impl Default for ExportStat {
    fn default() -> Self {
        Self {
            counter: 0.0,
            means: WindowedMean::new(SectorInfo::VALUE_WINDOW),
            loaded: false,
            mean: 0.0,
        }
    }
}
impl std::fmt::Display for ExportStat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.mean.fmt(formatter)
    }
}

#[derive(Clone, Debug)]
pub struct SectorInfo {
    pub production: SectorStatMap,
    pub raw_production: SectorStatMap,
    pub export: SectorStatMap,
    pub imports: SectorStatMap,
    pub items: ItemSeqRef,
    pub best_core_type: ContentRef,
    pub storage_capacity: i32,
    pub has_core: bool,
    pub last_preset_name: Option<String>,
    pub last_width: i32,
    pub last_height: i32,
    pub was_captured: bool,
    pub origin: Option<SectorId>,
    pub destination: Option<SectorId>,
    pub resources: Vec<ContentValue>,
    pub waves: bool,
    pub attack: bool,
    pub has_spawns: bool,
    pub attempts: i32,
    pub wave: i32,
    pub win_wave: i32,
    pub wave_spacing: f32,
    pub spawn_position: TilePosition,
    pub minutes_captured: f32,
    pub light_coverage: f32,
    pub name: Option<String>,
    pub icon: Option<String>,
    pub content_icon: Option<ContentValue>,
    pub wave_version: i32,
    pub shown: bool,
    pub import_cooldown_timers: HashMap<ItemRef, f32>,
    pub import_rate_cache: Option<Vec<f32>>,
    pub last_imported: ItemSeqRef,
    time: Interval,
    core_deltas: Option<Vec<i32>>,
    production_deltas: Option<Vec<i32>>,
}
impl SectorInfo {
    pub const VALUE_WINDOW: usize = 60;
    pub const REFRESH_PERIOD: f32 = 60.0;
    pub fn new(item_count: usize, best_core_type: ContentRef) -> Self {
        Self {
            production: SectorStatMap::new(),
            raw_production: SectorStatMap::new(),
            export: SectorStatMap::new(),
            imports: SectorStatMap::new(),
            items: ItemSeqRef::new(ItemSeq::new(item_count)),
            best_core_type,
            storage_capacity: 0,
            has_core: true,
            last_preset_name: None,
            last_width: 0,
            last_height: 0,
            was_captured: false,
            origin: None,
            destination: None,
            resources: Vec::new(),
            waves: true,
            attack: false,
            has_spawns: true,
            attempts: 0,
            wave: 1,
            win_wave: -1,
            wave_spacing: 2.0 * 60.0 * 60.0,
            spawn_position: 0,
            minutes_captured: 0.0,
            light_coverage: 0.0,
            name: None,
            icon: None,
            content_icon: None,
            wave_version: -1,
            shown: false,
            import_cooldown_timers: HashMap::new(),
            import_rate_cache: None,
            last_imported: ItemSeqRef::new(ItemSeq::new(item_count)),
            time: Interval::new(1),
            core_deltas: None,
            production_deltas: None,
        }
    }
    pub fn sector_data_matches(&self, preset: Option<(&str, i32, i32)>) -> bool {
        match preset {
            Some((name, width, height)) => {
                width == self.last_width
                    && height == self.last_height
                    && self.last_preset_name.as_deref() == Some(name)
            }
            None => self.last_preset_name.is_none(),
        }
    }
    pub fn handle_core_item(&mut self, item: ContentId, amount: i32, item_count: usize) {
        let values = self.core_deltas.get_or_insert_with(|| vec![0; item_count]);
        values[item as usize] = values[item as usize].wrapping_add(amount);
    }
    pub fn handle_production(&mut self, item: ContentId, amount: i32, item_count: usize) {
        let values = self
            .production_deltas
            .get_or_insert_with(|| vec![0; item_count]);
        values[item as usize] = values[item as usize].wrapping_add(amount);
    }
    pub fn handle_item_export(&mut self, item: &ItemRef, amount: i32) {
        stat_for(&self.export, item).borrow_mut().counter += amount as f32;
    }
    pub fn handle_stack_export(&mut self, stack: &ItemStackRef, _items: &ItemStore) {
        let stack = stack.borrow();
        self.handle_item_export(stack.item.as_ref().unwrap(), stack.amount);
    }
    pub fn handle_item_import(&mut self, item: &ItemRef, amount: i32) {
        stat_for(&self.imports, item).borrow_mut().counter += amount as f32;
    }
    pub fn get_export(&mut self, item: &ItemRef) -> f32 {
        stat_for(&self.export, item).borrow().mean
    }
    pub fn has_export(&self, item: &ItemRef) -> bool {
        self.export.borrow().get(item).is_some_and(|stat| stat.borrow().mean > 0.0)
    }
    /// Original exportRates allocates a new map while retaining its Item keys.
    pub fn export_rates(&self) -> super::rules_collections::RuleMap<ItemRef, f32> {
        self.export.borrow().iter()
            .map(|(item, stat)| (item.clone(), stat.borrow().mean))
            .collect()
    }
    pub fn any_exports(&self) -> bool {
        if self.export.is_empty() {
            return false;
        }
        self.export.borrow().values()
            .fold(0.0, |total, stat| total + stat.borrow().mean) >= 0.01
    }
    /// Import sources have already passed the source's base/destination/identity checks.
    pub fn refresh_import_rates<'a>(
        &mut self,
        item_count: usize,
        sources: impl IntoIterator<Item = &'a SectorInfo>,
    ) {
        let rates = self
            .import_rate_cache
            .get_or_insert_with(|| vec![0.0; item_count]);
        if rates.len() != item_count {
            *rates = vec![0.0; item_count];
        } else {
            rates.fill(0.0);
        }
        for source in sources {
            for (item, stat) in source.export.borrow().iter() {
                rates[item.id() as usize] += stat.borrow().mean;
            }
        }
    }
    pub fn import_stats<'a>(
        sources: impl IntoIterator<Item = &'a SectorInfo>,
    ) -> SectorStatMap {
        let imports = SectorStatMap::new();
        for source in sources {
            for (item, stat) in source.export.borrow().iter() {
                stat_for(&imports, item).borrow_mut().mean += stat.borrow().mean;
            }
        }
        imports
    }
    pub fn get_import_rate(&self, item: ContentId) -> f32 {
        self.import_rate_cache.as_ref().unwrap()[item as usize]
    }
    pub fn import_sources<'a>(
        receiver: &super::SectorInfoRef,
        planet: &'a crate::type_::Planet,
        planets: &'a [crate::type_::Planet],
        state: &super::GameState,
    ) -> Vec<std::cell::Ref<'a, crate::type_::Sector>> {
        planet
            .sectors
            .iter().map(crate::type_::SectorRef::borrow)
            .filter(|sector| {
                // eachImport compares Info objects, not sector IDs. Exclude
                // aliases before has_base reads the receiver's mutable body.
                if sector.info == *receiver || !sector.has_base(state) {
                    return false;
                }
                let destination = sector.info.borrow().destination;
                destination.is_some_and(|destination| {
                    let target = planets[destination.planet as usize]
                        .sectors[destination.id as usize].borrow();
                    target.info == *receiver
                }) && sector.info.borrow().any_exports()
            })
            .collect()
    }
    pub fn refresh_sector_import_rates(
        destination: SectorId,
        planets: &mut [crate::type_::Planet],
        state: &super::GameState,
        item_count: usize,
    ) {
        let receiver = planets[destination.planet as usize].sectors[destination.id as usize]
            .borrow().info.clone();
        let rates = Self::calculate_import_rates(
            &receiver,
            &planets[destination.planet as usize],
            planets,
            state,
            item_count,
        );
        receiver.borrow_mut().import_rate_cache = Some(rates);
    }
    pub fn with_sector_import_rates<R>(
        destination: SectorId,
        planets: &mut [crate::type_::Planet],
        state: &super::GameState,
        item_count: usize,
        read: impl FnOnce(&[f32]) -> R,
    ) -> R {
        let info = planets[destination.planet as usize].sectors[destination.id as usize]
            .borrow().info.clone();
        if info.borrow().import_rate_cache.is_none() {
            Self::refresh_sector_import_rates(destination, planets, state, item_count);
        }
        let info = info.borrow();
        read(info.import_rate_cache.as_deref().unwrap())
    }
    pub fn get_sector_import_rate(
        destination: SectorId,
        planets: &mut [crate::type_::Planet],
        state: &super::GameState,
        item_count: usize,
        item: ContentId,
    ) -> f32 {
        Self::with_sector_import_rates(destination, planets, state, item_count, |rates| rates[item as usize])
    }
    pub fn update_sector_stats(
        destination: SectorId,
        planets: &mut [crate::type_::Planet],
        state: &super::GameState,
        time: f32,
        network_client: bool,
        items: &ItemStore,
    ) {
        let planet = &planets[destination.planet as usize];
        let info_ref = planet.sectors[destination.id as usize].borrow().info.clone();
        let mut info = info_ref.borrow_mut();
        // Initialize only when the timed update requests an import rate. The
        // traversal excludes every source aliasing this Info before borrowing
        // source bodies, and resolves target Info identities across planets.
        let mut rates = info.import_rate_cache.take();
        info.update(time, network_client, items, |item| {
            rates.get_or_insert_with(|| {
                Self::calculate_import_rates(&info_ref, planet, planets, state, items.len())
            })[item as usize]
        });
        info.import_rate_cache = rates;
    }
    fn calculate_import_rates(
        receiver: &super::SectorInfoRef,
        planet: &crate::type_::Planet,
        planets: &[crate::type_::Planet],
        state: &super::GameState,
        item_count: usize,
    ) -> Vec<f32> {
        let mut rates = vec![0.0; item_count];
        for sector in Self::import_sources(receiver, planet, planets, state) {
            for (item, stat) in sector.info.borrow().export.borrow().iter() {
                rates[item.id() as usize] += stat.borrow().mean;
            }
        }
        rates
    }
    /// `time` is Arc Time.time, not a delta; network clients do not update statistics.
    pub fn update(
        &mut self,
        time: f32,
        network_client: bool,
        items: &ItemStore,
        mut import_rate: impl FnMut(ContentId) -> f32,
    ) {
        if network_client || !self.time.get(0, Self::REFRESH_PERIOD, time) {
            return;
        }
        Self::update_stats(&self.export);
        Self::update_stats(&self.imports);
        let core_deltas = self.core_deltas.get_or_insert_with(|| vec![0; items.len()]);
        let production_deltas = self.production_deltas.get_or_insert_with(|| vec![0; items.len()]);
        for index in 0..items.len() {
            let item = items.current_ref(index as ContentId);
            Self::update_delta(&item, &self.production, core_deltas);
            Self::update_delta(&item, &self.raw_production, production_deltas);
            let raw = stat_for(&self.raw_production, &item).borrow().mean;
            let production = stat_for(&self.production, &item);
            let capped = java_min(production.borrow().mean, raw);
            production.borrow_mut().mean = capped;
            if let Some(export) = self.export.borrow().get(&item).cloned() {
                let capped = java_min(export.borrow().mean, raw + java_max(-capped, 0.0));
                export.borrow_mut().mean = capped;
            }
            if let Some(import) = self.imports.borrow().get(&item).cloned() {
                let capped = java_min(import.borrow().mean, import_rate(item.id()));
                import.borrow_mut().mean = capped;
            }
        }
        core_deltas.fill(0);
        production_deltas.fill(0);
    }
    fn update_stats(map: &SectorStatMap) {
        for stat in map.borrow().values() {
            let mut stat = stat.borrow_mut();
            if !stat.loaded {
                let mean = stat.mean;
                stat.means.fill(mean);
                stat.loaded = true;
            }
            let counter = stat.counter;
            stat.means.add(java_max(counter, 0.0));
            stat.counter = 0.0;
            stat.mean = stat.means.raw_mean();
        }
    }
    fn update_delta(item: &ItemRef, map: &SectorStatMap, deltas: &[i32]) {
        let reference = stat_for(map, item);
        let mut stat = reference.borrow_mut();
        if !stat.loaded {
            let mean = stat.mean;
            stat.means.fill(mean);
            stat.loaded = true;
        }
        stat.means.add(deltas[item.id() as usize] as f32);
        stat.mean = stat.means.raw_mean();
    }
    pub fn write_to_state(
        &mut self,
        state: &mut super::GameState,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        allow_waves: bool,
        capture_wave: Option<i32>,
    ) {
        if !state.teams.cores(state.rules.borrow().wave_team).is_empty() {
            self.attack = true;
            if !allow_waves {
                self.win_wave = 0;
            }
        }
        if self.win_wave <= 0 && !self.attack && allow_waves {
            self.win_wave = 30;
        }
        if let Some(capture_wave) = capture_wave {
            if capture_wave > 0 && !allow_waves {
                self.win_wave = capture_wave;
            }
        }
        state.wave = self.wave;
        state.rules.borrow_mut().waves = self.waves;
        state.rules.borrow_mut().wave_spacing = self.wave_spacing;
        state.rules.borrow_mut().win_wave = self.win_wave;
        state.rules.borrow_mut().attack_mode = self.attack;
        if let Some(reference) = state.teams.cores(state.rules.borrow().default_team).first() {
            let capacity = core_storage_capacity(world, units, reference);
            let mut storage = world
                .resolve_building_ref(units, reference, None)
                .items
                .as_ref()
                .unwrap().share();
            storage.clear();
            self.items.borrow().each(&world.items, |item, amount| storage.add(&item, amount));
            let mut stored = Vec::new();
            storage.each(&world.items, |item, amount| stored.push((item, amount)));
            for (item, amount) in stored {
                storage.set(&item, amount.clamp(0, capacity));
            }
        }
    }
    /// Caller saves the returned state and invokes the planet generator's beforeSaveWrite.
    pub fn prepare(
        &mut self,
        state: &super::GameState,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        preset_name: Option<&str>,
        spawn_count: usize,
        launch_pad_efficiencies: impl IntoIterator<Item = f32>,
    ) {
        self.items.borrow_mut().clear();
        let cores = state.teams.cores(state.rules.borrow().default_team);
        let core = cores
            .first()
            .map(|reference| world.resolve_building_ref(units, reference, None));
        if let Some(core) = core {
            let storage = core.items.as_ref().unwrap();
            for index in 0..storage.length() {
                self.items.borrow_mut()
                    .set(index as ContentId, storage.get_id(index as ContentId));
            }
            if self.spawn_position == 0 {
                self.spawn_position = core.pos();
            }
        }
        self.wave_spacing = state.rules.borrow().wave_spacing;
        self.wave = state.wave;
        self.win_wave = state.rules.borrow().win_wave;
        self.waves = state.rules.borrow().waves;
        self.attack = state.rules.borrow().attack_mode;
        self.has_core = core.is_some();
        self.best_core_type = if core.is_none() {
            world.block_ref(Blocks::AIR)
        } else {
            // Seq.max(Floatf) selects the last entry when values compare equal.
            let mut best = world.resolve_building_ref(units, &cores[0], None).block.clone();
            for reference in &cores[1..] {
                let candidate = &world.resolve_building_ref(units, reference, None).block;
                if world.resolve_block(candidate).size >= world.resolve_block(&best).size {
                    best = candidate.clone();
                }
            }
            best
        };
        self.storage_capacity = cores.first().map_or(0, |reference| {
            core_storage_capacity(world, units, reference)
        });
        self.has_spawns = spawn_count > 0;
        self.last_preset_name = preset_name.map(str::to_owned);
        self.last_width = world.width();
        self.last_height = world.height();
        self.light_coverage = 0.0;
        if let Some(team) = state.teams.get(state.rules.borrow().default_team) {
            for &id in team.buildings().iter() {
                let building = &world.buildings[&id];
                let block = world.resolve_block(&building.block);
                if block.emit_light {
                    self.light_coverage += block.light_radius * building.efficiency;
                }
            }
            let mut unit_light = 0.0;
            for reference in &team.units {
                let unit = units.resolve_ref(world, reference, None);
                unit_light += units.resolve_unit_type(unit.type_ref()).light_radius / 2.0;
            }
            self.light_coverage += unit_light;
        }
        // Only the temporary traversal retains handles: values and keys are
        // the same native objects. Release the table before accessing a raw
        // production map that may be the same allocation as production.
        let production_entries: Vec<_> = self.production.borrow().iter()
            .map(|(item, stat)| (item.clone(), stat.clone())).collect();
        for (item, stat) in production_entries {
            let raw = stat_for(&self.raw_production, &item).borrow().mean;
            let capped = java_min(stat.borrow().mean, raw);
            stat.borrow_mut().mean = capped;
        }
        if !launch_pad_efficiencies
            .into_iter()
            .any(|efficiency| efficiency > 0.0)
        {
            self.export.clear();
        }
    }
    pub fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, item_defs: &crate::type_::ItemStore) -> Result<serde_json::Value, String> {
        use serde_json::{Map, Value};
        let mut object = Map::new();
        macro_rules! fields { ($($field:ident => $name:literal),* $(,)?) => { $(object.insert($name.into(), serde_json::to_value(&self.$field).map_err(|e| e.to_string())?);)* }; }
        fields!(storage_capacity => "storageCapacity", has_core => "hasCore", last_preset_name => "lastPresetName",
            last_width => "lastWidth", last_height => "lastHeight", was_captured => "wasCaptured", waves => "waves",
            attack => "attack", has_spawns => "hasSpawns", attempts => "attempts", wave => "wave", win_wave => "winWave",
            wave_spacing => "waveSpacing", spawn_position => "spawnPosition", minutes_captured => "minutesCaptured",
            light_coverage => "lightCoverage", name => "name", icon => "icon", wave_version => "waveVersion", shown => "shown");
        for (field, stats) in [
            ("production", &self.production),
            ("rawProduction", &self.raw_production),
            ("export", &self.export),
            ("imports", &self.imports),
        ] {
            let mut values = Map::new();
            for (item, stat) in stats.borrow().iter() {
                values.insert(
                    item.declared_name().into(),
                    serde_json::json!({"mean":stat.borrow().mean}),
                );
            }
            object.insert(field.into(), Value::Object(values));
        }
        object.insert("items".into(), self.items.borrow().to_json(item_defs));
        object.insert(
            "bestCoreType".into(),
            blocks.resolve(&self.best_core_type).name.clone().into(),
        );
        for (field, sector) in [("origin", self.origin), ("destination", self.destination)] {
            object.insert(
                field.into(),
                match sector {
                    Some(sector) => format!(
                        "{}-{}",
                        content_name(registry, ContentType::Planet, sector.planet)?,
                        sector.id
                    )
                    .into(),
                    None => Value::Null,
                },
            );
        }
        object.insert(
            "resources".into(),
            Value::Array(
                self.resources
                    .iter()
                    .map(|content| content_value_name(registry, blocks, content).map(Value::from))
                    .collect::<Result<_, _>>()?,
            ),
        );
        object.insert(
            "contentIcon".into(),
            match &self.content_icon {
                Some(content) => content_value_name(registry, blocks, content)?.into(),
                None => Value::Null,
            },
        );
        let mut timers = Map::new();
        for (item, &time) in &self.import_cooldown_timers {
            timers.insert(
                item.declared_name().into(),
                time.into(),
            );
        }
        object.insert("importCooldownTimers".into(), Value::Object(timers));
        Ok(Value::Object(object))
    }
    pub fn from_json(
        value: &serde_json::Value,
        registry: &ContentRegistry,
        item_defs: &crate::type_::ItemStore,
    ) -> Result<Self, String> {
        let object = value.as_object().ok_or("SectorInfo must be an object")?;
        let mut info = Self::new(registry.count(ContentType::Item), registry.block_reference(Blocks::CORE_SHARD));
        macro_rules! fields { ($($field:ident => $name:literal),* $(,)?) => { $(if let Some(value) = object.get($name) { info.$field = serde_json::from_value(value.clone()).map_err(|e| format!("SectorInfo.{}: {e}",$name))?; })* }; }
        fields!(storage_capacity => "storageCapacity", has_core => "hasCore", last_preset_name => "lastPresetName",
            last_width => "lastWidth", last_height => "lastHeight", was_captured => "wasCaptured", waves => "waves",
            attack => "attack", has_spawns => "hasSpawns", attempts => "attempts", wave => "wave", win_wave => "winWave",
            wave_spacing => "waveSpacing", spawn_position => "spawnPosition", minutes_captured => "minutesCaptured",
            light_coverage => "lightCoverage", name => "name", icon => "icon", wave_version => "waveVersion", shown => "shown");
        for (field, stats) in [
            ("production", &mut info.production),
            ("rawProduction", &mut info.raw_production),
            ("export", &mut info.export),
            ("imports", &mut info.imports),
        ] {
            if let Some(value) = object.get(field) {
                for (name, value) in value
                    .as_object()
                    .ok_or_else(|| format!("SectorInfo.{field} must be an object"))?
                {
                    let item = registry.item_reference(registry
                        .id(ContentType::Item, name)
                        .unwrap_or(crate::content::Items::COPPER));
                    let entry = value.as_object().ok_or("ExportStat must be an object")?;
                    let mean = match entry.get("mean") {
                        Some(value) => {
                            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?
                        }
                        None => 0.0,
                    };
                    stats.insert(
                        item,
                        ExportStatRef::new(ExportStat {
                            mean,
                            ..ExportStat::default()
                        }),
                    );
                }
            }
        }
        if let Some(value) = object.get("items") {
            info.items.borrow_mut().read_json(value, item_defs)?;
        }
        if let Some(value) = object.get("bestCoreType") {
            let name = value
                .as_str()
                .ok_or("SectorInfo.bestCoreType must be a block name")?;
            let block = registry
                .id(ContentType::Block, name)
                .or_else(|| {
                    registry.id(
                        ContentType::Block,
                        crate::io::save_file_reader::map_fallback(name),
                    )
                })
                .unwrap_or(Blocks::AIR);
            info.best_core_type = registry.block_reference(block);
        }
        for (field, destination) in [
            ("origin", &mut info.origin),
            ("destination", &mut info.destination),
        ] {
            if let Some(value) = object.get(field) {
                *destination = if value.is_null() {
                    None
                } else {
                    let name = value.as_str().ok_or("Sector reference must be a string")?;
                    let (planet, index) = name
                        .rsplit_once('-')
                        .ok_or("Sector reference has no index")?;
                    Some(SectorId {
                        planet: registry
                            .id(ContentType::Planet, planet)
                            .ok_or_else(|| format!("Unknown planet {planet}"))?,
                        id: index.parse::<i32>().map_err(|e| e.to_string())?,
                    })
                };
            }
        }
        if let Some(value) = object.get("resources") {
            // Sector.loadInfo removes unresolved references after deserialization.
            info.resources = value
                .as_array()
                .ok_or("SectorInfo.resources must be an array")?
                .iter()
                .filter_map(|value| value.as_str().and_then(|name| read_unlockable_content(registry, name)))
                .collect();
        }
        if let Some(value) = object.get("contentIcon") {
            info.content_icon = value.as_str().and_then(|name| read_unlockable_content(registry, name));
        }
        if let Some(value) = object.get("importCooldownTimers") {
            for (name, value) in value
                .as_object()
                .ok_or("SectorInfo.importCooldownTimers must be an object")?
            {
                info.import_cooldown_timers.insert(
                    registry
                        .id(ContentType::Item, name)
                        .map(|id| registry.item_reference(id))
                        .unwrap_or_else(|| registry.item_builtin_reference(crate::content::Items::COPPER)),
                    serde_json::from_value(value.clone()).map_err(|e| e.to_string())?,
                );
            }
        }
        Ok(info)
    }
}

/// ObjectMap.get(item, ExportStat::new) retains one mutable ExportStat body.
fn stat_for(map: &SectorStatMap, item: &ItemRef) -> ExportStatRef {
    if let Some(stat) = map.borrow().get(item).cloned() {
        return stat;
    }
    map.borrow_mut().entry(item.clone()).or_insert_with(ExportStatRef::default).clone()
}

// JsonIO's UnlockableContent serializer accepts only the original subclass kinds.
fn read_unlockable_content(registry: &ContentRegistry, name: &str) -> Option<ContentValue> {
    registry.by_name_value(name).filter(|content| matches!(
        content.key().content_type,
        ContentType::Item | ContentType::Block | ContentType::Liquid | ContentType::Status
            | ContentType::Unit | ContentType::Weather | ContentType::Sector
            | ContentType::Planet | ContentType::Team
    ))
}

fn content_value_name<'a>(
    registry: &'a ContentRegistry,
    blocks: &'a BlockStore,
    content: &'a ContentValue,
) -> Result<&'a str, String> {
    match content {
        ContentValue::Item(reference) | ContentValue::Liquid(reference)
            | ContentValue::Status(reference) => Ok(reference.declared_name()),
        ContentValue::Block(reference) => Ok(&blocks.resolve(reference).name),
        ContentValue::Unit(reference) => Ok(reference.declared_name()),
        ContentValue::Weather(reference) => Ok(reference.declared_name()),
        ContentValue::TeamEntry(reference) => Ok(reference.declared_name()),
        ContentValue::Other(key) => content_name(registry, key.content_type, key.id),
    }
}

fn content_name(
    registry: &ContentRegistry,
    kind: ContentType,
    id: ContentId,
) -> Result<&str, String> {
    registry
        .name(kind, id)
        .ok_or_else(|| format!("Unknown {kind} content ID {id}"))
}

pub(crate) fn core_storage_capacity(
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    reference: &crate::world::BuildingRef,
) -> i32 {
    crate::world::blocks::storage::core_lifecycle::core_state_in_world(world, units, reference)
        .storage_capacity
}
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.min(b)
    }
}
fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.max(b)
    }
}
