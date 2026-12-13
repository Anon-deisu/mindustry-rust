// Source: core/src/mindustry/graphics/LoadRenderer.java
// Source: Arc extensions/fx FxProcessor, BloomFilter, GaussianBlurFilter,
// Convolve2dFilter, CombineFilter; Arc Lines.java and FontCache.java.
//! The startup renderer owns only its GL resources, never the GL context.
//! It can draw before the game's atlas, content, or Renderer has been loaded.
use crate::{
    font::TechFont,
    planet_gpu::{GpuMesh, program},
};
use glow::HasContext;
use mindustry::{
    arc::{
        graphics::Color,
        math::{Mat, Vec3},
    },
    graphics::{
        draw::{BlendMode, DrawCommand, Primitive, align},
        g3d::camera::Camera3D,
        load_renderer::{LoadFrame, LoadStep, LoadTextMetrics},
    },
};
use std::{collections::HashMap, error::Error, path::Path, sync::Arc};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Target {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    stencil: Option<glow::Renderbuffer>,
    size: [u32; 2],
    rgb565: bool,
}
impl Target {
    fn new(gl: &glow::Context, size: [u32; 2], rgb565: bool, stencil: bool) -> Result<Self> {
        unsafe {
            let texture = texture(gl, size, rgb565, None)?;
            let framebuffer = gl.create_framebuffer()?;
            let stencil = if stencil { Some(gl.create_renderbuffer()?) } else { None };
            let draw_framebuffer = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            let read_framebuffer = gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
            if let Some(r) = stencil {
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(r));
                gl.renderbuffer_storage(
                    glow::RENDERBUFFER,
                    glow::STENCIL_INDEX8,
                    size[0] as i32,
                    size[1] as i32,
                );
                gl.framebuffer_renderbuffer(
                    glow::FRAMEBUFFER,
                    glow::STENCIL_ATTACHMENT,
                    glow::RENDERBUFFER,
                    Some(r),
                );
            }
            let result = Self {
                framebuffer,
                texture,
                stencil,
                size,
                rgb565,
            };
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw_framebuffer);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read_framebuffer);
            if status != glow::FRAMEBUFFER_COMPLETE {
                result.dispose(gl);
                return Err(format!("LoadRenderer framebuffer status {status:#x}").into());
            }
            Ok(result)
        }
    }
    fn resize(&mut self, gl: &glow::Context, size: [u32; 2]) -> Result<()> {
        if self.size != size {
            let next = Self::new(gl, size, self.rgb565, self.stencil.is_some())?;
            self.dispose(gl);
            *self = next;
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
            if let Some(stencil) = self.stencil {
                gl.delete_renderbuffer(stencil);
            }
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_texture(self.texture);
        }
    }
}

struct CachedGlyph {
    texture: Option<glow::Texture>,
    size: [f32; 2],
    offset: [f32; 2],
    advance: f32,
}

pub(crate) struct LoadRendererGpu {
    screen_target: Option<glow::Framebuffer>,
    scene: Target,
    result: Target,
    blur_a: Target,
    blur_b: Target,
    program: glow::Program,
    threshold: glow::Program,
    convolve: glow::Program,
    combine: glow::Program,
    copy: glow::Program,
    mesh_program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    screen_vao: glow::VertexArray,
    screen_buffer: glow::Buffer,
    white: glow::Texture,
    glyphs: HashMap<char, CachedGlyph>,
    tech: Option<TechFont>,
    mesh: Option<(
        Arc<mindustry::graphics::g3d::mesh_builder::MeshData>,
        GpuMesh,
    )>,
    weights: [f32; 5],
    fx_ping: PingState,
    blur_ping: PingState,
}

