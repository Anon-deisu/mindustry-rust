// Source: core/src/mindustry/service/SStat.java
use super::{AchievementBook, AchievementContext, GameService};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum SStat {
    UnitsDestroyed,
    AttacksWon,
    PvpsWon,
    TimesLaunched,
    BlocksDestroyed,
    ItemsLaunched,
    ReactorsOverheated,
    MaxUnitActive,
    UnitTypesBuilt,
    UnitsBuilt,
    BossesDefeated,
    MaxPlayersServer,
    MapsMade,
    MapsPublished,
    MaxWavesSurvived,
    BlocksBuilt,
    MaxProduction,
    SectorsControlled,
    SchematicsCreated,
    BouldersDeconstructed,
    TotalCampaignItems,
}

impl SStat {
    pub const COUNT: usize = 21;
    pub const ALL: [Self; Self::COUNT] = [
        Self::UnitsDestroyed,
        Self::AttacksWon,
        Self::PvpsWon,
        Self::TimesLaunched,
        Self::BlocksDestroyed,
        Self::ItemsLaunched,
        Self::ReactorsOverheated,
        Self::MaxUnitActive,
        Self::UnitTypesBuilt,
        Self::UnitsBuilt,
        Self::BossesDefeated,
        Self::MaxPlayersServer,
        Self::MapsMade,
        Self::MapsPublished,
        Self::MaxWavesSurvived,
        Self::BlocksBuilt,
        Self::MaxProduction,
        Self::SectorsControlled,
        Self::SchematicsCreated,
        Self::BouldersDeconstructed,
        Self::TotalCampaignItems,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::UnitsDestroyed => "unitsDestroyed",
            Self::AttacksWon => "attacksWon",
            Self::PvpsWon => "pvpsWon",
            Self::TimesLaunched => "timesLaunched",
            Self::BlocksDestroyed => "blocksDestroyed",
            Self::ItemsLaunched => "itemsLaunched",
            Self::ReactorsOverheated => "reactorsOverheated",
            Self::MaxUnitActive => "maxUnitActive",
            Self::UnitTypesBuilt => "unitTypesBuilt",
            Self::UnitsBuilt => "unitsBuilt",
            Self::BossesDefeated => "bossesDefeated",
            Self::MaxPlayersServer => "maxPlayersServer",
            Self::MapsMade => "mapsMade",
            Self::MapsPublished => "mapsPublished",
            Self::MaxWavesSurvived => "maxWavesSurvived",
            Self::BlocksBuilt => "blocksBuilt",
            Self::MaxProduction => "maxProduction",
            Self::SectorsControlled => "sectorsControlled",
            Self::SchematicsCreated => "schematicsCreated",
            Self::BouldersDeconstructed => "bouldersDeconstructed",
            Self::TotalCampaignItems => "totalCampaignItems",
        }
    }
}

/// Mirrors the mutable fields on Java enum instances; owned per game service.
pub struct StatState {
    pending: [i32; SStat::COUNT],
    linked: [Option<Vec<super::Achievement>>; SStat::COUNT],
}
impl Default for StatState {
    fn default() -> Self {
        Self {
            pending: [0; SStat::COUNT],
            linked: std::array::from_fn(|_| None),
        }
    }
}
impl StatState {
    pub fn get(&self, stat: SStat, service: &impl GameService) -> i32 {
        service
            .get_stat(stat.name(), 0)
            .wrapping_add(self.pending[stat as usize])
    }
    pub fn add(&mut self, stat: SStat, amount: i32) {
        self.pending[stat as usize] = self.pending[stat as usize].wrapping_add(amount);
    }
    pub fn increment(&mut self, stat: SStat) {
        self.add(stat, 1);
    }
    pub fn max(
        &mut self,
        stat: SStat,
        amount: i32,
        service: &mut impl GameService,
        achievements: &mut AchievementBook,
        context: &AchievementContext<'_>,
    ) {
        if amount > self.get(stat, service) {
            self.set(stat, amount, service, achievements, context);
        }
    }
    pub fn set(
        &mut self,
        stat: SStat,
        amount: i32,
        service: &mut impl GameService,
        achievements: &mut AchievementBook,
        context: &AchievementContext<'_>,
    ) {
        self.pending[stat as usize] = 0;
        service.set_stat(stat.name(), amount);
        service.store_stats();
        if self.linked[stat as usize].is_none() {
            self.linked[stat as usize] = Some(
                super::Achievement::ALL
                    .into_iter()
                    .filter(|achievement| achievement.stat() == Some(stat))
                    .collect(),
            );
        }
        for &achievement in self.linked[stat as usize].as_ref().unwrap() {
            achievements.check_completion(achievement, self, service, context);
        }
    }
    pub fn flush(
        &mut self,
        stat: SStat,
        service: &mut impl GameService,
        achievements: &mut AchievementBook,
        context: &AchievementContext<'_>,
    ) {
        if self.pending[stat as usize] != 0 {
            let amount = self.get(stat, service);
            self.set(stat, amount, service, achievements, context);
        }
    }
    pub fn flush_all(
        &mut self,
        service: &mut impl GameService,
        achievements: &mut AchievementBook,
        context: &AchievementContext<'_>,
    ) {
        for stat in SStat::ALL {
            self.flush(stat, service, achievements, context);
        }
    }
}
