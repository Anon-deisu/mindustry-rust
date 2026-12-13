// Source: core/src/mindustry/type/Sector.java (tmpSeq1/near)
// Source: core/src/mindustry/type/Planet.java and arc-core/src/arc/math/geom/Vec3.java
// Source: core/src/mindustry/game/SectorInfo.java
// Source: arc-core/src/arc/struct/Seq.java (SeqIterable/SeqIterator)
//! Retained Sector children contain native objects, never copied Sector bodies.
use super::{
    console_event_objects::EventFieldObject,
    console_host::{CanonicalRuntime, HostObject, boolean, error, number, object, string},
    script_host::{HostError, HostValue},
};
use crate::{
    ContentId,
    arc::math::Vec3,
    ctype::{ContentType, ContentValue},
    game::{SectorInfo, SectorInfoRef},
    type_::{Planet, SectorRef},
};
use std::{cell::RefCell, rc::Rc};

#[path = "console_sector_stats.rs"]
mod stats;
pub use stats::SectorStatsObject;

#[derive(Clone, Debug)]
pub struct SectorSequence(Rc<RefCell<SectorSequenceBody>>);

#[derive(Debug)]
struct SectorSequenceBody {
    items: Vec<Option<SectorRef>>,
    size: i32,
    ordered: bool,
    iterators: [Rc<RefCell<IteratorState>>; 2],
}

#[derive(Debug)]
struct IteratorState {
    index: i32,
    done: bool,
}

#[derive(Clone, Debug)]
pub struct SectorIterator {
    sequence: SectorSequence,
    state: Rc<RefCell<IteratorState>>,
}

#[derive(Clone, Copy, Debug)]
pub enum PlanetList {
    Children,
    LaunchCandidates,
}

impl PlanetList {
    fn ids(self, planet: &Planet) -> &[ContentId] {
        match self {
            Self::Children => &planet.children,
            Self::LaunchCandidates => &planet.launch_candidates,
        }
    }
}

#[derive(Clone, Debug)]
pub enum SectorChildObject {
    InfoClass,
    ExportStatClass,
    Stats(SectorStatsObject),
    /// Resolve the owner's live fields on each access, including retained JS views.
    PlanetSectors(crate::ctype::ContentKey),
    Planets(crate::ctype::ContentKey, PlanetList),
    PlanetPosition(crate::ctype::ContentKey),
    Tile(SectorRef),
    Sequence(SectorSequence),
    Iterator(SectorIterator),
    Info(SectorInfoRef),
    /// Read the retained info's native list, not the planet's current sector slot.
    Resources(SectorInfoRef),
}

thread_local! {
    // Sector.java's one static tmpSeq1 is shared by every near() receiver on
    // the simulation thread. A retained script Seq observes the next refill.
    static NEAR_SECTORS: SectorSequence = SectorSequence::new();
}

pub(super) const SECTOR_NEAR_METHODS: &[&str] = &["near", "__nearSize", "__nearGet"];

fn sector_value(value: Option<SectorRef>) -> HostValue {
    match value {
        Some(value) => object(HostObject::EventField(EventFieldObject::Sector(value))),
        None => HostValue::Null,
    }
}

fn sector_arg(value: &HostValue) -> Result<Option<SectorRef>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::EventField(EventFieldObject::Sector(value))) => {
            Ok(Some(value.clone()))
        }
        _ => Err(error("Expected Sector")),
    }
}

fn item_id(runtime: &CanonicalRuntime<'_>, value: &HostValue) -> Result<crate::ContentId, HostError> {
    match value {
        HostValue::Object(HostObject::Content(ContentValue::Item(value))) => {
            Ok(runtime.logic.world.items.resolve(value).id())
        }
        _ => Err(error("Expected Item")),
    }
}

fn item_reference(value: &HostValue) -> Result<crate::type_::ItemRef, HostError> {
    match value {
        HostValue::Object(HostObject::Content(ContentValue::Item(value))) => Ok(value.clone()),
        _ => Err(error("Expected Item")),
    }
}

fn planet_arg<'a>(runtime: &'a CanonicalRuntime<'_>, value: &HostValue) -> Result<&'a Planet, HostError> {
    match value {
        HostValue::Object(HostObject::Content(ContentValue::Other(key)))
            if key.content_type == ContentType::Planet => Ok(&runtime.services.planets[key.id as usize]),
        _ => Err(error("Expected Planet")),
    }
}

