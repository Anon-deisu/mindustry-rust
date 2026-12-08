// Source: Arc/arc-core/src/arc/graphics/g2d/SpriteCache.java
// Source: Arc/arc-core/src/arc/graphics/g2d/CacheBatch.java
// Source: core/src/mindustry/graphics/BlockRenderer.java
use super::{Renderer, Texture, shader};
use glow::HasContext;
use mindustry::{
    arc::{graphics::Color, math::Mat},
    graphics::building_cache::{CacheBatchDraw, CachePage, CacheSlot, CacheUpload, SPRITES_PER_CHUNK, SPRITES_PER_PAGE},
};
use std::{collections::HashMap, error::Error, rc::Rc};

const VERTEX_BYTES: usize = 20;
const SPRITE_BYTES: usize = 4 * VERTEX_BYTES;

struct TextureRun {
    texture: Texture,
    first_index: usize,
    count: usize,
}
struct CachedGeometry {
    runs: Vec<TextureRun>,
}
struct Page {
    allocation: Rc<CachePage>,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    caches: Vec<CachedGeometry>,
}

/// The captured bytes are uploaded once into the original SpriteCache's indexed
/// xy/packed-color/uv layout. The frame only issues retained texture-run draws.
pub(super) struct BuildingCacheGpu {
    gl: Rc<glow::Context>,
    program: glow::Program,
    projection: glow::UniformLocation,
    viewport: glow::UniformLocation,
    indices: glow::Buffer,
    pages: HashMap<u64, Page>,
}
impl BuildingCacheGpu {
    pub(super) fn new(gl: Rc<glow::Context>) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let program = gl.create_program()?;
            let vertex = shader(&gl, glow::VERTEX_SHADER, crate::shader_dialect::InlinePrecision::Medium, r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec4 color;
layout(location=2) in vec2 texture_coordinates;
uniform mat3 projection;
uniform vec2 viewport;
out vec4 tint;
out vec2 uv;
void main(){
    vec2 p=(projection*vec3(position,1.0)).xy;
    gl_Position=vec4(p/viewport*2.0-1.0,0.0,1.0);
    tint=color;
    tint.a *= 255.0/254.0;
    uv=texture_coordinates;
}
"#)?;
            let fragment = shader(&gl, glow::FRAGMENT_SHADER, crate::shader_dialect::InlinePrecision::Medium, r#"#version 330 core
in vec4 tint;
in vec2 uv;
uniform sampler2D image;
out vec4 out_color;
void main(){ out_color=tint*texture(image,uv); }
"#)?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program).into());
            }
            gl.detach_shader(program, vertex);
            gl.detach_shader(program, fragment);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "image").as_ref(), 0);
            let projection = gl.get_uniform_location(program, "projection").unwrap();
            let viewport = gl.get_uniform_location(program, "viewport").unwrap();
            let mut index_data = Vec::with_capacity(SPRITES_PER_PAGE * 6 * 2);
            for sprite in 0..SPRITES_PER_PAGE {
                let first = (sprite * 4) as u16;
                for offset in [0, 1, 2, 2, 3, 0] {
                    index_data.extend_from_slice(&(first + offset).to_ne_bytes());
                }
            }
            let indices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(indices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &index_data, glow::STATIC_DRAW);
            Ok(Self { gl, program, projection, viewport, indices, pages: HashMap::new() })
        }
    }
    fn allocate_page(&mut self, allocation: &Rc<CachePage>) -> Result<(), Box<dyn Error>> {
        unsafe {
            let vao = self.gl.create_vertex_array()?;
            let vertices = self.gl.create_buffer()?;
            self.gl.bind_vertex_array(Some(vao));
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            self.gl.buffer_data_size(glow::ARRAY_BUFFER, (SPRITES_PER_PAGE * SPRITE_BYTES) as i32, glow::DYNAMIC_DRAW);
            self.gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.indices));
            self.gl.enable_vertex_attrib_array(0);
            self.gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, VERTEX_BYTES as i32, 0);
            self.gl.enable_vertex_attrib_array(1);
            self.gl.vertex_attrib_pointer_f32(1, 4, glow::UNSIGNED_BYTE, true, VERTEX_BYTES as i32, 8);
            self.gl.enable_vertex_attrib_array(2);
            self.gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, VERTEX_BYTES as i32, 12);
            self.pages.insert(allocation.id, Page {
                allocation: allocation.clone(), vao, vertices, caches: Vec::new(),
            });
        }
        Ok(())
    }
    fn upload(&mut self, slot: &CacheSlot, mut capture: BuildingCacheCapture) -> Result<(), Box<dyn Error>> {
        // SpriteCache reserves six images per tile. Growing an existing cache
        // past that reserved range is the same source error, not a fresh page.
        if capture.vertices.len() > SPRITES_PER_CHUNK * SPRITE_BYTES {
            return Err(format!("SpriteCache entry exceeds its reserved {} sprites", SPRITES_PER_CHUNK).into());
        }
        if !self.pages.contains_key(&slot.page.id) { self.allocate_page(&slot.page)?; }
        let page = self.pages.get_mut(&slot.page.id).unwrap();
        for run in &mut capture.runs { run.first_index += slot.first_sprite * 6; }
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(page.vertices));
            self.gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, (slot.first_sprite * SPRITE_BYTES) as i32, &capture.vertices);
        }
        let geometry = CachedGeometry { runs: capture.runs };
        if slot.cache_id == page.caches.len() {
            page.caches.push(geometry);
        } else {
            page.caches[slot.cache_id] = geometry;
        }
        Ok(())
    }
    pub(super) fn collect(&mut self) {
        self.pages.retain(|_, page| {
            if !page.allocation.is_disposed() { return true; }
            unsafe {
                self.gl.delete_vertex_array(page.vao);
                self.gl.delete_buffer(page.vertices);
            }
            false
        });
    }
    fn draw(&self, batch: &CacheBatchDraw, transform: &Mat, size: [u32; 2]) {
        let page = &self.pages[&batch.page.id];
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(page.vao));
            self.gl.uniform_matrix_3_f32_slice(Some(&self.projection), false, &transform.val);
            self.gl.uniform_2_f32(Some(&self.viewport), size[0] as f32, size[1] as f32);
            self.gl.active_texture(glow::TEXTURE0);
            for &id in &batch.cache_ids {
                for run in &page.caches[id].runs {
                    self.gl.bind_texture(glow::TEXTURE_2D, run.texture.binding());
                    self.gl.draw_elements(glow::TRIANGLES, run.count as i32, glow::UNSIGNED_SHORT, (run.first_index * 2) as i32);
                }
            }
        }
    }
}
impl Drop for BuildingCacheGpu {
    fn drop(&mut self) {
        unsafe {
            for page in self.pages.values() {
                self.gl.delete_vertex_array(page.vao);
                self.gl.delete_buffer(page.vertices);
            }
            self.gl.delete_buffer(self.indices);
            self.gl.delete_program(self.program);
        }
    }
}

