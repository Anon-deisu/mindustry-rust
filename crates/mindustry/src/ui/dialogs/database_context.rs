// Source: core/src/mindustry/ui/dialogs/DatabaseDialog.java
//! Borrowed access to the application's canonical unlockable definitions.
use crate::{
    ContentId,
    arc::graphics::Color,
    content::{ContentRegistry, Planets, SectorPresets, runtime_context::unlockable_content},
    core::Logic,
    ctype::{ContentKey, ContentType, ContentValue, UnlockableContent},
    type_::TeamEntry,
    world::meta::VisibilityContext,
};

/// Team lore lives in the mutable content registry, not in the world or campaign tables.
pub enum DatabaseContent<'a> {
    Direct(&'a UnlockableContent),
    Team(std::cell::Ref<'a, TeamEntry>),
}
impl std::ops::Deref for DatabaseContent<'_> {
    type Target = UnlockableContent;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Direct(content) => content,
            Self::Team(entry) => &entry.unlockable,
        }
    }
}

pub struct DatabaseContext<'a> {
    pub logic: &'a Logic,
    pub planets: &'a Planets,
    pub presets: &'a SectorPresets,
    pub registry: &'a ContentRegistry,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
}

impl DatabaseContext<'_> {
    /// ContentLoader order, not the iteration order of the runtime's unit map.
    /// Commands and stances are MappableContent, not UnlockableContent.
    pub fn keys(&self) -> Vec<ContentKey> {
        [
            ContentType::Item,
            ContentType::Block,
            ContentType::Liquid,
            ContentType::Status,
            ContentType::Unit,
            ContentType::Weather,
            ContentType::Sector,
            ContentType::Planet,
            ContentType::Team,
        ]
        .into_iter()
        .flat_map(|content_type| {
            (0..self.registry.count(content_type)).map(move |id| ContentKey {
                content_type,
                id: id as ContentId,
            })
        })
        .collect()
    }

    pub fn content(&self, key: ContentKey) -> DatabaseContent<'_> {
        if key.content_type == ContentType::Team {
            return DatabaseContent::Team(self.registry.team_entry_ref(key.id));
        }
        DatabaseContent::Direct(unlockable_content(
            &self.logic.world,
            &self.logic.units,
            &self.logic.weather.definitions,
            self.planets,
            self.presets,
            key,
        ))
    }

    /// Current catalog entries bind once, before a row or callback retains them.
    pub fn bind(&self, key: ContentKey) -> ContentValue {
        if key.content_type == ContentType::Block {
            ContentValue::Block(self.logic.world.block_ref(key.id))
        } else {
            ContentValue::Other(key)
        }
    }

    pub fn content_value(&self, value: &ContentValue) -> DatabaseContent<'_> {
        match value {
            ContentValue::Block(reference) => {
                DatabaseContent::Direct(&self.logic.world.resolve_block(reference).content)
            }
            ContentValue::Other(key) => self.content(*key),
        }
    }

    pub fn hidden(&self, key: ContentKey) -> bool {
        let id = key.id as usize;
        match key.content_type {
            ContentType::Item => self.logic.world.items[id].is_hidden(),
            ContentType::Block => self.logic.world.blocks[id].is_hidden(
                &self.logic.state.rules,
                Some(self.visibility),
                self.advanced_launch_pad_unlocked,
            ),
            ContentType::Liquid => self.logic.world.liquids[id].is_hidden(),
            ContentType::Status => self.logic.units.status_effects[id].is_hidden(),
            ContentType::Unit => self.logic.units.unit_types[&key.id].is_hidden(),
            ContentType::Weather => self.logic.weather.definitions[id].is_hidden(),
            ContentType::Sector => self.presets.all[id].is_hidden(),
            ContentType::Planet => self.planets.all[id].is_hidden(),
            ContentType::Team => self.registry.team_entry_ref(key.id).is_hidden(),
            _ => unreachable!("Database keys refer to canonical UnlockableContent"),
        }
    }

    pub fn banned(&self, key: ContentKey) -> bool {
        match key.content_type {
            ContentType::Block => {
                self.logic.world.blocks[key.id as usize].is_banned(&self.logic.state.rules)
            }
            // UnitType.isBanned delegates to Rules.isBanned(UnitType).
            ContentType::Unit => self.logic.state.rules.is_unit_banned(key.id),
            _ => false,
        }
    }

    pub fn unlocked(&self, key: ContentKey) -> bool {
        (!self.logic.state.is_campaign() && !self.logic.state.is_menu())
            || self.content(key).unlocked_rules(
                self.logic.network_client,
                &self.logic.state.rules.researched,
            )
    }

    pub fn patched(&self, key: ContentKey) -> bool {
        let target = if key.content_type == ContentType::Block {
            crate::modding::data_patcher::PatchTarget::Block(self.logic.world.block_ref(key.id))
        } else {
            crate::modding::data_patcher::PatchTarget::Other(key)
        };
        self.logic.state.is_game() && self.logic.state.data.borrow().is_patched(&target)
    }

    pub fn hidden_value(&self, value: &ContentValue) -> bool {
        match value {
            ContentValue::Block(reference) => self.logic.world.resolve_block(reference).is_hidden(
                &self.logic.state.rules,
                Some(self.visibility),
                self.advanced_launch_pad_unlocked,
            ),
            ContentValue::Other(key) => self.hidden(*key),
        }
    }

    pub fn banned_value(&self, value: &ContentValue) -> bool {
        match value {
            ContentValue::Block(reference) => self
                .logic
                .world
                .resolve_block(reference)
                .is_banned(&self.logic.state.rules),
            ContentValue::Other(key) => self.banned(*key),
        }
    }

    pub fn unlocked_value(&self, value: &ContentValue) -> bool {
        (!self.logic.state.is_campaign() && !self.logic.state.is_menu())
            || self.content_value(value).unlocked_rules(
                self.logic.network_client,
                &self.logic.state.rules.researched,
            )
    }

    pub fn patched_value(&self, value: &ContentValue) -> bool {
        self.logic.state.is_game() && self.logic.state.data.borrow().is_patched(value)
    }

    pub fn sun(&self) -> ContentKey {
        ContentKey {
            content_type: ContentType::Planet,
            id: Planets::SUN,
        }
    }

    pub fn active_planet(&self) -> Option<ContentKey> {
        if self.logic.state.is_campaign() {
            Some(ContentKey {
                content_type: ContentType::Planet,
                id: self.logic.state.get_planet(),
            })
        } else if self.logic.state.is_game() {
            Some(ContentKey {
                content_type: ContentType::Planet,
                id: self.logic.state.rules.planet,
            })
        } else {
            None
        }
    }

    pub fn is_game(&self) -> bool {
        self.logic.state.is_game()
    }

    pub fn planet_icon(&self, key: ContentKey) -> Option<(&str, Color)> {
        (key.content_type == ContentType::Planet).then(|| {
            let planet = &self.planets.all[key.id as usize];
            (planet.icon.as_str(), planet.icon_color)
        })
    }
}
