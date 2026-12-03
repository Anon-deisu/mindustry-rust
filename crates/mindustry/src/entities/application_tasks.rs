// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: Arc/arc-core/src/arc/util/TaskQueue.java
//! Closures posted to Core.app, separate from simulation Time.run callbacks.
use super::comp::payload_comp::PayloadUnitIdTask;

#[derive(Clone)]
pub enum ApplicationTask {
    PayloadUnitId(PayloadUnitIdTask),
    SetState(crate::game::State),
    UnitDestroy(super::unit_ref::UnitRef),
}