// eachImport compares the destination's info object, not its sector id. Keep
// the source sector borrows alive while the model reads their export tables.
fn with_imports<R>(
    runtime: &CanonicalRuntime<'_>, receiver: &SectorInfoRef, planet: &Planet,
    read: impl FnOnce(&[std::cell::Ref<'_, SectorInfo>]) -> R,
) -> R {
    let sources = SectorInfo::import_sources(
        receiver, planet, runtime.services.planets, runtime.logic.state,
    );
    let infos: Vec<_> = sources.iter().map(|sector| sector.info.borrow()).collect();
    read(&infos)
}

fn stat_map(value: HostValue) -> Result<crate::game::SectorStatMap, HostError> {
    match value {
        HostValue::Object(HostObject::SectorChild(SectorChildObject::Stats(SectorStatsObject::Map(value)))) => Ok(value),
        _ => Err(error("Expected ObjectMap<Item, ExportStat>")),
    }
}

fn item_sequence(value: HostValue) -> Result<crate::type_::ItemSeqRef, HostError> {
    match value {
        HostValue::Object(HostObject::ItemSeq(value)) => Ok(value),
        _ => Err(error("Expected ItemSeq")),
    }
}

impl SectorSequence {
    fn new() -> Self {
        Self(Rc::new(RefCell::new(SectorSequenceBody {
            items: vec![None; 16],
            size: 0,
            ordered: true,
            iterators: std::array::from_fn(|_| Rc::new(RefCell::new(IteratorState {
                index: 0, done: true,
            }))),
        })))
    }

    fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }

    fn clear(&self) {
        let mut body = self.0.borrow_mut();
        let size = body.size as usize;
        body.items[..size].fill(None);
        body.size = 0;
    }

    fn add(&self, value: Option<SectorRef>) {
        let mut body = self.0.borrow_mut();
        let index = body.size as usize;
        if index == body.items.len() {
            let capacity = ((index as f32 * 1.75) as usize).max(8);
            body.items.resize(capacity, None);
        }
        body.items[index] = value;
        body.size += 1;
    }

    fn get(&self, index: i32) -> Result<Option<SectorRef>, HostError> {
        let body = self.0.borrow();
        if index < 0 || index >= body.size {
            return Err(error(format!("IndexOutOfBoundsException: {index}")));
        }
        Ok(body.items[index as usize].clone())
    }

    fn remove(&self, index: i32) -> Result<Option<SectorRef>, HostError> {
        let mut body = self.0.borrow_mut();
        if index < 0 || index >= body.size {
            return Err(error(format!("IndexOutOfBoundsException: {index}")));
        }
        let index = index as usize;
        let previous = body.items[index].take();
        body.size -= 1;
        let last = body.size as usize;
        if body.ordered {
            for i in index..last { body.items[i] = body.items[i + 1].take(); }
        } else {
            body.items[index] = body.items[last].take();
        }
        body.items[last] = None;
        Ok(previous)
    }

    fn iterator(&self) -> SectorIterator {
        let body = self.0.borrow();
        for state in &body.iterators {
            if state.borrow().done {
                *state.borrow_mut() = IteratorState { index: 0, done: false };
                return SectorIterator { sequence: self.clone(), state: state.clone() };
            }
        }
        // SeqIterable allocates after its two cached iterators are in use.
        SectorIterator {
            sequence: self.clone(),
            state: Rc::new(RefCell::new(IteratorState { index: 0, done: true })),
        }
    }
}

impl CanonicalRuntime<'_> {
    pub(super) fn planet_value(&self, id: ContentId) -> HostValue {
        let key = self.services.planets[id as usize].declaration_key();
        object(HostObject::Content(self.services.registry.value(key)))
    }

    pub(super) fn sector_link(&self, reference: &SectorRef, name: &str) -> HostValue {
        let sector = reference.borrow();
        match name {
            "planet" => self.planet_value(sector.key.planet),
            "preset" => sector.preset.map_or(HostValue::Null, |id| {
                let key = self.services.presets[id as usize].declaration_key();
                object(HostObject::Content(self.services.registry.value(key)))
            }),
            "shieldTarget" => self.sector_key_value(sector.shield_target),
            _ => unreachable!(),
        }
    }

    pub(super) fn sector_near_call(
        &mut self, reference: &SectorRef, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let sector = reference.borrow();
        let planet = self.services.planets.iter()
            .find(|planet| planet.declaration_key().id == sector.key.planet).unwrap();
        Ok(match (name, args) {
            ("near", []) => NEAR_SECTORS.with(|sequence| {
                sequence.clear();
                for &id in &sector.tile.tiles {
                    sequence.add(Some(planet.sector_ref(id as i32)));
                }
                object(HostObject::SectorChild(SectorChildObject::Sequence(sequence.clone())))
            }),
            ("__nearSize", []) => HostValue::Number(sector.tile.tiles.len() as f64),
            ("__nearGet", [index]) => {
                let index = number(index)? as i32;
                let id = sector.tile.tiles.get(index as usize)
                    .ok_or_else(|| error(format!("IndexOutOfBoundsException: {index}")))?;
                sector_value(Some(planet.sector_ref(*id as i32)))
            }
            _ => return Err(error(format!("No Sector.{name} overload for {} arguments", args.len()))),
        })
    }
}

impl SectorChildObject {
    pub(super) fn identity_key(&self) -> String {
        match self {
            Self::InfoClass => "sectorinfoclass".to_owned(),
            Self::ExportStatClass => "exportstatclass".to_owned(),
            Self::Stats(value) => value.identity_key(),
            Self::PlanetSectors(key) => format!("planetsectors:{}", key.id),
            Self::Planets(key, list) => format!("planetlist:{}:{list:?}", key.id),
            Self::PlanetPosition(key) => format!("planetposition:{}", key.id),
            Self::Tile(value) => format!("sectortile:{}", value.allocation_id()),
            Self::Sequence(value) => format!("sectorseq:{}", value.allocation_id()),
            Self::Iterator(value) => format!("sectorseqiterator:{}", Rc::as_ptr(&value.state) as usize),
            Self::Info(value) => format!("sectorinfo:{}", value.allocation_id()),
            Self::Resources(info) => format!("sectorresources:{}", info.allocation_id()),
        }
    }