// Arc PingPongBuffer deliberately establishes destination 1 before its first
// swap. Preserve writeState's original transition, including that first swap.
struct PingState {
    write_state: bool,
    src: usize,
    dst: usize,
}
impl PingState {
    fn new() -> Self {
        Self {
            write_state: false,
            src: 1,
            dst: 0,
        }
    }
    fn swap(&mut self) {
        if self.write_state {
            self.src = 0;
            self.dst = 1;
        } else {
            self.src = 1;
            self.dst = 0;
        }
        self.write_state = !self.write_state;
    }
}
impl LoadRendererGpu {
    pub(crate) fn new(gl: &glow::Context, assets: &Path) -> Result<Self> {
        Self::new_with_target(gl, assets, None)
    }
    /// The host owns the drawable; EGL/desktop use None, UIKit may supply an FBO.
    pub(crate) fn new_with_target(
        gl: &glow::Context,
        assets: &Path,
        screen_target: Option<glow::Framebuffer>,
    ) -> Result<Self> {
        // These three attempts are LoadRenderer's exact source capability order.
        let pair = |rgb565, stencil| -> Result<(Target, Target)> {
            let first = Target::new(gl, [2, 2], rgb565, stencil)?;
            match Target::new(gl, [2, 2], rgb565, stencil) {
                Ok(second) => Ok((first, second)),
                Err(error) => {
                    first.dispose(gl);
                    Err(error)
                }
            }
        };
        let (scene, result) = pair(false, true)
            .or_else(|_| pair(true, true))
            .or_else(|_| pair(false, false))?;
        let blur_a = Target::new(gl, [2, 2], false, false)?;
        let blur_b = Target::new(gl, [2, 2], false, false)?;
        let draw_program = program(gl, DRAW_VERTEX, DRAW_FRAGMENT, true)?;
        let threshold = program(gl, SCREEN_VERTEX, THRESHOLD_FRAGMENT, true)?;
        let convolve = program(gl, SCREEN_VERTEX, CONVOLVE_FRAGMENT, true)?;
        let combine = program(gl, SCREEN_VERTEX, COMBINE_FRAGMENT, true)?;
        let copy = program(gl, SCREEN_VERTEX, COPY_FRAGMENT, true)?;
        let mesh_program = program(
            gl,
            &std::fs::read_to_string(assets.join("shaders/mesh.vert"))?,
            &std::fs::read_to_string(assets.join("shaders/planet.frag"))?,
            false,
        )?;
        let (vao, buffer, screen_vao, screen_buffer, white) = unsafe {
            let vao = gl.create_vertex_array()?;
            let buffer = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (index, count, offset) in [(0, 2, 0), (1, 2, 8), (2, 4, 16)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, 32, offset);
            }
            let screen_vao = gl.create_vertex_array()?;
            let screen_buffer = gl.create_buffer()?;
            gl.bind_vertex_array(Some(screen_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(screen_buffer));
            let points: [f32; 24] = [
                -1., -1., 0., 0., 1., -1., 1., 0., 1., 1., 1., 1., 1., 1., 1., 1., -1., 1., 0., 1.,
                -1., -1., 0., 0.,
            ];
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&points), glow::STATIC_DRAW);
            for (index, offset) in [(0, 0), (1, 8)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, 2, glow::FLOAT, false, 16, offset);
            }
            let white = texture(gl, [1, 1], false, Some(&[255, 255, 255, 255]))?;
            (vao, buffer, screen_vao, screen_buffer, white)
        };
        let sigma = 10.0f32;
        let twice = 2.0 * sigma * sigma;
        let root = (twice as f64 * std::f64::consts::PI).sqrt() as f32;
        let mut weights = [0.; 5];
        let mut total = 0.;
        for i in -2i32..=2 {
            let distance = (i * i) as f32;
            let weight = ((-distance / twice) as f64).exp() as f32 / root;
            weights[(i + 2) as usize] = weight;
            total += weight;
        }
        for weight in &mut weights {
            *weight /= total;
        }
        Ok(Self {
            screen_target,
            scene,
            result,
            blur_a,
            blur_b,
            program: draw_program,
            threshold,
            convolve,
            combine,
            copy,
            mesh_program,
            vao,
            buffer,
            screen_vao,
            screen_buffer,
            white,
            glyphs: HashMap::new(),
            tech: None,
            mesh: None,
            weights,
            fx_ping: PingState::new(),
            blur_ping: PingState::new(),
        })
    }
    /// Update the host drawable after recreation; its physical extent is LoadFrame.size.
    pub(crate) fn set_screen_target(&mut self, screen_target: Option<glow::Framebuffer>) {
        self.screen_target = screen_target;
    }
    pub(crate) fn load_tech(
        &mut self,
        gl: &glow::Context,
        assets: &Path,
        scale: f32,
    ) -> Result<()> {
        let tech = TechFont::load(assets, scale)?;
        for (_, glyph) in self.glyphs.drain() {
            if let Some(texture) = glyph.texture {
                unsafe { gl.delete_texture(texture) };
            }
        }
        self.tech = Some(tech);
        Ok(())
    }
    pub(crate) fn tech_metrics(&self) -> Option<&dyn LoadTextMetrics> {
        self.tech.as_ref().map(|font| font as &dyn LoadTextMetrics)
    }
    pub(crate) fn render_stencil(&self) -> bool {
        self.scene.stencil.is_some()
    }
    pub(crate) fn render(&mut self, gl: &glow::Context, frame: &LoadFrame) -> Result<()> {
        self.scene.resize(gl, frame.size)?;
        self.result.resize(gl, frame.size)?;
        let small = [frame.size[0] / 4, frame.size[1] / 4];
        self.blur_a.resize(gl, small)?;
        self.blur_b.resize(gl, small)?;
        self.fx_target(self.fx_ping.dst).bind(gl);
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::STENCIL_TEST);
            gl.color_mask(true, true, true, true);
            gl.clear_color(0., 0., 0., 1.);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        for step in &frame.steps {
            match step {
                LoadStep::Draw { viewport, list } => {
                    self.begin_2d(gl, *viewport);
                    for command in &list.commands {
                        self.command(gl, command)?;
                    }
                }
                LoadStep::StencilBegin { viewport, polygon } => {
                    self.begin_2d(gl, *viewport);
                    unsafe {
                        gl.enable(glow::STENCIL_TEST);
                        gl.stencil_mask(0xff);
                        gl.clear_stencil(0);
                        gl.clear(glow::STENCIL_BUFFER_BIT);
                        gl.stencil_func(glow::ALWAYS, 1, 0xff);
                        gl.stencil_op(glow::REPLACE, glow::REPLACE, glow::REPLACE);
                        gl.color_mask(false, false, false, false);
                    }
                    self.polygon(gl, polygon, Color::WHITE);
                    unsafe {
                        gl.color_mask(true, true, true, true);
                        gl.stencil_func(glow::EQUAL, 1, 0xff);
                        gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
                    }
                }
                LoadStep::StencilEnd => unsafe {
                    gl.disable(glow::STENCIL_TEST);
                    gl.stencil_mask(0xff);
                },
                LoadStep::Planet {
                    viewport,
                    mesh,
                    camera_position,
                    fov,
                } => {
                    if self
                        .mesh
                        .as_ref()
                        .is_none_or(|(original, _)| !Arc::ptr_eq(original, mesh))
                    {
                        if let Some((_, old)) = self.mesh.take() {
                            old.dispose(gl);
                        }
                        self.mesh = Some((mesh.clone(), GpuMesh::new(gl, mesh)?));
                    }
                    let camera = Camera3D::with_projection(
                        Vec3::new(camera_position[0], camera_position[1], camera_position[2]),
                        Vec3::ZERO,
                        [viewport[2] as u32, viewport[3] as u32],
                        *fov,
                        1.,
                        100.,
                    );
                    unsafe {
                        gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
                        gl.use_program(Some(self.mesh_program));
                        gl.uniform_matrix_4_f32_slice(
                            gl.get_uniform_location(self.mesh_program, "u_proj")
                                .as_ref(),
                            false,
                            &camera.combined,
                        );
                    }
                    self.mesh.as_ref().unwrap().1.draw(gl);
                }
            }
        }
        self.bloom(gl, frame.size);
        Ok(())
    }
    fn begin_2d(&self, gl: &glow::Context, viewport: [i32; 4]) {
        unsafe {
            gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.uniform_2_f32(
                gl.get_uniform_location(self.program, "u_viewport").as_ref(),
                viewport[2] as f32,
                viewport[3] as f32,
            );
            gl.uniform_1_i32(
                gl.get_uniform_location(self.program, "u_texture0").as_ref(),
                0,
            );
            gl.uniform_matrix_3_f32_slice(
                gl.get_uniform_location(self.program, "u_transform")
                    .as_ref(),
                false,
                &Mat::new().val,
            );
        }
    }
    fn command(&mut self, gl: &glow::Context, c: &DrawCommand) -> Result<()> {
        unsafe {
            gl.uniform_matrix_3_f32_slice(
                gl.get_uniform_location(self.program, "u_transform")
                    .as_ref(),
                false,
                &c.transform.val,
            );
            match c.blend {
                BlendMode::Normal => {
                    gl.enable(glow::BLEND);
                    gl.blend_func_separate(
                        glow::SRC_ALPHA,
                        glow::ONE_MINUS_SRC_ALPHA,
                        glow::ONE,
                        glow::ONE_MINUS_SRC_ALPHA,
                    )
                }
                BlendMode::Additive => {
                    gl.enable(glow::BLEND);
                    gl.blend_func_separate(
                        glow::SRC_ALPHA,
                        glow::ONE,
                        glow::ONE,
                        glow::ONE_MINUS_SRC_ALPHA,
                    )
                }
                BlendMode::Underwater => {
                    gl.enable(glow::BLEND);
                    gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA,
                        glow::DST_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                }
                BlendMode::Disabled => gl.disable(glow::BLEND),
            }
        }
        match &c.primitive {
            Primitive::Quad(points) => self.quad(gl, *points, [c.color; 4], self.white),
            Primitive::Polygon(points) => self.polygon(gl, points, c.color),
            Primitive::TexturedQuad { points, colors, .. } => {
                self.quad(gl, *points, *colors, self.white);
            }
            Primitive::Polyline {
                points,
                stroke,
                closed,
            } => {
                for quad in line_quads(points, *stroke, *closed) {
                    self.quad(gl, quad, [c.color; 4], self.white)
                }
            }
            Primitive::Text {
                text,
                position,
                align,
                integer_positions,
                markup,
                ..
            } => {
                self.text(
                    gl,
                    text,
                    *position,
                    *align,
                    c.color,
                    *integer_positions,
                    *markup,
                )?;
            }
            other => unreachable!("LoadRenderer only emits source 2D primitives, got {other:?}"),
        }
        Ok(())
    }
    fn text(
        &mut self,
        gl: &glow::Context,
        text: &str,
        position: [f32; 2],
        alignment: i32,
        color: Color,
        integer: bool,
        markup: bool,
    ) -> Result<()> {
        let tech = self
            .tech
            .as_ref()
            .expect("LoadRenderer only submits text after tech load");
        let characters = tech.characters(text, color, markup);
        let lines: Vec<_> = characters.split(|(ch, _)| *ch == '\n').collect();
        let height = tech.layout_height(lines.len());
        let top = if alignment & align::TOP != 0 {
            position[1]
        } else if alignment & align::BOTTOM != 0 {
            position[1] + height
        } else {
            position[1] + height / 2.
        };
        for (number, line) in lines.iter().enumerate() {
            let width = tech.line_width(line);
            let mut x = if alignment & align::LEFT != 0 {
                position[0]
            } else if alignment & align::RIGHT != 0 {
                position[0] - width
            } else {
                position[0] - width / 2.
            };
            if let Some((ch, _)) = line.first() {
                x += tech.first_offset(*ch);
            }
            let baseline = top - number as f32 * tech.line_advance() - tech.cap_height();
            for (index, (ch, tint)) in line.iter().enumerate() {
                if index > 0 {
                    x += tech.kern(line[index - 1].0, *ch);
                }
                if !self.glyphs.contains_key(ch) {
                    let glyph = tech.glyph(*ch)?;
                    let texture = if glyph.width == 0 || glyph.height == 0 {
                        None
                    } else {
                        Some(unsafe {
                            texture(gl, [glyph.width, glyph.height], false, Some(&glyph.pixels))?
                        })
                    };
                    self.glyphs.insert(
                        *ch,
                        CachedGlyph {
                            texture,
                            size: [glyph.width as f32, glyph.height as f32],
                            offset: glyph.offset,
                            advance: glyph.advance,
                        },
                    );
                }
                let glyph = &self.glyphs[ch];
                if let Some(texture) = glyph.texture {
                    let mut b = [
                        x + glyph.offset[0],
                        baseline - glyph.offset[1] - glyph.size[1],
                        glyph.size[0],
                        glyph.size[1],
                    ];
                    if integer {
                        for value in &mut b {
                            *value = (*value + 0.5).floor();
                        }
                    }
                    self.quad(gl, rect(b), [*tint; 4], texture);
                }
                x += glyph.advance;
            }
        }
        Ok(())
    }
    fn polygon(&self, gl: &glow::Context, points: &[[f32; 2]], color: Color) {
        let mut vertices = Vec::new();
        for i in 1..points.len() - 1 {
            for point in [points[0], points[i], points[i + 1]] {
                vertex(&mut vertices, point, [0., 0.], color);
            }
        }
        self.submit(gl, &vertices, self.white);
    }
    fn quad(
        &self,
        gl: &glow::Context,
        points: [[f32; 2]; 4],
        colors: [Color; 4],
        texture: glow::Texture,
    ) {
        let uv = [[0., 1.], [1., 1.], [1., 0.], [0., 0.]];
        let mut vertices = Vec::with_capacity(48);
        for i in [0, 1, 2, 2, 3, 0] {
            vertex(&mut vertices, points[i], uv[i], colors[i]);
        }
        self.submit(gl, &vertices, texture);
    }
    fn submit(&self, gl: &glow::Context, vertices: &[f32], texture: glow::Texture) {
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(vertices), glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLES, 0, (vertices.len() / 8) as i32);
        }
    }
    fn screen(&self, gl: &glow::Context, program: glow::Program, texture: glow::Texture) {
        unsafe {
            gl.use_program(Some(program));
            gl.bind_vertex_array(Some(self.screen_vao));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_texture0").as_ref(), 0);
        }
    }
    fn fx_target(&self, index: usize) -> &Target {
        if index == 0 {
            &self.scene
        } else {
            &self.result
        }
    }
    fn blur_target(&self, index: usize) -> &Target {
        if index == 0 {
            &self.blur_a
        } else {
            &self.blur_b
        }
    }
    fn bloom(&mut self, gl: &glow::Context, size: [u32; 2]) {
        unsafe {
            gl.disable(glow::STENCIL_TEST);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
        }
        // FxProcessor.applyEffects swaps its real persistent ping-pong owner.
        self.fx_ping.swap();
        let source = self.fx_target(self.fx_ping.src).texture;
        self.blur_target(self.blur_ping.dst).bind(gl);
        self.screen(gl, self.threshold, source);
        unsafe {
            gl.uniform_1_f32(
                gl.get_uniform_location(self.threshold, "treshold").as_ref(),
                0.,
            );
            gl.uniform_1_f32(
                gl.get_uniform_location(self.threshold, "tresholdInvTx")
                    .as_ref(),
                1.,
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
        self.blur_ping.swap();
        for pass in 0..2 {
            for horizontal in [true, false] {
                let src = self.blur_target(self.blur_ping.src);
                let dst = self.blur_target(self.blur_ping.dst);
                dst.bind(gl);
                self.screen(gl, self.convolve, src.texture);
                let mut offsets = [0.; 10];
                for i in 0..5 {
                    offsets[2 * i + usize::from(!horizontal)] =
                        (i as f32 - 2.) / src.size[usize::from(!horizontal)] as f32;
                }
                unsafe {
                    gl.uniform_2_f32_slice(
                        gl.get_uniform_location(self.convolve, "SampleOffsets")
                            .as_ref(),
                        &offsets,
                    );
                    gl.uniform_1_f32_slice(
                        gl.get_uniform_location(self.convolve, "SampleWeights")
                            .as_ref(),
                        &self.weights,
                    );
                    gl.draw_arrays(glow::TRIANGLES, 0, 6);
                }
                if horizontal {
                    self.blur_ping.swap();
                }
            }
            if pass == 0 {
                self.blur_ping.swap();
            }
        }
        self.fx_target(self.fx_ping.dst).bind(gl);
        self.screen(gl, self.combine, source);
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(
                glow::TEXTURE_2D,
                Some(self.blur_target(self.blur_ping.dst).texture),
            );
            gl.uniform_1_i32(
                gl.get_uniform_location(self.combine, "u_texture1").as_ref(),
                1,
            );
            for (name, value) in [
                ("u_src1Intensity", 1.),
                ("u_src1Saturation", 1.),
                ("u_src2Intensity", 2.),
                ("u_src2Saturation", 2.),
            ] {
                gl.uniform_1_f32(gl.get_uniform_location(self.combine, name).as_ref(), value);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.bind_framebuffer(glow::FRAMEBUFFER, self.screen_target);
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            gl.disable(glow::BLEND);
        }
        self.screen(gl, self.copy, self.fx_target(self.fx_ping.dst).texture);
        unsafe {
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.active_texture(glow::TEXTURE0);
        }
    }
    pub(crate) fn dispose(self, gl: &glow::Context) {
        self.scene.dispose(gl);
        self.result.dispose(gl);
        self.blur_a.dispose(gl);
        self.blur_b.dispose(gl);
        if let Some((_, mesh)) = self.mesh {
            mesh.dispose(gl);
        }
        unsafe {
            for p in [
                self.program,
                self.threshold,
                self.convolve,
                self.combine,
                self.copy,
                self.mesh_program,
            ] {
                gl.delete_program(p);
            }
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.buffer);
            gl.delete_vertex_array(self.screen_vao);
            gl.delete_buffer(self.screen_buffer);
            gl.delete_texture(self.white);
            for (_, glyph) in self.glyphs {
                if let Some(texture) = glyph.texture {
                    gl.delete_texture(texture);
                }
            }
        }
    }
}

