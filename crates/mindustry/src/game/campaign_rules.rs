// Source: core/src/mindustry/game/CampaignRules.java
use super::{Difficulty, Rules};
use crate::TeamId;
use serde::{Deserialize, Serialize};

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

// Planet.saveRules uses the same prototype-based JsonIO writer for UBJSON.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CampaignRules {
    #[serde(skip_serializing_if = "is_default")]
    pub difficulty: Difficulty,
    #[serde(skip_serializing_if = "is_default")]
    pub fog: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub hide_spawns: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub sector_invasion: bool,
    #[serde(rename = "randomWaveAI", skip_serializing_if = "is_default")]
    pub random_wave_ai: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub legacy_launch_pads: bool,
    #[serde(rename = "rtsAI", skip_serializing_if = "is_default")]
    pub rts_ai: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub clear_sector_on_lose: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub pause_disabled: bool,
}

impl CampaignRules {
    /// `reset_controllers` resets non-player units of the supplied team.
    pub fn apply(
        &self,
        show_rts_ai_rule: bool,
        rules: &mut Rules,
        is_game: bool,
        mut reset_controllers: impl FnMut(TeamId),
    ) {
        if let Some(team) = self.apply_before_controller_reset(show_rts_ai_rule, rules, is_game) {
            reset_controllers(team);
        }
        self.apply_after_controller_reset(rules);
    }

    pub(crate) fn apply_before_controller_reset(
        &self,
        show_rts_ai_rule: bool,
        rules: &mut Rules,
        is_game: bool,
    ) -> Option<TeamId> {
        rules.fog = self.fog;
        rules.static_fog = self.fog;
        rules.hide_spawns = self.hide_spawns;
        rules.random_wave_ai = self.random_wave_ai;
        rules.pause_disabled = self.pause_disabled;
        rules.objective_timer_multiplier = self.difficulty.wave_time_multiplier();
        let team_id = rules.wave_team;
        let rule = rules.teams.get_mut(team_id);
        if show_rts_ai_rule {
            let enabled = self.rts_ai && rules.attack_mode;
            let swapped = rule.rts_ai != enabled;
            rule.rts_ai = enabled;
            rule.rts_max_squad = 15;
            if swapped && is_game {
                return Some(team_id);
            }
        }
        None
    }

    pub(crate) fn apply_after_controller_reset(&self, rules: &mut Rules) {
        let rule = rules.teams.get_mut(rules.wave_team);
        rule.block_health_multiplier = self.difficulty.enemy_health_multiplier();
        rule.unit_health_multiplier = self.difficulty.enemy_health_multiplier();
        rule.unit_cost_multiplier = 1.0 / self.difficulty.enemy_spawn_multiplier();
        rule.unit_build_speed_multiplier = self.difficulty.enemy_spawn_multiplier();
    }
}
