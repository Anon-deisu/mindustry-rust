// Source: core/src/mindustry/entities/comp/OwnerComp.java
use crate::EntityId;
#[derive(Clone, Copy, Debug, Default)]
pub struct OwnerComp {
    pub owner: Option<EntityId>,
}
