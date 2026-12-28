// Source: Arc/arc-core/src/arc/util/Timer.java
//! One wall clock per application queue. The worker posts tickets; actual
//! game objects and callbacks, including Rc-backed runnables, stay on the app thread.
use super::Time;
use std::{
    collections::HashMap,
    sync::{Arc, Condvar, Mutex, Weak},
    thread::{self, JoinHandle},
    time::Duration,
};

fn now_ms() -> i64 {
    Time::nanos_to_millis(Time::nanos())
}

struct Task {
    id: u64,
    execute: i64,
    interval: i64,
    repeats: i32,
    scheduled: bool,
}

/// Cancellation stops future posts, not callbacks already posted to Core.app.
#[derive(Clone)]
pub struct TimerTask {
    driver: Weak<Driver>,
    task: Arc<Mutex<Task>>,
}

impl TimerTask {
    pub fn cancel(&self) {
        if let Some(driver) = self.driver.upgrade() {
            let mut schedule = driver.schedule.lock().unwrap();
            let mut task = self.task.lock().unwrap();
            if task.scheduled {
                let index = schedule
                    .tasks
                    .iter()
                    .position(|t| Arc::ptr_eq(t, &self.task))
                    .unwrap();
                schedule.tasks.swap_remove(index);
                schedule.released.push(task.id);
                task.scheduled = false;
            }
            task.execute = 0;
        } else {
            self.task.lock().unwrap().execute = 0;
        }
    }

    pub fn is_scheduled(&self) -> bool {
        self.task.lock().unwrap().scheduled
    }

    pub fn execute_time_millis(&self) -> i64 {
        self.task.lock().unwrap().execute
    }
}

#[derive(Default)]
struct Schedule {
    next_id: u64,
    tasks: Vec<Arc<Mutex<Task>>>,
    posted: Vec<u64>,
    released: Vec<u64>,
    paused_at: Option<i64>,
    stopped: bool,
    disposed: bool,
}

impl Schedule {
    fn update(&mut self, now: i64) -> i64 {
        let mut wait = 5000;
        let mut i = 0;
        while i < self.tasks.len() {
            let mut task = self.tasks[i].lock().unwrap();
            if task.execute > now {
                wait = wait.min(task.execute.wrapping_sub(now));
                i += 1;
                continue;
            }
            self.posted.push(task.id);
            if task.repeats == 0 {
                task.scheduled = false;
                self.released.push(task.id);
                drop(task);
                // Timer.tasks is an unordered Seq: recheck the swapped-in task.
                self.tasks.swap_remove(i);
            } else {
                task.execute = now.wrapping_add(task.interval);
                wait = wait.min(task.interval);
                if task.repeats > 0 {
                    task.repeats -= 1;
                }
                i += 1;
            }
        }
        wait
    }

    fn delay(&self, millis: i64) {
        for task in &self.tasks {
            let mut task = task.lock().unwrap();
            task.execute = task.execute.wrapping_add(millis);
        }
    }

    fn clear(&mut self) {
        for task in self.tasks.drain(..) {
            let mut task = task.lock().unwrap();
            task.execute = 0;
            task.scheduled = false;
            self.released.push(task.id);
        }
    }
}

#[derive(Default)]
struct Driver {
    schedule: Mutex<Schedule>,
    wake: Condvar,
}

impl Driver {
    fn run(&self) {
        let mut state = self.schedule.lock().unwrap();
        while !state.disposed {
            if state.paused_at.is_some() || state.stopped || state.tasks.is_empty() {
                state = self.wake.wait(state).unwrap();
            } else {
                let wait = state.update(now_ms());
                if wait > 0 {
                    state = self
                        .wake
                        .wait_timeout(state, Duration::from_millis(wait as u64))
                        .unwrap()
                        .0;
                } else {
                    drop(state);
                    state = self.schedule.lock().unwrap();
                }
            }
        }
    }
}

struct TimerState<T> {
    driver: Arc<Driver>,
    worker: Option<JoinHandle<()>>,
    callbacks: Mutex<HashMap<u64, T>>,
}

impl<T> Drop for TimerState<T> {
    fn drop(&mut self) {
        let mut schedule = self.driver.schedule.lock().unwrap();
        schedule.clear();
        schedule.disposed = true;
        self.driver.wake.notify_one();
        drop(schedule);
        self.worker.take().unwrap().join().unwrap();
    }
}

pub struct Timer<T>(Arc<TimerState<T>>);

impl<T> Clone for Timer<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Timer<T> {
    pub(super) fn new() -> Self {
        let driver = Arc::new(Driver::default());
        let thread_driver = driver.clone();
        let worker = thread::Builder::new()
            .name("Timer".into())
            .spawn(move || thread_driver.run())
            .unwrap();
        Self(Arc::new(TimerState {
            driver,
            worker: Some(worker),
            callbacks: Mutex::new(HashMap::new()),
        }))
    }

