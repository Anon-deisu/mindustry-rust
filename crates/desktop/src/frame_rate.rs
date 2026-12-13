use std::time::{Duration, Instant};

/// Frequency of successful buffer swaps, not display scanout.
#[derive(Default)]
pub struct FrameRate {
    window_started: Option<Instant>,
    intervals: u64,
    fps: Option<f64>,
}

impl FrameRate {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Called only after a successful present while the overlay is visible.
    pub fn presented(&mut self) {
        let now = Instant::now();
        if let Some(started) = self.window_started {
            self.intervals += 1;
            let elapsed = now.duration_since(started);
            if elapsed >= Duration::from_millis(500) {
                self.fps = Some(self.intervals as f64 / elapsed.as_secs_f64());
                self.window_started = Some(now);
                self.intervals = 0;
            }
        } else {
            self.window_started = Some(now);
        }
    }

    pub fn fps(&self) -> Option<f64> {
        self.fps
    }
}
