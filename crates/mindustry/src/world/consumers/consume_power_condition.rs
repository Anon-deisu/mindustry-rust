// Source: core/src/mindustry/world/consumers/ConsumePowerCondition.java
use super::ConsumePower;
use crate::{ctype::ContentRef, world::Building};
use std::{fmt::{self, Debug}, rc::Rc};

/// A borrowed virtual-building predicate, not a cached result. RepairTurret's
/// adapter reads the target of its original state whenever the graph requests
/// this consumer's power.
pub enum PowerConditionInputs<'a> {
    None,
    Condition(&'a dyn Fn() -> bool),
}

impl Debug for PowerConditionInputs<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::None => "PowerConditionInputs::None",
            Self::Condition(_) => "PowerConditionInputs::Condition",
        })
    }

}

pub trait BuildingPowerCondition: Debug {
    fn get(&self, build: &Building, inputs: &PowerConditionInputs<'_>) -> bool;
    fn visit_content_refs(&self, visitor: &mut dyn FnMut(&ContentRef));
    fn visit_consumer_refs(&self, visitor: &mut dyn FnMut(&super::ConsumerRef));
}

#[derive(Debug)]
pub struct HasTargetPowerCondition;

impl BuildingPowerCondition for HasTargetPowerCondition {
    fn get(&self, _build: &Building, inputs: &PowerConditionInputs<'_>) -> bool {
        let PowerConditionInputs::Condition(condition) = inputs else {
            unreachable!("RepairTurret's power condition reads its original building state")
        };
        condition()
    }

    fn visit_content_refs(&self, _visitor: &mut dyn FnMut(&ContentRef)) {}
    fn visit_consumer_refs(&self, _visitor: &mut dyn FnMut(&super::ConsumerRef)) {}
}

#[derive(Debug)]
pub struct ConsumePowerCondition {
    pub power: ConsumePower,
    pub consume: Rc<dyn BuildingPowerCondition>,
}

impl ConsumePowerCondition {
    pub fn new(usage: f32, consume: Rc<dyn BuildingPowerCondition>) -> Self {
        Self { power: ConsumePower::new(usage, 0.0, false), consume }
    }

    pub fn has_target(usage: f32) -> Self {
        Self::new(usage, Rc::new(HasTargetPowerCondition))
    }

    pub fn requested_power(
        build: &Building,
        inputs: &PowerConditionInputs<'_>,
        consume: &dyn BuildingPowerCondition,
        usage: impl FnOnce() -> f32,
    ) -> f32 {
        // The conditional reads usage only after the predicate, and never
        // evaluates shouldConsume(), enabled, buffered, or capacity.
        if consume.get(build, inputs) { usage() } else { 0.0 }
    }
}
