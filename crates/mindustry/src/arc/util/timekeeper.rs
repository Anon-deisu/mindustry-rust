// Source: arc-core/src/arc/util/Timekeeper.java
use super::Time;

pub struct Timekeeper {
    interval_ms: i64,
    last_time: i64,
}

impl Timekeeper {
    pub fn of_millis(ms: i64) -> Self {
        Self { interval_ms: ms, last_time: 0 }
    }

    pub fn of_ticks(ticks: f32) -> Self {
        Self::of_seconds(ticks / 60.0)
    }

    pub fn of_seconds(seconds: f32) -> Self {
        Self::of_millis((seconds * 1000.0) as i64)
    }

    pub fn poll(&mut self) -> bool {
        let elapsed = self.get();
        if elapsed {
            self.reset();
        }
        elapsed
    }

    pub fn get(&self) -> bool {
        Time::time_since_millis(self.last_time) > self.interval_ms
    }

    pub fn reset(&mut self) {
        self.last_time = Time::millis();
    }
}
