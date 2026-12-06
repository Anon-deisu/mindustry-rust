// Source: core/src/mindustry/logic/LExecutor.java (SetRuleI)
use super::{LogicObject, LogicRule, VarRef};
use crate::{
    arc::{graphics::Color, math::Mathf},
    game::{GameState, rules::TeamRule},
};

/// The caller completes this result synchronously in the same instruction.
/// It is not an event or a task for a later frame.
pub enum SetRuleAction {
    Complete,
    MapArea { x: i32, y: i32, width: i32, height: i32 },
    RebuildPlacement,
}

pub fn run(
    state: &mut GameState,
    rule: LogicRule,
    value: &VarRef,
    params: &[VarRef; 4],
) -> SetRuleAction {
    match rule {
        LogicRule::CurrentWaveTime => {
            state.wavetime = Mathf::max(value.borrow().numf() * 60.0, 0.0);
        }
        LogicRule::WaveTimer => state.rules.borrow_mut().wave_timer = value.borrow().bool(),
        LogicRule::Waves => state.rules.borrow_mut().waves = value.borrow().bool(),
        LogicRule::Wave => state.wave = value.borrow().numi().max(1),
        LogicRule::WaveSpacing => state.rules.borrow_mut().wave_spacing = value.borrow().numf() * 60.0,
        LogicRule::WaveSending => state.rules.borrow_mut().wave_sending = value.borrow().bool(),
        LogicRule::AttackMode => state.rules.borrow_mut().attack_mode = value.borrow().bool(),
        LogicRule::EnemyCoreBuildRadius => {
            state.rules.borrow_mut().enemy_core_build_radius = value.borrow().numf() * 8.0;
        }
        LogicRule::DropZoneRadius => state.rules.borrow_mut().drop_zone_radius = value.borrow().numf() * 8.0,
        LogicRule::UnitCap => state.rules.borrow_mut().unit_cap = value.borrow().numi().max(0),
        LogicRule::MapArea => {
            let x = params[0].borrow().numi();
            let y = params[1].borrow().numi();
            let width = params[2].borrow().numi();
            let height = params[3].borrow().numi();
            return SetRuleAction::MapArea { x, y, width, height };
        }
        LogicRule::Lighting => state.rules.borrow_mut().lighting = value.borrow().bool(),
        LogicRule::CanGameOver => state.rules.borrow_mut().can_game_over = value.borrow().bool(),
        LogicRule::AmbientLight => state.rules.borrow_mut().ambient_light = Color::from_double(value.borrow().num()),
        LogicRule::UnitLight => state.rules.borrow_mut().unit_light = value.borrow().bool(),
        LogicRule::SolarMultiplier => {
            state.rules.borrow_mut().solar_multiplier = Mathf::max(value.borrow().numf(), 0.0);
        }
        LogicRule::DragMultiplier => {
            state.rules.borrow_mut().drag_multiplier = Mathf::max(value.borrow().numf(), 0.0);
        }
        LogicRule::Ban => {
            // Cloning this value retains the original content handle. Release the
            // variable borrow before the caller rebuilds the actual placement UI.
            let content = value.borrow().obj().cloned();
            match content {
                Some(LogicObject::Block(block)) => {
                    if state.rules.borrow_mut().banned_blocks.insert(block) {
                        return SetRuleAction::RebuildPlacement;
                    }
                }
                Some(LogicObject::UnitType(reference)) => {
                    state.rules.borrow_mut().banned_units.insert(reference);
                }
                _ => {}
            }
        }
        LogicRule::Unban => {
            let content = value.borrow().obj().cloned();
            match content {
                Some(LogicObject::Block(block)) => {
                    if state.rules.borrow_mut().banned_blocks.remove(&block) {
                        return SetRuleAction::RebuildPlacement;
                    }
                }
                Some(LogicObject::UnitType(reference)) => {
                    state.rules.borrow_mut().banned_units.remove(&reference);
                }
                _ => {}
            }
        }
        LogicRule::PauseDisabled => state.rules.borrow_mut().pause_disabled = value.borrow().bool(),
        LogicRule::MusicVolume => state.rules.borrow_mut().music_volume = Mathf::clamp(value.borrow().numf()),
        LogicRule::BuildSpeed => with_team(state, &params[0], value, |team, number| {
            team.build_speed_multiplier = Mathf::clamp_range(number, 0.001, 50.0);
        }),
        LogicRule::UnitHealth => with_team(state, &params[0], value, |team, number| {
            team.unit_health_multiplier = Mathf::max(number, 0.001);
        }),
        LogicRule::UnitBuildSpeed => with_team(state, &params[0], value, |team, number| {
            team.unit_build_speed_multiplier = Mathf::clamp_range(number, 0.0, 50.0);
        }),
        LogicRule::UnitMineSpeed => with_team(state, &params[0], value, |team, number| {
            team.unit_mine_speed_multiplier = Mathf::max(number, 0.0);
        }),
        LogicRule::UnitCost => with_team(state, &params[0], value, |team, number| {
            team.unit_cost_multiplier = Mathf::max(number, 0.0);
        }),
        LogicRule::UnitDamage => with_team(state, &params[0], value, |team, number| {
            team.unit_damage_multiplier = Mathf::max(number, 0.0);
        }),
        LogicRule::BlockHealth => with_team(state, &params[0], value, |team, number| {
            team.block_health_multiplier = Mathf::max(number, 0.001);
        }),
        LogicRule::BlockDamage => with_team(state, &params[0], value, |team, number| {
            team.block_damage_multiplier = Mathf::max(number, 0.0);
        }),
        LogicRule::RtsMinWeight => with_team(state, &params[0], value, |team, number| {
            team.rts_min_weight = number;
        }),
        LogicRule::RtsMinSquad => with_team(state, &params[0], value, |team, number| {
            team.rts_min_squad = number as i32;
        }),
    }
    SetRuleAction::Complete
}

fn with_team(
    state: &mut GameState,
    team: &VarRef,
    value: &VarRef,
    apply: impl FnOnce(&mut TeamRule, f32),
) {
    let team = team.borrow().team();
    if let Some(team) = team {
        let number = value.borrow().numf();
        apply(state.rules.borrow_mut().teams.get_mut(team), number);
    }
}