    pub(super) fn class_name(&self) -> &'static str {
        match self {
            Self::InfoClass => "mindustry.game.SectorInfo",
            Self::ExportStatClass => "mindustry.game.SectorInfo$ExportStat",
            Self::Stats(value) => value.class_name(),
            Self::PlanetSectors(_) | Self::Planets(..) | Self::Sequence(_) | Self::Resources(_) => "arc.struct.Seq",
            Self::PlanetPosition(_) => "arc.math.geom.Vec3",
            Self::Tile(_) => "mindustry.graphics.g3d.PlanetGrid.Ptile",
            Self::Iterator(_) => "arc.struct.Seq.SeqIterable.SeqIterator",
            Self::Info(_) => "mindustry.game.SectorInfo",
        }
    }

    pub(super) fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::InfoClass => &["ExportStat"],
            Self::ExportStatClass => &[],
            Self::Stats(value) => value.fields(),
            Self::PlanetSectors(_) | Self::Planets(..) => &["size", "ordered"],
            Self::PlanetPosition(_) => &["x", "y", "z"],
            Self::Resources(_) => &["size"],
            Self::Tile(_) => &["id"],
            Self::Sequence(_) => &["size", "ordered"],
            Self::Iterator(_) => &[],
            Self::Info(_) => &[
                "production", "rawProduction", "export", "imports", "items", "lastImported",
                "bestCoreType", "storageCapacity", "hasCore", "lastPresetName", "lastWidth",
                "lastHeight", "wasCaptured", "origin", "destination", "resources",
                "waves", "attack", "hasSpawns", "attempts", "wave",
                "winWave", "waveSpacing", "spawnPosition", "minutesCaptured", "lightCoverage",
                "name", "icon", "contentIcon", "waveVersion", "shown",
            ],
        }
    }

    pub(super) fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::InfoClass => &[],
            Self::ExportStatClass => &["<init>"],
            Self::Stats(value) => value.methods(),
            Self::PlanetPosition(_) => &["len", "len2", "dst", "dst2", "dot", "within", "isZero", "equals"],
            Self::PlanetSectors(_) | Self::Planets(..) | Self::Resources(_) => &[
                "get", "first", "firstOpt", "peek", "isEmpty", "any", "contains", "indexOf", "equals",
            ],
            Self::Tile(_) => &["equals"],
            Self::Sequence(_) => &[
                "get", "set", "add", "remove", "clear", "contains", "indexOf", "isEmpty",
                "any", "first", "peek", "pop", "reverse", "copy", "iterator", "equals",
            ],
            Self::Iterator(_) => &["hasNext", "next", "remove"],
            Self::Info(_) => &[
                "sectorDataMatches", "getImportRate", "importStats",
                "getExport", "hasExport", "anyExports", "handleItemExport", "handleItemImport",
                "handleCoreItem", "handleProduction", "equals",
            ],
        }
    }

    pub(super) fn get(&self, runtime: &CanonicalRuntime<'_>, name: &str) -> Result<HostValue, HostError> {
        Ok(match self {
            Self::InfoClass => match name {
                "ExportStat" => object(HostObject::SectorChild(Self::ExportStatClass)),
                _ => return Err(error(format!("SectorInfo class has no field '{name}'"))),
            },
            Self::ExportStatClass => return Err(error(format!("ExportStat class has no field '{name}'"))),
            Self::Stats(value) => return value.get(name),
            Self::PlanetSectors(key) | Self::Planets(key, _) => {
                let planet = &runtime.services.planets[key.id as usize];
                match name {
                    "size" => HostValue::Number(match self {
                        Self::Planets(_, list) => list.ids(planet).len(),
                        _ => planet.sectors.len(),
                    } as f64),
                    "ordered" => HostValue::Bool(true),
                    _ => return Err(error(format!("Seq has no field '{name}'"))),
                }
            }
            Self::PlanetPosition(key) => {
                let position = runtime.services.planets[key.id as usize].position;
                HostValue::Number(match name {
                    "x" => position.x,
                    "y" => position.y,
                    "z" => position.z,
                    _ => return Err(error(format!("Vec3 has no field '{name}'"))),
                } as f64)
            }
            Self::Tile(value) => match name {
                "id" => HostValue::Number(value.borrow().tile.id as i32 as f64),
                _ => return Err(error(format!("Ptile has no field '{name}'"))),
            },
            Self::Sequence(value) => {
                let body = value.0.borrow();
                match name {
                    "size" => HostValue::Number(body.size as f64),
                    "ordered" => HostValue::Bool(body.ordered),
                    _ => return Err(error(format!("Seq has no field '{name}'"))),
                }
            }
            Self::Resources(info) => match name {
                "size" => HostValue::Number(info.borrow().resources.len() as f64),
                _ => return Err(error(format!("Seq has no field '{name}'"))),
            },
            Self::Info(info) if name == "resources" => {
                object(HostObject::SectorChild(Self::Resources(info.clone())))
            }
            Self::Info(value) => {
                let value = value.borrow();
                match name {
                    "production" => object(HostObject::SectorChild(Self::Stats(SectorStatsObject::Map(value.production.clone())))),
                    "rawProduction" => object(HostObject::SectorChild(Self::Stats(SectorStatsObject::Map(value.raw_production.clone())))),
                    "export" => object(HostObject::SectorChild(Self::Stats(SectorStatsObject::Map(value.export.clone())))),
                    "imports" => object(HostObject::SectorChild(Self::Stats(SectorStatsObject::Map(value.imports.clone())))),
                    "items" => object(HostObject::ItemSeq(value.items.clone())),
                    "lastImported" => object(HostObject::ItemSeq(value.last_imported.clone())),
                    "bestCoreType" => object(HostObject::Content(ContentValue::Block(value.best_core_type.clone()))),
                    "storageCapacity" => HostValue::Number(value.storage_capacity as f64),
                    "hasCore" => HostValue::Bool(value.has_core),
                    "lastPresetName" => value.last_preset_name.clone().map_or(HostValue::Null, HostValue::String),
                    "lastWidth" => HostValue::Number(value.last_width as f64),
                    "lastHeight" => HostValue::Number(value.last_height as f64),
                    "wasCaptured" => HostValue::Bool(value.was_captured),
                    "origin" => runtime.sector_key_value(value.origin),
                    "destination" => runtime.sector_key_value(value.destination),
                    "waves" => HostValue::Bool(value.waves),
                    "attack" => HostValue::Bool(value.attack),
                    "hasSpawns" => HostValue::Bool(value.has_spawns),
                    "attempts" => HostValue::Number(value.attempts as f64),
                    "wave" => HostValue::Number(value.wave as f64),
                    "winWave" => HostValue::Number(value.win_wave as f64),
                    "waveSpacing" => HostValue::Number(value.wave_spacing as f64),
                    "spawnPosition" => HostValue::Number(value.spawn_position as f64),
                    "minutesCaptured" => HostValue::Number(value.minutes_captured as f64),
                    "lightCoverage" => HostValue::Number(value.light_coverage as f64),
                    "name" => value.name.clone().map_or(HostValue::Null, HostValue::String),
                    "icon" => value.icon.clone().map_or(HostValue::Null, HostValue::String),
                    "contentIcon" => value.content_icon.clone().map_or(HostValue::Null, |v| object(HostObject::Content(v))),
                    "waveVersion" => HostValue::Number(value.wave_version as f64),
                    "shown" => HostValue::Bool(value.shown),
                    _ => return Err(error(format!("SectorInfo has no field '{name}'"))),
                }
            }
            Self::Iterator(_) => return Err(error(format!("Iterator has no field '{name}'"))),
        })
    }

    pub(super) fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        match self {
            Self::InfoClass | Self::ExportStatClass => return Err(error(format!("Class field '{name}' is not writable"))),
            Self::Stats(receiver) => return receiver.set(name, value),
            Self::PlanetSectors(_) | Self::Planets(..) | Self::PlanetPosition(_) =>
                return Err(error(format!("Planet child field '{name}' is read-only"))),
            Self::Resources(_) => return Err(error(format!("SectorInfo.resources.{name} is read-only"))),
            Self::Tile(reference) => match name {
                "id" => reference.borrow_mut().tile.id = number(&value)? as i32 as usize,
                _ => return Err(error(format!("Ptile has no field '{name}'"))),
            },
            Self::Sequence(sequence) => {
                let mut body = sequence.0.borrow_mut();
                match name {
                    "size" => body.size = number(&value)? as i32,
                    "ordered" => body.ordered = boolean(&value)?,
                    _ => return Err(error(format!("Seq has no field '{name}'"))),
                }
            }
            Self::Info(reference) => {
                let mut info = reference.borrow_mut();
                match name {
                    "production" => info.production = stat_map(value)?,
                    "rawProduction" => info.raw_production = stat_map(value)?,
                    "export" => info.export = stat_map(value)?,
                    "imports" => info.imports = stat_map(value)?,
                    "items" => info.items = item_sequence(value)?,
                    "lastImported" => info.last_imported = item_sequence(value)?,
                    "bestCoreType" => {
                        let HostValue::Object(HostObject::Content(ContentValue::Block(value))) = value else {
                            return Err(error("Expected Block"));
                        };
                        info.best_core_type = value;
                    }
                    "storageCapacity" => info.storage_capacity = number(&value)? as i32,
                    "hasCore" => info.has_core = boolean(&value)?,
                    "lastPresetName" => info.last_preset_name = optional_string(&value)?,
                    "lastWidth" => info.last_width = number(&value)? as i32,
                    "lastHeight" => info.last_height = number(&value)? as i32,
                    "wasCaptured" => info.was_captured = boolean(&value)?,
                    "waves" => info.waves = boolean(&value)?,
                    "attack" => info.attack = boolean(&value)?,
                    "hasSpawns" => info.has_spawns = boolean(&value)?,
                    "attempts" => info.attempts = number(&value)? as i32,
                    "wave" => info.wave = number(&value)? as i32,
                    "winWave" => info.win_wave = number(&value)? as i32,
                    "waveSpacing" => info.wave_spacing = number(&value)? as f32,
                    "spawnPosition" => info.spawn_position = number(&value)? as i32,
                    "minutesCaptured" => info.minutes_captured = number(&value)? as f32,
                    "lightCoverage" => info.light_coverage = number(&value)? as f32,
                    "name" => info.name = optional_string(&value)?,
                    "icon" => info.icon = optional_string(&value)?,
                    "contentIcon" => info.content_icon = match value {
                        HostValue::Null => None,
                        HostValue::Object(HostObject::Content(value)) => Some(value),
                        _ => return Err(error("Expected UnlockableContent")),
                    },
                    "waveVersion" => info.wave_version = number(&value)? as i32,
                    "shown" => info.shown = boolean(&value)?,
                    _ => return Err(error(format!("SectorInfo has no field '{name}'"))),
                }
            }
            Self::Iterator(_) => return Err(error(format!("Iterator has no field '{name}'"))),
        }
        Ok(())
    }

    pub(super) fn call(
        &self, runtime: &mut CanonicalRuntime<'_>, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match self {
            Self::InfoClass => Err(error(format!("No SectorInfo class method '{name}'"))),
            Self::ExportStatClass => match (name, args) {
                ("<init>", []) => Ok(object(HostObject::SectorChild(Self::Stats(SectorStatsObject::Stat(
                    crate::game::ExportStatRef::default(),
                ))))),
                _ => Err(error(format!("No ExportStat.{name} overload for {} arguments", args.len()))),
            },
            Self::Stats(value) => value.call(runtime, name, args),
            Self::PlanetSectors(key) => planet_sectors_call(runtime, *key, name, args),
            Self::Planets(key, list) => {
                let ids = list.ids(&runtime.services.planets[key.id as usize]);
                planet_list_call(runtime, ids, name, args)
            }
            Self::PlanetPosition(key) => {
                let position = runtime.services.planets[key.id as usize].position;
                planet_position_call(runtime, position, name, args)
            }
            Self::Resources(info) => resources_call(&info.borrow().resources, name, args),
            Self::Tile(value) => match (name, args) {
                ("equals", [other]) => Ok(HostValue::Bool(matches!(other, HostValue::Object(HostObject::SectorChild(Self::Tile(other))) if value == other))),
                _ => Err(error(format!("No Ptile.{name} overload for {} arguments", args.len()))),
            },
            Self::Sequence(value) => sequence_call(value, name, args),
            Self::Iterator(value) => iterator_call(value, name, args),
            Self::Info(value) => {
                Ok(match (name, args) {
                    ("sectorDataMatches", [sector]) => {
                        let sector = sector_arg(sector)?.ok_or_else(|| error("NullPointerException: sector"))?;
                        let preset = if let Some(id) = sector.borrow().preset {
                            let preset = &runtime.services.presets[id as usize];
                            let map = preset.generator.as_ref().and_then(|generator| generator.map.as_ref())
                                .ok_or_else(|| error("NullPointerException: SectorPreset.generator.map"))?;
                            Some((preset.name.as_str(), map.width, map.height))
                        } else {
                            None
                        };
                        HostValue::Bool(value.borrow().sector_data_matches(preset))
                    }
                    ("getImportRate", [planet, item]) => {
                        let planet = planet_arg(runtime, planet)?;
                        let item = item_id(runtime, item)?;
                        if value.borrow().import_rate_cache.is_none() {
                            with_imports(runtime, value, planet, |infos| {
                                value.borrow_mut().refresh_import_rates(
                                    runtime.logic.world.items.len(), infos.iter().map(|info| &**info),
                                );
                            });
                        }
                        HostValue::Number(value.borrow().get_import_rate(item) as f64)
                    }
                    ("importStats", [planet]) => {
                        let planet = planet_arg(runtime, planet)?;
                        let stats = with_imports(runtime, value, planet, |infos| {
                            SectorInfo::import_stats(infos.iter().map(|info| &**info))
                        });
                        object(HostObject::SectorChild(Self::Stats(SectorStatsObject::Map(stats))))
                    }
                    ("getExport", [item]) => HostValue::Number(value.borrow_mut().get_export(&item_reference(item)?) as f64),
                    ("hasExport", [item]) => HostValue::Bool(value.borrow().has_export(&item_reference(item)?)),
                    ("anyExports", []) => HostValue::Bool(value.borrow().any_exports()),
                    ("handleItemExport", [item, amount]) => {
                        value.borrow_mut().handle_item_export(&item_reference(item)?, number(amount)? as i32);
                        HostValue::Undefined
                    }
                    ("handleItemImport", [item, amount]) => {
                        value.borrow_mut().handle_item_import(&item_reference(item)?, number(amount)? as i32);
                        HostValue::Undefined
                    }
                    ("handleCoreItem", [item, amount]) => {
                        value.borrow_mut().handle_core_item(item_id(runtime, item)?, number(amount)? as i32, runtime.logic.world.items.len());
                        HostValue::Undefined
                    }
                    ("handleProduction", [item, amount]) => {
                        value.borrow_mut().handle_production(item_id(runtime, item)?, number(amount)? as i32, runtime.logic.world.items.len());
                        HostValue::Undefined
                    }
                    ("equals", [other]) => HostValue::Bool(matches!(other,
                        HostValue::Object(HostObject::SectorChild(Self::Info(other))) if value == other)),
                    _ => return Err(error(format!("No SectorInfo.{name} overload for {} arguments", args.len()))),
                })
            }
        }
    }

    pub(super) fn display_string(&self, runtime: &mut CanonicalRuntime<'_>) -> Result<String, HostError> {
        Ok(match self {
            Self::InfoClass => "mindustry.game.SectorInfo".to_owned(),
            Self::ExportStatClass => "mindustry.game.SectorInfo$ExportStat".to_owned(),
            Self::Stats(value) => value.display_string(runtime),
            Self::PlanetPosition(key) => {
                use crate::arc::util::floating_decimal::float_to_java_string as float;
                let p = runtime.services.planets[key.id as usize].position;
                format!("({},{},{})", float(p.x), float(p.y), float(p.z))
            }
            Self::Planets(key, list) => {
                let planets = &*runtime.services.planets;
                let names = list.ids(&planets[key.id as usize]).iter()
                    .map(|&id| planets[id as usize].name.as_str()).collect::<Vec<_>>();
                format!("[{}]", names.join(", "))
            }
            Self::PlanetSectors(key) => {
                let contents = runtime.services.planets[key.id as usize].sectors.iter().map(|value| {
                    EventFieldObject::Sector(value.clone()).display_string(runtime.services.planets, runtime.services.presets, runtime.services.bundle)
                }).collect::<Vec<_>>().join(", ");
                format!("[{contents}]")
            }
            Self::Tile(value) => value.borrow().tile.to_string(),
            Self::Sequence(value) => {
                let body = value.0.borrow();
                let contents = body.items[..body.size as usize].iter().map(|value| {
                    value.as_ref().map_or_else(|| "null".to_owned(), |value| {
                        EventFieldObject::Sector(value.clone()).display_string(
                            runtime.services.planets, runtime.services.presets, runtime.services.bundle,
                        )
                    })
                }).collect::<Vec<_>>().join(", ");
                format!("[{contents}]")
            }
            Self::Iterator(value) => format!("arc.struct.Seq$SeqIterable$SeqIterator@{:x}", Rc::as_ptr(&value.state) as usize),
            Self::Info(value) => format!("mindustry.game.SectorInfo@{:x}", value.allocation_id()),
            Self::Resources(info) => {
                let mut names = Vec::new();
                for resource in &info.borrow().resources {
                    let content = HostObject::Content(resource.clone());
                    let text = runtime.content_call(&content, "toString", &[])?;
                    names.push(string(&text)?.to_owned());
                }
                format!("[{}]", names.join(", "))
            }
        })
    }
}