    pub fn schedule(&self, callback: T, delay_seconds: f32) -> TimerTask {
        self.schedule_repeating(callback, delay_seconds, 0.0, 0)
    }

    /// repeat_count counts *additional* invocations. Negative repeats indefinitely.
    pub fn schedule_repeating(
        &self,
        callback: T,
        delay_seconds: f32,
        interval_seconds: f32,
        repeat_count: i32,
    ) -> TimerTask {
        let driver = &self.0.driver;
        let mut schedule = driver.schedule.lock().unwrap();
        let id = schedule.next_id;
        schedule.next_id += 1;
        self.0.callbacks.lock().unwrap().insert(id, callback);
        let task = Arc::new(Mutex::new(Task {
            id,
            execute: now_ms().wrapping_add((delay_seconds * 1000.0) as i64),
            interval: (interval_seconds * 1000.0) as i64,
            repeats: repeat_count,
            scheduled: true,
        }));
        schedule.tasks.push(task.clone());
        driver.wake.notify_one();
        TimerTask {
            driver: Arc::downgrade(driver),
            task,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.driver.schedule.lock().unwrap().tasks.is_empty()
    }

    pub fn clear(&self) {
        self.0.driver.schedule.lock().unwrap().clear();
    }

    pub fn delay(&self, millis: i64) {
        self.0.driver.schedule.lock().unwrap().delay(millis);
        self.0.driver.wake.notify_one();
    }

    pub fn stop(&self) {
        self.0.driver.schedule.lock().unwrap().stopped = true;
    }

    pub fn start(&self) {
        self.0.driver.schedule.lock().unwrap().stopped = false;
        self.0.driver.wake.notify_one();
    }

    /// Non-desktop application pause. A game-state pause does not suspend Timer.
    pub fn pause(&self) {
        self.0.driver.schedule.lock().unwrap().paused_at = Some(now_ms());
    }

    pub fn resume(&self) {
        let mut schedule = self.0.driver.schedule.lock().unwrap();
        if let Some(start) = schedule.paused_at.take() {
            schedule.delay(now_ms().wrapping_sub(start));
            self.0.driver.wake.notify_one();
        }
    }

    pub(super) fn posted_count(&self) -> usize {
        self.0.driver.schedule.lock().unwrap().posted.len()
    }

    pub(super) fn collect_posts(&self, pending: &mut Vec<T>)
    where
        T: Clone,
    {
        let (posted, released) = {
            let mut schedule = self.0.driver.schedule.lock().unwrap();
            (
                std::mem::take(&mut schedule.posted),
                std::mem::take(&mut schedule.released),
            )
        };
        let mut callbacks = self.0.callbacks.lock().unwrap();
        for id in posted {
            pending.push(callbacks[&id].clone());
        }
        for id in released {
            callbacks.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arc::util::TaskQueue;

    #[test]
    fn timer_posts_share_app_order_and_use_unordered_removal() {
        let queue = TaskQueue::new();
        let timer = queue.timer();
        timer.stop();
        queue.post(0);
        let start = now_ms();
        let first = Time::run_task(&queue, 7.0, 1);
        assert!((start + 116..=now_ms() + 116).contains(&first.execute_time_millis()));
        Time::run_task(&queue, 7.0, 2);
        let last = Time::run_task(&queue, 7.0, 3);
        timer
            .0
            .driver
            .schedule
            .lock()
            .unwrap()
            .update(last.execute_time_millis());
        assert!(timer.is_empty());
        assert!(!first.is_scheduled());
        first.cancel();
        queue.post(4);
        let mut seen = Vec::new();
        queue.run(|task| {
            seen.push(task);
            if task == 1 {
                queue.post(5);
            }
        });
        assert_eq!(seen, [0, 1, 3, 2, 4]);
        assert_eq!(queue.size(), 1);
    }

    #[test]
    fn timer_repeat_uses_poll_time_and_cancel_keeps_existing_posts() {
        let queue = TaskQueue::new();
        let timer = queue.timer();
        timer.stop();
        let task = timer.schedule_repeating(1, 0.0, 0.0259, 1);
        let now = task.execute_time_millis() + 150;
        {
            let mut state = timer.0.driver.schedule.lock().unwrap();
            assert_eq!(state.update(now), 25);
            assert_eq!(task.execute_time_millis(), now + 25);
            state.update(now + 25);
        }
        assert!(!task.is_scheduled());
        let forever = timer.schedule_repeating(2, 0.0, 1.0, -1);
        timer
            .0
            .driver
            .schedule
            .lock()
            .unwrap()
            .update(forever.execute_time_millis());
        forever.cancel();
        assert!(timer.is_empty());
        let mut seen = Vec::new();
        queue.run(|task| seen.push(task));
        assert_eq!(seen, [1, 1, 2]);
    }
}
