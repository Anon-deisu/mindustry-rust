// Source: core/src/mindustry/graphics/ParticleRenderer.java
//! Experimental point sprites. These are separate from ordinary EffectState draws.
use super::Viewport;
use crate::arc::{
    math::{Mathf, Rect},
    util::threads::MAIN_EXECUTOR,
};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::Receiver,
    },
};

const USE_ASYNC: bool = !cfg!(any(target_os = "ios", target_os = "android"));
const MAX_PARTICLES: usize = 100_000;
const MAX_PARTICLES_PER_FRAME: usize = 25_000;
const GLOBAL_DRAG: f32 = 0.05;
const CULL_PADDING: f32 = 8.0 * 3.0;

#[derive(Default)]
struct ParticleBuffers {
    data: Vec<[f32; 9]>,
    vertices: Vec<[f32; 4]>,
}

impl ParticleBuffers {
    fn update(&mut self, delta: f32, count: &AtomicUsize) {
        let drag = Mathf::max(1.0 - GLOBAL_DRAG * delta, 0.0);
        let mut i = 0;
        while i < self.data.len() {
            let [time, lifetime, x, y, vx, vy, ..] = &mut self.data[i];
            *time += delta;
            if *time >= *lifetime {
                self.data.swap_remove(i);
            } else {
                *x += *vx * delta;
                *y += *vy * delta;
                *vx *= drag;
                *vy *= drag;
                i += 1;
            }
        }
        count.store(self.data.len(), Ordering::SeqCst);

        self.vertices.clear();
        for &[time, lifetime, x, y, _, _, from, to, color] in &self.data {
            let size = Mathf::lerp(from, to, Mathf::clamp(time / lifetime));
            self.vertices.push([x, y, size, color]);
        }
    }
}

pub struct ParticleRenderer {
    buffers: ParticleBuffers,
    added: Vec<[f32; 9]>,
    count: Arc<AtomicUsize>,
    task: Option<Receiver<ParticleBuffers>>,
}

impl Default for ParticleRenderer {
    fn default() -> Self {
        Self {
            buffers: ParticleBuffers {
                data: Vec::with_capacity(MAX_PARTICLES),
                vertices: Vec::with_capacity(MAX_PARTICLES),
            },
            added: Vec::with_capacity(MAX_PARTICLES_PER_FRAME),
            count: Arc::new(AtomicUsize::new(0)),
            task: None,
        }
    }
}

impl ParticleRenderer {
    pub fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    /// Color is Arc's packed Color.toFloatBits(), not a numeric RGBA value.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        camera: Viewport,
        x: f32,
        y: f32,
        lifetime: f32,
        vx: f32,
        vy: f32,
        size_from: f32,
        size_to: f32,
        color: f32,
    ) {
        // The source checks a rectangle centered on the added position itself.
        if self.added.len() >= MAX_PARTICLES_PER_FRAME
            || !Rect::new(
                x - camera.width / 2.0 - size_from - CULL_PADDING,
                y - camera.height / 2.0 - size_from - CULL_PADDING,
                camera.width + size_from * 2.0 + CULL_PADDING * 2.0,
                camera.height + size_from * 2.0 + CULL_PADDING * 2.0,
            )
            .contains(x, y)
        {
            return;
        }
        self.added.push([
            0.0,
            lifetime,
            x,
            y,
            vx,
            vy,
            size_from * 2.0,
            size_to * 2.0,
            color,
        ]);
    }

    /// Upload last frame's vertices before handing the new simulation to the executor.
    pub fn update(&mut self, delta: f32, upload: impl FnOnce(&[[f32; 4]])) -> io::Result<()> {
        if let Some(task) = self.task.take() {
            self.buffers = task.recv().map_err(io::Error::other)?;
        }
        let free = MAX_PARTICLES - self.buffers.data.len();
        let offset = self.added.len() - free.min(self.added.len());
        self.buffers.data.extend_from_slice(&self.added[offset..]);
        self.count.store(self.buffers.data.len(), Ordering::SeqCst);
        self.added.clear();
        upload(&self.buffers.vertices);

        if USE_ASYNC {
            let mut buffers = std::mem::take(&mut self.buffers);
            let count = Arc::clone(&self.count);
            self.task = Some(MAIN_EXECUTOR.submit(move || {
                buffers.update(delta, &count);
                buffers
            })?);
        } else {
            self.buffers.update(delta, &self.count);
        }
        Ok(())
    }
}
