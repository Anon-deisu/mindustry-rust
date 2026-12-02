// Source: core/src/mindustry/world/meta/StatValue.java
use super::StatUnit;
use crate::{ContentId, type_::ItemStack};

/// Semantic stat cells consumed by the native content-information table.
#[derive(Clone, Debug)]
pub enum StatValue {
    Number {
        value: f32,
        unit: StatUnit,
        merge: bool,
    },
    Squared {
        value: f32,
        unit: StatUnit,
    },
    MultiplierModifier {
        value: f32,
        unit: StatUnit,
        merge: bool,
    },
    PercentModifier {
        value: f32,
        unit: StatUnit,
        merge: bool,
    },
    Bool(bool),
    Text(String),
    Items {
        stacks: Vec<ItemStack>,
        display_name: bool,
        time_period: Option<f32>,
    },
    Liquid {
        liquid: ContentId,
        amount: f32,
        per_second: bool,
    },
    Attribute {
        attribute: usize,
        floating: bool,
        scale: f32,
        start_zero: bool,
    },
    Sequence(Vec<StatValue>),
}
