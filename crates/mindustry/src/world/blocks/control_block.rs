// Source: core/src/mindustry/world/blocks/ControlBlock.java
//! Shared interface for blocks backed by an internal controllable unit.
//!
//! Block units are kept in `UnitWorld::block_units` rather than in the normal
//! unit group.  The Java API returns that unit object directly; the Rust port
//! exposes its stable entity identity and resolves the canonical object on
//! demand so the interface remains valid while a building is detached.

use crate::{EntityId, entities::{Unit, UnitWorld}};

/// Any block that has a proxy unit that can be controlled by a player.
pub trait ControlBlock {
    /// Entity id of the canonical proxy unit, if it has been created.
    fn unit_id(&self) -> Option<EntityId>;

    /// Resolves the canonical proxy unit in the block-unit store.
    fn unit<'a>(&self, units: &'a UnitWorld) -> Option<&'a Unit> {
        self.unit_id()
            .and_then(|id| units.block_units.get(&id))
            .map(|proxy| &proxy.unit)
    }

    /// Whether this block is currently controlled by a player.
    fn is_controlled(&self, units: &UnitWorld) -> bool {
        self.unit(units).is_some_and(Unit::is_player)
    }

    /// Whether this block can be controlled at all.
    fn can_control(&self) -> bool {
        true
    }

    /// Whether targets should automatically be selected on mobile.
    fn should_auto_target(&self) -> bool {
        true
    }
}
