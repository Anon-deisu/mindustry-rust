// Source: core/src/mindustry/game/MapObjectives.java
use super::{GameStats, objective_markers::ObjectiveMarker};
use crate::{
    ContentId, TeamId,
    ctype::{ContentKey, ContentType},
};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub enum MapObjectiveKind {
    Research {
        content: ContentKey,
    },
    Produce {
        content: ContentKey,
    },
    Item {
        item: ContentId,
        amount: i32,
    },
    CoreItem {
        item: ContentId,
        amount: i32,
    },
    BuildCount {
        block: ContentId,
        count: i32,
    },
    UnitCount {
        unit: ContentId,
        count: i32,
    },
    DestroyUnits {
        count: i32,
    },
    Timer {
        text: Option<String>,
        duration: f32,
        countup: f32,
    },
    DestroyBlock {
        x: i32,
        y: i32,
        team: TeamId,
        block: ContentId,
    },
    DestroyBlocks {
        positions: Vec<(i32, i32)>,
        team: TeamId,
        block: ContentId,
    },
    DestroyCore,
    CommandMode,
    Flag {
        flag: String,
        text: Option<String>,
    },
}
impl MapObjectiveKind {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Research { .. } => "Research",
            Self::Produce { .. } => "Produce",
            Self::Item { .. } => "Item",
            Self::CoreItem { .. } => "CoreItem",
            Self::BuildCount { .. } => "BuildCount",
            Self::UnitCount { .. } => "UnitCount",
            Self::DestroyUnits { .. } => "DestroyUnits",
            Self::Timer { .. } => "Timer",
            Self::DestroyBlock { .. } => "DestroyBlock",
            Self::DestroyBlocks { .. } => "DestroyBlocks",
            Self::DestroyCore => "DestroyCore",
            Self::CommandMode => "CommandMode",
            Self::Flag { .. } => "Flag",
        }
    }
    pub fn update(&mut self, context: &impl MapObjectiveUpdateContext, delta: f32) -> bool {
        match self {
            Self::Research { content } | Self::Produce { content } => context.unlocked(*content),
            Self::Item { item, amount } => context.core_items(*item) >= *amount,
            Self::CoreItem { item, amount } => {
                context
                    .stats()
                    .core_item_count
                    .get(item)
                    .copied()
                    .unwrap_or(0)
                    >= *amount
            }
            Self::BuildCount { block, count } => context.stats().get_placed(*block) >= *count,
            Self::UnitCount { unit, count } => context.unit_count(*unit) >= *count,
            Self::DestroyUnits { count } => context.stats().enemy_units_destroyed >= *count,
            Self::Timer {
                duration, countup, ..
            } => {
                *countup += delta;
                *countup >= *duration * context.timer_multiplier()
            }
            Self::DestroyBlock { x, y, team, block } => {
                context.building_at(*x, *y) != Some((*team, *block))
            }
            Self::DestroyBlocks {
                positions,
                team,
                block,
            } => positions
                .iter()
                .all(|&(x, y)| context.building_at(x, y) != Some((*team, *block))),
            Self::DestroyCore => context.wave_core_count() == 0,
            Self::CommandMode => context.headless() || context.selected_commanded_unit(),
            Self::Flag { flag, .. } => context.flags().contains(flag),
        }
    }
    pub fn reset(&mut self) {
        if let Self::Timer { countup, .. } = self {
            *countup = 0.0;
        }
    }
    pub fn text(&mut self, context: &impl MapObjectiveContext) -> Option<String> {
        let format_content = |key: &str, content: ContentKey, prefix: Vec<String>| {
            let mut args = prefix;
            args.push(format!("{} ", context.content_emoji(content)));
            args.push(context.content_localized_name(content).to_owned());
            context.format(key, &args)
        };
        Some(match self {
            Self::Research { content } => format_content("objective.research", *content, vec![]),
            Self::Produce { content } => format_content("objective.produce", *content, vec![]),
            Self::Item { item, amount } => format_content(
                "objective.item",
                ContentKey {
                    content_type: ContentType::Item,
                    id: *item,
                },
                vec![context.core_items(*item).to_string(), amount.to_string()],
            ),
            Self::CoreItem { item, amount } => format_content(
                "objective.coreitem",
                ContentKey {
                    content_type: ContentType::Item,
                    id: *item,
                },
                vec![
                    context
                        .stats()
                        .core_item_count
                        .get(item)
                        .copied()
                        .unwrap_or(0)
                        .to_string(),
                    amount.to_string(),
                ],
            ),
            Self::BuildCount { block, count } => format_content(
                "objective.build",
                ContentKey {
                    content_type: ContentType::Block,
                    id: *block,
                },
                vec![
                    count
                        .wrapping_sub(context.stats().get_placed(*block))
                        .to_string(),
                ],
            ),
            Self::UnitCount { unit, count } => format_content(
                "objective.buildunit",
                ContentKey {
                    content_type: ContentType::Unit,
                    id: *unit,
                },
                vec![count.wrapping_sub(context.unit_count(*unit)).to_string()],
            ),
            Self::DestroyUnits { count } => context.format(
                "objective.destroyunits",
                &[count
                    .wrapping_sub(context.stats().enemy_units_destroyed)
                    .to_string()],
            ),
            Self::Timer {
                text,
                duration,
                countup,
            } => {
                let template = text.as_mut()?;
                let seconds = ((*duration * context.timer_multiplier() - *countup) / 60.0) as i32;
                let minutes = seconds / 60;
                let seconds = seconds % 60;
                let time = if minutes > 0 {
                    format!("{minutes}:{}{seconds}", if seconds < 10 { "0" } else { "" })
                } else {
                    seconds.to_string()
                };
                if let Some(key) = template.strip_prefix('@') {
                    if let Some(localized) = context.map_locale(key) {
                        // MapLocales.getFormatted replaces '@', not bundle's brace formatter.
                        return Some(localized.replacen('@', &time, 1));
                    }
                    context.format(
                        if key == "objective.enemyescelating" {
                            "objective.enemyescalating"
                        } else {
                            key
                        },
                        &[time],
                    )
                } else {
                    match context.format_raw(template, &[time]) {
                        Ok(text) => text,
                        Err(_) => {
                            template.clear();
                            return None;
                        }
                    }
                }
            }
            Self::DestroyBlock { block, .. } => format_content(
                "objective.destroyblock",
                ContentKey {
                    content_type: ContentType::Block,
                    id: *block,
                },
                vec![],
            ),
            Self::DestroyBlocks {
                positions,
                team,
                block,
            } => {
                let progress = positions
                    .iter()
                    .filter(|&&(x, y)| context.building_at(x, y) != Some((*team, *block)))
                    .count();
                format_content(
                    "objective.destroyblocks",
                    ContentKey {
                        content_type: ContentType::Block,
                        id: *block,
                    },
                    vec![progress.to_string(), positions.len().to_string()],
                )
            }
            Self::DestroyCore => context.format("objective.destroycore", &[]),
            Self::CommandMode => context.format("objective.command", &[]),
            Self::Flag { text, .. } => {
                let text = text.as_ref()?;
                if let Some(key) = text.strip_prefix('@') {
                    context
                        .map_locale(key)
                        .map(str::to_owned)
                        .unwrap_or_else(|| context.format(key, &[]))
                } else {
                    text.clone()
                }
            }
        })
    }
}

