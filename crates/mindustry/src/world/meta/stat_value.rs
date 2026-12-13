// Source: core/src/mindustry/world/meta/StatValue.java
use super::StatUnit;
use crate::{ContentId, ctype::ContentValue, type_::ItemStack, world::{blocks::payloads::PayloadContent, consumers::{ConsumerRef, RequirementArray}}};

/// StatValues.boosters/speedBoosters retain their predicate receiver until display.
/// Static registrations retain their explicit content selection instead.
#[derive(Clone, Debug)]
pub enum SpeedBoosterLiquids {
    Consumer(ConsumerRef),
    Block(crate::ctype::ContentRef),
    Static(Vec<crate::type_::LiquidRef>),
}

impl SpeedBoosterLiquids {
    pub fn accepts(&self, world: &crate::core::World, liquid: &crate::type_::Liquid) -> bool {
        match self {
            Self::Consumer(consumer) => consumer.accepts_liquid(liquid),
            Self::Block(block) => world.resolve_block(block).consumes_liquid(&liquid.reference()),
            Self::Static(liquids) => liquids.contains(&liquid.reference()),
        }
    }
}

/// Semantic stat cells consumed by the native content-information table.
#[derive(Clone, Debug)]
pub enum StatValue {
    StatusEffect { status: crate::type_::StatusEffectRef, duration: f32, chance: f32 },
    Boosters { reload: f32, max_used: f32, multiplier: f32, base_reload: bool, liquids: SpeedBoosterLiquids },
    UnitAbilities {
        unit: crate::ctype::ContentRef,
    },
    UnitWeapons {
        unit: crate::ctype::ContentRef,
    },
    StatusEffects {
        effects: Vec<crate::type_::StatusEffectRef>,
    },
    Ammo {
        entries: Vec<(ContentValue, ContentId)>,
        show_unit: bool,
        block_name: Option<String>,
    },
    UnitPlans {
        plans: Vec<(crate::ctype::ContentRef, f32, crate::type_::ItemStackArrayRef)>,
    },
    UnitUpgrades {
        upgrades: Vec<[crate::ctype::ContentRef; 2]>,
    },
    AssemblerPlans {
        plans: Vec<(
            crate::ctype::ContentRef,
            f32,
            RequirementArray<crate::type_::PayloadStack>,
            crate::type_::ItemStackArrayRef,
            RequirementArray<crate::type_::LiquidStack>,
        )>,
    },
    ItemFilter {
        items: Vec<crate::ctype::ContentRef>,
        time_period: f32,
    },
    ItemEfficiency {
        entries: Vec<(crate::ctype::ContentRef, f32, f32)>,
        time_period: f32,
    },
    ItemPercent {
        item: crate::ctype::ContentRef,
        percent: i32,
        display_name: bool,
    },
    Drillables {
        drill_time: f32,
        hardness_multiplier: f32,
        size: f32,
        multipliers: Option<Vec<(crate::ctype::ContentRef, f32)>>,
        blocks: Vec<crate::ctype::ContentRef>,
    },
    SpeedBoosters {
        unit: String,
        amount: f32,
        speed: f32,
        strength: bool,
        liquids: SpeedBoosterLiquids,
    },
    /// StatValues.itemBoosters captures the original ConsumeItems ItemStack[].
    ItemBoosters {
        unit: String,
        time_period: f32,
        speed_boost: f32,
        range_boost: f32,
        stacks: crate::type_::ItemStackArrayRef,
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
        stacks: crate::type_::ItemStackArrayRef,
        display_name: bool,
        time_period: Option<f32>,
    },
    /// ConsumeItems' StatValue captures the original ItemStack[] object.
    RequiredItems {
        stacks: crate::type_::ItemStackArrayRef,
        display_name: bool,
        time_period: Option<f32>,
    },
    /// ConsumeLiquids' deferred display reads the original LiquidStack[].
    RequiredLiquids {
        stacks: RequirementArray<crate::type_::LiquidStack>,
        time_period: f32,
        per_second: bool,
    },
    /// ConsumePayloads captures each original mutable PayloadStack object.
    PayloadStack {
        stack: crate::world::consumers::RequirementRef<crate::type_::PayloadStack>,
    },
    /// StatValues.content retains its content objects in their selection order.
    Contents {
        contents: Vec<PayloadContent>,
    },
    Liquid {
        liquid: crate::type_::LiquidRef,
        amount: f32,
        per_second: bool,
    },
    /// StatValues.blocks with per-floor item yield and crafting speed.
    AttributeItems {
        attribute: usize,
        floating: bool,
        speed_scale: f32,
        output_scale: f32,
        outputs: crate::type_::ItemStackArrayRef,
        time_period: f32,
    },
    Attribute {
        attribute: usize,
        floating: bool,
        scale: f32,
        start_zero: bool,
    },
    Sequence(Vec<StatValue>),
}

impl StatValue {
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        match self {
            Self::Boosters { liquids: SpeedBoosterLiquids::Block(block), .. }
            | Self::SpeedBoosters { liquids: SpeedBoosterLiquids::Block(block), .. } => visitor(block),
            Self::Ammo { entries, .. } => {
                for (content, _) in entries {
                    if let ContentValue::Block(block) = content { visitor(block); }
                }
            }
            Self::Drillables { blocks, .. } => {
                for block in blocks { visitor(block); }
            }
            Self::PayloadStack { stack } => {
                if let PayloadContent::Block(block) = &stack.borrow().item { visitor(block); }
            }
            Self::Contents { contents } => {
                for content in contents {
                    if let PayloadContent::Block(block) = content { visitor(block); }
                }
            }
            Self::AssemblerPlans { plans } => {
                for (_, _, payloads, _, _) in plans {
                    for payload in payloads.borrow().iter() {
                        let payload = payload.borrow();
                        if let crate::world::blocks::payloads::PayloadContent::Block(block) = &payload.item {
                            visitor(block);
                        }
                    }
                }
            }
            Self::Sequence(values) => {
                for value in values { value.visit_block_refs(visitor); }
            }
            _ => {}
        }
    }
}
