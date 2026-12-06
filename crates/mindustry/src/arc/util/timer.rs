// Source: Arc/arc-core/src/arc/util/Timer.java
//! Wall-clock Timer tasks post into the original application TaskQueue.
//! This is independent of simulation Time.run, game pause, and frame polling.
use super::task_queue::{RegisteredTask, TaskQueue};
use std::{
    collections::BTreeMap,
    fmt, io,
    sync::{Arc, Condvar, Mutex, OnceLock, Weak, atomic::{AtomicBool, Ordering}},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

fn now_millis() -> i64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_millis() as i64
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AlreadyScheduled;

impl fmt::Display for AlreadyScheduled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("The same task may not be scheduled twice.")
    }
}
impl std::error::Error for AlreadyScheduled {}
impl From<AlreadyScheduled> for io::Error {
    fn from(error: AlreadyScheduled) -> Self {
        Self::new(io::ErrorKind::InvalidInput, error)
    }
}

struct TaskData<T> {
    timer: Option<(Weak<Shared<T>>, u64)>,
    execute_time_millis: i64,
    interval_millis: i64,
    repeat_count: i32,
}

struct TaskInner<T> {
    data: Mutex<TaskData<T>>,
    app_task: RegisteredTask<T>,
}

/// The original Task identity and its original application post destination.
pub struct TimerTask<T> {
    inner: Arc<TaskInner<T>>,
}

impl<T> Clone for TimerTask<T> {
    fn clone(&self) -> Self { Self { inner: Arc::clone(&self.inner) } }
}

impl<T> TimerTask<T> {
    pub fn cancel(&self) {
        let timer = self.inner.data.lock().unwrap().timer.clone();
        if let Some((shared, id)) = timer.and_then(|(owner, id)| owner.upgrade().map(|owner| (owner, id))) {
            let mut state = shared.state.lock().unwrap();
            let mut data = self.inner.data.lock().unwrap();
            data.execute_time_millis = 0;
            data.timer = None;
            if let Some(timer) = state.timers.get_mut(&id) {
                if let Some(index) = timer.tasks.iter().position(|task| Arc::ptr_eq(task, &self.inner)) {
                    timer.tasks.swap_remove(index);
                }
            }
        } else {
            let mut data = self.inner.data.lock().unwrap();
            data.execute_time_millis = 0;
            data.timer = None;
        }
    }

    pub fn is_scheduled(&self) -> bool {
        self.inner.data.lock().unwrap().timer.is_some()
    }

    pub fn execute_time_millis(&self) -> i64 {
        self.inner.data.lock().unwrap().execute_time_millis
    }
}

struct TimerLease;

struct TimerRecord<T> {
    lease: Weak<TimerLease>,
    tasks: Vec<Arc<TaskInner<T>>>,
}

struct State<T> {
    running: bool,
    // Java uses zero for "not paused". The Rust monotonic origin can itself be
    // zero, so keep the sentinel separate from a pause at that valid instant.
    pause_millis: Option<i64>,
    next_timer: u64,
    instance: Option<(u64, Arc<TimerLease>)>,
    instances: Vec<u64>,
    timers: BTreeMap<u64, TimerRecord<T>>,
}

impl<T> State<T> {
    fn collect_stopped_timers(&mut self) {
        let active = &self.instances;
        self.timers.retain(|id, timer| {
            active.contains(id) || timer.lease.strong_count() != 0
                || timer.tasks.iter().any(|task| Arc::strong_count(task) != 1)
        });
    }
}

struct Shared<T> {
    desktop: AtomicBool,
    state: Mutex<State<T>>,
    wake: Condvar,
    worker: Mutex<Option<JoinHandle<()>>>,
}

/// One application/files lifetime's TimerThread and general-use Timer instance.
/// World reset does not replace this owner or clear its wall-clock tasks.
pub struct TimerSystem<T> {
    app: TaskQueue<T>,
    shared: Arc<Shared<T>>,
}

/// One Timer. Stopping removes it from the source ordered instance sequence;
/// its own unordered task sequence and task deadlines remain unchanged.
pub struct Timer<T> {
    shared: Arc<Shared<T>>,
    id: u64,
    lease: Arc<TimerLease>,
}

