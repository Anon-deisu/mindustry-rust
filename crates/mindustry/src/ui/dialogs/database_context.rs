// Source: core/src/mindustry/ui/dialogs/DatabaseDialog.java
//! Borrowed access to the application's canonical unlockable definitions.
use crate::{
    ContentId,
    arc::graphics::Color,
    content::{ContentRegistry, Planets, SectorPresets},
    core::Logic,
    ctype::{ContentKey, ContentType, ContentValue, UnlockableContent},
    world::meta::VisibilityContext,
};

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

    pub fn content(&self, key: ContentKey) -> &UnlockableContent {
        let id = key.id as usize;
        match key.content_type {
            ContentType::Item => &self.logic.world.items[id].unlockable,
            ContentType::Block => &self.logic.world.blocks[id].content,
            ContentType::Liquid => &self.logic.world.liquids[id].unlockable,
            ContentType::Status => &self.logic.units.status_effects[id].unlockable,
            ContentType::Unit => &self.logic.units.unit_types[&key.id].unlockable,
            ContentType::Weather => &self.logic.weather.definitions[id].unlockable,
            ContentType::Sector => &self.presets.all[id].unlockable,
            ContentType::Planet => &self.planets.all[id].unlockable,
            ContentType::Team => &self.logic.world.team_entries.resolve(&self.registry.team_entry_reference(key.id)).unlockable,
            _ => unreachable!("Database keys refer to canonical UnlockableContent"),
        }
    }

    /// Current catalog entries bind once, before a row or callback retains them.
    pub fn bind(&self, key: ContentKey) -> ContentValue {
        match key.content_type {
            ContentType::Item => ContentValue::Item(self.logic.world.items.current_ref(key.id)),
            ContentType::Liquid => ContentValue::Liquid(self.logic.world.liquids.current_ref(key.id)),
            ContentType::Status => ContentValue::Status(self.logic.units.status_effects.current_ref(key.id)),
            ContentType::Block => ContentValue::Block(self.logic.world.block_ref(key.id)),
            ContentType::Unit => ContentValue::Unit(self.logic.units.unit_type_ref(key.id)),
            ContentType::Weather => ContentValue::Weather(self.logic.weather.definitions[key.id as usize].reference()),
            ContentType::Team => ContentValue::TeamEntry(self.registry.team_entry_reference(key.id)),
            _ => ContentValue::Other(key),
        }
    }

    pub fn content_value(&self, value: &ContentValue) -> &UnlockableContent {
        match value {
            ContentValue::Item(reference) => &self.logic.world.items.resolve(reference).unlockable,
            ContentValue::Liquid(reference) => &self.logic.world.liquids.resolve(reference).unlockable,
            ContentValue::Status(reference) => &self.logic.units.status_effects.resolve(reference).unlockable,
            ContentValue::Block(reference) => &self.logic.world.resolve_block(reference).content,
            ContentValue::Unit(reference) => &self.logic.units.resolve_unit_type(reference).unlockable,
            ContentValue::Weather(reference) => &crate::type_::Weather::resolve(&self.logic.weather.definitions, reference).unlockable,
            ContentValue::TeamEntry(reference) => &self.logic.world.team_entries.resolve(reference).unlockable,
            ContentValue::Other(key) => self.content(*key),
        }
    }

    pub fn hidden(&self, key: ContentKey) -> bool {
        let id = key.id as usize;
        match key.content_type {
            ContentType::Item => self.logic.world.items[id].is_hidden(),
            ContentType::Block => self.logic.world.blocks[id].is_hidden(
                &self.logic.state.rules.borrow(),
                Some(self.visibility),
                self.advanced_launch_pad_unlocked,
            ),
            ContentType::Liquid => self.logic.world.liquids[id].is_hidden(),
            ContentType::Status => self.logic.units.status_effects[id].is_hidden(),
            ContentType::Unit => self.logic.units.unit_types[&key.id].is_hidden(),
            ContentType::Weather => self.logic.weather.definitions[id].is_hidden(),
            ContentType::Sector => self.presets.all[id].is_hidden(),
            ContentType::Planet => self.planets.all[id].is_hidden(),
            ContentType::Team => self.logic.world.team_entries.resolve(&self.registry.team_entry_reference(key.id)).is_hidden(),
            _ => unreachable!("Database keys refer to canonical UnlockableContent"),
        }
    }

    pub fn banned(&self, key: ContentKey) -> bool {
        match key.content_type {
            ContentType::Block => {
                self.logic.world.blocks[key.id as usize].is_banned(&self.logic.state.rules.borrow())
            }
            // UnitType.isBanned delegates to Rules.isBanned(UnitType).
            ContentType::Unit => self.logic.state.rules.borrow().is_unit_banned(&self.logic.units.unit_type_ref(key.id)),
            _ => false,
        }
    }

    pub fn unlocked(&self, key: ContentKey) -> bool {
        (!self.logic.state.is_campaign() && !self.logic.state.is_menu())
            || self.content(key).unlocked_rules(
                self.logic.network_client,
                &self.logic.state.rules.borrow().researched,
            )
    }

    pub fn patched(&self, key: ContentKey) -> bool {
        let target = self.bind(key);
        self.logic.state.is_game() && self.logic.state.data.borrow().is_patched(&target)
    }

    pub fn hidden_value(&self, value: &ContentValue) -> bool {
        match value {
            ContentValue::Item(reference) => self.logic.world.items.resolve(reference).is_hidden(),
            ContentValue::Liquid(reference) => self.logic.world.liquids.resolve(reference).is_hidden(),
            ContentValue::Status(reference) => self.logic.units.status_effects.resolve(reference).is_hidden(),
            ContentValue::Block(reference) => self.logic.world.resolve_block(reference).is_hidden(
                &self.logic.state.rules.borrow(),
                Some(self.visibility),
                self.advanced_launch_pad_unlocked,
            ),
            ContentValue::Weather(reference) => crate::type_::Weather::resolve(&self.logic.weather.definitions, reference).is_hidden(),
            ContentValue::TeamEntry(reference) => self.logic.world.team_entries.resolve(reference).is_hidden(),
            ContentValue::Unit(reference) => self.logic.units.resolve_unit_type(reference).is_hidden(),
            ContentValue::Other(key) => self.hidden(*key),
        }
    }

    pub fn banned_value(&self, value: &ContentValue) -> bool {
        match value {
            ContentValue::Block(reference) => self.logic.world.resolve_block(reference).is_banned(&self.logic.state.rules.borrow()),
            ContentValue::Item(_) | ContentValue::Liquid(_) | ContentValue::Status(_) => false,
            ContentValue::Weather(_) => false,
            ContentValue::TeamEntry(_) => false,
            ContentValue::Unit(reference) => self.logic.state.rules.borrow().is_unit_banned(reference),
            ContentValue::Other(key) => self.banned(*key),
        }
    }

    pub fn unlocked_value(&self, value: &ContentValue) -> bool {
        (!self.logic.state.is_campaign() && !self.logic.state.is_menu())
            || self.content_value(value).unlocked_rules(
                self.logic.network_client,
                &self.logic.state.rules.borrow().researched,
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

    pub fn active_tab(&self, tabs: &[ContentValue]) -> Option<ContentValue> {
        let state = &self.logic.state;
        let planet = |id| ContentValue::Other(ContentKey {
            content_type: ContentType::Planet,
            id,
        });
        if state.is_campaign() {
            let sector_tab = planet(state.get_planet());
            if tabs.contains(&sector_tab) {
                return Some(sector_tab);
            }
        }
        if state.is_game() {
            let rules_tab = planet(state.rules.borrow().planet);
            if tabs.contains(&rules_tab) {
                return Some(rules_tab);
            }
        }
        None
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
