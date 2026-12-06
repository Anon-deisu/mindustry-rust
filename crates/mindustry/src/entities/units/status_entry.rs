// Source: core/src/mindustry/entities/units/StatusEntry.java
use crate::type_::StatusEffectRef;
#[derive(Clone, Debug)]
pub struct StatusEntry {
    pub effect: Option<StatusEffectRef>,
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
            effect: None,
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
    pub fn set(&mut self, effect: StatusEffectRef, time: f32) -> &mut Self {
        self.effect = Some(effect);
        self.time = time;
        self
    }
}

/// One original pooled StatusEntry allocation. Retained loop variables survive
/// removal and observe a subsequent Pools.obtain of that same object.
#[derive(Clone, Debug)]
pub struct StatusEntryRef(std::rc::Rc<std::cell::RefCell<StatusEntry>>);
thread_local! {
    // Pools.free ignores the type until its first Pools.obtain creates a pool.
    static STATUS_ENTRY_POOL: std::cell::RefCell<Option<Vec<StatusEntryRef>>> = const {
        std::cell::RefCell::new(None)
    };
}
impl StatusEntryRef {
    /// TypeIO.readStatus uses new StatusEntry(), not Pools.obtain.
    pub fn new(entry: StatusEntry) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(entry)))
    }
    pub fn obtain() -> Self {
        STATUS_ENTRY_POOL.with(|pool| {
            let mut pool = pool.borrow_mut();
            let free = pool.get_or_insert_with(Vec::new);
            match free.pop() {
                Some(entry) => entry,
                None => Self::new(StatusEntry::default()),
            }
        })
    }
    pub fn free(&self) {
        STATUS_ENTRY_POOL.with(|pool| {
            if let Some(free) = pool.borrow_mut().as_mut() {
                if free.len() < 5000 { free.push(self.clone()); }
            }
        });
        // StatusEntry does not implement Poolable: its fields are not reset.
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, StatusEntry> { self.0.borrow() }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, StatusEntry> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { std::rc::Rc::strong_count(&self.0) }
    pub fn ptr_eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &other.0) }
}