unsafe fn texture(
    gl: &glow::Context,
    size: [u32; 2],
    rgb565: bool,
    pixels: Option<&[u8]>,
) -> Result<glow::Texture> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            if rgb565 { glow::RGB565 } else { glow::RGBA8 } as i32,
            size[0] as i32,
            size[1] as i32,
            0,
            if rgb565 { glow::RGB } else { glow::RGBA },
            if rgb565 {
                glow::UNSIGNED_SHORT_5_6_5
            } else {
                glow::UNSIGNED_BYTE
            },
            glow::PixelUnpackData::Slice(pixels),
        );
        for p in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, p, glow::LINEAR as i32);
        }
        for p in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, p, glow::CLAMP_TO_EDGE as i32);
        }
        Ok(texture)
    }
}
fn bytes<T>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}
fn vertex(v: &mut Vec<f32>, p: [f32; 2], uv: [f32; 2], c: Color) {
    v.extend([p[0], p[1], uv[0], uv[1], c.r, c.g, c.b, c.a]);
}
fn rect(b: [f32; 4]) -> [[f32; 2]; 4] {
    [
        [b[0], b[1]],
        [b[0] + b[2], b[1]],
        [b[0] + b[2], b[1] + b[3]],
        [b[0], b[1] + b[3]],
    ]
}
fn length(v: [f32; 2], n: f32) -> [f32; 2] {
    let len = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if len == 0. {
        v
    } else {
        [v[0] * n / len, v[1] * n / len]
    }
}
fn join(
    a: [f32; 2],
    b: [f32; 2],
    c: [f32; 2],
    h: f32,
    out: &mut Vec<[[f32; 2]; 4]>,
) -> [[f32; 2]; 4] {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let bc = [c[0] - b[0], c[1] - b[1]];
    let angle = (bc[0] * ab[1] - bc[1] * ab[0]).atan2(ab[0] * bc[0] + ab[1] * bc[1]);
    if angle.abs() <= 0.000001 || (angle - std::f32::consts::TAU).abs() <= 0.000001 {
        let v = length(ab, h);
        let d = [b[0] - v[1], b[1] + v[0]];
        let e = [b[0] + v[1], b[1] - v[0]];
        return [d, e, d, e];
    }
    let sin = angle.sin();
    let left = angle < 0.;
    if 1. / sin.abs() <= 4. {
        let a = length(ab, h / sin);
        let c = length(bc, h / sin);
        let inside = [b[0] - a[0] + c[0], b[1] - a[1] + c[1]];
        let outside = [b[0] + a[0] - c[0], b[1] + a[1] - c[1]];
        let (d, e) = if left {
            (inside, outside)
        } else {
            (outside, inside)
        };
        [d, e, d, e]
    } else {
        let a = length(ab, h);
        let c = length(bc, h);
        let d = [b[0] - a[1], b[1] + a[0]];
        let e = [b[0] + a[1], b[1] - a[0]];
        let d2 = [b[0] - c[1], b[1] + c[0]];
        let e2 = [b[0] + c[1], b[1] - c[0]];
        let (p, q) = if left { (e, e2) } else { (d, d2) };
        out.push([p, b, b, q]);
        [d, e, d2, e2]
    }
}
fn endpoint(path: [f32; 2], end: [f32; 2], half: f32) -> [[f32; 2]; 2] {
    let v = length([end[0] - path[0], end[1] - path[1]], half);
    [
        [end[0] + v[1], end[1] - v[0]],
        [end[0] - v[1], end[1] + v[0]],
    ]
}
fn line_quads(points: &[[f32; 2]], stroke: f32, closed: bool) -> Vec<[[f32; 2]; 4]> {
    let mut out = Vec::new();
    let half = stroke / 2.0;
    let n = points.len();
    if n == 2 {
        // LoadRenderer's two-point primitives are Lines.line(...), whose
        // source default cap=true extends both endpoints by half the stroke.
        let d = length(
            [points[1][0] - points[0][0], points[1][1] - points[0][1]],
            half,
        );
        let a = [points[0][0] - d[0], points[0][1] - d[1]];
        let b = [points[1][0] + d[0], points[1][1] + d[1]];
        out.push([
            [a[0] - d[1], a[1] + d[0]],
            [a[0] + d[1], a[1] - d[0]],
            [b[0] + d[1], b[1] - d[0]],
            [b[0] - d[1], b[1] + d[0]],
        ]);
        return out;
    }
    // Arc Lines.polyline: bevel fills are emitted at preparePointyJoin,
    // before that iteration's connecting quad (not batched ahead of all links).
    let mut start = [[0.; 2]; 2];
    let mut first = [[0.; 2]; 4];
    for i in 1..n - 1 {
        let j = join(points[i - 1], points[i], points[i + 1], half, &mut out);
        if i == 1 {
            if closed {
                first = join(points[n - 1], points[0], points[1], half, &mut out);
                start = [first[3], first[2]];
            } else {
                let ends = endpoint(points[1], points[0], half);
                start = [ends[1], ends[0]];
            }
        }
        out.push([start[0], start[1], j[0], j[1]]);
        start = [j[3], j[2]];
    }
    if closed {
        let j = join(points[n - 2], points[n - 1], points[0], half, &mut out);
        out.push([start[0], start[1], j[0], j[1]]);
        out.push([j[2], j[3], first[1], first[0]]);
    } else {
        let ends = endpoint(points[n - 2], points[n - 1], half);
        out.push([start[0], start[1], ends[1], ends[0]]);
    }
    out
}
const DRAW_VERTEX: &str = r#"
layout(location=0) in vec2 a_position;
layout(location=1) in vec2 a_texCoord0;
layout(location=2) in vec4 a_color;
uniform vec2 u_viewport; uniform mat3 u_transform;
out vec2 v_texCoords; out vec4 v_color;
void main(){vec2 p=(u_transform*vec3(a_position,1.0)).xy;gl_Position=vec4(p/u_viewport*2.0-1.0,0.0,1.0);v_texCoords=a_texCoord0;v_color=a_color;}
"#;
const DRAW_FRAGMENT: &str = r#"in vec2 v_texCoords;in vec4 v_color;uniform sampler2D u_texture0;void main(){gl_FragColor=texture2D(u_texture0,v_texCoords)*v_color;}"#;
const SCREEN_VERTEX: &str = r#"attribute vec4 a_position;attribute vec2 a_texCoord0;varying vec2 v_texCoords;void main(){v_texCoords=a_texCoord0;gl_Position=a_position;}"#;
const COPY_FRAGMENT: &str = r#"varying vec2 v_texCoords;uniform sampler2D u_texture0;void main(){gl_FragColor=texture2D(u_texture0,v_texCoords);}"#;
const THRESHOLD_FRAGMENT: &str = r#"uniform sampler2D u_texture0;uniform float treshold;uniform float tresholdInvTx;varying vec2 v_texCoords;void main(){vec4 tex=texture2D(u_texture0,v_texCoords);gl_FragColor=(tex-treshold)*tresholdInvTx;}"#;
const CONVOLVE_FRAGMENT: &str = r#"varying vec2 v_texCoords;uniform sampler2D u_texture0;uniform vec2 SampleOffsets[5];uniform float SampleWeights[5];void main(){vec4 c=vec4(0);for(int i=0;i<5;i++){c+=texture2D(u_texture0,v_texCoords+SampleOffsets[i])*SampleWeights[i];}gl_FragColor=c;}"#;
const COMBINE_FRAGMENT: &str = r#"uniform sampler2D u_texture0;uniform sampler2D u_texture1;uniform float u_src1Intensity;uniform float u_src2Intensity;uniform float u_src1Saturation;uniform float u_src2Saturation;varying vec2 v_texCoords;const vec3 GRAYSCALE=vec3(0.3,0.59,0.11);vec3 adjustSaturation(vec3 color,float saturation){vec3 grey=vec3(dot(color,GRAYSCALE));return mix(grey,color,saturation);}void main(){vec4 src1=texture2D(u_texture0,v_texCoords)*u_src1Intensity;vec4 src2=texture2D(u_texture1,v_texCoords)*u_src2Intensity;src1.rgb=adjustSaturation(src1.rgb,u_src1Saturation);src2.rgb=adjustSaturation(src2.rgb,u_src2Saturation);src1*=(1.0-src2);gl_FragColor=src1+src2;}"#;
