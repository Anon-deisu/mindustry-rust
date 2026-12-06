// Source: core/src/mindustry/entities/UnitSorts.java
use super::Unit;
use crate::{
    ctype::ContentRef,
    arc::math::Mathf,
    world::{Block, Building},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum UnitSort {
    #[default]
    Closest,
    Farthest,
    Strongest,
    Weakest,
    MostArmor,
    LeastArmor,
    MostShield,
    LeastShield,
    Grouped {
        distance_weight: f32,
    },
}
impl UnitSort {
    pub const GROUPED: Self = Self::Grouped {
        distance_weight: 0.003,
    };
    pub fn grouped(distance_weight: f32) -> Self {
        Self::Grouped { distance_weight }
    }
    pub fn cost(&self, unit: &Unit, x: f32, y: f32, clustered: f32) -> f32 {
        let distance = Mathf::dst2(unit.x, unit.y, x, y);
        match self {
            Self::Closest => distance,
            Self::Farthest => -distance,
            Self::Strongest => -unit.max_health + distance / 6400.0,
            Self::Weakest => unit.max_health + distance / 6400.0,
            Self::MostArmor => -unit.shield_comp.armor + distance / 6400.0,
            Self::LeastArmor => unit.shield_comp.armor + distance / 6400.0,
            Self::MostShield => -unit.shield_comp.shield + distance / 6400.0,
            Self::LeastShield => unit.shield_comp.shield + distance / 6400.0,
            Self::Grouped { distance_weight } => {
                -clustered
                    + if *distance_weight > 0.0 {
                        Mathf::sqrt(distance) * distance_weight
                    } else {
                        0.0
                    }
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub enum BuildingPriority {
    #[default]
    Default,
    Water,
}
impl BuildingPriority {
    pub fn cost(self, building: &Building, block: &Block, water: &ContentRef) -> f32 {
        block.priority
            + if matches!(self, Self::Water)
                && building
                    .liquids
                    .as_ref()
                    .is_some_and(|liquids| liquids.get(water) > 5.0)
            {
                10.0
            } else {
                0.0
            }
    }
}
