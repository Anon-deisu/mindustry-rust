// Source: core/src/mindustry/game/Gamemode.java
use super::{Rules, TeamRules};

/// Preset rule sets, in the same order as the Java enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gamemode {
    Survival,
    Sandbox,
    Attack,
    Pvp,
    Editor,
}

impl Gamemode {
    pub const ALL: [Self; 5] = [
        Self::Survival,
        Self::Sandbox,
        Self::Attack,
        Self::Pvp,
        Self::Editor,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Sandbox => "sandbox",
            Self::Attack => "attack",
            Self::Pvp => "pvp",
            Self::Editor => "editor",
        }
    }

    pub const fn hidden(self) -> bool {
        matches!(self, Self::Editor)
    }

    pub fn apply(self, rules: &mut Rules) -> &mut Rules {
        self.apply_fields(rules);
        self.apply_team(rules.wave_team, &mut rules.teams);
        rules
    }

    /// Map.applyRules builds a separate Rules object. Team.rules(), however,
    /// always resolves against the currently installed state.rules.teams.
    pub(crate) fn map_defaults(self, live_teams: &mut TeamRules) -> Rules {
        let mut rules = Rules::default();
        self.apply_fields(&mut rules);
        self.apply_team(rules.wave_team, live_teams);
        rules
    }

    fn apply_team(self, wave_team: crate::TeamId, teams: &mut TeamRules) {
        if self == Self::Attack {
            teams.get_mut(wave_team).infinite_resources = true;
        }
    }

    fn apply_fields(self, rules: &mut Rules) {
        match self {
            Self::Survival => {
                rules.wave_timer = true;
                rules.waves = true;
            }
            Self::Sandbox => {
                rules.infinite_resources = true;
                rules.allow_edit_rules = true;
                rules.waves = true;
                rules.wave_timer = false;
            }
            Self::Attack => {
                rules.attack_mode = true;
                rules.wave_timer = true;
                rules.wave_spacing = 2.0 * 60.0 * 60.0;
            }
            Self::Pvp => {
                rules.pvp = true;
                rules.enemy_core_build_radius = 600.0;
                rules.build_cost_multiplier = 1.0;
                rules.build_speed_multiplier = 1.0;
                rules.unit_build_speed_multiplier = 2.0;
                rules.attack_mode = true;
            }
            Self::Editor => {
                rules.infinite_resources = true;
                rules.instant_build = true;
                rules.editor = true;
                rules.waves = false;
                rules.wave_timer = false;
            }
        }
    }

    /// Inputs are the map's spawn count and distinct team count.
    pub fn valid(self, spawns: i32, teams: usize) -> bool {
        match self {
            Self::Survival => spawns > 0,
            Self::Attack | Self::Pvp => teams > 1,
            Self::Sandbox | Self::Editor => true,
        }
    }

    pub fn description_key(self) -> String {
        format!("mode.{}.description", self.name())
    }
    pub fn name_key(self) -> String {
        format!("mode.{}.name", self.name())
    }
}
