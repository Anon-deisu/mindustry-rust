// Source: Arc/arc-core/src/arc/mock/MockGraphics.java
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

/// Shared by the headless application, server snapshots and script callbacks.
#[derive(Debug)]
pub struct MockGraphics {
    frame_id: Cell<i64>,
    delta_time: Cell<f32>,
    frames_per_second: Cell<i32>,
    frames: Cell<i32>,
    frame_start: Cell<Option<Instant>>,
    last_time: Cell<Instant>,
}

impl Default for MockGraphics {
    fn default() -> Self {
        Self {
            frame_id: Cell::new(-1),
            delta_time: Cell::new(0.0),
            frames_per_second: Cell::new(0),
            frames: Cell::new(0),
            frame_start: Cell::new(None),
            last_time: Cell::new(Instant::now()),
        }
    }
}

impl MockGraphics {
    pub fn frame_id(&self) -> i64 {
        self.frame_id.get()
    }
    pub fn delta_time(&self) -> f32 {
        self.delta_time.get()
    }
    pub fn frames_per_second(&self) -> i32 {
        self.frames_per_second.get()
    }
    pub fn increment_frame_id(&self) {
        self.frame_id.set(self.frame_id.get().wrapping_add(1));
    }
    pub fn update_time(&self, time: Instant) {
        let elapsed = time.duration_since(self.last_time.replace(time));
        self.delta_time.set(elapsed.as_nanos() as f32 / 1_000_000_000.0);
        if self
            .frame_start
            .get()
            .is_none_or(|start| time.duration_since(start) >= Duration::from_secs(1))
        {
            self.frames_per_second.set(self.frames.replace(0));
            self.frame_start.set(Some(time));
        }
        self.frames.set(self.frames.get() + 1);
    }
}
