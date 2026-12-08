// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/graphics/Shaders.java (DarknessShader)
// Source: core/assets/shaders/darkness.frag
// Source: Arc/arc-core/src/arc/graphics/gl/FrameBuffer.java
//! The one native pair of block mask framebuffers. Core receives a capability
//! for these same allocations, so updateDarkness writes immediately while the
//! atlas and minimap are already independently borrowed by RuntimeServices.
use super::Renderer;
use glow::HasContext;
use mindustry::{
    arc::math::Mat,
    core::FileTree,
    graphics::{Viewport, block_shadow::{BlockMaskBackend, BlockMaskKind, BlockMaskQuad, BlockMaskUpdate}},
};
use std::{cell::RefCell, error::Error, io, rc::Rc};

struct MaskTarget {
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    size: [u32; 2],
    grid_size: [u32; 2],
}
impl MaskTarget {
    fn new(gl: &glow::Context, grid_size: [u32; 2]) -> Result<Self, Box<dyn Error>> {
        // FrameBuffer.create/resize clamp their actual attachments to 2x2;
        // Draw.fbo still uses the world's original grid dimensions.
        let size = [grid_size[0].max(2), grid_size[1].max(2)];
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for parameter in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::LINEAR as i32);
            }
            for parameter in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::CLAMP_TO_EDGE as i32);
            }
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32,
                size[0] as i32, size[1] as i32, 0,
                glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            let framebuffer = gl.create_framebuffer()?;
            let previous = gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D, Some(texture), 0);
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_framebuffer(glow::FRAMEBUFFER, previous);
            if status != glow::FRAMEBUFFER_COMPLETE {
                gl.delete_framebuffer(framebuffer);
                gl.delete_texture(texture);
                return Err(format!("Block mask framebuffer incomplete: {status:#x}").into());
            }
            Ok(Self { texture, framebuffer, size, grid_size })
        }
    }
    fn resize(&mut self, gl: &glow::Context, grid_size: [u32; 2]) -> Result<(), Box<dyn Error>> {
        let size = [grid_size[0].max(2), grid_size[1].max(2)];
        if self.size != size {
            self.dispose(gl);
            *self = Self::new(gl, grid_size)?;
        }
        self.grid_size = grid_size;
        Ok(())
    }
    fn dispose(&self, gl: &glow::Context) {
        unsafe { gl.delete_framebuffer(self.framebuffer); gl.delete_texture(self.texture); }
    }
}

struct MaskBuffers {
    shadows: MaskTarget,
    darkness: MaskTarget,
}
impl MaskBuffers {
    fn target(&self, kind: BlockMaskKind) -> &MaskTarget {
        match kind { BlockMaskKind::Shadows => &self.shadows, BlockMaskKind::Darkness => &self.darkness }
    }
    fn target_mut(&mut self, kind: BlockMaskKind) -> &mut MaskTarget {
        match kind { BlockMaskKind::Shadows => &mut self.shadows, BlockMaskKind::Darkness => &mut self.darkness }
    }
}

pub(super) struct BlockShadowGpu {
    gl: Rc<glow::Context>,
    buffers: RefCell<MaskBuffers>,
    program: glow::Program,
    projection: glow::UniformLocation,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    fill_program: glow::Program,
    fill_extent: glow::UniformLocation,
    fill_vao: glow::VertexArray,
    fill_vertices: glow::Buffer,
}
impl BlockShadowGpu {
    pub(super) fn new(gl: Rc<glow::Context>, files: &FileTree) -> Result<Self, Box<dyn Error>> {
        let saved = MaskGlState::capture(&gl);
        let result = Self::create(gl.clone(), files);
        saved.restore(&gl);
        result
    }

    fn create(gl: Rc<glow::Context>, files: &FileTree) -> Result<Self, Box<dyn Error>> {
        let vertex = std::fs::read_to_string(files.get("shaders/default.vert"))?;
        let fragment = std::fs::read_to_string(files.get("shaders/darkness.frag"))?;
        let program = crate::planet_gpu::program(&gl, &vertex, &fragment, true)?;
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture").as_ref(), 0);
            let projection = gl.get_uniform_location(program, "u_projTrans").unwrap();
            let vao = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);

