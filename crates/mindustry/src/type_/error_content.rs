// Source: core/src/mindustry/type/ErrorContent.java
use crate::{
    ContentId,
    ctype::{Content, ContentType},
};

/// The source game's content record for an unsuccessful mod-content parse.
#[derive(Clone, Debug)]
pub struct ErrorContent {
    pub content: Content,
}
impl ErrorContent {
    pub fn new(id: ContentId) -> Self {
        Self {
            content: Content::new(id, ContentType::Error),
        }
    }
}
impl std::ops::Deref for ErrorContent {
    type Target = Content;
    fn deref(&self) -> &Content {
        &self.content
    }
}
impl std::ops::DerefMut for ErrorContent {
    fn deref_mut(&mut self) -> &mut Content {
        &mut self.content
    }
}
