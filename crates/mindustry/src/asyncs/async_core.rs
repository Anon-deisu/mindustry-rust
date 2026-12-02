// Source: core/src/mindustry/async/AsyncCore.java
use super::AsyncProcess;
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};

type Process = Arc<Mutex<dyn AsyncProcess>>;
type ProcessResult = Result<(), Box<dyn Any + Send>>;

struct Worker {
    sender: mpsc::Sender<bool>,
    receiver: mpsc::Receiver<ProcessResult>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn new(process: Process) -> Self {
        let (sender, incoming) = mpsc::channel();
        let (completed, receiver) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("AsyncLogic-Thread".into())
            .spawn(move || {
                while incoming.recv() == Ok(true) {
                    let result =
                        catch_unwind(AssertUnwindSafe(|| process.lock().unwrap().process()));
                    if completed.send(result).is_err() {
                        break;
                    }
                }
            })
            .unwrap();
        Self {
            sender,
            receiver,
            thread: Some(thread),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.sender.send(false);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The process list is supplied by application wiring (physics and avoidance).
pub struct AsyncCore {
    pub processes: Vec<Process>,
    workers: Vec<Worker>,
    pending: Vec<usize>,
}

impl AsyncCore {
    pub fn new(processes: Vec<Process>) -> Self {
        Self {
            processes,
            workers: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub fn world_loaded(&mut self) {
        self.complete();
        for process in &self.processes {
            process.lock().unwrap().init();
        }
    }

    pub fn reset(&mut self) {
        self.complete();
        for process in &self.processes {
            process.lock().unwrap().reset();
        }
    }

    pub fn begin(&mut self, playing: bool) {
        if !playing {
            return;
        }
        for process in &self.processes {
            process.lock().unwrap().begin();
        }
        if self.workers.is_empty() {
            self.workers = self
                .processes
                .iter()
                .map(|process| Worker::new(Arc::clone(process)))
                .collect();
        }
        self.pending.clear();
        for (index, process) in self.processes.iter().enumerate() {
            if process.lock().unwrap().should_process() {
                self.workers[index].sender.send(true).unwrap();
                self.pending.push(index);
            }
        }
    }

    pub fn end(&mut self, playing: bool) {
        if !playing {
            return;
        }
        self.complete();
        for process in &self.processes {
            process.lock().unwrap().end();
        }
    }

    pub fn complete(&mut self) {
        for index in self.pending.drain(..) {
            if let Err(panic) = self.workers[index].receiver.recv().unwrap() {
                resume_unwind(panic);
            }
        }
    }
}