#[derive(Clone, Debug)]
pub struct MapObjective {
    pub kind: MapObjectiveKind,
    pub hidden: bool,
    pub details: Option<String>,
    pub completion_logic_code: Option<String>,
    pub flags_added: Vec<String>,
    pub flags_removed: Vec<String>,
    pub markers: Vec<ObjectiveMarker>,
    pub parents: Vec<usize>,
    pub editor_x: i32,
    pub editor_y: i32,
    completed: bool,
    dep_finished: bool,
}
impl MapObjective {
    pub fn new(kind: MapObjectiveKind) -> Self {
        Self {
            kind,
            hidden: false,
            details: None,
            completion_logic_code: None,
            flags_added: Vec::new(),
            flags_removed: Vec::new(),
            markers: Vec::new(),
            parents: Vec::with_capacity(2),
            editor_x: -999,
            editor_y: -999,
            completed: false,
            dep_finished: false,
        }
    }
    pub fn is_completed(&self) -> bool {
        self.completed
    }
    pub fn set_completed_from_save(&mut self, value: bool) {
        self.completed = value;
    }
    pub fn type_name_key(&self) -> String {
        format!("objective.{}.name", self.kind.type_name().to_lowercase())
    }
}

#[derive(Clone, Debug, Default)]
pub struct MapObjectives {
    all: Vec<MapObjective>,
}
impl MapObjectives {
    pub fn new(all: Vec<MapObjective>) -> Self {
        Self { all }
    }
    pub fn all(&self) -> &[MapObjective] {
        &self.all
    }
    pub fn get(&self, index: i32) -> Option<&MapObjective> {
        self.all.get(index as usize)
    }
    pub fn get_mut(&mut self, index: i32) -> Option<&mut MapObjective> {
        self.all.get_mut(index as usize)
    }
    pub fn add(&mut self, objective: MapObjective) -> usize {
        let index = self.all.len();
        self.all.push(objective);
        index
    }
    pub fn clear(&mut self) {
        self.all.clear();
    }
    pub fn qualified(&mut self, index: usize) -> bool {
        if self.all[index].completed {
            return false;
        }
        if self.all[index].dep_finished {
            return true;
        }
        if self.all[index]
            .parents
            .iter()
            .all(|&parent| self.all[parent].completed)
        {
            self.all[index].dep_finished = true;
            true
        } else {
            false
        }
    }
    pub fn any(&mut self) -> bool {
        (0..self.all.len()).any(|index| self.qualified(index))
    }
    pub fn running(&mut self) -> Vec<usize> {
        (0..self.all.len())
            .filter(|&index| self.qualified(index))
            .collect()
    }
    pub fn update(
        &mut self,
        context: &mut impl MapObjectiveUpdateContext,
        delta: f32,
        client: bool,
    ) {
        for index in 0..self.all.len() {
            if self.qualified(index) && self.all[index].kind.update(context, delta) && !client {
                context.broadcast_completion(index);
                self.complete(index, context);
            }
        }
    }
    pub fn complete(&mut self, index: usize, context: &mut impl MapObjectiveUpdateContext) {
        let objective = &mut self.all[index];
        for flag in &objective.flags_removed {
            context.flags_mut().remove(flag);
        }
        context
            .flags_mut()
            .extend(objective.flags_added.iter().cloned());
        objective.completed = true;
        context.run_logic_script(objective.completion_logic_code.as_deref());
    }
}

