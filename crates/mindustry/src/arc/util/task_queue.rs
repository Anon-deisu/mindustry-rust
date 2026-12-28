// Source: Arc/arc-core/src/arc/util/TaskQueue.java
use super::Timer;
use std::sync::{Arc, Mutex};

struct QueueState<T> {
    pending: Vec<T>,
    executed: Vec<T>,
    timer: Option<Timer<T>>,
}

/// Application posts, separate from simulation Time.run. Posts made while a
/// batch is executing remain pending until the next application drain.
pub struct TaskQueue<T> {
    state: Arc<Mutex<QueueState<T>>>,
}

impl<T> Default for TaskQueue<T> {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(QueueState {
                pending: Vec::new(),
                executed: Vec::new(),
                timer: None,
            })),
        }
    }
}

impl<T> Clone for TaskQueue<T> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
}

impl<T> std::fmt::Debug for TaskQueue<T> {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("TaskQueue")
            .field("size", &self.size())
            .finish()
    }
}

impl<T> TaskQueue<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn size(&self) -> usize {
        let state = self.state.lock().unwrap();
        state.pending.len() + state.timer.as_ref().map_or(0, Timer::posted_count)
    }

    /// Arc Timer.instance belongs to the application, not the current World tick.
    pub fn timer(&self) -> Timer<T> {
        let mut state = self.state.lock().unwrap();
        state.timer.get_or_insert_with(Timer::new).clone()
    }
}

impl<T: Clone> QueueState<T> {
    fn collect_timer_posts(&mut self) {
        if let Some(timer) = &self.timer {
            timer.collect_posts(&mut self.pending);
        }
    }
}

impl<T: Clone> TaskQueue<T> {
    /// Like Arc, clear cancels pending tasks, not the batch already executing.
    pub fn clear(&self) {
        let mut state = self.state.lock().unwrap();
        state.collect_timer_posts();
        state.pending.clear();
    }

    pub fn post(&self, task: T) {
        let mut state = self.state.lock().unwrap();
        // Timer deliveries already posted precede this ordinary Core.app.post.
        state.collect_timer_posts();
        state.pending.push(task);
    }

    pub fn run(&self, mut execute: impl FnMut(T)) {
        match self.try_run(|task| {
            execute(task);
            Ok::<(), std::convert::Infallible>(())
        }) {
            Ok(()) => (),
            Err(never) => match never {},
        }
    }

    /// A thrown application task interrupts this batch immediately. Pending
    /// tasks and the current executed array retain the source TaskQueue lifetime.
    pub fn try_run<E>(&self, mut execute: impl FnMut(T) -> Result<(), E>) -> Result<(), E> {
        {
            let mut state = self.state.lock().unwrap();
            state.collect_timer_posts();
            let QueueState {
                pending, executed, ..
            } = &mut *state;
            executed.clear();
            std::mem::swap(pending, executed);
        }
        let mut index = 0;
        loop {
            let task = self.state.lock().unwrap().executed.get(index).cloned();
            let Some(task) = task else { break };
            index += 1;
            execute(task)?;
        }
        Ok(())
    }
}
