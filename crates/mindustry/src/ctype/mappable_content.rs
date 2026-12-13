// Source: core/src/mindustry/ctype/MappableContent.java
use super::{Content, ContentType};
use crate::ContentId;

#[derive(Clone, Debug)]
pub struct MappableContent {
    pub content: Content,
    pub name: String,
}

impl MappableContent {
    /// `name` has already been transformed by the content loader's mod namespace.
    pub fn new(id: ContentId, content_type: ContentType, name: impl Into<String>) -> Self {
        let name = name.into();
        let content = Content::new(id, content_type);
        content.bind_mappable_name(name.clone());
        Self { content, name }
    }
}
impl std::ops::Deref for MappableContent {
    type Target = Content;
    fn deref(&self) -> &Content {
        &self.content
    }
}
impl std::ops::DerefMut for MappableContent {
    fn deref_mut(&mut self) -> &mut Content {
        &mut self.content
    }
}
impl std::fmt::Display for MappableContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}
