// Source: core/src/mindustry/core/ContentLoader.java
// Name/ID storage extracted for sharing by the content loader and contextual serializers.
use crate::{
    ContentId,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
};
use std::collections::{BTreeMap, HashMap};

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

#[derive(Clone, Debug)]
pub struct ContentRegistry {
    names: [Vec<String>; 18],
    ids: [HashMap<String, ContentId>; 18],
    all_names: HashMap<String, ContentValue>,
    // Loader copies (including dp name resolution) share Attribute.all and Attribute.map.
    pub(crate) attributes: std::sync::Arc<std::sync::RwLock<crate::world::meta::AttributeRegistry>>,
    current_mod: Option<String>,
    last_added: Option<ContentKey>,
    item_membership: Vec<ContentRef>,
    item_builtins: BTreeMap<ContentId, ContentRef>,
    liquid_membership: Vec<ContentRef>,
    liquid_builtins: BTreeMap<ContentId, ContentRef>,
    status_membership: Vec<ContentRef>,
    status_builtins: BTreeMap<ContentId, ContentRef>,
    block_membership: Vec<ContentRef>,
    block_builtins: BTreeMap<ContentId, ContentRef>,
    unit_membership: BTreeMap<ContentId, ContentRef>,
    unit_builtins: BTreeMap<ContentId, ContentRef>,
    weather_membership: Vec<ContentRef>,
    team_entry_membership: Vec<ContentRef>,
    // BulletType is unnamed. Loader order can change while fired bullets
    // and resetters still hold their CombatWorld definition indices.
    bullet_membership: Vec<ContentId>,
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
            attributes: Default::default(),
            current_mod: None,
            last_added: None,
            item_membership: Vec::new(),
            item_builtins: BTreeMap::new(),
            liquid_membership: Vec::new(),
            liquid_builtins: BTreeMap::new(),
            status_membership: Vec::new(),
            status_builtins: BTreeMap::new(),
            block_membership: Vec::new(),
            block_builtins: BTreeMap::new(),
            unit_membership: BTreeMap::new(),
            unit_builtins: BTreeMap::new(),
            weather_membership: Vec::new(),
            team_entry_membership: Vec::new(),
            bullet_membership: Vec::new(),
        }
    }
    pub fn set_current_mod(&mut self, name: Option<String>) {
        self.current_mod = name;
    }
    pub fn transform_name(&self, name: &str) -> String {
        match &self.current_mod {
            Some(prefix) => format!("{prefix}-{name}"),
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
        // Block and UnitType bodies are not constructed at ordinal reservation.
        // Their bind methods publish the actual original object's name entry.
        if !matches!(kind, ContentType::Item | ContentType::Liquid | ContentType::Status | ContentType::Block | ContentType::Unit | ContentType::Weather | ContentType::Team) {
            self.all_names.insert(name.to_owned(), ContentValue::Other(key));
        }
        self.last_added = Some(key);
        Ok(id)
    }
    pub fn bind_item(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Item as usize][reference.key().id as usize].clone();
        self.all_names.insert(name, ContentValue::Item(reference.clone()));
        self.item_membership.push(reference);
    }
    pub fn bind_builtin_item(&mut self, reference: ContentRef) {
        self.item_builtins.insert(reference.key().id, reference);
    }
    pub fn item_reference(&self, id: ContentId) -> ContentRef { self.item_membership[id as usize].clone() }
    pub fn item_builtin_reference(&self, id: ContentId) -> ContentRef { self.item_builtins[&id].clone() }
    pub fn try_item_builtin_reference(&self, id: ContentId) -> Option<ContentRef> { self.item_builtins.get(&id).cloned() }
    pub fn bind_liquid(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Liquid as usize][reference.key().id as usize].clone();
        self.all_names.insert(name, ContentValue::Liquid(reference.clone()));
        self.liquid_membership.push(reference);
    }
    pub fn bind_builtin_liquid(&mut self, reference: ContentRef) {
        self.liquid_builtins.insert(reference.key().id, reference);
    }
    pub fn liquid_reference(&self, id: ContentId) -> ContentRef { self.liquid_membership[id as usize].clone() }
    pub fn liquid_builtin_reference(&self, id: ContentId) -> ContentRef { self.liquid_builtins[&id].clone() }
    pub fn try_liquid_builtin_reference(&self, id: ContentId) -> Option<ContentRef> { self.liquid_builtins.get(&id).cloned() }
    pub fn bind_status(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Status as usize][reference.key().id as usize].clone();
        self.all_names.insert(name, ContentValue::Status(reference.clone()));
        self.status_membership.push(reference);
    }
    pub fn bind_builtin_status(&mut self, reference: ContentRef) {
        self.status_builtins.insert(reference.key().id, reference);
    }
    pub fn status_reference(&self, id: ContentId) -> ContentRef { self.status_membership[id as usize].clone() }
    pub fn status_builtin_reference(&self, id: ContentId) -> ContentRef { self.status_builtins[&id].clone() }
    pub fn try_status_builtin_reference(&self, id: ContentId) -> Option<ContentRef> { self.status_builtins.get(&id).cloned() }
    /// Binds an ordinal at a loader / wire boundary. Retained receivers store this value.
    pub fn value(&self, key: ContentKey) -> ContentValue {
        match key.content_type {
            ContentType::Bullet => ContentValue::Other(ContentKey {
                content_type: ContentType::Bullet, id: self.bullet_membership[key.id as usize],
            }),
            ContentType::Item => ContentValue::Item(self.item_reference(key.id)),
            ContentType::Liquid => ContentValue::Liquid(self.liquid_reference(key.id)),
            ContentType::Status => ContentValue::Status(self.status_reference(key.id)),
            ContentType::Block => ContentValue::Block(self.block_reference(key.id)),
            ContentType::Unit => ContentValue::Unit(self.unit_reference(key.id)),
            ContentType::Weather => ContentValue::Weather(self.weather_reference(key.id)),
            ContentType::Team => ContentValue::TeamEntry(self.team_entry_reference(key.id)),
            _ => ContentValue::Other(key),
        }
    }
    pub fn id(&self, kind: ContentType, name: &str) -> Option<ContentId> {
        self.ids[kind as usize].get(name).copied()
    }
    /// Publishes the actual newly declared Block in current loader membership.
    /// Its body remains uniquely owned by BlockStore, including after rollback.
    pub fn bind_block(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Block as usize][reference.key().id as usize].clone();
        self.all_names.insert(name, ContentValue::Block(reference.clone()));
        self.block_membership.push(reference);
    }
    pub fn bind_team_entry(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Team as usize][reference.key().id as usize].clone();
        self.all_names.insert(name, ContentValue::TeamEntry(reference.clone()));
        self.team_entry_membership.push(reference);
    }
    pub fn team_entry_reference(&self, id: ContentId) -> ContentRef {
        self.team_entry_membership[id as usize].clone()
    }
    pub fn bind_builtin_block(&mut self, reference: ContentRef) { self.block_builtins.insert(reference.key().id, reference); }
    pub fn block_builtin_reference(&self, id: ContentId) -> ContentRef { self.block_builtins[&id].clone() }
    pub fn try_block_builtin_reference(&self, id: ContentId) -> Option<ContentRef> { self.block_builtins.get(&id).cloned() }
    pub fn block_reference(&self, id: ContentId) -> ContentRef {
        self.block_membership[id as usize].clone()
    }
    /// Publishes an original UnitType after construction, including definitions
    /// whose reserved ordinal precedes other declarations that were bound first.
    pub fn bind_unit(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Unit as usize][reference.key().id as usize].clone();
        self.all_names.insert(name, ContentValue::Unit(reference.clone()));
        self.unit_membership.insert(reference.key().id, reference);
    }
    /// Called only for the actual assigned UnitTypes static fields during base load.
    pub fn bind_builtin_unit(&mut self, reference: ContentRef) {
        self.unit_builtins.insert(reference.key().id, reference.clone());
        self.bind_unit(reference);
    }
    pub fn unit_builtin_reference(&self, id: ContentId) -> ContentRef {
        self.unit_builtins[&id].clone()
    }
    /// Source static fields are null before their declaration is initialized.
    pub fn try_unit_builtin_reference(&self, id: ContentId) -> Option<ContentRef> {
        self.unit_builtins.get(&id).cloned()
    }
    pub fn unit_reference(&self, id: ContentId) -> ContentRef {
        self.unit_membership[&id].clone()
    }
    /// Reads the original final name even after this registry has been rolled back.
    pub fn unit_name<'a>(&self, reference: &'a ContentRef) -> &'a str {
        reference.declared_name()
    }
    /// Publishes the one declared Weather object, retaining that identity in nameMap.
    pub fn bind_weather(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Weather as usize][reference.key().id as usize].clone();
        self.all_names.insert(name, ContentValue::Weather(reference.clone()));
        self.weather_membership.push(reference);
    }
    pub fn weather_reference(&self, id: ContentId) -> ContentRef {
        self.weather_membership[id as usize].clone()
    }
    pub fn name(&self, kind: ContentType, id: ContentId) -> Option<&str> {
        self.names[kind as usize]
            .get(id as usize)
            .map(String::as_str)
    }
    /// Reporting/wire metadata only; retaining runtime callers use by_name_value.
    pub fn by_name(&self, name: &str) -> Option<ContentKey> {
        self.all_names.get(name).map(ContentValue::public_key)
    }
    /// The actual global-name entry survives removeLast exactly as in Java.
    /// A retired Block or UnitType remains the same object after ordinal reuse.
    pub fn by_name_value(&self, name: &str) -> Option<ContentValue> {
        self.all_names.get(name).cloned()
    }
    pub(crate) fn bind_bullets(&mut self, ids: impl IntoIterator<Item = ContentId>) {
        self.bullet_membership.extend(ids);
    }
    pub fn count(&self, kind: ContentType) -> usize {
        if kind == ContentType::Bullet { return self.bullet_membership.len(); }
        self.names[kind as usize].len()
    }
    pub fn names(&self, kind: ContentType) -> &[String] {
        &self.names[kind as usize]
    }
    pub fn last_added(&self) -> Option<ContentKey> {
        self.last_added
    }
    /// A failed declaration can leave last_added pointing past the active sequence.
    /// Compare original objects, not a reused ordinal, across the next parse.
    pub(crate) fn last_added_value(&self) -> Option<ContentValue> {
        let key = self.last_added()?;
        self.name(key.content_type, key.id)?;
        Some(self.value(key))
    }

    pub(crate) fn map_ordinal(&self, target: &ContentValue) -> Option<ContentId> {
        let reference = match target {
            ContentValue::Item(r) | ContentValue::Liquid(r) | ContentValue::Status(r)
            | ContentValue::Block(r) | ContentValue::Unit(r) | ContentValue::Weather(r) => r,
            _ => unreachable!("ContentAsset.loadableContent"),
        };
        let content_type = reference.key().content_type;
        let id = self.id(content_type, reference.declared_name())?;
        (self.value(ContentKey { content_type, id }) == *target).then_some(id)
    }

    /// ContentLoader.remove(content), distinct from removeLast: both name maps
    /// and the active sequence lose exactly this object. Public IDs stay intact.
    pub(crate) fn remove_map_content(&mut self, target: &ContentValue) -> bool {
        let Some(id) = self.map_ordinal(target) else { return false };
        let kind = target.key().content_type;
        let index = kind as usize;
        let slot = id as usize;
        let name = self.names[index].remove(slot);
        self.ids[index].remove(&name);
        for (position, sibling) in self.names[index].iter().enumerate().skip(slot) {
            *self.ids[index].get_mut(sibling).unwrap() = position as ContentId;
        }
        if self.all_names.get(&name) == Some(target) {
            self.all_names.remove(&name);
        }
        match kind {
            ContentType::Item => { self.item_membership.remove(slot); }
            ContentType::Liquid => { self.liquid_membership.remove(slot); }
            ContentType::Status => { self.status_membership.remove(slot); }
            ContentType::Block => { self.block_membership.remove(slot); }
            ContentType::Weather => { self.weather_membership.remove(slot); }
            ContentType::Unit => {
                self.unit_membership.remove(&id);
                let tail = self.unit_membership.split_off(&id);
                self.unit_membership.extend(tail.into_iter().map(|(key, value)| (key - 1, value)));
            }
            _ => unreachable!("ContentAsset.loadableContent"),
        }
        true
    }

    pub fn remove_last(&mut self) {
        if let Some(key) = self.last_added {
            let index = key.content_type as usize;
            if self.names[index].len() == key.id as usize + 1 {
                let name = self.names[index].pop().unwrap();
                self.ids[index].remove(&name);
                if key.content_type == ContentType::Block
                    && self.block_membership.len() == key.id as usize + 1
                {
                    self.block_membership.pop();
                }
                if key.content_type == ContentType::Unit {
                    self.unit_membership.remove(&key.id);
                }
                if key.content_type == ContentType::Weather
                    && self.weather_membership.len() == key.id as usize + 1
                {
                    self.weather_membership.pop();
                }
                if key.content_type == ContentType::Team
                    && self.team_entry_membership.len() == key.id as usize + 1
                {
                    self.team_entry_membership.pop();
                }
                if key.content_type == ContentType::Item
                    && self.item_membership.len() == key.id as usize + 1 { self.item_membership.pop(); }
                if key.content_type == ContentType::Liquid
                    && self.liquid_membership.len() == key.id as usize + 1 { self.liquid_membership.pop(); }
                if key.content_type == ContentType::Status
                    && self.status_membership.len() == key.id as usize + 1 { self.status_membership.pop(); }
                // The Java nameMap intentionally retains the last global-name entry.
            }
        }
    }
}
