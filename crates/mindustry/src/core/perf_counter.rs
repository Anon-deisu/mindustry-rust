// Source: core/src/mindustry/core/PerfCounter.java
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum PerfCounter {
    Frame,
    Update,
    Other,
    StateUpdate,
    EntityMisc,
    EntityUpdate,
    BuildingUpdate,
    PowerUpdate,
    UnitUpdate,
    UnitPhysicsAsync,
    UnitPhysicsWait,
    BulletUpdate,
    Ui,
    Render,
}

impl PerfCounter {
    pub const ALL: [Self; 14] = [
        Self::Frame,
        Self::Update,
        Self::Other,
        Self::StateUpdate,
        Self::EntityMisc,
        Self::EntityUpdate,
        Self::BuildingUpdate,
        Self::PowerUpdate,
        Self::UnitUpdate,
        Self::UnitPhysicsAsync,
        Self::UnitPhysicsWait,
        Self::BulletUpdate,
        Self::Ui,
        Self::Render,
    ];
    pub const DISPLAYED: [Self; 9] = [
        Self::PowerUpdate,
        Self::BuildingUpdate,
        Self::EntityMisc,
        Self::BulletUpdate,
        Self::UnitUpdate,
        Self::Render,
        Self::Ui,
        Self::StateUpdate,
        Self::Other,
    ];
}

pub struct Counter {
    last_update_frame: i64,
    value_refresh_time: Instant,
    refresh_value: f32,
    begin_time: Option<Instant>,
    part_value: u64,
    values: [f32; 120],
    added: usize,
    next: usize,
}

impl Default for Counter {
    fn default() -> Self {
        Self {
            last_update_frame: -1,
            value_refresh_time: Instant::now() - Duration::from_millis(101),
            refresh_value: 0.0,
            begin_time: None,
            part_value: 0,
            values: [0.0; 120],
            added: 0,
            next: 0,
        }
    }
}
impl Counter {
    fn push(&mut self, nanos: i64) {
        self.values[self.next] = nanos as f32;
        self.next = (self.next + 1) % 120;
        self.added = (self.added + 1).min(120);
    }
    pub fn add(&mut self, nanos: i64, frame: i64) {
        self.push(nanos);
        self.last_update_frame = frame;
    }
    pub fn begin(&mut self, frame: i64) {
        self.last_update_frame = frame;
        self.begin_time = Some(Instant::now());
    }
    pub fn end(&mut self, frame: i64, subtract: i64) {
        if let Some(begin) = self.begin_time.take() {
            self.add(begin.elapsed().as_nanos() as i64 - subtract, frame);
        }
    }
    pub fn check_update(&mut self, frame: i64) {
        if self.last_update_frame < frame {
            self.push(0);
        }
    }
    pub fn begin_part(&mut self) {
        self.begin_time = Some(Instant::now());
    }
    pub fn end_part(&mut self) {
        if let Some(begin) = self.begin_time.take() {
            self.part_value += begin.elapsed().as_nanos() as u64;
        }
    }
    pub fn finish_parts(&mut self, frame: i64) {
        self.add(self.part_value as i64, frame);
        self.part_value = 0;
    }
    pub fn value_ms(&mut self) -> f32 {
        if self.value_refresh_time.elapsed() > Duration::from_millis(100) {
            self.refresh_value = self.raw_value_ms();
            self.value_refresh_time = Instant::now();
        }
        self.refresh_value
    }
    pub fn latest_value_ns(&self) -> i64 {
        self.values[(self.next + 119) % 120] as i64
    }
    pub fn raw_value_ms(&self) -> f32 {
        self.raw_mean() / 1_000_000.0
    }
    pub fn raw_value_ns(&self) -> i64 {
        self.raw_mean() as i64
    }
    fn raw_mean(&self) -> f32 {
        if self.added == 0 {
            0.0
        } else {
            self.values.iter().sum::<f32>() / self.added as f32
        }
    }
}

pub struct PerfCounters {
    pub counters: [Counter; 14],
}
impl Default for PerfCounters {
    fn default() -> Self {
        Self {
            counters: std::array::from_fn(|_| Counter::default()),
        }
    }
}
impl std::ops::Index<PerfCounter> for PerfCounters {
    type Output = Counter;
    fn index(&self, counter: PerfCounter) -> &Counter {
        &self.counters[counter as usize]
    }
}
impl std::ops::IndexMut<PerfCounter> for PerfCounters {
    fn index_mut(&mut self, counter: PerfCounter) -> &mut Counter {
        &mut self.counters[counter as usize]
    }
}
