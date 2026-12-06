// Source: core/src/mindustry/type/TeamEntry.java
use crate::{
    ContentId, TeamId,
    ctype::{ContentType, UnlockableContent},
    game::Team,
};

/// Team lore content. The team ID refers to the canonical Team registry.
#[derive(Clone, Debug)]
pub struct TeamEntry {
    pub unlockable: UnlockableContent,
    pub team: TeamId,
}
impl TeamEntry {
    pub fn new(id: ContentId, name: impl Into<String>, team: TeamId) -> Self {
        Self {
            unlockable: UnlockableContent::new(id, ContentType::Team, name),
            team,
        }
    }
    pub fn from_team(id: ContentId, team: &Team) -> Self {
        Self::new(id, &team.name, team.id)
    }
    /// Inherited from core/src/mindustry/ctype/UnlockableContent.java:237-239.
    pub fn is_hidden(&self) -> bool {
        false
    }
    pub fn lore_key(&self) -> String {
        format!("team.{}.log", self.name)
    }
}
impl std::ops::Deref for TeamEntry {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for TeamEntry {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}
