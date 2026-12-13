// Source: core/src/mindustry/core/ContentLoader.java
// Name/ID storage extracted for sharing by the content loader and contextual serializers.
use crate::{
    ContentId,
    ctype::{ContentKey, ContentType},
};
use std::collections::HashMap;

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
    all_names: HashMap<String, ContentKey>,
    current_mod: Option<String>,
    last_added: Option<ContentKey>,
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
        self.all_names.insert(name.to_owned(), key);
        self.last_added = Some(key);
        Ok(id)
    }
    pub fn id(&self, kind: ContentType, name: &str) -> Option<ContentId> {
        self.ids[kind as usize].get(name).copied()
    }
    pub fn name(&self, kind: ContentType, id: ContentId) -> Option<&str> {
        self.names[kind as usize]
            .get(id as usize)
            .map(String::as_str)
    }
    pub fn by_name(&self, name: &str) -> Option<ContentKey> {
        self.all_names.get(name).copied()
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
                // The Java nameMap intentionally retains the last global-name entry.
            }
        }
    }
}
