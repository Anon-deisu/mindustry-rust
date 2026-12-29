// Source: core/src/mindustry/game/SectorInfo.java
use crate::{
    ContentId, TilePosition,
    arc::{
        math::{Mathf, windowed_mean::WindowedMean},
        util::interval::Interval,
    },
    content::{Blocks, ContentRegistry},
    ctype::{ContentRef, ContentType, ContentValue},
    type_::{ItemSeq, ItemStack, SectorId},
    world::BlockStore,
};
use std::collections::HashMap;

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
    pub production: HashMap<ContentId, ExportStat>,
    pub raw_production: HashMap<ContentId, ExportStat>,
    pub export: HashMap<ContentId, ExportStat>,
    pub imports: HashMap<ContentId, ExportStat>,
    pub items: ItemSeq,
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
    pub import_cooldown_timers: HashMap<ContentId, f32>,
    pub import_rate_cache: Option<Vec<f32>>,
    pub last_imported: ItemSeq,
    time: Interval,
    core_deltas: Option<Vec<i32>>,
    production_deltas: Option<Vec<i32>>,
}
impl SectorInfo {
    pub const VALUE_WINDOW: usize = 60;
    pub const REFRESH_PERIOD: f32 = 60.0;
    pub fn new(item_count: usize, best_core_type: ContentRef) -> Self {
        Self {
            production: HashMap::new(),
            raw_production: HashMap::new(),
            export: HashMap::new(),
            imports: HashMap::new(),
            items: ItemSeq::new(item_count),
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
            last_imported: ItemSeq::new(item_count),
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
    pub fn handle_item_export(&mut self, item: ContentId, amount: i32) {
        self.export.entry(item).or_default().counter += amount as f32;
    }
    pub fn handle_stack_export(&mut self, stack: ItemStack) {
        self.handle_item_export(stack.item, stack.amount);
    }
    pub fn handle_item_import(&mut self, item: ContentId, amount: i32) {
        self.imports.entry(item).or_default().counter += amount as f32;
    }
    pub fn get_export(&mut self, item: ContentId) -> f32 {
        self.export.entry(item).or_default().mean
    }
    pub fn has_export(&self, item: ContentId) -> bool {
        self.export.get(&item).is_some_and(|stat| stat.mean > 0.0)
    }
    pub fn export_rates(&self) -> HashMap<ContentId, f32> {
        self.export
            .iter()
            .map(|(&item, stat)| (item, stat.mean))
            .collect()
    }
    pub fn any_exports(&self) -> bool {
        if self.export.is_empty() {
            return false;
        }
        self.export
            .values()
            .fold(0.0, |total, stat| total + stat.mean)
            >= 0.01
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
            for (&item, stat) in &source.export {
                rates[item as usize] += stat.mean;
            }
        }
    }
    pub fn import_stats<'a>(
        sources: impl IntoIterator<Item = &'a SectorInfo>,
    ) -> HashMap<ContentId, ExportStat> {
        let mut imports: HashMap<ContentId, ExportStat> = HashMap::new();
        for source in sources {
            for (&item, stat) in &source.export {
                imports.entry(item).or_default().mean += stat.mean;
            }
        }
        imports
    }
    pub fn get_import_rate(&self, item: ContentId) -> f32 {
        self.import_rate_cache.as_ref().unwrap()[item as usize]
    }
    pub fn import_sources<'a>(
        destination: SectorId,
        planet: &'a crate::type_::Planet,
        state: &super::GameState,
    ) -> Vec<&'a crate::type_::Sector> {
        planet
            .sectors
            .iter()
            .filter(|sector| {
                sector.has_base(state)
                    && sector.key != destination
                    && sector.info.destination == Some(destination)
                    && sector.info.any_exports()
            })
            .collect()
    }
    pub fn refresh_sector_import_rates(
        destination: SectorId,
        planets: &mut [crate::type_::Planet],
        state: &super::GameState,
        item_count: usize,
    ) {
        let rates = Self::calculate_import_rates(
            destination,
            &planets[destination.planet as usize],
            state,
            item_count,
        );
        planets[destination.planet as usize].sectors[destination.id as usize]
            .info
            .import_rate_cache = Some(rates);
    }
    pub fn get_sector_import_rates<'a>(
        destination: SectorId,
        planets: &'a mut [crate::type_::Planet],
        state: &super::GameState,
        item_count: usize,
    ) -> &'a [f32] {
        if planets[destination.planet as usize].sectors[destination.id as usize]
            .info
            .import_rate_cache
            .is_none()
        {
            Self::refresh_sector_import_rates(destination, planets, state, item_count);
        }
        planets[destination.planet as usize].sectors[destination.id as usize]
            .info
            .import_rate_cache
            .as_ref()
            .unwrap()
    }
    pub fn get_sector_import_rate(
        destination: SectorId,
        planets: &mut [crate::type_::Planet],
        state: &super::GameState,
        item_count: usize,
        item: ContentId,
    ) -> f32 {
        Self::get_sector_import_rates(destination, planets, state, item_count)[item as usize]
    }
    pub fn update_sector_stats(
        destination: SectorId,
        planets: &mut [crate::type_::Planet],
        state: &super::GameState,
        time: f32,
        network_client: bool,
        item_count: usize,
    ) {
        let (before, current_and_after) = planets[destination.planet as usize]
            .sectors
            .split_at_mut(destination.id as usize);
        let (current, after) = current_and_after.split_first_mut().unwrap();
        let info = &mut current.info;
        // The original getImportRate initializes the cache only when a timed
        // refresh actually encounters an import. Keep the same allocation;
        // moving its owner here permits borrowing the other sectors directly.
        let mut rates = info.import_rate_cache.take();
        info.update(time, network_client, item_count, |item| {
            rates.get_or_insert_with(|| {
                let mut rates = vec![0.0; item_count];
                for source in before.iter().chain(after.iter()) {
                    if source.has_base(state)
                        && source.info.destination == Some(destination)
                        && source.info.any_exports()
                    {
                        for (&item, stat) in &source.info.export {
                            rates[item as usize] += stat.mean;
                        }
                    }
                }
                rates
            })[item as usize]
        });
        info.import_rate_cache = rates;
    }
    fn calculate_import_rates(
        destination: SectorId,
        planet: &crate::type_::Planet,
        state: &super::GameState,
        item_count: usize,
    ) -> Vec<f32> {
        let mut rates = vec![0.0; item_count];
        for sector in Self::import_sources(destination, planet, state) {
            for (&item, stat) in &sector.info.export {
                rates[item as usize] += stat.mean;
            }
        }
        rates
    }
    /// `time` is Arc Time.time, not a delta; network clients do not update statistics.
    pub fn update(
        &mut self,
        time: f32,
        network_client: bool,
        item_count: usize,
        mut import_rate: impl FnMut(ContentId) -> f32,
    ) {
        if network_client || !self.time.get(0, Self::REFRESH_PERIOD, time) {
            return;
        }
        Self::update_stats(&mut self.export);
        Self::update_stats(&mut self.imports);
        let core_deltas = self.core_deltas.get_or_insert_with(|| vec![0; item_count]);
        let production_deltas = self
            .production_deltas
            .get_or_insert_with(|| vec![0; item_count]);
        for index in 0..item_count {
            let item = index as ContentId;
            Self::update_delta(item, &mut self.production, core_deltas);
            Self::update_delta(item, &mut self.raw_production, production_deltas);
            let raw = self.raw_production[&item].mean;
            let production = self.production.get_mut(&item).unwrap();
            production.mean = Mathf::min(production.mean, raw);
            if let Some(export) = self.export.get_mut(&item) {
                export.mean = Mathf::min(export.mean, raw + Mathf::max(-production.mean, 0.0));
            }
            if let Some(import) = self.imports.get_mut(&item) {
                import.mean = Mathf::min(import.mean, import_rate(item));
            }
        }
        core_deltas.fill(0);
        production_deltas.fill(0);
    }
    fn update_stats(map: &mut HashMap<ContentId, ExportStat>) {
        for stat in map.values_mut() {
            if !stat.loaded {
                stat.means.fill(stat.mean);
                stat.loaded = true;
            }
            stat.means.add(Mathf::max(stat.counter, 0.0));
            stat.counter = 0.0;
            stat.mean = stat.means.raw_mean();
        }
    }
    fn update_delta(item: ContentId, map: &mut HashMap<ContentId, ExportStat>, deltas: &[i32]) {
        let stat = map.entry(item).or_default();
        if !stat.loaded {
            stat.means.fill(stat.mean);
            stat.loaded = true;
        }
        stat.means.add(deltas[item as usize] as f32);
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
        if !state.teams.cores(state.rules.wave_team).is_empty() {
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
        state.rules.waves = self.waves;
        state.rules.wave_spacing = self.wave_spacing;
        state.rules.win_wave = self.win_wave;
        state.rules.attack_mode = self.attack;
        if let Some(reference) = state.teams.cores(state.rules.default_team).first() {
            let capacity = core_storage_capacity(world, units, reference);
            let storage = world
                .resolve_building_ref_mut(units, reference, None)
                .items
                .as_mut()
                .unwrap();
            storage.clear();
            self.items.each(|item, amount| storage.add(item, amount));
            let mut stored = Vec::new();
            storage.each(|item, amount| stored.push((item, amount)));
            for (item, amount) in stored {
                storage.set(item, amount.clamp(0, capacity));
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
        self.items.clear();
        let cores = state.teams.cores(state.rules.default_team);
        let core = cores
            .first()
            .map(|reference| world.resolve_building_ref(units, reference, None));
        if let Some(core) = core {
            let storage = core.items.as_ref().unwrap();
            for index in 0..storage.length() {
                self.items
                    .set(index as ContentId, storage.get(index as ContentId));
            }
            if self.spawn_position == 0 {
                self.spawn_position = core.pos();
            }
        }
        self.wave_spacing = state.rules.wave_spacing;
        self.wave = state.wave;
        self.win_wave = state.rules.win_wave;
        self.waves = state.rules.waves;
        self.attack = state.rules.attack_mode;
        self.has_core = core.is_some();
        self.best_core_type = if core.is_none() {
            world.block_ref(Blocks::AIR)
        } else {
            // Seq.max(Floatf) selects the last entry when values compare equal.
            let mut best = world
                .resolve_building_ref(units, &cores[0], None)
                .block
                .clone();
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
        if let Some(team) = state.teams.get(state.rules.default_team) {
            for reference in team.buildings().iter() {
                let building = world.resolve_building_ref(units, reference, None);
                let block = world.resolve_block(&building.block);
                if block.emit_light {
                    self.light_coverage += block.light_radius * building.efficiency;
                }
            }
            let mut unit_light = 0.0;
            for reference in &team.units {
                let unit = units.resolve_ref(world, reference, None);
                unit_light += units.unit_type(unit.type_id).light_radius / 2.0;
            }
            self.light_coverage += unit_light;
        }
        for (&item, stat) in &mut self.production {
            stat.mean = Mathf::min(stat.mean, self.raw_production.entry(item).or_default().mean);
        }
        if !launch_pad_efficiencies
            .into_iter()
            .any(|efficiency| efficiency > 0.0)
        {
            self.export.clear();
        }
    }
    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<serde_json::Value, String> {
        use serde_json::{Map, Value};
        let mut object = Map::new();
        // Arc Json.writeFields omits values equal to the no-argument prototype.
        // In particular JsonIO's Sector reader expects a planet-index string,
        // so writing a null destination would invalidate the whole sector.
        let prototype = Self::new(
            registry.count(ContentType::Item),
            registry.block_reference(Blocks::CORE_SHARD),
        );
        macro_rules! fields {
            ($($field:ident => $name:literal),* $(,)?) => {
                $(if self.$field != prototype.$field {
                    object.insert(
                        $name.into(),
                        serde_json::to_value(&self.$field).map_err(|e| e.to_string())?,
                    );
                })*
            };
        }
        fields!(storage_capacity => "storageCapacity", has_core => "hasCore", last_preset_name => "lastPresetName",
            last_width => "lastWidth", last_height => "lastHeight", was_captured => "wasCaptured", waves => "waves",
            attack => "attack", has_spawns => "hasSpawns", attempts => "attempts", wave => "wave", win_wave => "winWave",
            wave_spacing => "waveSpacing", spawn_position => "spawnPosition", name => "name", icon => "icon",
            wave_version => "waveVersion", shown => "shown");
        // Java Float.equals distinguishes signed zero.
        for (field, value) in [
            ("minutesCaptured", self.minutes_captured),
            ("lightCoverage", self.light_coverage),
        ] {
            if value.to_bits() != 0 {
                object.insert(field.into(), value.into());
            }
        }
        for (field, stats) in [
            ("production", &self.production),
            ("rawProduction", &self.raw_production),
            ("export", &self.export),
            ("imports", &self.imports),
        ] {
            if stats.is_empty() {
                continue;
            }
            let mut values = Map::new();
            for (&item, stat) in stats {
                let mut entry = Map::new();
                if stat.mean.to_bits() != 0 {
                    entry.insert("mean".into(), stat.mean.into());
                }
                values.insert(
                    content_name(registry, ContentType::Item, item)?.into(),
                    Value::Object(entry),
                );
            }
            object.insert(field.into(), Value::Object(values));
        }
        // ItemSeq uses object identity even when both inventories are empty.
        object.insert("items".into(), self.items.to_json(registry));
        if self.best_core_type != prototype.best_core_type {
            object.insert(
                "bestCoreType".into(),
                blocks.resolve(&self.best_core_type).name.clone().into(),
            );
        }
        for (field, sector) in [("origin", self.origin), ("destination", self.destination)] {
            if let Some(sector) = sector {
                object.insert(
                    field.into(),
                    format!(
                        "{}-{}",
                        content_name(registry, ContentType::Planet, sector.planet)?,
                        sector.id
                    )
                    .into(),
                );
            }
        }
        if !self.resources.is_empty() {
            object.insert(
                "resources".into(),
                Value::Array(
                    self.resources
                        .iter()
                        .map(|content| content_value_name(registry, blocks, content).map(Value::from))
                        .collect::<Result<_, _>>()?,
                ),
            );
        }
        if let Some(content) = &self.content_icon {
            object.insert(
                "contentIcon".into(),
                content_value_name(registry, blocks, content)?.into(),
            );
        }
        if !self.import_cooldown_timers.is_empty() {
            let mut timers = Map::new();
            for (&item, &time) in &self.import_cooldown_timers {
                timers.insert(
                    content_name(registry, ContentType::Item, item)?.into(),
                    time.into(),
                );
            }
            object.insert("importCooldownTimers".into(), Value::Object(timers));
        }
        Ok(Value::Object(object))
    }
    pub fn from_json(
        value: &serde_json::Value,
        registry: &ContentRegistry,
    ) -> Result<Self, String> {
        let object = value.as_object().ok_or("SectorInfo must be an object")?;
        let mut info = Self::new(
            registry.count(ContentType::Item),
            registry.block_reference(Blocks::CORE_SHARD),
        );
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
                    let item = registry
                        .id(ContentType::Item, name)
                        .unwrap_or(crate::content::Items::COPPER);
                    let entry = value.as_object().ok_or("ExportStat must be an object")?;
                    let mean = match entry.get("mean") {
                        Some(value) => {
                            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?
                        }
                        None => 0.0,
                    };
                    stats.insert(
                        item,
                        ExportStat {
                            mean,
                            ..ExportStat::default()
                        },
                    );
                }
            }
        }
        if let Some(value) = object.get("items") {
            info.items.read_json(value, registry)?;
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
                .filter_map(|value| {
                    value
                        .as_str()
                        .and_then(|name| read_unlockable_content(registry, name))
                })
                .collect();
        }
        if let Some(value) = object.get("contentIcon") {
            info.content_icon = value
                .as_str()
                .and_then(|name| read_unlockable_content(registry, name));
        }
        if let Some(value) = object.get("importCooldownTimers") {
            for (name, value) in value
                .as_object()
                .ok_or("SectorInfo.importCooldownTimers must be an object")?
            {
                info.import_cooldown_timers.insert(
                    registry
                        .id(ContentType::Item, name)
                        .unwrap_or(crate::content::Items::COPPER),
                    serde_json::from_value(value.clone()).map_err(|e| e.to_string())?,
                );
            }
        }
        Ok(info)
    }
}

// JsonIO's UnlockableContent serializer accepts only the original subclass kinds.
fn read_unlockable_content(registry: &ContentRegistry, name: &str) -> Option<ContentValue> {
    registry.by_name_value(name).filter(|content| {
        matches!(
            content.key().content_type,
            ContentType::Item
                | ContentType::Block
                | ContentType::Liquid
                | ContentType::Status
                | ContentType::Unit
                | ContentType::Weather
                | ContentType::Sector
                | ContentType::Planet
                | ContentType::Team
        )
    })
}

fn content_value_name<'a>(
    registry: &'a ContentRegistry,
    blocks: &'a BlockStore,
    content: &ContentValue,
) -> Result<&'a str, String> {
    match content {
        ContentValue::Block(reference) => Ok(&blocks.resolve(reference).name),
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
