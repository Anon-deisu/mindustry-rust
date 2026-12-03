// Source: core/src/mindustry/world/meta/StatValue.java
use super::StatUnit;
use crate::{ContentId, ctype::ContentKey, type_::ItemStack};

/// Semantic stat cells consumed by the native content-information table.
#[derive(Clone, Debug)]
pub enum StatValue {
    StatusEffect { status: crate::ContentId, duration: f32, chance: f32 },
    Boosters { reload: f32, max_used: f32, multiplier: f32, base_reload: bool, liquids: Vec<crate::ContentId> },
    UnitAbilities {
        unit: ContentId,
    },
    UnitWeapons {
        unit: ContentId,
    },
    StatusEffects {
        effects: Vec<ContentId>,
    },
    Ammo {
        entries: Vec<(ContentKey, ContentId)>,
        show_unit: bool,
        block_name: Option<String>,
    },
    UnitPlans {
        plans: Vec<(ContentId, f32, Vec<ItemStack>)>,
    },
    UnitUpgrades {
        upgrades: Vec<[ContentId; 2]>,
    },
    AssemblerPlans {
        plans: Vec<(
            ContentId,
            f32,
            Vec<crate::type_::PayloadStack>,
            Vec<ItemStack>,
            Vec<crate::type_::LiquidStack>,
        )>,
    },
    ItemFilter {
        items: Vec<ContentId>,
        time_period: f32,
    },
    ItemEfficiency {
        entries: Vec<(ContentId, f32, f32)>,
        time_period: f32,
    },
    ItemPercent {
        item: ContentId,
        percent: i32,
        display_name: bool,
    },
    Drillables {
        drill_time: f32,
        hardness_multiplier: f32,
        size: f32,
        multipliers: Option<Vec<(ContentId, f32)>>,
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
