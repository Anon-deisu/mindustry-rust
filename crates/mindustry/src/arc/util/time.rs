// Source: Arc/arc-core/src/arc/util/Time.java
//! Tick-relative delayed tasks. Handles share one insertion-ordered source queue.
use super::{TaskQueue, TimerTask};
use std::{cell::RefCell, rc::Rc, sync::OnceLock, time::Instant};

pub const TO_SECONDS: f32 = 60.0;
pub const TO_MINUTES: f32 = 60.0 * 60.0;
pub const TO_HOURS: f32 = 60.0 * 60.0 * 60.0;
pub const NANOS_PER_MILLI: i64 = 1_000_000;

type Run<T> = Rc<RefCell<DelayRun<T>>>;
struct DelayRun<T> {
    delay: f32,
    finish: Option<T>,
}
struct QueueState<T> {
    runs: Vec<Run<T>>,
    removal: Vec<Run<T>>,
    pool: Vec<Run<T>>,
    executing: Option<Run<T>>,
    index: usize,
    delta: f32,
}

pub struct DelayQueue<T> {
    state: Rc<RefCell<QueueState<T>>>,
}
impl<T> Clone for DelayQueue<T> {
    fn clone(&self) -> Self {
        Self {
            state: Rc::clone(&self.state),
        }
    }
}
impl<T> Default for DelayQueue<T> {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(QueueState {
                runs: Vec::new(),
                removal: Vec::new(),
                pool: Vec::new(),
                executing: None,
                index: 0,
                delta: 1.0,
            })),
        }
    }
}
impl<T> std::fmt::Debug for DelayQueue<T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("DelayQueue")
            .field("len", &self.len())
            .finish()
    }
}
impl<T> DelayQueue<T> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn run(&self, delay: f32, task: T) {
        let mut state = self.state.borrow_mut();
        let run = match state.pool.pop() {
            Some(run) => {
                let mut value = run.borrow_mut();
                value.delay = delay;
                value.finish = Some(task);
                drop(value);
                run
            }
            None => Rc::new(RefCell::new(DelayRun {
                delay,
                finish: Some(task),
            })),
        };
        state.runs.push(run);
    }
    pub fn schedule(&self, delay: f32, task: T) {
        self.run(delay, task);
    }
    pub fn len(&self) -> usize {
        self.state.borrow().runs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.state.borrow().runs.is_empty()
    }
    /// Time.clear cancels tasks without resetting the global simulation clock.
    pub fn clear(&self) {
        self.state.borrow_mut().runs.clear();
    }
    pub fn begin_update(&self, delta: f32) {
        let mut state = self.state.borrow_mut();
        state.removal.clear();
        state.index = 0;
        state.delta = delta;
    }
    /// Call immediately after executing the task returned by next_due.
    /// Pool reuse deliberately occurs before final removal, as in Arc Time.update.
    pub fn finish_task(&self) {
        let mut state = self.state.borrow_mut();
        let run = state.executing.take().unwrap();
        {
            let mut run_value = run.borrow_mut();
            run_value.delay = 0.0;
            run_value.finish = None;
        }
        state.removal.push(Rc::clone(&run));
        // Pools.obtain creates the DelayRun class pool with its default max=5000.
        // Pool.free resets every object, including one discarded at the limit.
        if state.pool.len() < 5000 {
            state.pool.push(run);
        }
    }
    pub fn finish_update(&self) {
        let mut state = self.state.borrow_mut();
        // Seq.removeAll uses identity for DelayRun (Object.equals), removing the
        // first matching slot per removal entry rather than retaining by value.
        for run in std::mem::take(&mut state.removal) {
            if let Some(index) = state.runs.iter().position(|entry| Rc::ptr_eq(entry, &run)) {
                state.runs.remove(index);
            }
        }
    }
}
impl<T: Clone> DelayQueue<T> {
    /// The iterator observes queue growth during callbacks, matching SeqIterator.
    /// Each entry's delay is subtracted in f32, never converted to an absolute deadline.
    pub fn next_due(&self) -> Option<T> {
        let mut state = self.state.borrow_mut();
        while state.index < state.runs.len() {
            let run = Rc::clone(&state.runs[state.index]);
            state.index += 1;
            let mut run_value = run.borrow_mut();
            run_value.delay -= state.delta;
            if run_value.delay <= 0.0 {
                let task = run_value.finish.as_ref().unwrap().clone();
                drop(run_value);
                state.executing = Some(run);
                return Some(task);
            }
        }
        None
    }
}

/// Arc Time's double accumulators with its public float views. Scheduling is
/// separate so World can expose the shared queue without borrowing this clock.
#[derive(Clone, Copy, Debug)]
pub struct Time {
    pub delta: f32,
    pub time: f32,
    pub global_time: f32,
    time_raw: f64,
    global_time_raw: f64,
}
impl Default for Time {
    fn default() -> Self {
        Self {
            delta: 1.0,
            time: 0.0,
            global_time: 0.0,
            time_raw: 0.0,
            global_time_raw: 0.0,
        }
    }
}
impl Time {
    /// Unlike Time.run, runTask uses the application timer and survives Time.clear.
    pub fn run_task<T>(app: &TaskQueue<T>, delay: f32, task: T) -> TimerTask {
        app.timer().schedule(task, delay / TO_SECONDS)
    }
    pub fn nanos() -> i64 {
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as i64
    }
    pub fn time_since_nanos(previous: i64) -> i64 {
        Self::nanos().wrapping_sub(previous)
    }
    pub fn time_since_millis(previous: i64) -> i64 {
        Self::millis().wrapping_sub(previous)
    }
    pub fn millis() -> i64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => duration.as_millis() as i64,
            Err(error) => {
                let nanos = error.duration().as_nanos();
                -(((nanos + 999_999) / 1_000_000) as i64)
            }
        }
    }
    pub fn update_global(&mut self, graphics_delta_seconds: f32, delta: f32) {
        self.global_time_raw += (graphics_delta_seconds * 60.0) as f64;
        self.delta = delta;
        self.publish();
    }
    pub fn update(&mut self) {
        self.time_raw += self.delta as f64;
        self.publish();
    }
    fn publish(&mut self) {
        if self.time_raw.is_infinite() || self.time_raw.is_nan() {
            self.time_raw = 0.0;
        }
        self.time = self.time_raw as f32;
        self.global_time = self.global_time_raw as f32;
    }
    pub fn internal_time(&self) -> f64 {
        self.time_raw
    }
    pub fn set_internal_time(&mut self, time: f64) {
        self.time_raw = time;
        self.time = time as f32;
    }
    pub fn nanos_to_millis(nanos: i64) -> i64 {
        nanos / NANOS_PER_MILLI
    }
    pub fn millis_to_nanos(millis: i64) -> i64 {
        millis.wrapping_mul(NANOS_PER_MILLI)
    }
}