// Arc Seq.each, find, predicate contains and JS iteration already dispatch via size/get.
fn resources_call(
    resources: &[ContentValue], name: &str, args: &[HostValue],
) -> Result<HostValue, HostError> {
    let content = |value: &ContentValue| object(HostObject::Content(value.clone()));
    Ok(match (name, args) {
        ("get", [index]) => {
            let index = number(index)? as i32;
            let value = resources.get(index as usize)
                .ok_or_else(|| error(format!("IndexOutOfBoundsException: {index}")))?;
            content(value)
        }
        ("firstOpt", []) => resources.first().map_or(HostValue::Null, content),
        ("first", []) | ("peek", []) => {
            let value = if name == "first" { resources.first() } else { resources.last() };
            content(value.ok_or_else(|| error("IllegalStateException: Array is empty."))?)
        }
        ("any", []) => HostValue::Bool(!resources.is_empty()),
        ("isEmpty", []) => HostValue::Bool(resources.is_empty()),
        ("contains" | "indexOf", [arg]) | ("contains" | "indexOf", [arg, HostValue::Bool(_)]) => {
            // UnlockableContent uses object identity for both Seq overloads.
            let index = match arg {
                HostValue::Object(HostObject::Content(value)) => resources.iter().position(|v| v == value),
                _ => None,
            };
            if name == "contains" {
                HostValue::Bool(index.is_some())
            } else {
                HostValue::Number(index.map_or(-1.0, |i| i as f64))
            }
        }
        ("equals", [other]) => HostValue::Bool(matches!(other,
            HostValue::Object(HostObject::SectorChild(SectorChildObject::Resources(other)))
                if resources == other.borrow().resources.as_slice())),
        _ => return Err(error(format!("No Seq.{name} overload for {} arguments", args.len()))),
    })
}

