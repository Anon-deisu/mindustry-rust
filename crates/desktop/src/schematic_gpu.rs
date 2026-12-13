// Source: core/src/mindustry/game/Schematics.java
// Source: Arc/arc-core/src/arc/graphics/gl/FrameBuffer.java
// Source: Arc/arc-core/src/arc/util/ScreenUtils.java
//! Renderer-owned schematic framebuffer cache. Both passes consume the same
//! command backend as the world and scene; the mask composite uses its quad batch.
use super::{Region, Renderer, Texture};
use glow::HasContext;
use mindustry::{
    arc::{graphics::Color, math::Mat, util::Time},
    core::World,
    game::SchematicHandle,
    graphics::{
        DrawList,
        draw::{RegionSource, TextureRegion},
        schematic_renderer::{
            PlanRenderOptions, SCHEMATIC_PADDING, SchematicFrame, SchematicPreviewCache,
            SchematicRenderer,
        },
    },
};
use std::{
    error::Error,
    path::{Path, PathBuf},
    rc::Rc,
};

struct Framebuffer {
    texture: Texture,
    framebuffer: glow::Framebuffer,
}
impl Framebuffer {
    fn new(gl: &Rc<glow::Context>, size: [u32; 2]) -> Result<Self, Box<dyn Error>> {
        unsafe {
            let id = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(id));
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
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                size[0] as i32,
                size[1] as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            let framebuffer = gl.create_framebuffer()?;
            let previous = gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(id),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_framebuffer(glow::FRAMEBUFFER, previous);
            if status != glow::FRAMEBUFFER_COMPLETE {
                gl.delete_framebuffer(framebuffer);
                gl.delete_texture(id);
                return Err(format!("Schematic framebuffer incomplete: {status:#x}").into());
            }
            Ok(Self {
                framebuffer,
                texture: Texture {
                    allocation: super::texture_allocation(gl, id),
                    width: size[0],
                    height: size[1],
                    fixed_linear: Some(true),
                },
            })
        }
    }
    fn begin(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            gl.viewport(0, 0, self.texture.width as i32, self.texture.height as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }
    fn dispose(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            self.texture.dispose();
        }
    }
}

struct SchematicBuffer {
    target: Framebuffer,
    region: String,
    path: PathBuf,
}

pub(super) struct SchematicGpu {
    shadow: Framebuffer,
    previews: SchematicPreviewCache<SchematicBuffer>,
    next_id: u64,
    options: PlanRenderOptions,
}
impl SchematicGpu {
    pub(super) fn new(gl: &Rc<glow::Context>, max_schematic_size: i32) -> Result<Self, Box<dyn Error>> {
        let side = (max_schematic_size + SCHEMATIC_PADDING + 8) as u32;
        Ok(Self {
            shadow: Framebuffer::new(gl, [side, side])?,
            previews: SchematicPreviewCache::default(),
            next_id: 0,
            options: PlanRenderOptions::default(),
        })
    }
    /// Preview textures are registered with Renderer.textures and deleted by
    /// its destructor. This owns their framebuffers and the unregistered mask.
    pub(super) fn dispose(&mut self, gl: &glow::Context) {
        for buffer in self.previews.drain() {
            unsafe {
                gl.delete_framebuffer(buffer.target.framebuffer);
            }
        }
        unsafe {
            gl.delete_framebuffer(self.shadow.framebuffer);
            self.shadow.texture.dispose();
        }
    }
}

