// Source: core/src/mindustry/entities/units/StatusEntry.java
// Source: Arc/arc-core/src/arc/util/pooling/{Pools,Pool}.java
use crate::ContentId;
use std::{cell::RefCell, rc::Rc};

/// Reactions and periodic damage can reenter StatusComp; a selected entry
/// remains the same object even if the unit's Seq is modified by a listener.
pub type StatusEntryRef = Rc<RefCell<StatusEntry>>;

#[derive(Default)]
pub struct StatusEntryPool {
    free: Option<Vec<StatusEntryRef>>,
}

impl StatusEntryPool {
    pub fn obtain(&mut self) -> StatusEntryRef {
        self.free
            .get_or_insert_with(|| Vec::with_capacity(4))
            .pop()
            .unwrap_or_default()
    }

    pub fn free(&mut self, entry: StatusEntryRef) {
        // Pools.free ignores entries before the first obtain. StatusEntry does
        // not implement Poolable, so the fields are not reset here.
        if let Some(free) = &mut self.free
            && free.len() < 5000
        {
            free.push(entry);
        }
    }
}

#[derive(Clone, Debug)]
pub struct StatusEntry {
    pub effect: ContentId,
    pub time: f32,
    pub damage_time: f32,
    pub damage_multiplier: f32,
    pub health_multiplier: f32,
    pub speed_multiplier: f32,
    pub reload_multiplier: f32,
    pub build_speed_multiplier: f32,
    pub drag_multiplier: f32,
    pub armor_override: f32,
}
impl Default for StatusEntry {
    fn default() -> Self {
        Self {
            effect: -1,
            time: 0.0,
            damage_time: 0.0,
            damage_multiplier: 1.0,
            health_multiplier: 1.0,
            speed_multiplier: 1.0,
            reload_multiplier: 1.0,
            build_speed_multiplier: 1.0,
            drag_multiplier: 1.0,
            armor_override: -1.0,
        }
    }
}
impl StatusEntry {
    pub fn into_ref(self) -> StatusEntryRef {
        Rc::new(RefCell::new(self))
    }

    pub fn set(&mut self, effect: ContentId, time: f32) -> &mut Self {
        self.effect = effect;
        self.time = time;
        self
    }
}
