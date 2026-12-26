// Source: core/src/mindustry/world/consumers/ConsumeItemEfficiency.java
use super::ConsumeItemFilter;
use crate::{ContentId, type_::Item};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct ConsumeItemEfficiency {
    pub filter: ConsumeItemFilter,
    pub item_duration_multipliers: Option<BTreeMap<ContentId, f32>>,
}
impl ConsumeItemEfficiency {
    pub fn new(filter: fn(&Item) -> bool) -> Self {
        Self {
            filter: ConsumeItemFilter::new(filter),
            item_duration_multipliers: None,
        }
    }
}