fn optional_string(value: &HostValue) -> Result<Option<String>, HostError> {
    match value { HostValue::Null => Ok(None), _ => Ok(Some(string(value)?.to_owned())) }
}

fn sequence_call(value: &SectorSequence, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    Ok(match (name, args) {
        ("get", [index]) => sector_value(value.get(number(index)? as i32)?),
        ("set", [index, sector]) => {
            let index = number(index)? as i32;
            value.get(index)?;
            value.0.borrow_mut().items[index as usize] = sector_arg(sector)?;
            HostValue::Undefined
        }
        ("add", [sector]) => {
            value.add(sector_arg(sector)?);
            object(HostObject::SectorChild(SectorChildObject::Sequence(value.clone())))
        }
        ("remove", [HostValue::Number(index)]) => sector_value(value.remove(*index as i32)?),
        ("remove", [sector]) | ("remove", [sector, HostValue::Bool(_)]) => {
            let sector = sector_arg(sector)?;
            let index = {
                let body = value.0.borrow();
                body.items[..body.size as usize].iter().position(|item| item == &sector)
            };
            if let Some(index) = index { value.remove(index as i32)?; }
            HostValue::Bool(index.is_some())
        }
        ("contains", [sector]) | ("contains", [sector, HostValue::Bool(_)]) => {
            let sector = sector_arg(sector)?;
            let body = value.0.borrow();
            HostValue::Bool(body.items[..body.size as usize].contains(&sector))
        }
        ("indexOf", [sector]) | ("indexOf", [sector, HostValue::Bool(_)]) => {
            let sector = sector_arg(sector)?;
            let body = value.0.borrow();
            HostValue::Number(body.items[..body.size as usize].iter()
                .position(|item| item == &sector).map_or(-1, |i| i as i32) as f64)
        }
        ("clear", []) => {
            value.clear();
            object(HostObject::SectorChild(SectorChildObject::Sequence(value.clone())))
        }
        ("isEmpty", []) => HostValue::Bool(value.0.borrow().size == 0),
        ("any", []) => HostValue::Bool(value.0.borrow().size > 0),
        ("first", []) => {
            if value.0.borrow().size == 0 { return Err(error("IllegalStateException: Array is empty.")); }
            sector_value(value.get(0)?)
        }
        ("peek", []) => {
            let size = value.0.borrow().size;
            if size == 0 { return Err(error("IllegalStateException: Array is empty.")); }
            sector_value(value.get(size - 1)?)
        }
        ("pop", []) => {
            let size = value.0.borrow().size;
            if size == 0 { return Err(error("IllegalStateException: Array is empty.")); }
            sector_value(value.remove(size - 1)?)
        }
        ("reverse", []) => {
            let mut body = value.0.borrow_mut(); let size = body.size as usize;
            body.items[..size].reverse();
            object(HostObject::SectorChild(SectorChildObject::Sequence(value.clone())))
        }
        ("copy", []) => {
            let copy = SectorSequence::new();
            let body = value.0.borrow();
            copy.0.borrow_mut().ordered = body.ordered;
            for item in &body.items[..body.size as usize] { copy.add(item.clone()); }
            object(HostObject::SectorChild(SectorChildObject::Sequence(copy)))
        }
        ("iterator", []) => object(HostObject::SectorChild(SectorChildObject::Iterator(value.iterator()))),
        ("equals", [other]) => {
            let equal = match other {
                HostValue::Object(HostObject::SectorChild(SectorChildObject::Sequence(other))) => {
                    if Rc::ptr_eq(&value.0, &other.0) { true } else {
                        let a = value.0.borrow(); let b = other.0.borrow();
                        a.ordered && b.ordered && a.size == b.size
                            && a.items[..a.size as usize] == b.items[..b.size as usize]
                    }
                }
                _ => false,
            };
            HostValue::Bool(equal)
        }
        _ => return Err(error(format!("No Seq.{name} overload for {} arguments", args.len()))),
    })
}

