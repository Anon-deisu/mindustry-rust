// Source: core/src/mindustry/world/consumers/ConsumePayloadFilter.java
use super::Consume;
use crate::{
    ctype::{ContentRef, UnlockableContent},
    type_::PayloadSeq,
    world::{blocks::payloads::PayloadContent, meta::{Stat, StatValue, Stats}},
};
use std::{fmt::Debug, rc::Rc};

pub trait PayloadFilter: Debug {
    fn get(&self, content: &UnlockableContent) -> bool;
    fn visit_content_refs(&self, visitor: &mut dyn FnMut(&ContentRef));
    fn visit_consumer_refs(&self, visitor: &mut dyn FnMut(&super::ConsumerRef));
}

#[derive(Debug)]
pub struct ConsumePayloadFilter {
    pub base: Consume,
    pub filter: Rc<dyn PayloadFilter>,
    /// This constructor-time selection is intentionally independent of later
    /// filter replacement. Building the requirement UI reads `filter` again.
    pub(crate) fitting: Vec<PayloadContent>,
}

impl ConsumePayloadFilter {
    /// Both iterators are supplied in content registration order; blocks
    /// precede units exactly as in Vars.content.blocks().copy().add(units()).
    pub fn new<'a>(
        filter: Rc<dyn PayloadFilter>,
        blocks: impl IntoIterator<Item = (&'a UnlockableContent, PayloadContent)>,
        units: impl IntoIterator<Item = (&'a UnlockableContent, PayloadContent)>,
    ) -> Self {
        let fitting = blocks.into_iter().chain(units)
            .filter_map(|(content, reference)| filter.get(content).then_some(reference))
            .collect();
        Self { base: Consume::default(), filter, fitting }
    }

    pub fn efficiency(&self, inventory: impl FnOnce() -> Option<PayloadSeq>) -> f32 {
        let inventory = inventory();
        if self.fitting.iter().any(|content| inventory.as_ref().unwrap().contains_amount(content, 1)) {
            1.0
        } else {
            0.0
        }
    }

    pub fn trigger(&self, inventory: impl FnOnce() -> Option<PayloadSeq>) {
        let mut inventory = inventory();
        for content in &self.fitting {
            let inventory = inventory.as_mut().unwrap();
            if inventory.contains_amount(content, 1) {
                inventory.remove_one(content.clone());
                return;
            }
        }
    }

    pub fn display(&self, stats: &mut Stats) {
        stats.add(
            if self.base.booster { Stat::BOOSTER } else { Stat::INPUT },
            StatValue::Contents { contents: self.fitting.clone() },
        );
    }
}
