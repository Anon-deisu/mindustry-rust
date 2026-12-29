// Source: core/src/mindustry/world/consumers/ConsumeItemDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumeLiquidsDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumePayloadDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumePayloads.java
// Source: core/src/mindustry/world/consumers/ConsumePayloadFilter.java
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
    /// PayloadAmmoTurret's anonymous override uses payloads.any() for efficiency.
    pub turret_ammo: bool,
}
impl ConsumePayloadFilter {
    pub fn new(fitting: Vec<PayloadContent>) -> Self {
        Self {
            base: Consume::default(),
            fitting,
            turret_ammo: false,
        }
    }
    pub fn turret_ammo(types: &[PayloadContent]) -> Self {
        // ConsumePayloadFilter caches content.blocks() followed by content.units().
        // This is independent of the owner's ammoKeys iteration order used to shoot.
        let mut fitting: Vec<_> = types
            .iter()
            .filter(|content| !matches!(content, PayloadContent::Other(_)))
            .cloned()
            .collect();
        fitting.sort_by_key(|content| (matches!(content, PayloadContent::Unit(_)), content.wire_id()));
        Self {
            base: Consume::default(),
            fitting,
            turret_ammo: true,
        }
    }
}
