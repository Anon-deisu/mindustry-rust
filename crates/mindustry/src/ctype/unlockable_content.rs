// Source: core/src/mindustry/ctype/UnlockableContent.java
use super::{ContentKey, ContentType, ContentValue, MappableContent, ModOrigin};
use crate::ContentId;
use crate::game::rules_collections::RuleSet;
use crate::graphics::draw::{RegionSource, TextureRegion};
use crate::world::meta::Stats;
use std::collections::{HashMap, HashSet};

/// Runtime state formerly read from Vars/Core. The owner persists settings and emits unlock events.
pub trait UnlockContext {
    fn is_campaign(&self) -> bool;
    fn is_client(&self) -> bool;
    fn is_researched(&self, content: &ContentValue) -> bool;
    fn store_unlocked(&mut self, key: &str, unlocked: bool);
    fn on_unlock(&mut self, content: ContentValue);
}

/// Binds progression queries to the real game state and Arc settings service.
pub struct RuntimeUnlockContext<'a, F: FnMut(ContentValue)> {
    pub state: &'a crate::game::GameState,
    pub network_client: bool,
    pub settings: &'a mut crate::arc::settings::Settings,
    pub unlocked_event: F,
}
impl<F: FnMut(ContentValue)> UnlockContext for RuntimeUnlockContext<'_, F> {
    fn is_campaign(&self) -> bool {
        self.state.is_campaign()
    }
    fn is_client(&self) -> bool {
        self.network_client
    }
    fn is_researched(&self, content: &ContentValue) -> bool {
        self.state.rules.borrow().researched.contains(content)
    }
    fn store_unlocked(&mut self, key: &str, unlocked: bool) {
        self.settings
            .put(key, crate::arc::settings::SettingValue::Bool(unlocked));
    }
    fn on_unlock(&mut self, content: ContentValue) {
        (self.unlocked_event)(content);
    }
}

#[derive(Clone, Debug)]
pub struct UnlockableContent {
    pub mappable: MappableContent,
    pub stats: Stats,
    pub localized_name: String,
    pub description: Option<String>,
    pub details: Option<String>,
    pub credit: Option<String>,
    pub always_unlocked: bool,
    pub inline_description: bool,
    pub hide_details: bool,
    pub hide_database: bool,
    pub generate_icons: bool,
    pub selection_size: f32,
    pub ui_icon: Option<TextureRegion>,
    pub full_icon: Option<TextureRegion>,
    pub full_override: String,
    pub all_database_tabs: bool,
    pub shown_planets: HashSet<ContentId>,
    pub database_tabs: HashSet<ContentValue>,
    pub database_category: Option<String>,
    pub database_tag: Option<String>,
    pub tech_node: Option<crate::content::TechNodeRef>,
    pub tech_nodes: Vec<crate::content::TechNodeRef>,
    unlocked: std::cell::Cell<bool>,
}

