// Source: Arc/arc-core/src/arc/util/Threads.java:executor
// Source: Arc/arc-core/src/arc/Core.java:executor
// Source: core/src/mindustry/Vars.java:mainExecutor
use std::{
    io,
    sync::{Arc, LazyLock, Mutex, mpsc},
    thread,
};

type Job = Box<dyn FnOnce() + Send>;

/// Source: Arc/arc-core/src/arc/util/Threads.java:daemon
/// A detached Rust thread, like an Arc daemon, never keeps the process alive.
pub fn daemon<T: Send + 'static>(
    name: &str,
    run: impl FnOnce() -> T + Send + 'static,
) -> io::Result<thread::JoinHandle<T>> {
    thread::Builder::new().name(name.into()).spawn(run)
}

/// Core.executor is shared by all submitters. Fixed-pool workers are created
/// on submission and stay alive for the lifetime of the executor.
pub static MAIN_EXECUTOR: LazyLock<Executor> = LazyLock::new(|| {
    Executor::new("Main Executor", thread::available_parallelism().unwrap().get())
});

pub struct Executor {
    name: String,
    threads: usize,
    workers: Mutex<usize>,
    queue: mpsc::Sender<Job>,
    jobs: Arc<Mutex<mpsc::Receiver<Job>>>,
}

impl Executor {
    pub fn new(name: &str, threads: usize) -> Self {
        assert!(threads > 0);
        let (queue, jobs) = mpsc::channel();
        Self {
            name: name.to_owned(),
            threads,
            workers: Mutex::new(0),
            queue,
            jobs: Arc::new(Mutex::new(jobs)),
        }
    }

    pub fn submit<T: Send + 'static>(
        &self,
        run: impl FnOnce() -> T + Send + 'static,
    ) -> io::Result<mpsc::Receiver<T>> {
        let (complete, result) = mpsc::channel();
        let job: Job = Box::new(move || {
            let _ = complete.send(run());
        });
        let mut workers = self.workers.lock().unwrap();
        if *workers < self.threads {
            let jobs = Arc::clone(&self.jobs);
            daemon(&self.name, move || {
                job();
                loop {
                    let next = jobs.lock().unwrap().recv();
                    let Ok(next) = next else { break };
                    next();
                }
            })?;
            *workers += 1;
        } else {
            self.queue.send(job).unwrap();
        }
        Ok(result)
    }
}
