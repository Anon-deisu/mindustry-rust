// Source: core/src/mindustry/world/meta/StatValue.java
use super::StatUnit;
use crate::{
    ContentId,
    type_::ItemStack,
    world::{
        blocks::payloads::PayloadContent,
        consumers::{ConsumerRef, RequirementArray, RequirementRef},
    },
};

/// StatValues.boosters/speedBoosters retain their predicate receiver until display.
/// Static registrations retain their explicit content selection instead.
#[derive(Clone, Debug)]
pub enum SpeedBoosterLiquids {
    Consumer(ConsumerRef),
    Block(crate::ctype::ContentRef),
    Static(Vec<ContentId>),
}

impl SpeedBoosterLiquids {
    pub fn accepts(&self, world: &crate::core::World, liquid: &crate::type_::Liquid) -> bool {
        match self {
            Self::Consumer(consumer) => consumer.accepts_liquid(liquid),
            Self::Block(block) => world.resolve_block(block).consumes_liquid(liquid.id),
            Self::Static(liquids) => liquids.contains(&liquid.id),
        }
    }
}

#[derive(Clone, Debug)]
pub struct AttributeOutput {
    pub scale: f32,
    pub stacks: Option<Vec<ItemStack>>,
    pub time_period: f32,
}

/// Semantic stat cells consumed by the native content-information table.
#[derive(Clone, Debug)]
pub enum StatValue {
    StatusEffect {
        status: crate::ContentId,
        duration: f32,
        chance: f32,
    },
    Boosters {
        reload: f32,
        max_used: f32,
        multiplier: f32,
        base_reload: bool,
        liquids: SpeedBoosterLiquids,
    },
    /// ForceProjector.setStats evaluates coolant properties against the live block.
    ForceCoolants {
        block: crate::ctype::ContentRef,
    },
    CoreUnit {
        unit: ContentId,
    },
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
        entries: Vec<(PayloadContent, ContentId)>,
        show_unit: bool,
        block_name: Option<String>,
    },
    UnitPlans {
        plans: Vec<(ContentId, f32, RequirementArray<ItemStack>)>,
    },
    UnitUpgrades {
        upgrades: Vec<[ContentId; 2]>,
    },
    AssemblerPlans {
        plans: Vec<(
            ContentId,
            f32,
            RequirementArray<crate::type_::PayloadStack>,
            RequirementArray<ItemStack>,
            RequirementArray<crate::type_::LiquidStack>,
        )>,
    },
    /// StatValues' filtered overloads evaluate their predicates at display time.
    ItemFilter {
        consumer: ConsumerRef,
        time_period: f32,
    },
    ItemEfficiency {
        consumer: ConsumerRef,
        time_period: f32,
    },
    LiquidFilter {
        consumer: ConsumerRef,
        amount: f32,
    },
    LiquidEfficiency {
        consumer: ConsumerRef,
        amount: f32,
    },
    RequiredPayload {
        stack: RequirementRef<crate::type_::PayloadStack>,
    },
    PayloadList {
        entries: Vec<PayloadContent>,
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
        stacks: RequirementArray<ItemStack>,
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
    /// ConsumeItems' StatValue captures the original ItemStack[] object.
    RequiredItems {
        stacks: RequirementArray<ItemStack>,
        display_name: bool,
        time_period: Option<f32>,
    },
    /// ConsumeLiquids' deferred display reads the original LiquidStack[].
    RequiredLiquids {
        stacks: RequirementArray<crate::type_::LiquidStack>,
        time_period: f32,
        per_second: bool,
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
        check_floors: bool,
        output: Option<AttributeOutput>,
    },
    Sequence(Vec<StatValue>),
}

impl StatValue {
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        match self {
            Self::ForceCoolants { block }
            | Self::Boosters {
                liquids: SpeedBoosterLiquids::Block(block),
                ..
            }
            | Self::SpeedBoosters {
                liquids: SpeedBoosterLiquids::Block(block),
                ..
            } => visitor(block),
            Self::Ammo { entries, .. } => {
                for (content, _) in entries {
                    if let PayloadContent::Block(block) = content {
                        visitor(block);
                    }
                }
            }
            Self::RequiredPayload { stack } => {
                if let PayloadContent::Block(block) = &stack.borrow().item {
                    visitor(block);
                }
            }
            Self::PayloadList { entries } => {
                for content in entries {
                    if let PayloadContent::Block(block) = content {
                        visitor(block);
                    }
                }
            }
            Self::Drillables { blocks, .. } => {
                for block in blocks {
                    visitor(block);
                }
            }
            Self::AssemblerPlans { plans } => {
                for (_, _, payloads, _, _) in plans {
                    for payload in payloads.borrow().iter() {
                        let payload = payload.borrow();
                        if let crate::world::blocks::payloads::PayloadContent::Block(block) =
                            &payload.item
                        {
                            visitor(block);
                        }
                    }
                }
            }
            Self::Sequence(values) => {
                for value in values {
                    value.visit_block_refs(visitor);
                }
            }
            _ => {}
        }
    }
}