impl<T> Clone for Timer<T> {
    fn clone(&self) -> Self {
        Self { shared: Arc::clone(&self.shared), id: self.id, lease: Arc::clone(&self.lease) }
    }
}

impl<T> fmt::Debug for TimerSystem<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TimerSystem").field("timers", &self.shared.state.lock().unwrap().timers.len()).finish()
    }
}

impl<T: 'static> TimerSystem<T> {
    pub fn new(app: TaskQueue<T>) -> Self {
        let _ = now_millis();
        Self {
            app,
            shared: Arc::new(Shared {
                desktop: AtomicBool::new(false),
                state: Mutex::new(State {
                    running: false,
                    pause_millis: None,
                    next_timer: 0,
                    instance: None,
                    instances: Vec::new(),
                    timers: BTreeMap::new(),
                }),
                wake: Condvar::new(),
                worker: Mutex::new(None),
            }),
        }
    }

    /// Platform application type is assigned by the actual launcher, not game state.
    pub fn set_desktop(&self, desktop: bool) {
        self.shared.desktop.store(desktop, Ordering::Relaxed);
    }

    pub fn task(&self, value: T) -> TimerTask<T> {
        TimerTask {
            inner: Arc::new(TaskInner {
                data: Mutex::new(TaskData {
                    timer: None, execute_time_millis: 0, interval_millis: 0, repeat_count: 0,
                }),
                app_task: self.app.register_local(value),
            }),
        }
    }

    pub fn instance(&self) -> io::Result<Timer<T>> {
        start_thread(&self.shared)?;
        let mut state = self.shared.state.lock().unwrap();
        if let Some((id, lease)) = &state.instance {
            return Ok(Timer { shared: Arc::clone(&self.shared), id: *id, lease: Arc::clone(lease) });
        }
        let timer = add_timer(&self.shared, &mut state);
        state.instance = Some((timer.id, Arc::clone(&timer.lease)));
        self.shared.wake.notify_all();
        Ok(timer)
    }

    pub fn new_timer(&self) -> io::Result<Timer<T>> {
        start_thread(&self.shared)?;
        let mut state = self.shared.state.lock().unwrap();
        let timer = add_timer(&self.shared, &mut state);
        self.shared.wake.notify_all();
        Ok(timer)
    }

    pub fn pause(&self) {
        if self.shared.desktop.load(Ordering::Relaxed) { return; }
        self.shared.state.lock().unwrap().pause_millis = Some(now_millis());
        self.shared.wake.notify_all();
    }

    pub fn resume(&self) {
        if self.shared.desktop.load(Ordering::Relaxed) { return; }
        let mut state = self.shared.state.lock().unwrap();
        let delay = now_millis().wrapping_sub(state.pause_millis.unwrap_or(0));
        for id in &state.instances {
            for task in &state.timers[id].tasks {
                let mut data = task.data.lock().unwrap();
                data.execute_time_millis = data.execute_time_millis.wrapping_add(delay);
            }
        }
        state.pause_millis = None;
        self.shared.wake.notify_all();
    }

    /// Core.files identity replacement retires the current TimerThread. Existing
    /// Timer tasks keep their original application queue and can be started again.
    pub fn files_replaced(&self) { self.dispose(); }

    pub fn dispose(&self) { dispose_thread(&self.shared); }
}

impl<T> Drop for TimerSystem<T> {
    fn drop(&mut self) { dispose_thread(&self.shared); }
}

fn add_timer<T>(shared: &Arc<Shared<T>>, state: &mut State<T>) -> Timer<T> {
    state.collect_stopped_timers();
    let id = state.next_timer;
    state.next_timer += 1;
    let lease = Arc::new(TimerLease);
    state.timers.insert(id, TimerRecord { lease: Arc::downgrade(&lease), tasks: Vec::with_capacity(8) });
    state.instances.push(id);
    Timer { shared: Arc::clone(shared), id, lease }
}

