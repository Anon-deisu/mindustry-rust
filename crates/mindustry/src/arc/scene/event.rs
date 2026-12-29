// Source: Arc/arc-core/src/arc/scene/event/HandCursorListener.java
// Source: Arc/arc-core/src/arc/scene/event/IbeamCursorListener.java
// Source: Arc/arc-core/src/arc/scene/event/ClickListener.java
use crate::{
    arc::{
        math::{Mat, Vec2},
        util::Time,
    },
    ui::fonts::Cursor,
};

/// ClickListener state for the primary pointer in a group of native buttons.
/// Capture determines which button can click; each actor keeps its own short
/// visual press even if both edges arrive before the next draw.
pub(crate) struct ButtonPress<K> {
    captured: Option<K>,
    visual: Vec<(K, i64)>,
}

impl<K> Default for ButtonPress<K> {
    fn default() -> Self {
        Self {
            captured: None,
            visual: Vec::new(),
        }
    }
}

impl<K: Copy + PartialEq> ButtonPress<K> {
    pub fn touch_down(&mut self, target: Option<K>) {
        self.captured = target;
        if let Some(id) = target {
            let now = Time::millis();
            self.visual.retain(|&(key, until)| key != id && until > now);
            self.visual.push((id, now + 100));
        }
    }

    pub fn release(&mut self) -> Option<K> {
        self.captured.take()
    }

    pub fn cancel(&mut self) {
        self.captured = None;
    }

    pub fn reset(&mut self) {
        self.cancel();
        self.visual.clear();
    }

    pub fn is_visual_pressed(&self, id: K, over: bool) -> bool {
        (over && self.captured == Some(id))
            || self
                .visual
                .iter()
                .any(|&(key, until)| key == id && until > Time::millis())
    }
}

/// The immediate scene adapter visits actors in paint order. Only the front
/// actor hit inside every enclosing ScrollPane receives the mouse cursor.
#[derive(Clone, Debug, Default)]
pub struct CursorHit {
    mouse: Option<Vec2>,
    clips: Vec<bool>,
    hit: Option<Cursor>,
}

impl CursorHit {
    pub fn begin(&mut self, pointer: Option<[f32; 2]>) {
        self.mouse = pointer.map(|[x, y]| Vec2::new(x, y));
        self.hit = None;
        self.clips.clear();
    }

    pub fn finish(&mut self) -> Option<Cursor> {
        self.mouse = None;
        self.hit.take()
    }

    fn contains(&self, [x, y, width, height]: [f32; 4], mut transform: Mat) -> bool {
        let Some(mut point) = self.mouse else { return false };
        if self.clips.last() == Some(&false) {
            return false;
        }
        if transform != Mat::new() {
            if transform.det() == 0.0 {
                return false;
            }
            point.mul(transform.inv());
        }
        point.x >= x && point.y >= y && point.x < x + width && point.y < y + height
    }

    pub(crate) fn enter(&mut self, rect: [f32; 4], transform: Mat, cursor: Cursor) {
        if self.contains(rect, transform) {
            self.hit = Some(cursor);
        }
    }

    pub(crate) fn push_clip(&mut self, rect: [f32; 4], transform: Mat) {
        if self.mouse.is_some() {
            self.clips.push(self.contains(rect, transform));
        }
    }

    pub(crate) fn pop_clip(&mut self) {
        self.clips.pop();
    }
}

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
    pub fn active(&self) -> bool {
        self.hand
    }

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
