// Source: core/src/mindustry/game/Teams.java (TeamData.updateCount/countType)
use crate::ContentId;
use std::{cell::RefCell, rc::Rc};

pub type TeamUnitCountRef = Rc<RefCell<TeamUnitCount>>;
pub type TeamUnitCounts = [TeamUnitCountRef; 256];

/// Shared by TeamData and UnitWorld; the authoritative count includes carried units.
#[derive(Debug, Default)]
pub struct TeamUnitCount {
    pub unit_count: i32,
    pub type_counts: Vec<i32>,
    pub(crate) count_owner: super::teams::TeamOwner<Vec<i32>>,
}

impl TeamUnitCount {
    /// Teams.updateTeamStats resets this store before recursively counting live payloads.
    pub fn begin_stats_update(&mut self) {
        self.unit_count = 0;
        self.type_counts.fill(0);
    }

    pub fn update_count(
        &mut self,
        unit_type: Option<ContentId>,
        amount: i32,
        content_unit_count: usize,
    ) {
        let Some(unit_type) = unit_type else {
            return;
        };
        self.unit_count = self.unit_count.wrapping_add(amount).max(0);
        if self.type_counts.len() <= unit_type as usize {
            if let Some(previous) = self.count_owner.detach() {
                previous.replace(Some(self.type_counts.clone()));
            }
            self.type_counts.resize(content_unit_count, 0);
        }
        let count = &mut self.type_counts[unit_type as usize];
        *count = count.wrapping_add(amount).max(0);
    }

    pub fn count_type(&self, unit_type: ContentId) -> i32 {
        self.type_counts
            .get(unit_type as usize)
            .copied()
            .unwrap_or(0)
    }
}