fn iterator_call(value: &SectorIterator, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    Ok(match (name, args) {
        ("hasNext", []) => {
            let mut state = value.state.borrow_mut();
            let has_next = state.index < value.sequence.0.borrow().size;
            if !has_next { state.done = true; }
            HostValue::Bool(has_next)
        }
        ("next", []) => {
            let mut state = value.state.borrow_mut();
            if state.index >= value.sequence.0.borrow().size {
                return Err(error(format!("NoSuchElementException: {}", state.index)));
            }
            let result = value.sequence.get(state.index)?;
            state.index += 1;
            sector_value(result)
        }
        ("remove", []) => {
            let mut state = value.state.borrow_mut(); state.index -= 1;
            value.sequence.remove(state.index)?;
            HostValue::Undefined
        }
        _ => return Err(error(format!("No Iterator.{name} overload for {} arguments", args.len()))),
    })
}

fn planet_position_call(
    runtime: &CanonicalRuntime<'_>, position: Vec3, name: &str, args: &[HostValue],
) -> Result<HostValue, HostError> {
    let other = |key: &crate::ctype::ContentKey| runtime.services.planets[key.id as usize].position;
    Ok(match (name, args) {
        ("len", []) => HostValue::Number(position.len() as f64),
        ("len2", []) => HostValue::Number(position.len2() as f64),
        ("isZero", []) => HostValue::Bool(position.is_zero()),
        ("isZero", [margin]) => HostValue::Bool(position.is_zero_margin(number(margin)? as f32)),
        ("equals", [value]) => HostValue::Bool(matches!(value,
            HostValue::Object(HostObject::SectorChild(SectorChildObject::PlanetPosition(key)))
                if position == other(key))),
        ("within", [HostValue::Object(HostObject::SectorChild(SectorChildObject::PlanetPosition(key))), distance]) =>
            HostValue::Bool(position.within(other(key), number(distance)? as f32)),
        ("dst" | "dst2" | "dot", args) => {
            let v = match args {
                [HostValue::Object(HostObject::SectorChild(SectorChildObject::PlanetPosition(key)))] => other(key),
                [x, y, z] => Vec3::new(number(x)? as f32, number(y)? as f32, number(z)? as f32),
                _ => return Err(error(format!("Vec3.{name} expects Vec3 or x, y, z"))),
            };
            HostValue::Number(match name {
                "dst" => position.dst(v),
                "dst2" => position.dst2(v),
                "dot" => position.dot(v),
                _ => unreachable!(),
            } as f64)
        }
        _ => return Err(error(format!("No Vec3.{name} overload for {} arguments", args.len()))),
    })
}