pub trait MapObjectiveUpdateContext {
    fn unlocked(&self, content: ContentKey) -> bool;
    fn core_items(&self, item: ContentId) -> i32;
    fn stats(&self) -> &GameStats;
    fn unit_count(&self, unit: ContentId) -> i32;
    fn timer_multiplier(&self) -> f32;
    fn building_at(&self, x: i32, y: i32) -> Option<(TeamId, ContentId)>;
    fn wave_core_count(&self) -> usize;
    fn headless(&self) -> bool;
    fn selected_commanded_unit(&self) -> bool;
    fn flags(&self) -> &HashSet<String>;
    fn flags_mut(&mut self) -> &mut HashSet<String>;
    fn broadcast_completion(&mut self, index: usize);
    fn run_logic_script(&mut self, script: Option<&str>);
}

pub trait MapObjectiveContext {
    fn core_items(&self, item: ContentId) -> i32;
    fn stats(&self) -> &GameStats;
    fn unit_count(&self, unit: ContentId) -> i32;
    fn timer_multiplier(&self) -> f32;
    fn building_at(&self, x: i32, y: i32) -> Option<(TeamId, ContentId)>;
    fn content_emoji(&self, content: ContentKey) -> &str;
    fn content_localized_name(&self, content: ContentKey) -> &str;
    fn map_locale(&self, key: &str) -> Option<&str>;
    fn format(&self, key: &str, args: &[String]) -> String;
    fn format_raw(&self, template: &str, args: &[String]) -> Result<String, String>;
}
