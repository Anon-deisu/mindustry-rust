// Source: core/src/mindustry/graphics/FogRenderer.java
// Source: core/src/mindustry/graphics/MinimapRenderer.java (shared fog texture pass)
// Source: core/assets/shaders/fog.frag
// Source: Arc/arc-core/src/arc/graphics/g2d/Draw.java
//! Native framebuffer execution of FogRenderer's prepared original passes.
use glow::HasContext;
use mindustry::{
    arc::graphics::Color,
    graphics::{
        Viewport,
        draw::{DrawList, Primitive},
        fog_renderer::FogFrame,
    },
};
use std::error::Error;

pub struct FogGpu {
    static_texture: glow::Texture,
    dynamic_texture: glow::Texture,
    static_buffer: glow::Framebuffer,
    dynamic_buffer: glow::Framebuffer,
    width: i32,
    height: i32,
    mask_program: glow::Program,
    mask_extent: glow::UniformLocation,
    fog_program: glow::Program,
    fog_color: glow::UniformLocation,
    vao: glow::VertexArray,
    vertices: glow::Buffer,
}

impl FogGpu {
    pub fn new(gl: &glow::Context) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let mask_program = program(
                gl,
                r#"#version 330 core
layout(location=0) in vec2 position;
uniform vec2 extent;
void main(){ gl_Position=vec4(position/extent*2.0-1.0,0.0,1.0); }
"#,
                r#"#version 330 core
out vec4 out_color;
void main(){ out_color=vec4(1.0); }
"#,
            )?;
            let fog_program = program(
                gl,
                r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec2 texture_coordinates;
out vec2 tex_coords;
void main(){ gl_Position=vec4(position,0.0,1.0);tex_coords=texture_coordinates; }
"#,
                r#"#version 330 core
in vec2 tex_coords;
uniform sampler2D image;
uniform vec4 tint;
out vec4 out_color;
void main(){
    vec4 color=texture(image,tex_coords);
    out_color=vec4(1.0,1.0,1.0,(1.0-floor(color.r/0.3)*0.3)*step(color.r,0.99))*tint;
}
"#,
            )?;
            let mask_extent = gl
                .get_uniform_location(mask_program, "extent")
                .expect("mask extent uniform");
            let fog_color = gl
                .get_uniform_location(fog_program, "tint")
                .expect("fog tint uniform");
            gl.use_program(Some(fog_program));
            gl.uniform_1_i32(gl.get_uniform_location(fog_program, "image").as_ref(), 0);
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vertices = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            Ok(Self {
                static_texture: texture(gl)?,
                dynamic_texture: texture(gl)?,
                static_buffer: gl.create_framebuffer()?,
                dynamic_buffer: gl.create_framebuffer()?,
                width: 0,
                height: 0,
                mask_program,
                mask_extent,
                fog_program,
                fog_color,
                vao,
                vertices,
            })
        }
    }

    /// Updates the tile-resolution reveal masks, preserving static exploration.
    /// Leaves framebuffer zero bound; call composite at Layer.fogOfWar.
    pub fn prepare(&mut self, gl: &glow::Context, frame: &FogFrame) -> Result<(), Box<dyn Error>> {
        unsafe {
            if self.width != frame.width || self.height != frame.height {
                self.width = frame.width;
                self.height = frame.height;
                for (texture, buffer) in [
                    (self.static_texture, self.static_buffer),
                    (self.dynamic_texture, self.dynamic_buffer),
                ] {
                    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        self.width,
                        self.height,
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(None),
                    );
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(buffer));
                    gl.framebuffer_texture_2d(
                        glow::FRAMEBUFFER,
                        glow::COLOR_ATTACHMENT0,
                        glow::TEXTURE_2D,
                        Some(texture),
                        0,
                    );
                    let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                    if status != glow::FRAMEBUFFER_COMPLETE {
                        return Err(format!("Fog framebuffer incomplete: {status:#x}").into());
                    }
                }
            }
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
            gl.viewport(0, 0, self.width, self.height);
            gl.use_program(Some(self.mask_program));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.dynamic_buffer));
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(
                frame.scissor[0],
                frame.scissor[1],
                frame.scissor[2],
                frame.scissor[3],
            );
            gl.uniform_2_f32(
                Some(&self.mask_extent),
                self.width as f32 * 8.0,
                self.height as f32 * 8.0,
            );
            self.draw_mask(gl, &frame.dynamic);
            if let Some(update) = &frame.static_update {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.static_buffer));
                if frame.clear_static {
                    gl.disable(glow::SCISSOR_TEST);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                    gl.enable(glow::SCISSOR_TEST);
                }
                gl.uniform_2_f32(
                    Some(&self.mask_extent),
                    self.width as f32,
                    self.height as f32,
                );
                self.draw_mask(gl, update);
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        Ok(())
    }

    /// Runs the exact quantized fog shader: dynamic first, then static. Returns
    /// with the enclosing scene viewport/target and conventional alpha blending.
    /// Caller rebinds its own shader and VAO before continuing the scene batch.
    pub fn composite(
        &self,
        gl: &glow::Context,
        frame: &FogFrame,
        view: Viewport,
        screen_width: u32,
        screen_height: u32,
        target: Option<glow::Framebuffer>,
    ) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            gl.viewport(0, 0, screen_width as i32, screen_height as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.fog_program));
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);
            // FogRenderer.draw restores these after MinimapRenderer's nearest
            // sampling. Texture filter state belongs to the shared FBO textures.
            for texture in [
                Some(self.dynamic_texture),
                frame.static_fog.then_some(self.static_texture),
            ]
            .into_iter()
            .flatten()
            {
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::LINEAR as i32,
                );
            }
            self.composite_mask(
                gl,
                self.dynamic_texture,
                frame.uv(view, false),
                frame.dynamic_color,
            );
            if frame.static_fog {
                self.composite_mask(
                    gl,
                    self.static_texture,
                    frame.uv(view, true),
                    frame.static_color,
                );
            }
        }
    }
    /// MinimapRenderer draws the same reveal textures in its entity transform.
    /// The enclosing actor owns framebuffer, viewport and scissor state.
    pub fn composite_minimap(
        &self,
        gl: &glow::Context,
        frame: &mindustry::graphics::minimap_renderer::MinimapFog,
        screen: [u32; 2],
        outer: Option<&mindustry::arc::math::Mat>,
    ) {
        let mut transform = frame.transform;
        if let Some(outer) = outer {
            transform.mul_left(outer);
        }
        let [width, height] = frame.world_size;
        let points = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];
        let uv = frame.uv;
        let uvs = [
            [uv[0], uv[3]],
            [uv[2], uv[3]],
            [uv[2], uv[1]],
            [uv[0], uv[1]],
        ];
        let m = transform.val;
        let mut vertices = Vec::with_capacity(24);
        for index in [0, 1, 2, 2, 3, 0] {
            let [x, y] = points[index];
            vertices.extend_from_slice(&[
                (m[0] * x + m[3] * y + m[6]) / screen[0] as f32 * 2.0 - 1.0,
                (m[1] * x + m[4] * y + m[7]) / screen[1] as f32 * 2.0 - 1.0,
                uvs[index][0],
                uvs[index][1],
            ]);
        }
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.fog_program));
            gl.bind_vertex_array(Some(self.vao));
            gl.active_texture(glow::TEXTURE0);
            for (texture, color) in [
                Some((self.dynamic_texture, frame.dynamic_color)),
                frame
                    .static_fog
                    .then_some((self.static_texture, Color::BLACK)),
            ]
            .into_iter()
            .flatten()
            {
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::NEAREST as i32,
                );
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::NEAREST as i32,
                );
                gl.uniform_4_f32(Some(&self.fog_color), color.r, color.g, color.b, color.a);
                self.submit(gl, &vertices);
            }
        }
    }
    fn draw_mask(&self, gl: &glow::Context, list: &DrawList) {
        let mut vertices = Vec::new();
        for command in &list.commands {
            match &command.primitive {
                Primitive::Quad(points) => {
                    for index in [0, 1, 2, 2, 3, 0] {
                        vertices.extend_from_slice(&[points[index][0], points[index][1], 0.0, 0.0]);
                    }
                }
                Primitive::Polygon(points) => {
                    for i in 1..points.len() - 1 {
                        for index in [0, i, i + 1] {
                            vertices.extend_from_slice(&[
                                points[index][0],
                                points[index][1],
                                0.0,
                                0.0,
                            ]);
                        }
                    }
                }
                _ => unreachable!("FogRenderer creates only reveal polygons and CPU-copy quads"),
            }
        }
        self.submit(gl, &vertices);
    }
    fn composite_mask(
        &self,
        gl: &glow::Context,
        texture: glow::Texture,
        uv: [f32; 4],
        color: Color,
    ) {
        let vertices = [
            -1.0, -1.0, uv[0], uv[1], 1.0, -1.0, uv[2], uv[1], 1.0, 1.0, uv[2], uv[3], 1.0, 1.0,
            uv[2], uv[3], -1.0, 1.0, uv[0], uv[3], -1.0, -1.0, uv[0], uv[1],
        ];
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.uniform_4_f32(Some(&self.fog_color), color.r, color.g, color.b, color.a);
        }
        self.submit(gl, &vertices);
    }
    fn submit(&self, gl: &glow::Context, vertices: &[f32]) {
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(vertices),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLES, 0, (vertices.len() / 4) as i32);
        }
    }
    pub fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.static_texture);
            gl.delete_texture(self.dynamic_texture);
            gl.delete_framebuffer(self.static_buffer);
            gl.delete_framebuffer(self.dynamic_buffer);
            gl.delete_program(self.mask_program);
            gl.delete_program(self.fog_program);
            gl.delete_buffer(self.vertices);
            gl.delete_vertex_array(self.vao);
        }
    }
}

unsafe fn texture(gl: &glow::Context) -> Result<glow::Texture, String> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        Ok(texture)
    }
}
unsafe fn program(
    gl: &glow::Context,
    vertex: &str,
    fragment: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, vertex),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}