impl UnlockableContent {
    pub fn new(id: ContentId, content_type: ContentType, name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            mappable: MappableContent::new(id, content_type, name.clone()),
            stats: Stats::default(),
            localized_name: name,
            description: None,
            details: None,
            credit: None,
            always_unlocked: false,
            inline_description: true,
            hide_details: true,
            hide_database: false,
            generate_icons: true,
            selection_size: 24.0,
            ui_icon: None,
            full_icon: None,
            full_override: String::new(),
            all_database_tabs: false,
            shown_planets: HashSet::new(),
            database_tabs: HashSet::new(),
            database_category: None,
            database_tag: None,
            tech_node: None,
            tech_nodes: Vec::new(),
            unlocked: std::cell::Cell::new(false),
        }
    }

    pub fn load_localization(&mut self, bundle: &HashMap<String, String>) {
        let prefix = format!("{}.{}", self.content_type, self.name);
        self.localized_name = bundle
            .get(&format!("{prefix}.name"))
            .cloned()
            .unwrap_or_else(|| self.name.clone());
        self.description = bundle.get(&format!("{prefix}.description")).cloned();
        self.details = bundle.get(&format!("{prefix}.details")).cloned();
        self.credit = bundle.get(&format!("{prefix}.credit")).cloned();
    }
    /// Mirrors the constructor's Core.bundle/Core.settings reads once those client services exist.
    pub fn load_services(
        &mut self,
        bundle: &crate::ui::Bundle,
        settings: Option<&crate::arc::settings::Settings>,
    ) {
        let prefix = format!("{}.{}", self.content_type, self.name);
        self.localized_name = bundle
            .get(&format!("{prefix}.name"))
            .map(str::to_owned)
            .unwrap_or_else(|| self.name.clone());
        self.description = bundle
            .get(&format!("{prefix}.description"))
            .map(str::to_owned);
        self.details = bundle.get(&format!("{prefix}.details")).map(str::to_owned);
        self.credit = bundle.get(&format!("{prefix}.credit")).map(str::to_owned);
        self.unlocked.set(settings.is_some_and(|settings| {
            settings.get_bool_or(&format!("{}-unlocked", self.name), false)
        }));
    }

    pub fn load_unlock_state(&mut self, settings: &HashMap<String, bool>) {
        self.unlocked.set(
            settings
                .get(&format!("{}-unlocked", self.name))
                .copied()
                .unwrap_or(false),
        );
    }
    /// Constructor settings lookup without requiring the graphical client's localization service.
    pub fn load_unlock_settings(&self, settings: &crate::arc::settings::Settings) {
        self.unlocked
            .set(settings.get_bool_or(&format!("{}-unlocked", self.name), false));
    }

    pub fn after_patch(&mut self) {
        self.stats = Stats::default();
    }

    pub fn post_init(&mut self) {
        if self.database_category.as_deref().is_none_or(str::is_empty) {
            self.database_category = Some(self.content_type.name().to_owned());
        }
        if self.database_tag.as_deref().is_none_or(str::is_empty) {
            self.database_tag = Some("default".to_owned());
        }
        for &id in &self.shown_planets {
            self.database_tabs.insert(ContentValue::Other(ContentKey {
                content_type: ContentType::Planet,
                id,
            }));
        }
    }

    /// Atlas lookup priority, including the source game's intentional missing-region fallbacks.
    pub fn full_icon_candidates(&self) -> [String; 6] {
        [
            self.full_override.clone(),
            format!("{}-{}-full", self.content_type, self.name),
            format!("{}-full", self.name),
            self.name.clone(),
            format!("{}-{}", self.content_type, self.name),
            format!("{}1", self.name),
        ]
    }
    pub fn ui_icon_name(&self) -> String {
        format!("{}-{}-ui", self.content_type, self.name)
    }
    pub fn load_icon(&mut self, atlas: &impl RegionSource) {
        let candidates = self.full_icon_candidates();
        let mut full = atlas.region(&candidates[5]);
        for candidate in candidates[..5].iter().rev() {
            if atlas.has_region(candidate) {
                full = atlas.region(candidate);
            }
        }
        let ui_name = self.ui_icon_name();
        self.ui_icon = Some(if atlas.has_region(&ui_name) {
            atlas.region(&ui_name)
        } else {
            full.clone()
        });
        self.full_icon = Some(full);
    }
    pub fn is_on_planet(&self, planet: Option<ContentId>, sun: ContentId) -> bool {
        planet.is_none()
            || planet == Some(sun)
            || self.shown_planets.is_empty()
            || self.shown_planets.contains(&planet.unwrap())
    }
    pub fn display_description(&self, format_mod: impl FnOnce(&str) -> String) -> Option<String> {
        match &self.minfo.origin {
            Some(ModOrigin::Mod { display_name, .. }) => Some(format!(
                "{}\n{}",
                self.description.as_deref().unwrap_or("null"),
                format_mod(display_name)
            )),
            _ => self.description.clone(),
        }
    }
    pub fn unlocked(&self, context: &impl UnlockContext) -> bool {
        self.always_unlocked
            || self.unlocked.get()
            || (context.is_client() && context.is_researched(&self.content_value()))
    }
    pub fn unlocked_host(&self, context: &impl UnlockContext) -> bool {
        if context.is_client() {
            self.always_unlocked || context.is_researched(&self.content_value())
        } else {
            self.unlocked.get() || self.always_unlocked
        }
    }
    pub fn unlocked_now(&self, context: &impl UnlockContext) -> bool {
        self.unlocked(context) || !context.is_campaign()
    }
    pub fn unlocked_now_host(&self, context: &impl UnlockContext) -> bool {
        !context.is_campaign() || self.unlocked_host(context)
    }
    pub fn unlocked_now_host_rules(
        &self,
        campaign: bool,
        client: bool,
        researched: &RuleSet<ContentValue>,
    ) -> bool {
        !campaign
            || self.always_unlocked
            || if client {
                researched.contains(&self.content_value())
            } else {
                self.unlocked.get()
            }
    }
    pub fn unlocked_now_rules(
        &self,
        campaign: bool,
        client: bool,
        researched: &RuleSet<ContentValue>,
    ) -> bool {
        !campaign
            || self.always_unlocked
            || self.unlocked.get()
            || (client && researched.contains(&self.content_value()))
    }
    pub fn unlocked_rules(&self, client: bool, researched: &RuleSet<ContentValue>) -> bool {
        self.always_unlocked || self.unlocked.get() || (client && researched.contains(&self.content_value()))
    }

    /// A Block's current value retains this original body, not its reusable ID.
    pub fn content_value(&self) -> ContentValue {
        if self.content_type == ContentType::Item {
            ContentValue::Item(self.reference())
        } else if self.content_type == ContentType::Liquid {
            ContentValue::Liquid(self.reference())
        } else if self.content_type == ContentType::Status {
            ContentValue::Status(self.reference())
        } else if self.content_type == ContentType::Block {
            ContentValue::Block(self.reference())
        } else if self.content_type == ContentType::Weather {
            ContentValue::Weather(self.reference())
        } else if self.content_type == ContentType::Team {
            ContentValue::TeamEntry(self.reference())
        } else if self.content_type == ContentType::Unit {
            ContentValue::Unit(self.reference())
        } else {
            ContentValue::Other(self.key())
        }
    }
    pub fn locked(&self, context: &impl UnlockContext) -> bool {
        !self.unlocked(context)
    }
    pub fn unlock(&self, context: &mut impl UnlockContext) {
        if !self.unlocked.get() && !self.always_unlocked {
            self.unlocked.set(true);
            context.store_unlocked(&format!("{}-unlocked", self.name), true);
            context.on_unlock(self.content_value());
        }
    }
    pub fn quiet_unlock(&self, context: &mut impl UnlockContext) {
        if !self.unlocked(context) {
            self.unlocked.set(true);
            context.store_unlocked(&format!("{}-unlocked", self.name), true);
        }
    }
    pub fn clear_unlock(&self, context: &mut impl UnlockContext) {
        if self.unlocked.get() {
            self.unlocked.set(false);
            context.store_unlocked(&format!("{}-unlocked", self.name), false);
        }
    }
}
impl std::ops::Deref for UnlockableContent {
    type Target = MappableContent;
    fn deref(&self) -> &MappableContent {
        &self.mappable
    }
}
impl std::ops::DerefMut for UnlockableContent {
    fn deref_mut(&mut self) -> &mut MappableContent {
        &mut self.mappable
    }
}
