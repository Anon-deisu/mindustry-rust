// Source: core/src/mindustry/entities/comp/BuildingComp.java (create/init)
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
use crate::{
    entities::unit_type_store::UnitTypeStore,
    game::{GameState, Rules},
};

/// Read-only collaborators needed synchronously by Building.init/created.
/// The references point to the active simulation, including during map reads.
#[derive(Clone, Copy)]
pub struct BuildingCreateContext<'a> {
    pub state: &'a GameState,
    pub unit_types: &'a UnitTypeStore,
    pub network_client: bool,
}

/// Item admission and transport read current team rules at the call site.
/// No rule values are cached in World or in individual building runtimes.
#[derive(Clone, Copy)]
pub struct ItemContext<'a> {
    pub rules: &'a Rules,
}
