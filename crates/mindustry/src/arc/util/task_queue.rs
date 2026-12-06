// Source: Arc/arc-core/src/arc/util/TaskQueue.java
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

enum PostedTask<T> {
    Local(u64),
    Registered(u64, Arc<()>),
    Thread(Arc<dyn Fn() -> T + Send + Sync>),
}

impl<T> Clone for PostedTask<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Local(id) => Self::Local(*id),
            Self::Registered(id, lease) => Self::Registered(*id, Arc::clone(lease)),
            Self::Thread(factory) => Self::Thread(Arc::clone(factory)),
        }
    }
}

struct QueueState<T> {
    pending: Vec<PostedTask<T>>,
    executed: Vec<PostedTask<T>>,
}

struct LocalTasks<T> {
    next_id: u64,
    values: HashMap<u64, T>,
    registered: HashMap<u64, (std::sync::Weak<()>, T)>,
}

impl<T> LocalTasks<T> {
    fn collect_registered(&mut self) {
        self.registered.retain(|_, (lease, _)| lease.strong_count() != 0);
    }
}

/// Application posts, separate from simulation Time.run. Posts made while a
/// batch is executing remain pending until the next application drain.
pub struct TaskQueue<T> {
    state: Arc<Mutex<QueueState<T>>>,
    local: Rc<RefCell<LocalTasks<T>>>,
}

/// The same application queue's cross-thread post endpoint. Local Rc-backed
/// tasks stay with their owner; a worker posts a Send factory into the original
/// pending sequence and that factory produces its task on the application thread.
pub struct ThreadPoster<T> {
    state: Arc<Mutex<QueueState<T>>>,
}

/// A reusable post of one original owner-thread task. The task value stays in
/// the application registry; handles and queued entries retain the same lease.
/// No Rc-backed application value crosses the timer or worker thread boundary.
pub struct RegisteredTask<T> {
    state: Arc<Mutex<QueueState<T>>>,
    id: u64,
    lease: Arc<()>,
}

impl<T> Clone for RegisteredTask<T> {
    fn clone(&self) -> Self {
        Self { state: Arc::clone(&self.state), id: self.id, lease: Arc::clone(&self.lease) }
    }
}

impl<T> RegisteredTask<T> {
    pub fn post(&self) {
        self.state.lock().unwrap().pending.push(PostedTask::Registered(
            self.id, Arc::clone(&self.lease),
        ));
    }
}

impl<T> Clone for ThreadPoster<T> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
}

impl<T> ThreadPoster<T> {
    pub fn post(&self, factory: impl Fn() -> T + Send + Sync + 'static) {
        self.state
            .lock()
            .unwrap()
            .pending
            .push(PostedTask::Thread(Arc::new(factory)));
    }
}

impl<T> Default for TaskQueue<T> {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(QueueState {
                pending: Vec::new(),
                executed: Vec::new(),
            })),
            local: Rc::new(RefCell::new(LocalTasks {
                next_id: 0,
                values: HashMap::new(),
                registered: HashMap::new(),
            })),
        }
    }
}

impl<T> Clone for TaskQueue<T> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
            local: Rc::clone(&self.local),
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
        let mut state = self.state.lock().unwrap();
        let mut local = self.local.borrow_mut();
        for task in state.pending.drain(..) {
            if let PostedTask::Local(id) = task {
                local.values.remove(&id);
            }
        }
        local.collect_registered();
    }

    pub fn post(&self, task: T) {
        let id = {
            let mut local = self.local.borrow_mut();
            let id = local.next_id;
            local.next_id += 1;
            local.values.insert(id, task);
            id
        };
        self.state.lock().unwrap().pending.push(PostedTask::Local(id));
    }

    pub fn thread_poster(&self) -> ThreadPoster<T> {
        ThreadPoster {
            state: Arc::clone(&self.state),
        }
    }

    /// Registers one reusable task without posting it. Its original value is
    /// retained while any handle or pending/executing post retains the lease.
    pub fn register_local(&self, task: T) -> RegisteredTask<T> {
        let lease = Arc::new(());
        let id = {
            let mut local = self.local.borrow_mut();
            local.collect_registered();
            let id = local.next_id;
            local.next_id += 1;
            local.registered.insert(id, (Arc::downgrade(&lease), task));
            id
        };
        RegisteredTask { state: Arc::clone(&self.state), id, lease }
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
            let mut local = self.local.borrow_mut();
            for task in state.executed.drain(..) {
                if let PostedTask::Local(id) = task {
                    local.values.remove(&id);
                }
            }
            local.collect_registered();
            let QueueState { pending, executed } = &mut *state;
            std::mem::swap(pending, executed);
        }
        let mut index = 0;
        loop {
            let task = self.state.lock().unwrap().executed.get(index).cloned();
            let Some(task) = task else { break };
            index += 1;
            let task = match task {
                PostedTask::Local(id) => self.local.borrow().values[&id].clone(),
                PostedTask::Registered(id, _lease) => self.local.borrow().registered[&id].1.clone(),
                PostedTask::Thread(factory) => factory(),
            };
            execute(task)?;
        }
        Ok(())
    }
}
