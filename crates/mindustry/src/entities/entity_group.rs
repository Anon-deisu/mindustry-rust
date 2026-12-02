// Source: core/src/mindustry/entities/EntityGroup.java
use crate::EntityId;
use std::sync::atomic::{AtomicI32, Ordering};

static LAST_ID: AtomicI32 = AtomicI32::new(0);

/// Shared generated-entity ID sequence, including the upstream wrap threshold.
pub fn next_id() -> EntityId {
    let previous = LAST_ID
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
            Some(if id >= i32::MAX - 2 { 1 } else { id + 1 })
        })
        .unwrap();
    if previous >= i32::MAX - 2 {
        0
    } else {
        previous
    }
}
pub fn check_next_id(id: EntityId) {
    LAST_ID.fetch_max(id.wrapping_add(1), Ordering::Relaxed);
}
