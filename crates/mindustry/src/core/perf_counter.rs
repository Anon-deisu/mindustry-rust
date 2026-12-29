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
    pub const fn name(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::Update => "update",
            Self::Other => "other",
            Self::StateUpdate => "stateUpdate",
            Self::EntityMisc => "entityMisc",
            Self::EntityUpdate => "entityUpdate",
            Self::BuildingUpdate => "buildingUpdate",
            Self::PowerUpdate => "powerUpdate",
            Self::UnitUpdate => "unitUpdate",
            Self::UnitPhysicsAsync => "unitPhysicsAsync",
            Self::UnitPhysicsWait => "unitPhysicsWait",
            Self::BulletUpdate => "bulletUpdate",
            Self::Ui => "ui",
            Self::Render => "render",
        }
    }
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
    frame_id: i64,
}
impl Default for PerfCounters {
    fn default() -> Self {
        Self {
            counters: std::array::from_fn(|_| Counter::default()),
            frame_id: 0,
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

impl PerfCounters {
    pub fn begin(&mut self, counter: PerfCounter) {
        self.counters[counter as usize].begin(self.frame_id);
    }
    pub fn end(&mut self, counter: PerfCounter) {
        self.counters[counter as usize].end(self.frame_id, 0);
    }
    pub fn end_excluding(&mut self, counter: PerfCounter, excluded: PerfCounter) {
        let subtract = self[excluded].latest_value_ns();
        self.counters[counter as usize].end(self.frame_id, subtract);
    }
    pub fn add(&mut self, counter: PerfCounter, nanos: i64) {
        self.counters[counter as usize].add(nanos, self.frame_id);
    }

    // Source: core/src/mindustry/ClientLauncher.java
    /// With a frame cap the native event loop waits *between* redraws instead
    /// of sleeping inside update(). Close that sample once the actual wait ends.
    pub fn begin_client_update(&mut self, frame_id: i64) {
        if self[PerfCounter::Update].begin_time.is_some() {
            self.end_client_update();
        }
        self.frame_id = frame_id;
        self.begin(PerfCounter::Update);
    }

    pub fn end_client_update(&mut self) {
        use PerfCounter::*;
        self.end(Update);
        let mut remaining = self[Update].latest_value_ns();
        for counter in PerfCounter::DISPLAYED {
            if counter != Other {
                remaining -= self[counter].latest_value_ns();
            }
        }
        self.add(Other, remaining);
        for counter in &mut self.counters {
            counter.check_update(self.frame_id);
        }
    }

    /// The desktop draw list submits the UI tail in the same pass as the
    /// world. Attribute that tail to UI once, not to both render and UI.
    pub fn finish_drawing(&mut self, submitted_ui_nanos: u64) {
        use PerfCounter::*;
        let frame = self.frame_id;
        self[Render].part_value -= submitted_ui_nanos;
        self[Ui].part_value += submitted_ui_nanos;
        self[Render].finish_parts(frame);
        self[Ui].finish_parts(frame);
    }
}
