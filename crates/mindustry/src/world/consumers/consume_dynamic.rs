// Source: ConsumeItemDynamic.java, ConsumeLiquidsDynamic.java,
// ConsumePayloadDynamic.java, ConsumePayloads.java and ConsumePayloadFilter.java.
use super::{Consume, RequirementArray};
use crate::{type_::PayloadStack, world::blocks::payloads::PayloadContent};

/// Dynamic plans are read from the concrete building owner by
/// `ConsumptionInputs` at each consumption phase.
#[derive(Clone, Debug, Default)]
pub struct ConsumeItemDynamic {
    pub base: Consume,
}

#[derive(Clone, Debug, Default)]
pub struct ConsumeLiquidsDynamic {
    pub base: Consume,
}

#[derive(Clone, Debug, Default)]
pub struct ConsumePayloadDynamic {
    pub base: Consume,
}

#[derive(Clone, Debug)]
pub struct ConsumePayloads {
    pub base: Consume,
    pub payloads: RequirementArray<PayloadStack>,
}
impl ConsumePayloads {
    pub fn new(payloads: Vec<PayloadStack>) -> Self {
        Self {
            base: Consume::default(),
            payloads: RequirementArray::new(payloads),
        }
    }
}

/// The cached fitting-content set from ConsumePayloadFilter. The owner supplies
/// its actual PayloadSeq through ConsumptionInputs.
#[derive(Clone, Debug)]
pub struct ConsumePayloadFilter {
    pub base: Consume,
    pub fitting: Vec<PayloadContent>,
}
impl ConsumePayloadFilter {
    pub fn new(fitting: Vec<PayloadContent>) -> Self {
        Self {
            base: Consume::default(),
            fitting,
        }
    }
}