impl<T: 'static> Timer<T> {
    pub fn post_task(&self, task: TimerTask<T>) -> Result<TimerTask<T>, AlreadyScheduled> {
        self.schedule_task(task, 0.0, 0.0, 0)
    }

    pub fn schedule_task(
        &self, task: TimerTask<T>, delay_seconds: f32, interval_seconds: f32, repeat_count: i32,
    ) -> Result<TimerTask<T>, AlreadyScheduled> {
        {
            let mut state = self.shared.state.lock().unwrap();
            let mut data = task.inner.data.lock().unwrap();
            if data.timer.is_some() { return Err(AlreadyScheduled); }
            data.timer = Some((Arc::downgrade(&self.shared), self.id));
            data.execute_time_millis = now_millis().wrapping_add((delay_seconds * 1000.0) as i64);
            data.interval_millis = (interval_seconds * 1000.0) as i64;
            data.repeat_count = repeat_count;
            state.timers.get_mut(&self.id).unwrap().tasks.push(Arc::clone(&task.inner));
        }
        self.shared.wake.notify_all();
        Ok(task)
    }

    pub fn stop(&self) {
        let mut state = self.shared.state.lock().unwrap();
        if let Some(index) = state.instances.iter().position(|id| *id == self.id) {
            state.instances.remove(index);
        }
    }

    pub fn start(&self) -> io::Result<()> {
        start_thread(&self.shared)?;
        let mut state = self.shared.state.lock().unwrap();
        if !state.instances.contains(&self.id) {
            state.instances.push(self.id);
            self.shared.wake.notify_all();
        }
        Ok(())
    }

    pub fn clear(&self) {
        let mut state = self.shared.state.lock().unwrap();
        let timer = state.timers.get_mut(&self.id).unwrap();
        for task in &timer.tasks {
            let mut data = task.data.lock().unwrap();
            data.execute_time_millis = 0;
            data.timer = None;
        }
        timer.tasks.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.shared.state.lock().unwrap().timers[&self.id].tasks.is_empty()
    }

    pub fn delay(&self, delay_millis: i64) {
        let state = self.shared.state.lock().unwrap();
        for task in &state.timers[&self.id].tasks {
            let mut data = task.data.lock().unwrap();
            data.execute_time_millis = data.execute_time_millis.wrapping_add(delay_millis);
        }
    }
}

fn start_thread<T: 'static>(shared: &Arc<Shared<T>>) -> io::Result<()> {
    let mut worker = shared.worker.lock().unwrap();
    if worker.is_some() { return Ok(()); }
    {
        let mut state = shared.state.lock().unwrap();
        state.running = true;
        state.pause_millis = None;
    }
    let owner = Arc::clone(shared);
    *worker = Some(thread::Builder::new().name("Timer".into()).spawn(move || run_thread(owner))?);
    Ok(())
}

fn run_thread<T>(shared: Arc<Shared<T>>) {
    loop {
        let mut state = shared.state.lock().unwrap();
        if !state.running { break; }
        state.collect_stopped_timers();
        let mut wait_millis = 5000i64;
        if state.pause_millis.is_none() {
            let now = now_millis();
            for i in 0..state.instances.len() {
                let id = state.instances[i];
                let timer = state.timers.get_mut(&id).unwrap();
                let mut index = 0;
                while index < timer.tasks.len() {
                    let task = Arc::clone(&timer.tasks[index]);
                    let mut data = task.data.lock().unwrap();
                    if data.execute_time_millis > now {
                        wait_millis = wait_millis.min(data.execute_time_millis.wrapping_sub(now));
                        index += 1;
                        continue;
                    }
                    if data.repeat_count == 0 {
                        data.timer = None;
                        timer.tasks.swap_remove(index);
                    } else {
                        data.execute_time_millis = now.wrapping_add(data.interval_millis);
                        wait_millis = wait_millis.min(data.interval_millis);
                        if data.repeat_count > 0 { data.repeat_count -= 1; }
                        index += 1;
                    }
                    task.app_task.post();
                }
            }
        }
        if wait_millis > 0 {
            drop(shared.wake.wait_timeout(state, Duration::from_millis(wait_millis as u64)).unwrap());
        }
        // A zero/negative interval still exits the original synchronized block
        // each iteration, allowing cancel/stop/pause/dispose to acquire it.
    }
}

fn dispose_thread<T>(shared: &Shared<T>) {
    let mut worker = shared.worker.lock().unwrap();
    {
        let mut state = shared.state.lock().unwrap();
        state.running = false;
        state.instances.clear();
        state.instance = None;
        shared.wake.notify_all();
    }
    if let Some(thread) = worker.take() {
        thread.join().unwrap();
    }
}
