// Source: core/src/mindustry/game/Objectives.java
use crate::{ContentId, ctype::ContentValue, ui::fonts::ContentIcons};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Objective {
    Research { content: ContentValue },
    Produce { content: ContentValue },
    SectorComplete { preset: ContentId },
    OnSector { preset: ContentId },
    OnPlanet { planet: ContentId },
}

impl Objective {
    pub fn complete(&self, context: &impl ObjectiveContext) -> bool {
        match self {
            Self::Research { content } | Self::Produce { content } => {
                context.unlocked_host(content)
            }
            Self::SectorComplete { preset } => {
                context.sector_has_save(*preset)
                    && context.sector_captured(*preset)
                    && context.sector_has_base(*preset)
            }
            Self::OnSector { preset } => context.sector_has_base(*preset),
            Self::OnPlanet { planet } => context.planet_has_base(*planet),
        }
    }
    pub fn display(&self, context: &impl ObjectiveContext, icons: &ContentIcons) -> String {
        let content_display = |content: &ContentValue| {
            format!(
                "{} {}",
                icons.unicode_str(context.content_name(content)),
                context.content_localized_name(content)
            )
        };
        match self {
            Self::Research { content } => {
                let visible = context
                    .research_parent(content)
                    .is_none_or(|parent| context.unlocked_host(&parent));
                context.format(
                    "requirement.research",
                    &if visible {
                        content_display(content)
                    } else {
                        "???".into()
                    },
                )
            }
            Self::Produce { content } => context.format(
                "requirement.produce",
                &if context.unlocked_host(content) {
                    content_display(content)
                } else {
                    "???".into()
                },
            ),
            Self::SectorComplete { preset } => context.format(
                "requirement.capture",
                context.sector_localized_name(*preset),
            ),
            Self::OnSector { preset } => context.format(
                "requirement.onsector",
                context.sector_localized_name(*preset),
            ),
            Self::OnPlanet { planet } => context.format(
                "requirement.onplanet",
                context.planet_localized_name(*planet),
            ),
        }
    }
    pub fn describe(&self, context: &impl ObjectiveContext) -> String {
        match self {
            Self::Research { content } => format!("research: {}", context.content_name(content)),
            Self::Produce { content } => format!("produce: {}", context.content_name(content)),
            Self::SectorComplete { preset } => {
                format!("sectorComplete: {}", context.sector_name(*preset))
            }
            Self::OnSector { preset } => format!("onSector: {}", context.sector_name(*preset)),
            Self::OnPlanet { planet } => format!("onPlanet: {}", context.planet_name(*planet)),
        }
    }
}

/// Read access to campaign content, progression and localization.
pub trait ObjectiveContext {
    fn unlocked_host(&self, content: &ContentValue) -> bool;
    fn research_parent(&self, content: &ContentValue) -> Option<ContentValue>;
    fn content_localized_name(&self, content: &ContentValue) -> String;
    fn content_name(&self, content: &ContentValue) -> &str;
    fn sector_has_save(&self, preset: ContentId) -> bool;
    fn sector_captured(&self, preset: ContentId) -> bool;
    fn sector_has_base(&self, preset: ContentId) -> bool;
    fn planet_has_base(&self, planet: ContentId) -> bool;
    fn sector_localized_name(&self, preset: ContentId) -> &str;
    fn planet_localized_name(&self, planet: ContentId) -> &str;
    fn sector_name(&self, preset: ContentId) -> &str;
    fn planet_name(&self, planet: ContentId) -> &str;
    fn format(&self, key: &str, argument: &str) -> String;
}
