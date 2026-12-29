// Source: core/src/mindustry/world/consumers/ConsumePower.java
// Source: core/src/mindustry/world/consumers/ConsumePowerCondition.java
// Source: core/src/mindustry/world/consumers/ConsumePowerDynamic.java
use super::Consume;
use crate::world::{Block, Building, blocks::units::repair_turret::RepairPointBuild};

/// The only stock consumePowerCond predicate belongs to RepairPointBuild.
/// Keep the callback on the consumer so replacing a block's power consumer
/// also replaces its requestedPower behavior.
type ConsumePowerCondition = fn(&RepairPointBuild) -> bool;

#[derive(Clone, Debug)]
pub struct ConsumePower {
    pub base: Consume,
    pub usage: f32,
    pub capacity: f32,
    pub buffered: bool,
    condition: Option<ConsumePowerCondition>,
}

/// Its requested amount is evaluated by the
/// concrete owner (the only stock owner is PayloadLoader); the consumer object
/// still participates in normal block initialization and power accounting.
#[derive(Clone, Debug)]
pub struct ConsumePowerDynamic {
    pub power: ConsumePower,
    pub displayed_power_usage: f32,
}
impl ConsumePowerDynamic {
    pub fn new(displayed_power_usage: f32) -> Self {
        Self {
            power: ConsumePower::new(0.0, 0.0, false),
            displayed_power_usage,
        }
    }
}
impl ConsumePower {
    pub fn new(usage: f32, capacity: f32, buffered: bool) -> Self {
        Self {
            base: Consume::default(),
            usage,
            capacity,
            buffered,
            condition: None,
        }
    }
    pub(crate) fn conditional(usage: f32, consume: ConsumePowerCondition) -> Self {
        Self {
            condition: Some(consume),
            ..Self::new(usage, 0.0, false)
        }
    }
    pub(crate) fn is_conditional(&self) -> bool {
        self.condition.is_some()
    }
    pub(crate) fn repair_demand(&self, build: &Building, state: &RepairPointBuild) -> bool {
        match self.condition {
            Some(consume) => consume(state),
            None => state.should_consume(build),
        }
    }
    pub fn apply(&self, block: &mut Block) {
        block.has_power = true;
    }
    pub fn ignore(&self) -> bool {
        self.buffered
    }
    pub fn efficiency(&self, build: &Building) -> f32 {
        build.power.as_ref().unwrap().status
    }
    pub fn requested_power(&self, build: &Building, should_consume: bool) -> f32 {
        if self.is_conditional() {
            if should_consume { self.usage } else { 0.0 }
        } else if self.buffered {
            (1.0 - build.power.as_ref().unwrap().status) * self.capacity
        } else {
            self.usage * if should_consume { 1.0 } else { 0.0 }
        }
    }
}
