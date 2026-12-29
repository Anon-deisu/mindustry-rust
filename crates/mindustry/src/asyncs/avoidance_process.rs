// Source: core/src/mindustry/async/AvoidanceProcess.java
// Source: core/src/mindustry/async/AsyncCore.java
use crate::arc::math::Mathf;
use std::{
    any::Any,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::mpsc,
    thread::{self, JoinHandle},
};

/// One ground-unit contribution, populated only for AI teams without RTS AI.
#[derive(Debug, Clone, Copy)]
pub struct AvoidanceRequest {
    pub tile_x: i16,
    pub tile_y: i16,
    pub radius: f32,
    pub entity_id: i32,
}

#[derive(Debug, Default)]
pub struct AvoidanceProcess {
    pub width: i32,
    pub height: i32,
    buffers: Option<[Option<Vec<i32>>; 2]>,
    swap: bool,
    visible: Option<usize>,
    modified: bool,
    active: bool,
    requests: Vec<AvoidanceRequest>,
    worker: Option<AvoidanceWorker>,
    pending: Option<usize>,
}

#[derive(Debug)]
struct AvoidanceStep {
    width: i32,
    height: i32,
    buffer: Vec<i32>,
    requests: Vec<AvoidanceRequest>,
    modified: bool,
}

impl AvoidanceStep {
    fn process(&mut self) {
        if self.modified {
            self.buffer.fill(0);
        }
        self.modified = !self.requests.is_empty();
        for request in &self.requests {
            let radius_squared = request.radius * request.radius;
            // The argument order is retained from Mathf.clamp(1, ceil(rad), 20).
            let radius = Mathf::clamp_int(1, Mathf::ceil(request.radius), 20);
            for dx in -radius..=radius {
                for dy in -radius..=radius {
                    let x = dx + request.tile_x as i32;
                    let y = dy + request.tile_y as i32;
                    if x >= 0
                        && y >= 0
                        && x < self.width
                        && y < self.height
                        && (dx * dx + dy * dy) as f32 <= radius_squared
                    {
                        let cell = &mut self.buffer[(x + y * self.width) as usize];
                        *cell = (*cell).max(i32::MAX.wrapping_sub(request.entity_id));
                    }
                }
            }
        }
    }
}

#[derive(Debug)]
struct AvoidanceWorker {
    sender: mpsc::Sender<Option<AvoidanceStep>>,
    completed: mpsc::Receiver<Result<AvoidanceStep, Box<dyn Any + Send>>>,
    thread: Option<JoinHandle<()>>,
}

impl AvoidanceWorker {
    fn new() -> Self {
        let (sender, incoming) = mpsc::channel::<Option<AvoidanceStep>>();
        let (result, completed) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("AsyncLogic-Thread".into())
            .spawn(move || {
                while let Ok(Some(mut step)) = incoming.recv() {
                    let completed = catch_unwind(AssertUnwindSafe(|| {
                        step.process();
                        step
                    }));
                    if result.send(completed).is_err() {
                        break;
                    }
                }
            })
            .unwrap();
        Self {
            sender,
            completed,
            thread: Some(thread),
        }
    }
}

impl Drop for AvoidanceWorker {
    fn drop(&mut self) {
        let _ = self.sender.send(None);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl AvoidanceProcess {
    pub fn init(&mut self, width: i32, height: i32) {
        self.end();
        self.width = width;
        self.height = height;
    }

    pub fn reset(&mut self) {
        self.end();
        self.buffers = None;
        self.visible = None;
        self.swap = false;
        self.modified = false;
        self.active = false;
        self.requests.clear();
    }

    /// Lazily activates processing; before the first begin there is no completed buffer.
    pub fn get_avoidance(&mut self) -> Option<&[i32]> {
        if !self.active {
            let len = (self.width * self.height) as usize;
            self.buffers = Some([Some(vec![0; len]), Some(vec![0; len])]);
            self.active = true;
        }
        self.visible_avoidance()
    }

    /// Reads only the published buffer; activation remains on get_avoidance.
    pub fn visible_avoidance(&self) -> Option<&[i32]> {
        self.visible.map(|index| {
            self.buffers.as_ref().unwrap()[index]
                .as_ref()
                .unwrap()
                .as_slice()
        })
    }

    pub fn should_process(&self) -> bool {
        self.active
    }

    pub fn begin(&mut self, requests: impl IntoIterator<Item = AvoidanceRequest>) {
        // A state change can skip AsyncCore.end. Reclaim the previous worker's
        // owned write buffer before publishing it; no grid is copied or recomputed.
        self.end();
        if !self.active {
            return;
        }
        self.requests.clear();
        self.visible = Some(if self.swap { 1 } else { 0 });
        self.requests.extend(requests);
    }

    pub fn process(&mut self) {
        let index = if self.swap { 0 } else { 1 };
        self.swap = !self.swap;
        let Some(buffers) = self.buffers.as_mut() else {
            return;
        };
        let step = AvoidanceStep {
            width: self.width,
            height: self.height,
            buffer: buffers[index].take().unwrap(),
            requests: std::mem::take(&mut self.requests),
            modified: self.modified,
        };
        self.worker
            .get_or_insert_with(AvoidanceWorker::new)
            .sender
            .send(Some(step))
            .unwrap();
        self.pending = Some(index);
    }

    /// AsyncCore.end waits without publishing the new grid until next begin.
    pub fn end(&mut self) {
        if let Some(index) = self.pending.take() {
            let step = match self.worker.as_ref().unwrap().completed.recv().unwrap() {
                Ok(step) => step,
                Err(panic) => resume_unwind(panic),
            };
            self.buffers.as_mut().unwrap()[index] = Some(step.buffer);
            self.requests = step.requests;
            self.modified = step.modified;
        }
    }
}
