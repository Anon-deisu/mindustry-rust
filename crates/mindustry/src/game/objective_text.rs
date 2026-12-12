// Source: core/src/mindustry/game/MapObjectives.java (text)
// Source: core/src/mindustry/ui/fragments/HudFragment.java (objective status)
use super::{GameState, GameStats, MapObjectiveContext};
use crate::{
    ContentId, TeamId,
    content::ContentRegistry,
    core::{Logic, World},
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
    entities::UnitWorld,
    ui::{Bundle, fonts::ContentIcons},
};

/// The original membership and bodies remain installed in Rules. Only its Seq
/// handle is shared while Timer text mutates the original objective body.
pub fn hud_objective_texts<'a>(
    logic: &mut Logic,
    registry: &ContentRegistry,
    bundle: &Bundle,
    icons: &ContentIcons,
    current_locale: &str,
    extra_localized_name: impl Fn(ContentKey) -> &'a str,
) -> Vec<String> {
    let rules = logic.state.rules.borrow();
    if rules.mission.as_deref().is_some_and(|mission| !mission.is_empty()) {
        return Vec::new();
    }
    let mut objectives = super::MapObjectives::from_membership(rules.objectives.membership());
    drop(rules);
    let context = ObjectiveTextContext {
        world: &logic.world,
        units: &logic.units,
        weather: &logic.weather.definitions,
        state: &logic.state,
        registry,
        bundle,
        icons,
        current_locale,
        extra_localized_name,
    };
    let mut texts = Vec::new();
    let mut cursor = 0;
    while cursor < objectives.membership().len() {
        let index = cursor;
        cursor += 1;
        if !objectives.qualified(index) {
            continue;
        }
        let reference = objectives.get_ref(index as i32).unwrap();
        let mut objective = reference.borrow_mut();
        if objective.hidden {
            continue;
        }
        if let Some(text) = objective.kind.text(&context) {
            if !text.is_empty() {
                texts.push(crate::ui::format::format_icons(&text, icons));
            }
        }
    }
    texts
}

pub struct ObjectiveTextContext<'a, F> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub weather: &'a [crate::type_::Weather],
    pub state: &'a GameState,
    pub registry: &'a ContentRegistry,
    pub bundle: &'a Bundle,
    pub icons: &'a ContentIcons,
    pub current_locale: &'a str,
    pub extra_localized_name: F,
}
impl<'context, 'extra: 'context, F: Fn(ContentKey) -> &'extra str> MapObjectiveContext
    for ObjectiveTextContext<'context, F>
{
    fn core_items(&self, item: &crate::type_::ItemRef) -> i32 {
        self.state
            .teams
            .cores(self.state.rules.borrow().default_team)
            .first()
            .map_or(0, |core| {
                self.world
                    .resolve_building_ref(self.units, core, None)
                    .items
                    .as_ref()
                    .unwrap()
                    .get(item)
            })
    }
    fn stats(&self) -> &GameStats {
        &self.state.stats
    }
    fn unit_count(&self, unit: ContentId) -> i32 {
        self.state
            .teams
            .get(self.state.rules.borrow().default_team)
            .map_or(0, |team| team.count_type(unit))
    }
    fn timer_multiplier(&self) -> f32 {
        self.state.rules.borrow().objective_timer_multiplier
    }
    fn building_at(&self, x: i32, y: i32) -> Option<(TeamId, ContentRef)> {
        self.world
            .build(x, y)
            .map(|building| (building.team, building.block.clone()))
    }
    fn content_emoji(&self, content: &ContentValue) -> &str {
        let name = match content {
            ContentValue::Item(reference) => &self.world.items.resolve(reference).name,
            ContentValue::Liquid(reference) => &self.world.liquids.resolve(reference).name,
            ContentValue::Status(reference) => &self.units.status_effects.resolve(reference).name,
            ContentValue::Block(reference) => &self.world.resolve_block(reference).name,
            ContentValue::Unit(reference) => reference.declared_name(),
            ContentValue::Weather(reference) => reference.declared_name(),
            ContentValue::TeamEntry(reference) => &self.world.team_entries.resolve(reference).name,
            ContentValue::Other(key) => self.registry.name(key.content_type, key.id).unwrap(),
        };
        self.icons.unicode_str(name)
    }
    fn content_localized_name(&self, content: &ContentValue) -> &str {
        match content {
            ContentValue::Item(reference) => &self.world.items.resolve(reference).localized_name,
            ContentValue::Liquid(reference) => &self.world.liquids.resolve(reference).localized_name,
            ContentValue::Status(reference) => &self.units.status_effects.resolve(reference).localized_name,
            ContentValue::Block(reference) => &self.world.resolve_block(reference).localized_name,
            ContentValue::Unit(reference) => &self.units.resolve_unit_type(reference).localized_name,
            ContentValue::Weather(reference) => &crate::type_::Weather::resolve(self.weather, reference).localized_name,
            ContentValue::TeamEntry(reference) => &self.world.team_entries.resolve(reference).localized_name,
            ContentValue::Other(content) => match content.content_type {
                ContentType::Item => &self.world.items[content.id as usize].localized_name,
                ContentType::Liquid => &self.world.liquids[content.id as usize].localized_name,
                ContentType::Status => &self.units.status_effects[content.id as usize].localized_name,
                ContentType::Weather => &self.weather[content.id as usize].localized_name,
                _ => (self.extra_localized_name)(*content),
            },
        }
    }
    fn map_locale(&self, key: &str) -> Option<&str> {
        self.state
            .map_locales
            .get(self.current_locale)
            .and_then(|entries| entries.get(key))
            .or_else(|| {
                self.state
                    .map_locales
                    .get("en")
                    .and_then(|entries| entries.get(key))
            })
            .map(String::as_str)
    }
    fn bundle_text(&self, key: &str) -> String {
        self.bundle.get(key).map(str::to_owned).unwrap_or_else(|| format!("???{key}???"))
    }
    fn format(&self, key: &str, args: &[String]) -> String {
        self.format_raw(&self.bundle_text(key), args).unwrap()
    }
    fn format_raw(&self, template: &str, args: &[String]) -> Result<String, String> {
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        self.bundle.format_string(template, &args)
    }
}
