// Source: core/src/mindustry/world/meta/StatValue.java
use super::StatUnit;
use crate::{ContentId, type_::ItemStack};

/// Semantic stat cells consumed by the native content-information table.
#[derive(Clone, Debug)]
pub enum StatValue {
    ItemPercent {
        item: ContentId,
        percent: i32,
        display_name: bool,
    },
    Drillables {
        drill_time: f32,
        hardness_multiplier: f32,
        size: f32,
        multipliers: Vec<(ContentId, f32)>,
        blocks: Vec<ContentId>,
    },
    SpeedBoosters {
        unit: String,
        amount: f32,
        speed: f32,
        strength: bool,
        liquids: Vec<ContentId>,
    },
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
