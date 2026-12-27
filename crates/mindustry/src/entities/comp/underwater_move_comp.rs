// Source: core/src/mindustry/entities/comp/UnderwaterMoveComp.java
//
// This component has no constructor family in the 6.3a UnitTypes.java source.
// Keep it independent from WaterMoveComp; the generated source may select it
// for a custom entity even though the stock units do not.
use crate::TeamId;

/// The draw operation submitted by `UnderwaterMoveComp.draw`.
///
/// Java calls `Drawf.underwater(() -> type.draw(self()))`.  A draw plan keeps
/// that delayed wrapper explicit without inventing a stock unit that owns this
/// component.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnderwaterDrawPlan {
    pub type_name: String,
    pub underwater_wrapper: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnderwaterMoveComp {
    pub type_name: String,
}

impl UnderwaterMoveComp {
    /// PhysicsProcess.layerUnderwater in the Java source.
    pub const LAYER_UNDERWATER: i32 = 3;

    pub fn new(type_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
        }
    }

    /// Mirrors `Drawf.underwater(() -> type.draw(self()))`.
    pub fn draw(&self) -> UnderwaterDrawPlan {
        UnderwaterDrawPlan {
            type_name: self.type_name.clone(),
            underwater_wrapper: true,
        }
    }

    pub const fn collision_layer(&self) -> i32 {
        Self::LAYER_UNDERWATER
    }

    /// Java is explicitly `false && type.hittable(self())`.
    pub const fn hittable(&self) -> bool {
        false
    }

    /// Java is explicitly `false && type.targetable(self(), targeter)`.
    pub const fn targetable(&self, _targeter: TeamId) -> bool {
        false
    }
}