fn planet_list_call(
    runtime: &CanonicalRuntime<'_>, ids: &[ContentId], name: &str, args: &[HostValue],
) -> Result<HostValue, HostError> {
    Ok(match (name, args) {
        ("get", [index]) => {
            let index = number(index)? as i32;
            let id = ids.get(index as usize)
                .ok_or_else(|| error(format!("IndexOutOfBoundsException: {index}")))?;
            runtime.planet_value(*id)
        }
        ("firstOpt", []) => ids.first().map_or(HostValue::Null, |&id| runtime.planet_value(id)),
        ("first" | "peek", []) => {
            let id = if name == "first" { ids.first() } else { ids.last() };
            runtime.planet_value(*id.ok_or_else(|| error("IllegalStateException: Array is empty."))?)
        }
        ("any", []) => HostValue::Bool(!ids.is_empty()),
        ("isEmpty", []) => HostValue::Bool(ids.is_empty()),
        ("contains" | "indexOf", [arg]) | ("contains" | "indexOf", [arg, HostValue::Bool(_)]) => {
            let index = match arg {
                HostValue::Object(HostObject::Content(ContentValue::Other(key))) if key.content_type == ContentType::Planet =>
                    ids.iter().position(|id| *id == key.id),
                _ => None,
            };
            if name == "contains" {
                HostValue::Bool(index.is_some())
            } else {
                HostValue::Number(index.map_or(-1.0, |i| i as f64))
            }
        }
        ("equals", [value]) => HostValue::Bool(matches!(value,
            HostValue::Object(HostObject::SectorChild(SectorChildObject::Planets(key, list)))
                if ids == list.ids(&runtime.services.planets[key.id as usize]))),
        _ => return Err(error(format!("No Seq.{name} overload for {} arguments", args.len()))),
    })
}