/// Projection/clip state lives in the renderer, while the FBO is a GL binding.
/// Restoring these makes previews legal during a parent framebuffer pass too.
pub(super) struct TargetState {
    framebuffer: Option<glow::Framebuffer>,
    viewport: [i32; 4],
    projection: [f32; 2],
    transform: [f32; 9],
    mix: [f32; 4],
    blend_enabled: bool,
    blend_factors: [u32; 4],
    blend_equations: [u32; 2],
    scissor: [i32; 4],
    scissor_enabled: bool,
    clips: Vec<[f32; 4]>,
}
impl TargetState {
    pub(super) fn capture(renderer: &mut Renderer) -> Self {
        unsafe {
            let mut viewport = [0; 4];
            let mut scissor = [0; 4];
            let mut projection = [0.0; 2];
            let mut transform = [0.0; 9];
            let mut mix = [0.0; 4];
            renderer
                .gl
                .get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            renderer
                .gl
                .get_parameter_i32_slice(glow::SCISSOR_BOX, &mut scissor);
            renderer
                .gl
                .get_uniform_f32(renderer.program, &renderer.viewport, &mut projection);
            renderer.gl.get_uniform_f32(
                renderer.program,
                &renderer.transform_uniform,
                &mut transform,
            );
            renderer.gl.get_uniform_f32(renderer.program, &renderer.mix_uniform, &mut mix);
            Self {
                framebuffer: renderer
                    .gl
                    .get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING),
                viewport,
                projection,
                transform,
                mix,
                blend_enabled: renderer.gl.is_enabled(glow::BLEND),
                blend_factors: [
                    renderer.gl.get_parameter_i32(glow::BLEND_SRC_RGB) as u32,
                    renderer.gl.get_parameter_i32(glow::BLEND_DST_RGB) as u32,
                    renderer.gl.get_parameter_i32(glow::BLEND_SRC_ALPHA) as u32,
                    renderer.gl.get_parameter_i32(glow::BLEND_DST_ALPHA) as u32,
                ],
                blend_equations: [
                    renderer.gl.get_parameter_i32(glow::BLEND_EQUATION_RGB) as u32,
                    renderer.gl.get_parameter_i32(glow::BLEND_EQUATION_ALPHA) as u32,
                ],
                scissor,
                scissor_enabled: renderer.gl.is_enabled(glow::SCISSOR_TEST),
                clips: std::mem::take(&mut renderer.clips),
            }
        }
    }
    pub(super) fn restore(self, renderer: &mut Renderer) {
        unsafe {
            renderer
                .gl
                .bind_framebuffer(glow::FRAMEBUFFER, self.framebuffer);
            renderer.gl.viewport(
                self.viewport[0],
                self.viewport[1],
                self.viewport[2],
                self.viewport[3],
            );
            renderer.gl.use_program(Some(renderer.program));
            renderer.gl.bind_vertex_array(Some(renderer.vao));
            renderer.gl.uniform_2_f32(
                Some(&renderer.viewport),
                self.projection[0],
                self.projection[1],
            );
            renderer.gl.uniform_matrix_3_f32_slice(
                Some(&renderer.transform_uniform),
                false,
                &self.transform,
            );
            renderer.gl.uniform_4_f32(Some(&renderer.mix_uniform), self.mix[0], self.mix[1], self.mix[2], self.mix[3]);
            renderer.gl.blend_func_separate(
                self.blend_factors[0], self.blend_factors[1], self.blend_factors[2], self.blend_factors[3],
            );
            renderer.gl.blend_equation_separate(self.blend_equations[0], self.blend_equations[1]);
            if self.blend_enabled {
                renderer.gl.enable(glow::BLEND);
            } else {
                renderer.gl.disable(glow::BLEND);
            }
            renderer.gl.scissor(
                self.scissor[0],
                self.scissor[1],
                self.scissor[2],
                self.scissor[3],
            );
            if self.scissor_enabled {
                renderer.gl.enable(glow::SCISSOR_TEST);
            } else {
                renderer.gl.disable(glow::SCISSOR_TEST);
            }
        }
        renderer.clips = self.clips;
    }
}

impl Renderer {
    /// Draw into the caller's currently bound target, without clearing or Z
    /// sorting. The caller controls its FBO lifetime and restores its target.
    pub(crate) fn render_commands_to_fbo(
        &mut self,
        viewport: [u32; 2],
        commands: &DrawList,
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.gl
                .viewport(0, 0, viewport[0] as i32, viewport[1] as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.disable(glow::DEPTH_TEST);
            self.gl.enable(glow::BLEND);
            self.gl.blend_equation(glow::FUNC_ADD);
            self.gl
                .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl
                .uniform_2_f32(Some(&self.viewport), viewport[0] as f32, viewport[1] as f32);
            self.gl.uniform_matrix_3_f32_slice(
                Some(&self.transform_uniform),
                false,
                &Mat::new().val,
            );
        }
        self.clips.clear();
        for command in &commands.commands {
            self.command(command)?;
        }
        Ok(())
    }

