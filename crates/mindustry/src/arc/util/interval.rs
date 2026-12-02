// Source: Arc/arc-core/src/arc/util/Interval.java
/// Arc interval slots; callers pass the authoritative Time.time value.
#[derive(Clone, Debug)]
pub struct Interval {
    times: Vec<f32>,
}
impl Default for Interval {
    fn default() -> Self {
        Self::new(1)
    }
}
impl Interval {
    pub fn new(capacity: usize) -> Self {
        Self {
            times: vec![0.0; capacity],
        }
    }
    pub fn get(&mut self, id: usize, interval: f32, now: f32) -> bool {
        let elapsed = self.check(id, interval, now);
        if elapsed {
            self.times[id] = now;
        }
        elapsed
    }
    pub fn get_first(&mut self, interval: f32, now: f32) -> bool {
        self.get(0, interval, now)
    }
    pub fn check(&self, id: usize, interval: f32, now: f32) -> bool {
        now - self.times[id] >= interval || now < self.times[id]
    }
    pub fn reset(&mut self, id: usize, time: f32, now: f32) {
        self.times[id] = now - time;
    }
    pub fn clear(&mut self) {
        self.times.fill(0.0);
    }
    pub fn get_time(&self, id: usize, now: f32) -> f32 {
        now - self.times[id]
    }
    pub fn get_times(&self) -> &[f32] {
        &self.times
    }
    pub fn get_times_mut(&mut self) -> &mut [f32] {
        &mut self.times
    }
}