pub(super) struct BuildingCacheCapture {
    vertices: Vec<u8>,
    runs: Vec<TextureRun>,
}
impl BuildingCacheCapture {
    fn new() -> Self { Self { vertices: Vec::new(), runs: Vec::new() } }
    fn vertex(&mut self, vertex: &[f32]) {
        // CacheBatch forwards positions to SpriteCache unchanged; unlike the
        // live SpriteBatch it does not bake Draw.trans into each submission.
        let x = vertex[0];
        let y = vertex[1];
        let color = Color { r: vertex[4], g: vertex[5], b: vertex[6], a: vertex[7] }.to_float_bits().to_bits();
        self.vertices.extend_from_slice(&x.to_ne_bytes());
        self.vertices.extend_from_slice(&y.to_ne_bytes());
        self.vertices.extend_from_slice(&color.to_ne_bytes());
        self.vertices.extend_from_slice(&vertex[2].to_ne_bytes());
        self.vertices.extend_from_slice(&vertex[3].to_ne_bytes());
    }
    fn add(&mut self, vertices: &[f32], texture: Texture) {
        let first_index = self.vertices.len() / SPRITE_BYTES * 6;
        let mut at = 0;
        while at < vertices.len() {
            // Renderer.quad is already tessellated as 0,1,2,2,3,0. Recover its
            // four source vertices rather than retaining a duplicate triangle.
            if at + 48 <= vertices.len()
                && vertices[at + 16..at + 24] == vertices[at + 24..at + 32]
                && vertices[at..at + 8] == vertices[at + 40..at + 48]
            {
                for offset in [0, 8, 16, 32] { self.vertex(&vertices[at + offset..at + offset + 8]); }
                at += 48;
            } else {
                // Fill's triangle path occupies one indexed sprite with a
                // degenerate second triangle, preserving its winding/color.
                for offset in [0, 8, 16, 16] { self.vertex(&vertices[at + offset..at + offset + 8]); }
                at += 24;
            }
        }
        let count = self.vertices.len() / SPRITE_BYTES * 6 - first_index;
        if let Some(last) = self.runs.last_mut().filter(|last| last.texture.allocation == texture.allocation) {
            last.count += count;
        } else {
            self.runs.push(TextureRun { texture, first_index, count });
        }
    }
}

impl Renderer {
    /// Called by the shared quad/geometry submission before touching OpenGL.
    pub(super) fn capture_building_vertices(&self, vertices: &[f32], texture: Texture) -> bool {
        let mut capture = self.building_cache_capture.borrow_mut();
        if let Some(capture) = capture.as_mut() { capture.add(vertices, texture); true } else { false }
    }
    pub(crate) fn upload_building_caches(&mut self, uploads: &[CacheUpload]) -> Result<(), Box<dyn Error>> {
        let saved = super::schematic_gpu::TargetState::capture(self);
        let result = self.upload_building_caches_inner(uploads);
        saved.restore(self);
        result
    }
    fn upload_building_caches_inner(&mut self, uploads: &[CacheUpload]) -> Result<(), Box<dyn Error>> {
        self.building_caches.collect();
        for upload in uploads {
            unsafe {
                self.gl.use_program(Some(self.program));
                self.gl.bind_vertex_array(Some(self.vao));
            }
            *self.building_cache_capture.borrow_mut() = Some(BuildingCacheCapture::new());
            let result = upload.commands.iter().try_for_each(|command| self.command(command));
            let capture = self.building_cache_capture.borrow_mut().take().unwrap();
            result?;
            self.building_caches.upload(&upload.slot, capture)?;
        }
        Ok(())
    }
    pub(crate) fn draw_building_cache(&self, batch: &CacheBatchDraw, transform: &Mat, size: [u32; 2]) {
        self.building_caches.draw(batch, transform, size);
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
        }
    }
}