            // Fill.rect uses the batch's white pixel. Core already preserves
            // SpriteBatch RGB packing and opaque-alpha expansion, so this
            // specialization submits exactly those original colored vertices.
            let fill_program = gl.create_program()?;
            let vertex = super::shader(&gl, glow::VERTEX_SHADER, crate::shader_dialect::InlinePrecision::ShadowFill, r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec4 color;
uniform vec2 extent;
out vec4 tint;
void main(){ gl_Position=vec4(position/extent*2.0-1.0,0.0,1.0); tint=color; }
"#)?;
            let fragment = super::shader(&gl, glow::FRAGMENT_SHADER, crate::shader_dialect::InlinePrecision::ShadowFill, r#"#version 330 core
in vec4 tint;
out vec4 out_color;
void main(){ out_color=tint; }
"#)?;
            gl.attach_shader(fill_program, vertex);
            gl.attach_shader(fill_program, fragment);
            gl.link_program(fill_program);
            gl.detach_shader(fill_program, vertex);
            gl.detach_shader(fill_program, fragment);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            if !gl.get_program_link_status(fill_program) { return Err(gl.get_program_info_log(fill_program).into()); }
            let fill_extent = gl.get_uniform_location(fill_program, "extent").unwrap();
            let fill_vao = gl.create_vertex_array()?;
            let fill_vertices = gl.create_buffer()?;
            gl.bind_vertex_array(Some(fill_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(fill_vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 24, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, 24, 8);
            let buffers = RefCell::new(MaskBuffers {
                shadows: MaskTarget::new(&gl, [2, 2])?,
                darkness: MaskTarget::new(&gl, [2, 2])?,
            });
            Ok(Self { gl, buffers, program, projection, vao, vertices,
                fill_program, fill_extent, fill_vao, fill_vertices })
        }
    }

    fn update_inner(&self, update: &BlockMaskUpdate) -> Result<(), Box<dyn Error>> {
        let gl = &self.gl;
        let mut buffers = self.buffers.borrow_mut();
        unsafe { gl.active_texture(glow::TEXTURE0); }
        let target = buffers.target_mut(update.kind);
        target.resize(gl, update.size)?;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
            gl.viewport(0, 0, target.size[0] as i32, target.size[1] as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            if let Some(color) = update.clear {
                gl.clear_color(color.r, color.g, color.b, color.a);
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
            gl.use_program(Some(self.fill_program));
            gl.bind_vertex_array(Some(self.fill_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.fill_vertices));
            gl.uniform_2_f32(Some(&self.fill_extent), target.size[0] as f32, target.size[1] as f32);
            for rect in &update.rects {
                let [x, y, width, height] = rect.bounds;
                let points = [[x, y], [x + width, y], [x + width, y + height], [x, y + height]];
                let color = rect.color;
                let mut vertices = [0.0f32; 36];
                for (out, index) in vertices.chunks_exact_mut(6).zip([0, 1, 2, 2, 3, 0]) {
                    out.copy_from_slice(&[points[index][0], points[index][1], color.r, color.g, color.b, color.a]);
                }
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER,
                    std::slice::from_raw_parts(vertices.as_ptr().cast(), std::mem::size_of_val(&vertices)), glow::STREAM_DRAW);
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }
        }
        Ok(())
    }

    pub(super) fn quad(&self, kind: BlockMaskKind, camera: Viewport) -> BlockMaskQuad {
        let size = self.buffers.borrow().target(kind).grid_size;
        let x = camera.x + 4.0;
        let y = camera.y + 4.0;
        BlockMaskQuad { center: [camera.x, camera.y], size: [camera.width, camera.height], uv: [
            (x - camera.width / 2.0) / (size[0] as f32 * 8.0),
            (y - camera.height / 2.0) / (size[1] as f32 * 8.0),
            (x + camera.width / 2.0) / (size[0] as f32 * 8.0),
            (y + camera.height / 2.0) / (size[1] as f32 * 8.0),
        ] }
    }

    pub(super) fn draw(&self, kind: BlockMaskKind, quad: BlockMaskQuad, transform: &Mat, viewport: [f32; 2]) {
        let gl = &self.gl;
        let buffers = self.buffers.borrow();
        let x = quad.center[0] - quad.size[0] / 2.0;
        let y = quad.center[1] - quad.size[1] / 2.0;
        let x2 = x + quad.size[0];
        let y2 = y + quad.size[1];
        let [u, v, u2, v2] = quad.uv;
        let vertices = [x,y,u,v, x2,y,u2,v, x2,y2,u2,v2, x2,y2,u2,v2, x,y2,u,v2, x,y,u,v];
        let sx = 2.0 / viewport[0];
        let sy = 2.0 / viewport[1];
        let m = &transform.val;
        let projection = [sx*m[0],sy*m[1],0.0,0.0, sx*m[3],sy*m[4],0.0,0.0,
            0.0,0.0,1.0,0.0, sx*m[6]-1.0,sy*m[7]-1.0,0.0,1.0];
        unsafe {
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER,
                std::slice::from_raw_parts(vertices.as_ptr().cast(), std::mem::size_of_val(&vertices)), glow::STREAM_DRAW);
            gl.uniform_matrix_4_f32_slice(Some(&self.projection), false, &projection);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(buffers.target(kind).texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        let buffers = self.buffers.borrow();
        buffers.shadows.dispose(gl);
        buffers.darkness.dispose(gl);
        unsafe {
            gl.delete_program(self.program); gl.delete_vertex_array(self.vao); gl.delete_buffer(self.vertices);
            gl.delete_program(self.fill_program); gl.delete_vertex_array(self.fill_vao); gl.delete_buffer(self.fill_vertices);
        }
    }
}

impl BlockMaskBackend for BlockShadowGpu {
    fn update(&self, update: &BlockMaskUpdate) -> io::Result<()> {
        let saved = MaskGlState::capture(&self.gl);
        let result = self.update_inner(update).map_err(|error| io::Error::other(error.to_string()));
        saved.restore(&self.gl);
        result
    }
}

/// This independent mask batch never mutates Renderer uniforms or CPU clips.
/// Restore every GL binding/state it does change before the source call returns.
struct MaskGlState {
    draw_framebuffer: Option<glow::Framebuffer>, read_framebuffer: Option<glow::Framebuffer>,
    viewport: [i32; 4], scissor: [i32; 4], clear: [f32; 4],
    program: Option<glow::Program>, vao: Option<glow::VertexArray>, buffer: Option<glow::Buffer>,
    active_texture: u32, texture_zero: Option<glow::Texture>,
    scissor_enabled: bool, depth_enabled: bool, blend_enabled: bool,
    blend_src_rgb: u32, blend_dst_rgb: u32, blend_src_alpha: u32, blend_dst_alpha: u32,
    blend_equation_rgb: u32, blend_equation_alpha: u32,
}
impl MaskGlState {
    fn capture(gl: &glow::Context) -> Self {
        unsafe {
            let mut viewport = [0; 4]; let mut scissor = [0; 4]; let mut clear = [0.0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            gl.get_parameter_i32_slice(glow::SCISSOR_BOX, &mut scissor);
            gl.get_parameter_f32_slice(glow::COLOR_CLEAR_VALUE, &mut clear);
            let active_texture = gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32;
            gl.active_texture(glow::TEXTURE0);
            let texture_zero = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            gl.active_texture(active_texture);
            Self {
                draw_framebuffer: gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING),
                read_framebuffer: gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING),
                viewport, scissor, clear,
                program: gl.get_parameter_program(glow::CURRENT_PROGRAM),
                vao: gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING),
                buffer: gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING),
                active_texture, texture_zero,
                scissor_enabled: gl.is_enabled(glow::SCISSOR_TEST), depth_enabled: gl.is_enabled(glow::DEPTH_TEST), blend_enabled: gl.is_enabled(glow::BLEND),
                blend_src_rgb: gl.get_parameter_i32(glow::BLEND_SRC_RGB) as u32,
                blend_dst_rgb: gl.get_parameter_i32(glow::BLEND_DST_RGB) as u32,
                blend_src_alpha: gl.get_parameter_i32(glow::BLEND_SRC_ALPHA) as u32,
                blend_dst_alpha: gl.get_parameter_i32(glow::BLEND_DST_ALPHA) as u32,
                blend_equation_rgb: gl.get_parameter_i32(glow::BLEND_EQUATION_RGB) as u32,
                blend_equation_alpha: gl.get_parameter_i32(glow::BLEND_EQUATION_ALPHA) as u32,
            }
        }
    }
    fn restore(self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.draw_framebuffer);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.read_framebuffer);
            gl.viewport(self.viewport[0], self.viewport[1], self.viewport[2], self.viewport[3]);
            gl.scissor(self.scissor[0], self.scissor[1], self.scissor[2], self.scissor[3]);
            gl.clear_color(self.clear[0], self.clear[1], self.clear[2], self.clear[3]);
            gl.use_program(self.program); gl.bind_vertex_array(self.vao); gl.bind_buffer(glow::ARRAY_BUFFER, self.buffer);
            gl.active_texture(glow::TEXTURE0); gl.bind_texture(glow::TEXTURE_2D, self.texture_zero); gl.active_texture(self.active_texture);
            gl.blend_func_separate(self.blend_src_rgb, self.blend_dst_rgb, self.blend_src_alpha, self.blend_dst_alpha);
            gl.blend_equation_separate(self.blend_equation_rgb, self.blend_equation_alpha);
            for (capability, enabled) in [(glow::SCISSOR_TEST,self.scissor_enabled),(glow::DEPTH_TEST,self.depth_enabled),(glow::BLEND,self.blend_enabled)] {
                if enabled { gl.enable(capability); } else { gl.disable(capability); }
            }
        }
    }
}

impl Renderer {
    pub(crate) fn block_mask_backend(&self) -> Rc<dyn BlockMaskBackend> { self.block_shadows.clone() }
    pub(crate) fn update_block_mask(&mut self, update: &BlockMaskUpdate) -> Result<(), Box<dyn Error>> {
        self.block_shadows.update(update)?;
        Ok(())
    }
    pub(crate) fn draw_block_mask(&mut self, kind: BlockMaskKind, quad: BlockMaskQuad, transform: &Mat) {
        let saved = MaskGlState::capture(&self.gl);
        unsafe {
            let mut viewport = [0.0; 2];
            self.gl.get_uniform_f32(self.program, &self.viewport, &mut viewport);
            self.block_shadows.draw(kind, quad, transform, viewport);
        }
        saved.restore(&self.gl);
    }
}
