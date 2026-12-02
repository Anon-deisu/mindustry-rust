// Source: core/src/mindustry/logic/RadarTarget.java
use crate::TeamId;
pub trait RadarUnit {
    fn team(&self) -> TeamId;
    fn is_player(&self) -> bool;
    fn can_shoot(&self) -> bool;
    fn is_flying(&self) -> bool;
    fn is_boss(&self) -> bool;
    fn is_grounded(&self) -> bool;
    fn x(&self) -> f32;
    fn y(&self) -> f32;
    fn health(&self) -> f32;
    fn shield(&self) -> f32;
    fn armor(&self) -> f32;
    fn max_health(&self) -> f32;
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RadarTarget {
    Any,
    Enemy,
    Ally,
    Player,
    Attacker,
    Flying,
    Boss,
    Ground,
}
impl RadarTarget {
    pub const ALL: &'static [Self] = &[
        Self::Any,
        Self::Enemy,
        Self::Ally,
        Self::Player,
        Self::Attacker,
        Self::Flying,
        Self::Boss,
        Self::Ground,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Enemy => "enemy",
            Self::Ally => "ally",
            Self::Player => "player",
            Self::Attacker => "attacker",
            Self::Flying => "flying",
            Self::Boss => "boss",
            Self::Ground => "ground",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|v| v.name() == name)
    }
    pub fn test(self, team: TeamId, other: &impl RadarUnit) -> bool {
        match self {
            Self::Any => true,
            Self::Enemy => team != other.team() && other.team() != 0,
            Self::Ally => team == other.team(),
            Self::Player => other.is_player(),
            Self::Attacker => other.can_shoot(),
            Self::Flying => other.is_flying(),
            Self::Boss => other.is_boss(),
            Self::Ground => other.is_grounded(),
        }
    }
}
