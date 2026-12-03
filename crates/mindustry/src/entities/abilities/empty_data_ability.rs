// Source: core/src/mindustry/entities/abilities/EmptyDataAbility.java
use super::AbilityData;

/// TypeIO's data-only placeholder, replaced by UnitComp.setType once content is known.
#[derive(Clone, Debug, Default)]
pub struct EmptyDataAbility {
    pub base: AbilityData,
}