    pub fn set_schematic_render_options(&mut self, options: PlanRenderOptions) {
        self.schematics.options = options;
    }
    /// A cached SchematicImage keeps drawing without calling Schematics.getBuffer.
    /// Evict on a cache miss, before this frame records any region names.
    pub(crate) fn prepare_schematic_previews<'a>(
        &mut self,
        mobile: bool,
        mut visible: impl Iterator<Item = &'a SchematicHandle>,
    ) {
        if mobile && visible.any(|key| {
            !self.has_schematic_preview(key) && !self.schematics.previews.errored(key)
        }) {
            for buffer in self.schematics.previews.trim_mobile(mobile, Time::millis()) {
                self.release_schematic_buffer(buffer);
            }
        }
    }
    pub fn has_schematic_preview(&self, schematic: &SchematicHandle) -> bool {
        self.schematics.previews.has_preview(schematic)
    }

    /// Schematics.getPreview: failed previews are logged once for this object,
    /// then use the original error texture until the renderer is disposed.
    pub fn schematic_preview(
        &mut self,
        schematic: &SchematicHandle,
        world: &World,
    ) -> TextureRegion {
        if self.schematics.previews.errored(schematic) {
            return RegionSource::region(self, "error");
        }
        match self.schematic_buffer(schematic, world) {
            Ok(region) => region,
            Err(error) => {
                eprintln!(
                    "Failed to get preview for schematic '{}' ({:?}): {error}",
                    schematic.borrow().name(),
                    schematic.borrow().file
                );
                self.schematics.previews.mark_errored(Rc::clone(schematic));
                RegionSource::region(self, "error")
            }
        }
    }

    fn schematic_buffer(
        &mut self,
        schematic: &SchematicHandle,
        world: &World,
    ) -> Result<TextureRegion, Box<dyn Error>> {
        if let Some(buffer) = self.schematics.previews.get(schematic) {
            return Ok(RegionSource::region(self, &buffer.region));
        }
        let id = self.schematics.next_id;
        self.schematics.next_id += 1;
        let namespace = format!("__schematic-{id}");
        let frame = SchematicRenderer::prepare(
            &schematic.borrow(),
            world,
            self,
            self.schematics.options,
            &namespace,
        );
        let target = Framebuffer::new(&self.gl, frame.size)?;
        let previous = TargetState::capture(self);
        let rendered = self.render_schematic_frame(&target, &frame);
        for texture in &frame.textures {
            self.remove_logic_pixels(&texture.region);
        }
        previous.restore(self);
        if let Err(error) = rendered {
            target.dispose(&self.gl);
            return Err(error);
        }
        let path = PathBuf::from(&namespace);
        self.textures.insert(path.clone(), target.texture.clone());
        self.regions.insert(
            namespace.clone(),
            Region {
                identity: mindustry::graphics::draw::RegionIdentity::fresh(),
                image: path.clone(),
                uv: [0.0, 0.0, 1.0, 1.0],
                width: frame.size[0] as f32,
                height: frame.size[1] as f32,
                original: [frame.size[0] as f32, frame.size[1] as f32],
                offset: [0.0, 0.0],
                splits: None,
                pads: None,
                raw_nine: false,
            },
        );
        self.schematics.previews.insert(
            Rc::clone(schematic),
            SchematicBuffer {
                target,
                region: namespace.clone(),
                path,
            },
        );
        Ok(RegionSource::region(self, &namespace))
    }

    fn render_schematic_frame(
        &mut self,
        target: &Framebuffer,
        frame: &SchematicFrame,
    ) -> Result<(), Box<dyn Error>> {
        for texture in &frame.textures {
            self.upload_logic_pixels(&texture.region, &texture.image)?;
        }
        self.schematics.shadow.begin(&self.gl);
        let shadow = self.schematics.shadow.texture.clone();
        self.render_commands_to_fbo([shadow.width, shadow.height], &frame.shadow)?;
        target.begin(&self.gl);
        self.render_commands_to_fbo(frame.size, &DrawList::new())?;
        unsafe {
            self.gl
                .uniform_4_f32(Some(&self.mix_uniform), 0.0, 0.0, 0.0, 0.0);
        }
        let [width, height] = [frame.size[0] as f32, frame.size[1] as f32];
        self.quad(
            [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]],
            [
                0.0,
                0.0,
                frame.shadow_crop[0] as f32 / shadow.width as f32,
                frame.shadow_crop[1] as f32 / shadow.height as f32,
            ],
            shadow.clone(),
            Color::BLACK,
        );
        self.render_commands_to_fbo(frame.size, &frame.plans)
    }

    fn release_schematic_buffer(&mut self, buffer: SchematicBuffer) {
        self.regions.remove(&buffer.region);
        self.textures.remove(&buffer.path);
        buffer.target.dispose(&self.gl);
    }
    pub fn dispose_schematic_preview(&mut self, schematic: &SchematicHandle) {
        if let Some(buffer) = self.schematics.previews.remove(schematic) {
            self.release_schematic_buffer(buffer);
        }
    }
    pub fn save_schematic_preview(
        &mut self,
        schematic: &SchematicHandle,
        world: &World,
        path: &Path,
    ) -> Result<(), Box<dyn Error>> {
        self.schematic_buffer(schematic, world)?;
        let previous = TargetState::capture(self);
        let buffer = self.schematics.previews.get(schematic).unwrap();
        let texture = buffer.target.texture.clone();
        let mut pixels = vec![0; texture.width as usize * texture.height as usize * 4];
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(buffer.target.framebuffer));
            self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.gl.read_pixels(
                0,
                0,
                texture.width as i32,
                texture.height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        previous.restore(self);
        // getFrameBufferPixmap does not flip. The preview projection already
        // stores the source's top row at framebuffer row zero.
        image::save_buffer_with_format(
            path,
            &pixels,
            texture.width,
            texture.height,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )?;
        Ok(())
    }
}
