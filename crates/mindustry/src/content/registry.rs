// Source: core/src/mindustry/core/ContentLoader.java
// Name/ID storage extracted for sharing by the content loader and contextual serializers.
use crate::{
    ContentId,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
    graphics::draw::RegionSource,
    type_::{ErrorContent, TeamEntry, Weather},
    world::meta::AttributeRegistry,
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DuplicateContentName(pub String);
impl std::fmt::Display for DuplicateContentName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Two content objects defined with the same name: '{}'",
            self.0
        )
    }
}
impl std::error::Error for DuplicateContentName {}

/// Both a mod named "dp" and a DataPatcher declaration prefix their names
/// with "dp-", but only the former allows qualified classes and new assets.
#[derive(Clone, Debug)]
enum ContentNamespace {
    Mod(String),
    DataPatch {
        headless: bool,
        sounds: Rc<HashSet<String>>,
    },
}

// ContentLoader.copy shares Core.atlas and the current Scl value. A reset
// restores content membership, not an earlier atlas or display scale.
struct ContentRegions {
    atlas: Rc<dyn RegionSource>,
    ui_scale: Cell<f32>,
    linear: Cell<bool>,
}
impl std::fmt::Debug for ContentRegions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContentRegions")
            .field("ui_scale", &self.ui_scale.get())
            .field("linear", &self.linear.get())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub struct ContentRegistry {
    names: [Vec<String>; 18],
    ids: [HashMap<String, ContentId>; 18],
    all_names: HashMap<String, ContentValue>,
    namespace: Option<ContentNamespace>,
    /// Mod field reads can request assets. A data patch may only see requests
    /// that are already loaded, even when it uses a clone of this registry.
    pub(crate) mod_sound_tree: crate::core::FileTree,
    pub(crate) mod_headless: bool,
    // Loader copies share the mod ABI but must never keep a JVM host alive.
    pub(crate) java_content: Option<crate::modding::java_mod::JavaContentView>,
    regions: Option<Rc<ContentRegions>>,
    /// Field reads through cloned parser views share the construction order
    /// of Effect.all, including effects never drawn on a headless server.
    pub(crate) inline_effects: Rc<RefCell<Vec<String>>>,
    last_added: Option<ContentKey>,
    // ErrorContent extends Content, not MappableContent. It has an ordinal
    // and appears in getBy(error), but never in either name map or save header.
    errors: Vec<ErrorContent>,
    block_membership: Vec<ContentRef>,
    // SpawnGroup.read runs with a registry, before it has a UnitWorld.
    // The internal flag follows the live definitions through patch/rollback.
    internal_units: Rc<RefCell<HashSet<ContentId>>>,
    /// During Mods.loadContent the parser owns the actual weather definitions.
    /// Data patches stage just their newly declared weather here.
    weather_definitions: RefCell<HashMap<ContentId, Weather>>,
    // Loader snapshots copy membership, not the entry whose research, unlocks
    // and patched fields are observed by the world and the database.
    team_entries: HashMap<ContentId, Rc<RefCell<TeamEntry>>>,
    /// Attribute names are content-parser state as well.  Keep this behind a
    /// shared cell so the short-lived registry clones used while resolving a
    /// dotted patch path still observe attributes registered by an earlier
    /// field in the same patch pass.
    attributes: Rc<RefCell<AttributeRegistry>>,
}
impl Default for ContentRegistry {
    fn default() -> Self {
        Self::new()
    }
}
impl ContentRegistry {
    pub fn new() -> Self {
        Self {
            names: std::array::from_fn(|_| Vec::new()),
            ids: std::array::from_fn(|_| HashMap::new()),
            all_names: HashMap::new(),
            namespace: None,
            mod_sound_tree: crate::core::FileTree::new(None),
            mod_headless: false,
            java_content: None,
            regions: None,
            inline_effects: Rc::default(),
            last_added: None,
            errors: Vec::new(),
            block_membership: Vec::new(),
            internal_units: Rc::new(RefCell::new(HashSet::new())),
            weather_definitions: RefCell::new(HashMap::new()),
            team_entries: HashMap::new(),
            attributes: Rc::new(RefCell::new(AttributeRegistry::default())),
        }
    }
    pub fn set_current_mod(&mut self, name: Option<String>) {
        self.namespace = name.map(ContentNamespace::Mod);
    }
    pub fn set_region_source(&mut self, atlas: Rc<dyn RegionSource>, ui_scale: f32, linear: bool) {
        self.regions = Some(Rc::new(ContentRegions {
            atlas,
            ui_scale: Cell::new(ui_scale),
            linear: Cell::new(linear),
        }));
    }
    pub fn set_region_scale(&self, ui_scale: f32) {
        self.regions.as_ref().unwrap().ui_scale.set(ui_scale);
    }
    pub fn set_region_linear(&self, linear: bool) {
        self.regions.as_ref().unwrap().linear.set(linear);
    }
    pub(crate) fn region_linear(&self) -> bool {
        self.regions.as_ref().unwrap().linear.get()
    }
    pub(crate) fn region_source(&self) -> Option<(&dyn RegionSource, f32)> {
        let regions = self.regions.as_ref()?;
        let headless = match &self.namespace {
            Some(ContentNamespace::DataPatch { headless, .. }) => *headless,
            _ => self.mod_headless,
        };
        (!headless).then(|| (regions.atlas.as_ref(), regions.ui_scale.get()))
    }
    pub(crate) fn set_data_patch_namespace<'a>(
        &mut self,
        headless: bool,
        globals: impl Iterator<Item = &'a String>,
    ) {
        let sounds = globals
            .filter_map(|name| name.strip_prefix("@sfx-").map(str::to_owned))
            .collect();
        self.namespace = Some(ContentNamespace::DataPatch {
            headless,
            sounds: Rc::new(sounds),
        });
    }
    pub(crate) fn is_data_patch(&self) -> bool {
        matches!(self.namespace, Some(ContentNamespace::DataPatch { .. }))
    }
    pub(crate) fn patch_audio(&self) -> Option<(bool, &HashSet<String>)> {
        match &self.namespace {
            Some(ContentNamespace::DataPatch { headless, sounds }) => Some((*headless, sounds)),
            _ => None,
        }
    }
    pub fn transform_name(&self, name: &str) -> String {
        match &self.namespace {
            Some(ContentNamespace::Mod(prefix)) => format!("{prefix}-{name}"),
            Some(ContentNamespace::DataPatch { .. }) => format!("dp-{name}"),
            None => name.to_owned(),
        }
    }
    /// Registers an already transformed name in this content type's ordinal sequence.
    pub fn register(
        &mut self,
        kind: ContentType,
        name: &str,
    ) -> Result<ContentId, DuplicateContentName> {
        let index = kind as usize;
        if self.ids[index].contains_key(name) {
            return Err(DuplicateContentName(name.to_owned()));
        }
        let id = self.names[index].len() as ContentId;
        let key = ContentKey {
            content_type: kind,
            id,
        };
        self.names[index].push(name.to_owned());
        self.ids[index].insert(name.to_owned(), id);
        // A Block's body has not been constructed at this ordinal reservation
        // boundary. bind_block publishes that actual object's global-name value.
        if kind != ContentType::Block {
            self.all_names
                .insert(name.to_owned(), ContentValue::Other(key));
        }
        self.last_added = Some(key);
        Ok(id)
    }
    pub fn id(&self, kind: ContentType, name: &str) -> Option<ContentId> {
        self.ids[kind as usize].get(name).copied()
    }
    pub(crate) fn set_internal_units<'a>(
        &self,
        units: impl Iterator<Item = &'a crate::type_::UnitType>,
    ) {
        let mut internal = self.internal_units.borrow_mut();
        internal.clear();
        internal.extend(units.filter(|unit| unit.internal).map(|unit| unit.id));
    }
    pub(crate) fn sync_internal_units(&self, units: &crate::entities::UnitWorld) {
        self.set_internal_units(units.unit_types.values().map(|unit| unit.as_ref()));
    }
    pub(crate) fn unit_internal(&self, id: ContentId) -> bool {
        self.internal_units.borrow().contains(&id)
    }
    /// Publishes the actual newly declared Block in current loader membership.
    /// Its body remains uniquely owned by BlockStore, including after rollback.
    pub fn bind_block(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Block as usize][reference.id() as usize].clone();
        self.all_names
            .insert(name, ContentValue::Block(reference.clone()));
        self.block_membership.push(reference);
    }
    pub fn block_reference(&self, id: ContentId) -> ContentRef {
        self.block_membership[id as usize].clone()
    }
    pub fn name(&self, kind: ContentType, id: ContentId) -> Option<&str> {
        self.names[kind as usize]
            .get(id as usize)
            .map(String::as_str)
    }
    /// Reporting/wire metadata only; retaining runtime callers use by_name_value.
    pub fn by_name(&self, name: &str) -> Option<ContentKey> {
        self.all_names.get(name).map(ContentValue::key)
    }
    /// The actual global-name entry survives removeLast exactly as in Java.
    /// A retired Block remains the same object even if its ordinal is reused.
    pub fn by_name_value(&self, name: &str) -> Option<ContentValue> {
        self.all_names.get(name).cloned()
    }
    pub fn count(&self, kind: ContentType) -> usize {
        match kind {
            ContentType::Error => self.errors.len(),
            _ => self.names[kind as usize].len(),
        }
    }
    pub fn register_error(&mut self) -> &mut ErrorContent {
        let error = ErrorContent::new(self.errors.len() as ContentId);
        self.last_added = Some(error.key());
        self.errors.push(error);
        self.errors.last_mut().unwrap()
    }
    pub fn errors(&self) -> &[ErrorContent] {
        &self.errors
    }
    pub fn names(&self, kind: ContentType) -> &[String] {
        &self.names[kind as usize]
    }
    pub fn last_added(&self) -> Option<ContentKey> {
        self.last_added
    }
    pub fn remove_last(&mut self) {
        if let Some(key) = self.last_added {
            if key.content_type == ContentType::Error {
                if self.errors.len() == key.id as usize + 1 {
                    self.errors.pop();
                }
                return;
            }
            let index = key.content_type as usize;
            if self.names[index].len() == key.id as usize + 1 {
                let name = self.names[index].pop().unwrap();
                self.ids[index].remove(&name);
                if key.content_type == ContentType::Unit {
                    self.internal_units.borrow_mut().remove(&key.id);
                }
                if key.content_type == ContentType::Weather {
                    self.weather_definitions.get_mut().remove(&key.id);
                }
                if key.content_type == ContentType::Team {
                    self.team_entries.remove(&key.id);
                }
                if key.content_type == ContentType::Block
                    && self.block_membership.len() == key.id as usize + 1
                {
                    self.block_membership.pop();
                }
                // The Java nameMap intentionally retains the last global-name entry.
            }
        }
    }

    /// Bind an existing or newly declared weather for deferred field reads.
    pub fn bind_weather(&self, weather: Weather) {
        self.weather_definitions.borrow_mut().insert(weather.id, weather);
    }

    /// Runs a mutation against a registered mod weather without exposing a
    /// `RefMut` guard across the parser's field assignment API.
    pub(crate) fn with_weather_mut<R>(
        &self,
        id: ContentId,
        callback: impl FnOnce(&mut Weather) -> R,
    ) -> Option<R> {
        self.weather_definitions
            .borrow_mut()
            .get_mut(&id)
            .map(callback)
    }

    pub(crate) fn weather(&self, id: ContentId) -> Option<Weather> {
        self.weather_definitions.borrow().get(&id).cloned()
    }

    /// Publish declarations and overrides together, before research and init.
    pub(crate) fn take_weather_definitions(&mut self) -> Vec<Weather> {
        self.weather_definitions
            .get_mut()
            .drain()
            .map(|(_, weather)| weather)
            .collect()
    }

    /// Read the current declarations in ID order without transferring ownership.
    pub fn weather_definitions(&self) -> Vec<Weather> {
        let mut values: Vec<_> = self.weather_definitions.borrow().values().cloned().collect();
        values.sort_by_key(|weather| weather.id);
        values
    }

    pub fn bind_team_entry(&mut self, entry: TeamEntry) {
        self.team_entries.insert(entry.id, Rc::new(RefCell::new(entry)));
    }

    pub fn with_team_entry_mut<R>(
        &self,
        id: ContentId,
        callback: impl FnOnce(&mut TeamEntry) -> R,
    ) -> Option<R> {
        self.team_entries
            .get(&id)
            .map(|entry| callback(&mut entry.borrow_mut()))
    }

    pub fn team_entry(&self, id: ContentId) -> Option<TeamEntry> {
        self.team_entries.get(&id).map(|entry| entry.borrow().clone())
    }

    /// A live catalog entry, including its current unlock state and loaded regions.
    pub fn team_entry_ref(&self, id: ContentId) -> std::cell::Ref<'_, TeamEntry> {
        self.team_entries[&id].borrow()
    }

    pub(crate) fn team_entry_mut(&self, id: ContentId) -> std::cell::RefMut<'_, TeamEntry> {
        self.team_entries[&id].borrow_mut()
    }

    pub fn team_entries(&self) -> Vec<TeamEntry> {
        let mut values: Vec<_> = self
            .team_entries
            .values()
            .map(|entry| entry.borrow().clone())
            .collect();
        values.sort_by_key(|entry| entry.id);
        values
    }

    /// Returns the canonical attribute table used by ContentParser and
    /// DataPatcher.  Attribute ids are process-local and must be allocated in
    /// declaration order, just like ContentLoader ids.
    pub fn attributes(&self) -> AttributeRegistry {
        self.attributes.borrow().clone()
    }

    pub(crate) fn restore_attributes(&self, attributes: AttributeRegistry) {
        *self.attributes.borrow_mut() = attributes;
    }

    pub(crate) fn attribute_id_if_present(&self, name: &str) -> Option<usize> {
        self.attributes
            .borrow()
            .get_or_null(name)
            .map(|attribute| attribute.id)
    }

    pub fn attribute_id(&self, name: &str) -> usize {
        if let Some(id) = self.attribute_id_if_present(name) {
            return id;
        }
        self.attributes.borrow_mut().add(name.to_owned()).id
    }

    pub fn attribute_names(&self) -> Vec<String> {
        self.attributes
            .borrow()
            .all
            .iter()
            .map(|attribute| attribute.name.clone())
            .collect()
    }

    pub fn attribute_count(&self) -> usize {
        self.attributes.borrow().all.len()
    }
}