// Source: Planet.java.sectors and Arc Seq's read operations. Every operation
// reads the owning Planet's current native list; entries retain Sector bodies.
fn planet_sectors_call(
    runtime: &CanonicalRuntime<'_>, key: crate::ctype::ContentKey,
    name: &str, args: &[HostValue],
) -> Result<HostValue, HostError> {
    let values = &runtime.services.planets[key.id as usize].sectors;
    Ok(match (name, args) {
        ("firstOpt", []) => sector_value(values.first().cloned()),
        ("get", [index]) => {
            let index = number(index)? as i32;
            let sector = values.get(index as usize)
                .ok_or_else(|| error(format!("IndexOutOfBoundsException: {index}")))?;
            sector_value(Some(sector.clone()))
        }
        ("first", []) | ("peek", []) => {
            if values.is_empty() { return Err(error("IllegalStateException: Array is empty.")); }
            sector_value(Some(if name == "first" { values[0].clone() } else { values[values.len() - 1].clone() }))
        }
        ("isEmpty", []) => HostValue::Bool(values.is_empty()),
        ("any", []) => HostValue::Bool(!values.is_empty()),
        ("contains", [value]) | ("contains", [value, HostValue::Bool(_)]) => {
            let value = sector_arg(value)?;
            HostValue::Bool(value.is_some_and(|value| values.contains(&value)))
        }
        ("indexOf", [value]) | ("indexOf", [value, HostValue::Bool(_)]) => {
            let value = sector_arg(value)?;
            let index = value.and_then(|value| values.iter().position(|sector| sector == &value));
            HostValue::Number(index.map_or(-1, |index| index as i32) as f64)
        }
        ("equals", [HostValue::Object(HostObject::SectorChild(SectorChildObject::PlanetSectors(other)))]) => {
            HostValue::Bool(values == &runtime.services.planets[other.id as usize].sectors)
        }
        ("equals", [HostValue::Object(HostObject::SectorChild(SectorChildObject::Sequence(other)))]) => {
            let other = other.0.borrow();
            HostValue::Bool(other.ordered && other.size == values.len() as i32
                && values.iter().zip(&other.items).all(|(value, other)| other.as_ref() == Some(value)))
        }
        ("equals", [_]) => HostValue::Bool(false),
        _ => return Err(error(format!("No Planet.sectors.{name} overload for {} arguments", args.len()))),
    })
}
