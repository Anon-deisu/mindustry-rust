// Source: core/src/mindustry/world/consumers/ConsumeItemEfficiency.java
use super::{Consume, ConsumeItemFilter};
use crate::{ctype::ContentRef, type_::Item};

#[derive(Clone, Debug, Default)]
pub struct ConsumeItemEfficiency {
    pub filter: ConsumeItemFilter,
    pub item_duration_multipliers: Option<crate::type_::item::ItemMultiplierMap>,
}
impl ConsumeItemEfficiency {
    pub fn display(&self, stats: &mut crate::world::meta::Stats, items: &crate::type_::ItemStore) {
        display_efficiency(
            &self.filter.base,
            stats,
            items,
            |item| self.filter.consumes(item),
            |_| 1.0,
            self.item_duration_multipliers.as_ref(),
        );
    }
    pub fn new(filter: fn(&Item) -> bool) -> Self {
        Self {
            filter: ConsumeItemFilter::new(filter),
            item_duration_multipliers: None,
        }
    }
}

pub(super) fn display_efficiency(
    base: &Consume,
    stats: &mut crate::world::meta::Stats,
    items: &crate::type_::ItemStore,
    filter: impl Fn(&Item) -> bool,
    efficiency: impl Fn(&Item) -> f32,
    durations: Option<&crate::type_::item::ItemMultiplierMap>,
) {
    use crate::world::meta::{Stat, StatValue};
    let stat = if base.booster { Stat::BOOSTER } else { Stat::INPUT };
    stats.add(
        stat,
        StatValue::ItemEfficiency {
            entries: items
                .iter()
                .filter(|item| filter(item))
                .map(|item| {
                    (
                        item.reference(),
                        efficiency(item),
                        // StatValues.itemEffMultiplier uses 1 when the map is
                        // null or ObjectFloatMap.get(item, 1f) has no entry.
                        durations
                            .and_then(|values| values.borrow().get(&item.reference()).copied())
                            .unwrap_or(1.0),
                    )
                })
                .collect(),
            time_period: stats.time_period,
        },
    );
}
