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
    current_mod: Option<String>,
    last_added: Option<ContentKey>,
    block_membership: Vec<ContentRef>,
    unit_membership: BTreeMap<ContentId, ContentRef>,
    unit_builtins: BTreeMap<ContentId, ContentRef>,
    weather_membership: Vec<ContentRef>,
    team_entry_membership: Vec<ContentRef>,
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
            current_mod: None,
            last_added: None,
            block_membership: Vec::new(),
            unit_membership: BTreeMap::new(),
            unit_builtins: BTreeMap::new(),
            weather_membership: Vec::new(),
            team_entry_membership: Vec::new(),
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
        if !matches!(kind, ContentType::Block | ContentType::Unit | ContentType::Weather | ContentType::Team) {
            self.all_names.insert(name.to_owned(), ContentValue::Other(key));
        }
        self.last_added = Some(key);
        Ok(id)
    }
    pub fn id(&self, kind: ContentType, name: &str) -> Option<ContentId> {
        self.ids[kind as usize].get(name).copied()
    }
    /// Publishes the actual newly declared Block in current loader membership.
    /// Its body remains uniquely owned by BlockStore, including after rollback.
    pub fn bind_block(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Block as usize][reference.id() as usize].clone();
        self.all_names.insert(name, ContentValue::Block(reference.clone()));
        self.block_membership.push(reference);
    }
    pub fn bind_team_entry(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Team as usize][reference.id() as usize].clone();
        self.all_names.insert(name, ContentValue::TeamEntry(reference.clone()));
        self.team_entry_membership.push(reference);
    }
    pub fn team_entry_reference(&self, id: ContentId) -> ContentRef {
        self.team_entry_membership[id as usize].clone()
    }
    pub fn block_reference(&self, id: ContentId) -> ContentRef {
        self.block_membership[id as usize].clone()
    }
    /// Publishes an original UnitType after construction, including definitions
    /// whose reserved ordinal precedes other declarations that were bound first.
    pub fn bind_unit(&mut self, reference: ContentRef) {
        let name = self.names[ContentType::Unit as usize][reference.id() as usize].clone();
        self.all_names.insert(name, ContentValue::Unit(reference.clone()));
        self.unit_membership.insert(reference.id(), reference);
    }
    /// Called only for the actual assigned UnitTypes static fields during base load.
    pub fn bind_builtin_unit(&mut self, reference: ContentRef) {
        self.unit_builtins.insert(reference.id(), reference.clone());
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
        let name = self.names[ContentType::Weather as usize][reference.id() as usize].clone();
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
        self.all_names.get(name).map(ContentValue::key)
    }
    /// The actual global-name entry survives removeLast exactly as in Java.
    /// A retired Block or UnitType remains the same object after ordinal reuse.
    pub fn by_name_value(&self, name: &str) -> Option<ContentValue> {
        self.all_names.get(name).cloned()
    }
    pub fn count(&self, kind: ContentType) -> usize {
        self.names[kind as usize].len()
    }
    pub fn names(&self, kind: ContentType) -> &[String] {
        &self.names[kind as usize]
    }
    pub fn last_added(&self) -> Option<ContentKey> {
        self.last_added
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
                // The Java nameMap intentionally retains the last global-name entry.
            }
        }
    }
}
