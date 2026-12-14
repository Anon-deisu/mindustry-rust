// Source: core/src/mindustry/graphics/ParticleRenderer.java
//! Experimental point-sprite particle renderer.
//!
//! Particle coordinates and sizes are in world units. Colors use Arc's packed
//! float representation, matching `VertexAttribute.color` in the source.
use super::{draw::{DrawList, Primitive}, floor_renderer::Viewport};

const MAX_PARTICLES: usize = 100_000;
const MAX_PARTICLES_PER_FRAME: usize = 25_000;
const PARTICLE_SIZE: usize = 9;
const PARTICLE_VERTEX_SIZE: usize = 4;
const GLOBAL_DRAG: f32 = 0.05;
const CULL_PADDING: f32 = 8.0 * 3.0;

/// Camera values used by `ParticleRenderer.add` and its point-size shader.
#[derive(Clone, Copy, Debug)]
pub struct ParticleView {
    pub viewport: Viewport,
    /// Physical graphics width, used by the original point-size shader.
    pub screen_width: f32,
}

/// Simulation and upload buffers for the source's WIP particle renderer.
///
/// `uploaded_vertices` models the mesh contents. `vertex_buffer` is built from
/// the just-updated particle state and uploaded by the following update, which
/// preserves the original one-frame mesh upload boundary.
pub struct ParticleRenderer {
    data: Vec<f32>,
    count: usize,
    add_buffer: Vec<f32>,
    add_count: usize,
    vertex_buffer: Vec<f32>,
    vertex_buffer_length: usize,
    uploaded_vertices: Vec<f32>,
}

impl Default for ParticleRenderer {
    fn default() -> Self { Self::new() }
}

impl ParticleRenderer {
    pub fn new() -> Self {
        Self {
            data: vec![0.0; MAX_PARTICLES * PARTICLE_SIZE],
            count: 0,
            add_buffer: vec![0.0; MAX_PARTICLES_PER_FRAME * PARTICLE_SIZE],
            add_count: 0,
            vertex_buffer: vec![0.0; MAX_PARTICLES * PARTICLE_VERTEX_SIZE],
            vertex_buffer_length: 0,
            uploaded_vertices: Vec::new(),
        }
    }

    pub fn count(&self) -> usize { self.count }

    /// Queue a particle if it is inside the camera rectangle expanded by the
    /// original size and culling padding.
    pub fn add(
        &mut self,
        view: ParticleView,
        x: f32,
        y: f32,
        lifetime: f32,
        vx: f32,
        vy: f32,
        size_from: f32,
        size_to: f32,
        color: f32,
    ) {
        if self.add_count * PARTICLE_SIZE >= self.add_buffer.len() {
            return;
        }
        let width = view.viewport.width;
        let height = view.viewport.height;
        let margin = size_from + CULL_PADDING;
        let bounds_x = view.viewport.x - width / 2.0 - margin;
        let bounds_y = view.viewport.y - height / 2.0 - margin;
        let bounds_width = width + size_from * 2.0 + CULL_PADDING * 2.0;
        let bounds_height = height + size_from * 2.0 + CULL_PADDING * 2.0;
        if x < bounds_x || x > bounds_x + bounds_width || y < bounds_y || y > bounds_y + bounds_height {
            return;
        }

        let i = self.add_count * PARTICLE_SIZE;
        self.add_buffer[i] = 0.0;
        self.add_buffer[i + 1] = lifetime;
        self.add_buffer[i + 2] = x;
        self.add_buffer[i + 3] = y;
        self.add_buffer[i + 4] = vx;
        self.add_buffer[i + 5] = vy;
        self.add_buffer[i + 6] = size_from * 2.0;
        self.add_buffer[i + 7] = size_to * 2.0;
        self.add_buffer[i + 8] = color;
        self.add_count += 1;
    }

    /// Append queued particles, publish the prior vertex build, then update
    /// simulation state and build the next frame's vertices.
    pub fn update(&mut self, delta: f32) {
        let max_added = (MAX_PARTICLES - self.count).min(self.add_count);
        let add_offset = self.add_count - max_added;
        if max_added > 0 {
            let src = add_offset * PARTICLE_SIZE;
            let dst = self.count * PARTICLE_SIZE;
            let end = src + max_added * PARTICLE_SIZE;
            self.data[dst..dst + max_added * PARTICLE_SIZE]
                .copy_from_slice(&self.add_buffer[src..end]);
        }
        self.count += max_added;
        self.add_count = 0;

        self.uploaded_vertices.clear();
        self.uploaded_vertices.extend_from_slice(&self.vertex_buffer[..self.vertex_buffer_length]);

        self.count = update_particles(&mut self.data, self.count, delta);
        self.build_vertices();
    }

    /// Submit the currently uploaded mesh with the same camera-dependent point
    /// size factor as `Core.graphics.getWidth() / Core.camera.width`.
    pub fn render(&self, view: ParticleView, draw: &mut DrawList) {
        if !self.uploaded_vertices.is_empty() {
            draw.push(Primitive::ParticlePoints {
                vertices: self.uploaded_vertices.clone(),
                scaling: view.screen_width / view.viewport.width,
            });
        }
    }

    pub fn update_and_render(&mut self, paused: bool, delta: f32, view: ParticleView, draw: &mut DrawList) {
        if !paused {
            self.update(delta);
        }
        self.render(view, draw);
    }

    fn build_vertices(&mut self) {
        let mut buffer_index = 0;
        for i in (0..self.count * PARTICLE_SIZE).step_by(PARTICLE_SIZE) {
            let progress = (self.data[i] / self.data[i + 1]).clamp(0.0, 1.0);
            let size_from = self.data[i + 6];
            let size = size_from + (self.data[i + 7] - size_from) * progress;
            self.vertex_buffer[buffer_index] = self.data[i + 2];
            self.vertex_buffer[buffer_index + 1] = self.data[i + 3];
            self.vertex_buffer[buffer_index + 2] = size;
            self.vertex_buffer[buffer_index + 3] = self.data[i + 8];
            buffer_index += PARTICLE_VERTEX_SIZE;
        }
        self.vertex_buffer_length = buffer_index;
    }
}

fn update_particles(data: &mut [f32], count: usize, delta: f32) -> usize {
    let mut head = count * PARTICLE_SIZE;
    let drag = (1.0 - GLOBAL_DRAG * delta).max(0.0);
    let mut i = 0;
    while i < head {
        data[i] += delta;
        if data[i] >= data[i + 1] {
            if head > PARTICLE_SIZE {
                let last = head - PARTICLE_SIZE;
                data.copy_within(last..last + PARTICLE_SIZE, i);
            }
            head -= PARTICLE_SIZE;
            // The swapped-in particle is processed in this iteration.
        } else {
            data[i + 2] += data[i + 4] * delta;
            data[i + 3] += data[i + 5] * delta;
            data[i + 4] *= drag;
            data[i + 5] *= drag;
            i += PARTICLE_SIZE;
        }
    }
    head / PARTICLE_SIZE
}
