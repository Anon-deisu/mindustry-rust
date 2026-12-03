// Source: Arc/arc-core/src/arc/util/TaskQueue.java
use std::sync::{Arc, Mutex};

struct QueueState<T> {
    pending: Vec<T>,
    executed: Vec<T>,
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
        self.state.lock().unwrap().pending.len()
    }

    /// Like Arc, clear cancels pending tasks, not the batch already executing.
    pub fn clear(&self) {
        self.state.lock().unwrap().pending.clear();
    }

    pub fn post(&self, task: T) {
        self.state.lock().unwrap().pending.push(task);
    }
}

impl<T: Clone> TaskQueue<T> {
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
            let QueueState { pending, executed } = &mut *state;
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
