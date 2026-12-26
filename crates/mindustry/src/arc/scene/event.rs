// Source: Arc/arc-core/src/arc/scene/event/HandCursorListener.java

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CursorChange {
    Hand,
    Restore,
}

/// The scene adapter supplies the original enabled predicate and ancestor
/// disabled/visibility result for its hit actor, rather than a label rectangle.
pub struct HandCursorListener {
    pub check_enabled: bool,
    hand: bool,
}

impl Default for HandCursorListener {
    fn default() -> Self {
        Self {
            check_enabled: true,
            hand: false,
        }
    }
}

impl HandCursorListener {
    pub fn enter(
        &mut self,
        pointer: i32,
        enabled: bool,
        target_disabled: bool,
        from_disabled: bool,
    ) -> Option<CursorChange> {
        if pointer != -1 || !enabled || (self.check_enabled && (target_disabled || from_disabled)) {
            return None;
        }
        self.hand = true;
        Some(CursorChange::Hand)
    }
    pub fn exit(&mut self, pointer: i32) -> Option<CursorChange> {
        if pointer != -1 {
            return None;
        }
        self.hand = false;
        Some(CursorChange::Restore)
    }
    /// Scene re-hit after layout also detects hidden/removed actors and modal
    /// coverage without requiring another native mouse-motion event.
    pub fn sync_hover(&mut self, clickable: bool) -> Option<CursorChange> {
        match (self.hand, clickable) {
            (false, true) => self.enter(-1, true, false, false),
            (true, false) => self.exit(-1),
            _ => None,
        }
    }
}
