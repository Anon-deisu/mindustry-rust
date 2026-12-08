// Source: Arc/arc-core/src/arc/graphics/g2d/Bloom.java
// Source: core/assets/bloomshaders/{alpha_threshold,alpha_gaussian,alpha_bloom}.frag
//! The main world's Bloom(true) pass, separate from planet Bloom(false).
use glow::HasContext;
use std::{error::Error, path::Path};

/// Bloom.createShader uses internal assets, not the mod-overridden FileTree.
/// Retaining the shader sources permits the original disable/dispose/recreate
/// lifecycle without retaining an additional asset provider.
pub(super) struct BloomSources {
    screen: String,
    blur_space: String,
    threshold: String,
    blur: String,
    bloom: String,
}

impl BloomSources {
    pub(super) fn load(assets: &Path) -> Result<Self, Box<dyn Error>> {
        let read = |name: &str| std::fs::read_to_string(assets.join("bloomshaders").join(name));
        Ok(Self {
            screen: read("screenspace.vert")?,
            blur_space: read("blurspace.vert")?,
            threshold: read("alpha_threshold.frag")?,
            blur: read("alpha_gaussian.frag")?,
            bloom: read("alpha_bloom.frag")?,
        })
    }
}

struct Buffer {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: [u32; 2],
}

impl Buffer {
    fn new(gl: &glow::Context) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            Ok(Self { framebuffer: gl.create_framebuffer()?, texture, size: [0, 0] })
        }
    }

    fn resize(&mut self, gl: &glow::Context, size: [u32; 2]) -> Result<(), Box<dyn Error>> {
        // Arc FrameBuffer enforces this minimum in both create and resize.
        let size = [size[0].max(2), size[1].max(2)];
        if self.size == size { return Ok(()); }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D, 0, glow::RGBA8 as i32, size[0] as i32, size[1] as i32,
                0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None),
            );
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D,
                Some(self.texture), 0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("Bloom framebuffer incomplete: {status:#x}").into());
            }
            self.size = size;
        }
        Ok(())
    }

    fn bind(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            gl.viewport(0, 0, self.size[0] as i32, self.size[1] as i32);
        }
    }

    fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_texture(self.texture);
        }
    }
}

pub(super) struct GameBloomGpu {
    capture: Buffer,
    ping: Buffer,
    pong: Buffer,
    threshold: glow::Program,
    blur: glow::Program,
    bloom: glow::Program,
    blur_size: glow::UniformLocation,
    blur_direction: glow::UniformLocation,
    intensity: glow::UniformLocation,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
}

impl GameBloomGpu {
    pub(super) fn new(gl: &glow::Context, sources: &BloomSources) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let threshold = crate::planet_gpu::program(gl, &sources.screen, &sources.threshold, true)?;
            let blur = crate::planet_gpu::program(gl, &sources.blur_space, &sources.blur, true)?;
            let bloom = crate::planet_gpu::program(gl, &sources.screen, &sources.bloom, true)?;
            gl.use_program(Some(threshold));
            gl.uniform_1_i32(gl.get_uniform_location(threshold, "u_texture0").as_ref(), 0);
            // The shipped alpha-threshold shader currently hardcodes 0.5,
            // so its declared threshold uniform may be optimized away.
            gl.uniform_2_f32(gl.get_uniform_location(threshold, "threshold").as_ref(), 0.5, 2.0);
            gl.use_program(Some(blur));
            gl.uniform_1_i32(gl.get_uniform_location(blur, "u_texture").as_ref(), 0);
            let blur_size = gl.get_uniform_location(blur, "size").unwrap();
            let blur_direction = gl.get_uniform_location(blur, "dir").unwrap();
            gl.use_program(Some(bloom));
            gl.uniform_1_i32(gl.get_uniform_location(bloom, "u_texture0").as_ref(), 0);
            gl.uniform_1_i32(gl.get_uniform_location(bloom, "u_texture1").as_ref(), 1);
            gl.uniform_1_f32(gl.get_uniform_location(bloom, "OriginalIntensity").as_ref(), 1.0);
            let intensity = gl.get_uniform_location(bloom, "BloomIntensity").unwrap();
            gl.uniform_1_f32(Some(&intensity), 2.5);

            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vertices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            let quad: [f32; 24] = [
                -1.0, -1.0, 0.0, 0.0, 1.0, -1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0,
                1.0, 1.0, 1.0, 1.0, -1.0, 1.0, 0.0, 1.0, -1.0, -1.0, 0.0, 0.0,
            ];
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                std::slice::from_raw_parts(quad.as_ptr().cast(), std::mem::size_of_val(&quad)),
                glow::STATIC_DRAW,
            );
            Ok(Self {
                capture: Buffer::new(gl)?, ping: Buffer::new(gl)?, pong: Buffer::new(gl)?,
                threshold, blur, bloom, blur_size, blur_direction, intensity, vao, vertices,
            })
        }
    }

    pub(super) fn capture_size(&self) -> [u32; 2] {
        self.capture.size
    }

    pub(super) fn begin(&mut self, gl: &glow::Context, screen: [u32; 2]) -> Result<(), Box<dyn Error>> {
        let quarter = [screen[0] / 4, screen[1] / 4];
        // Original Bloom.resize changes all three buffers only when the
        // quarter-resolution dimensions change; capture uses graphics size.
        if self.capture.size == [0, 0] || self.ping.size != quarter {
            self.capture.resize(gl, screen)?;
            self.ping.resize(gl, quarter)?;
            self.pong.resize(gl, quarter)?;
            unsafe {
                gl.use_program(Some(self.blur));
                gl.uniform_2_f32(Some(&self.blur_size), quarter[0] as f32, quarter[1] as f32);
            }
        }
        self.capture.bind(gl);
        unsafe {
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        Ok(())
    }

    fn blit(&self, gl: &glow::Context, program: glow::Program, texture: glow::Texture) {
        unsafe {
            gl.use_program(Some(program));
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }

    /// Ends the full-resolution capture, runs Bloom(true)'s threshold/blur,
    /// and blends the captured objects plus their glow into the parent target.
    pub(super) fn composite(
        &self, gl: &glow::Context, intensity: f32, blur_passes: i32,
        target: Option<glow::Framebuffer>, extent: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
        }
        self.ping.bind(gl);
        self.blit(gl, self.threshold, self.capture.texture);
        for _ in 0..blur_passes {
            self.pong.bind(gl);
            unsafe {
                gl.use_program(Some(self.blur));
                gl.uniform_2_f32(Some(&self.blur_direction), 1.0, 0.0);
            }
            self.blit(gl, self.blur, self.ping.texture);
            self.ping.bind(gl);
            unsafe {
                gl.use_program(Some(self.blur));
                gl.uniform_2_f32(Some(&self.blur_direction), 0.0, 1.0);
            }
            self.blit(gl, self.blur, self.pong.texture);
        }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            gl.viewport(0, 0, extent[0] as i32, extent[1] as i32);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.bloom));
            gl.uniform_1_f32(Some(&self.intensity), intensity);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.ping.texture));
        }
        self.blit(gl, self.bloom, self.capture.texture);
        Ok(())
    }

    pub(super) fn dispose(&self, gl: &glow::Context) {
        self.capture.dispose(gl);
        self.ping.dispose(gl);
        self.pong.dispose(gl);
        unsafe {
            gl.delete_program(self.threshold);
            gl.delete_program(self.blur);
            gl.delete_program(self.bloom);
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
        }
    }
}
