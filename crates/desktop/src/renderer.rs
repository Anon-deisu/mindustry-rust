// Source: core/src/mindustry/core/Renderer.java
//! Native OpenGL submission backend for the ported Arc draw command stream.
use crate::font::Fonts;
use glow::HasContext;
use mindustry::{
    arc::graphics::Color,
    graphics::{
        atlas::{TextureAtlas, index_loose_sprites},
        draw::{
            BlendMode, DrawCommand, DrawList, FontKind, Primitive, RegionSource, TextureRegion,
            align,
        },
        pal::Pal,
    },
};
use std::{
    collections::HashMap,
    error::Error,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
struct Texture {
    id: glow::Texture,
    width: u32,
    height: u32,
}
#[derive(Clone)]
struct Region {
    image: PathBuf,
    uv: [f32; 4],
    width: f32,
    height: f32,
    original: [f32; 2],
    offset: [f32; 2],
    splits: Option<[f32; 4]>,
    raw_nine: bool,
}
#[derive(Clone, Copy)]
struct Glyph {
    texture: Option<Texture>,
    size: [f32; 2],
    offset: [f32; 2],
    advance: f32,
}

pub struct Renderer {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    viewport: glow::UniformLocation,
    mix_uniform: glow::UniformLocation,
    transform_uniform: glow::UniformLocation,
    white: Texture,
    textures: HashMap<PathBuf, Texture>,
    regions: HashMap<String, Region>,
    source_images: HashMap<String, mindustry::graphics::unit_icons::RgbaImage>,
    glyphs: HashMap<(u8, char, u32), Glyph>,
    fonts: Fonts,
    clips: Vec<[f32; 4]>,
    linear: bool,
    fog: crate::fog_gpu::FogGpu,
    displays: HashMap<mindustry::EntityId, (glow::Framebuffer, Texture)>,
    light: crate::light_gpu::LightGpu,
    light_ambient: Option<Color>,
    construction: crate::construct_gpu::ConstructGpu,
}

impl Renderer {
    pub fn font_metrics(&self) -> &Fonts {
        &self.fonts
    }
    pub fn new(gl: glow::Context, assets: &Path) -> Result<Self, Box<dyn Error>> {
        let fonts = Fonts::load(assets)?;
        let regions = load_regions(assets)?;
        let fog = crate::fog_gpu::FogGpu::new(&gl)?;
        let light = crate::light_gpu::LightGpu::new(&gl)?;
        let construction = crate::construct_gpu::ConstructGpu::new(&gl)?;
        let (program, vao, buffer, viewport, mix_uniform, transform_uniform, white) = unsafe {
            let program = gl.create_program()?;
            let vertex = shader(
                &gl,
                glow::VERTEX_SHADER,
                r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec2 texture_coordinates;
layout(location=2) in vec4 color;
uniform vec2 viewport;
uniform mat3 transform;
out vec2 uv;
out vec4 tint;
void main(){ vec2 p=(transform*vec3(position,1.0)).xy; gl_Position=vec4(p/viewport*2.0-1.0,0.0,1.0); uv=texture_coordinates; tint=color; }
"#,
            )?;
            let fragment = shader(
                &gl,
                glow::FRAGMENT_SHADER,
                r#"#version 330 core
in vec2 uv;
in vec4 tint;
uniform sampler2D image;
uniform vec4 mix_color;
out vec4 out_color;
void main(){ vec4 sampled=texture(image,uv); out_color=vec4(mix(sampled.rgb,mix_color.rgb,mix_color.a),sampled.a)*tint; }
"#,
            )?;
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
            let viewport = gl
                .get_uniform_location(program, "viewport")
                .expect("viewport shader uniform");
            let mix_uniform = gl
                .get_uniform_location(program, "mix_color")
                .expect("mix color shader uniform");
            let transform_uniform = gl
                .get_uniform_location(program, "transform")
                .expect("transform shader uniform");
            gl.uniform_1_i32(gl.get_uniform_location(program, "image").as_ref(), 0);
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (index, count, offset) in [(0, 2, 0), (1, 2, 8), (2, 4, 16)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, 32, offset);
            }
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.disable(glow::DEPTH_TEST);
            let white = upload(&gl, 1, 1, &[255, 255, 255, 255])?;
            (
                program,
                vao,
                buffer,
                viewport,
                mix_uniform,
                transform_uniform,
                white,
            )
        };
        Ok(Self {
            gl,
            program,
            vao,
            buffer,
            viewport,
            mix_uniform,
            transform_uniform,
            white,
            textures: HashMap::new(),
            regions,
            source_images: HashMap::new(),
            glyphs: HashMap::new(),
            fonts,
            clips: Vec::new(),
            linear: true,
            fog,
            displays: HashMap::new(),
            light,
            light_ambient: None,
            construction,
        })
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn Error>> {
        self.draw_with_fog(list, width, height, None)
    }
    pub fn draw_with_fog(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
        fog: Option<(
            &mindustry::graphics::fog_renderer::FogFrame,
            mindustry::graphics::Viewport,
        )>,
    ) -> Result<(), Box<dyn Error>> {
        if let Some((frame, _)) = fog {
            self.fog.prepare(&self.gl, frame)?;
        }
        unsafe {
            self.gl.viewport(0, 0, width as i32, height as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl
                .uniform_2_f32(Some(&self.viewport), width as f32, height as f32);
            self.gl.uniform_matrix_3_f32_slice(
                Some(&self.transform_uniform),
                false,
                &mindustry::arc::math::Mat::new().val,
            );
        }
        self.clips.clear();
        list.commands.sort_by(|a, b| a.z.total_cmp(&b.z));
        let mut composited = false;
        let mut light_composited = false;
        for command in &list.commands {
            if !light_composited && command.z >= mindustry::graphics::Layer::LIGHT {
                if let Some(ambient) = self.light_ambient {
                    self.light.composite(&self.gl, ambient, width, height);
                    unsafe {
                        self.gl.use_program(Some(self.program));
                        self.gl.bind_vertex_array(Some(self.vao));
                    }
                }
                light_composited = true;
            }
            if !composited && command.z >= mindustry::graphics::Layer::FOG_OF_WAR {
                if let Some((frame, view)) = fog {
                    self.fog.composite(&self.gl, frame, view, width, height);
                    unsafe {
                        self.gl.use_program(Some(self.program));
                        self.gl.bind_vertex_array(Some(self.vao));
                    }
                }
                composited = true;
            }
            self.command(command)?;
        }
        if !light_composited {
            if let Some(ambient) = self.light_ambient {
                self.light.composite(&self.gl, ambient, width, height);
            }
        }
        if !composited {
            if let Some((frame, view)) = fog {
                self.fog.composite(&self.gl, frame, view, width, height);
            }
        }
        Ok(())
    }
    pub fn prepare_light(
        &mut self,
        mut list: Option<DrawList>,
        camera: &crate::camera::Camera,
        width: u32,
        height: u32,
        ambient: Color,
    ) -> Result<(), Box<dyn Error>> {
        self.light_ambient = list.as_ref().map(|_| ambient);
        if let Some(list) = &mut list {
            let [w, h] = self.light.begin(&self.gl, width, height)?;
            let ratio = w as f32 / width as f32;
            crate::camera::Camera {
                x: camera.x,
                y: camera.y,
                scale: camera.scale * ratio,
                target_scale: camera.scale * ratio,
            }
            .project(list, w, h);
            unsafe {
                self.gl.use_program(Some(self.program));
                self.gl.bind_vertex_array(Some(self.vao));
                self.gl
                    .uniform_2_f32(Some(&self.viewport), w as f32, h as f32);
                self.gl.uniform_matrix_3_f32_slice(
                    Some(&self.transform_uniform),
                    false,
                    &mindustry::arc::math::Mat::new().val,
                );
            }
            for command in &list.commands {
                self.command(command)?;
            }
            self.light.finish(&self.gl, width, height);
        }
        Ok(())
    }

    pub fn process_displays(
        &mut self,
        world: &mut mindustry::core::World,
        screen_width: u32,
        screen_height: u32,
    ) -> Result<(), Box<dyn Error>> {
        let ids = world.processors.displays.clone();
        let removed: Vec<_> = self
            .displays
            .keys()
            .filter(|id| !world.buildings.contains_key(id))
            .copied()
            .collect();
        for id in removed {
            let (buffer, texture) = self.displays.remove(&id).unwrap();
            unsafe {
                self.gl.delete_framebuffer(buffer);
                self.gl.delete_texture(texture.id);
            }
            self.regions.remove(&format!("display-{id}"));
            self.textures
                .remove(&PathBuf::from(format!("display://{id}")));
        }
        let mut processing = std::collections::HashSet::new();
        let mut done = std::collections::HashSet::new();
        for id in ids {
            self.process_display(id, world, &mut processing, &mut done)?;
        }
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl
                .viewport(0, 0, screen_width as i32, screen_height as i32);
            self.gl.uniform_matrix_3_f32_slice(
                Some(&self.transform_uniform),
                false,
                &mindustry::arc::math::Mat::new().val,
            );
        }
        Ok(())
    }
    fn process_display(
        &mut self,
        id: mindustry::EntityId,
        world: &mut mindustry::core::World,
        processing: &mut std::collections::HashSet<mindustry::EntityId>,
        done: &mut std::collections::HashSet<mindustry::EntityId>,
    ) -> Result<(), Box<dyn Error>> {
        use mindustry::world::blocks::logic::{
            logic_display::{DisplayImage, DisplayRenderOp},
            runtime::{LogicDefinition, LogicState},
        };
        if done.contains(&id) || !processing.insert(id) {
            return Ok(());
        }
        let LogicState::Display(state) = &world.processors.states[&id] else {
            return Ok(());
        };
        let dependencies = state.image_dependencies();
        for index in dependencies {
            if let Some(dependency) = world.processors.displays.get(index as usize).copied() {
                self.process_display(dependency, world, processing, done)?;
            }
        }
        let block_id = world.buildings[&id].block;
        let LogicDefinition::Display(definition) = &world.processors.definitions[&block_id] else {
            unreachable!()
        };
        let definition = definition.clone();
        if !self.displays.contains_key(&id) {
            let n = definition.display_size as u32;
            let texture = unsafe { upload(&self.gl, n, n, &vec![0; (n * n * 4) as usize])? };
            let framebuffer = unsafe {
                let buffer = self.gl.create_framebuffer()?;
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(buffer));
                self.gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(texture.id),
                    0,
                );
                if self.gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE
                {
                    return Err("Logic display framebuffer incomplete".into());
                }
                self.gl.clear_color(
                    definition.background_color.r,
                    definition.background_color.g,
                    definition.background_color.b,
                    definition.background_color.a,
                );
                self.gl.clear(glow::COLOR_BUFFER_BIT);
                buffer
            };
            self.displays.insert(id, (framebuffer, texture));
            let path = PathBuf::from(format!("display://{id}"));
            self.textures.insert(path.clone(), texture);
            self.regions.insert(
                format!("display-{id}"),
                Region {
                    image: path,
                    uv: [0.0, 1.0, 1.0, 0.0],
                    width: n as f32,
                    height: n as f32,
                    original: [n as f32, n as f32],
                    offset: [0.0; 2],
                    splits: None,
                    raw_nine: false,
                },
            );
        }
        let (framebuffer, texture) = self.displays[&id];
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            self.gl
                .viewport(0, 0, texture.width as i32, texture.height as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.uniform_2_f32(
                Some(&self.viewport),
                texture.width as f32,
                texture.height as f32,
            );
        }
        let LogicState::Display(state) = world.processors.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        for operation in state.process_commands(&definition) {
            match operation {
                DisplayRenderOp::Clear(color) => unsafe {
                    self.gl.clear_color(color.r, color.g, color.b, color.a);
                    self.gl.clear(glow::COLOR_BUFFER_BIT);
                },
                DisplayRenderOp::Draw { list, transform } => {
                    self.set_transform(transform.as_ref());
                    for command in &list.commands {
                        self.command(command)?;
                    }
                }
                DisplayRenderOp::Image {
                    source,
                    position,
                    size,
                    rotation,
                    color,
                    transform,
                } => {
                    let name = match source {
                        DisplayImage::Display(index) => world
                            .processors
                            .displays
                            .get(index as usize)
                            .map(|id| format!("display-{id}")),
                        DisplayImage::Content { kind, id } => {
                            let kind = mindustry::ctype::ContentType::from_ordinal(kind);
                            kind.and_then(|kind| {
                                world.processors.registry.name(kind, id as i16).map(|name| {
                                    let type_name = kind.name();
                                    let candidates = [
                                        format!("{type_name}-{name}-full"),
                                        format!("{name}-full"),
                                        format!("{type_name}-{name}"),
                                        name.into(),
                                    ];
                                    candidates
                                        .into_iter()
                                        .find(|name| self.has_region(name))
                                        .unwrap_or_else(|| "error".into())
                                })
                            })
                        }
                    };
                    if let Some(name) = name {
                        let metadata = RegionSource::region(self, &name);
                        let mut list = DrawList::new();
                        list.color = color;
                        list.sprite(
                            name,
                            position[0],
                            position[1],
                            size,
                            size * metadata.height / metadata.width,
                            rotation,
                        );
                        self.set_transform(transform.as_ref());
                        for command in &list.commands {
                            self.command(command)?;
                        }
                    }
                }
                DisplayRenderOp::Glyph {
                    character,
                    position,
                    color,
                    transform,
                } => {
                    if let Some(ch) = char::from_u32(character as u32) {
                        let glyph = self.glyph(FontKind::Logic, ch, 16.0)?;
                        if let Some(texture) = glyph.texture {
                            self.set_transform(transform.as_ref());
                            unsafe {
                                self.gl
                                    .uniform_4_f32(Some(&self.mix_uniform), 0.0, 0.0, 0.0, 0.0);
                            }
                            let points = rect(
                                position[0] + glyph.offset[0],
                                position[1] - glyph.offset[1] - glyph.size[1],
                                glyph.size[0],
                                glyph.size[1],
                            );
                            self.quad(points, [0.0, 0.0, 1.0, 1.0], texture, color);
                        }
                    }
                }
            }
        }
        processing.remove(&id);
        done.insert(id);
        Ok(())
    }
    fn set_transform(&self, matrix: Option<&mindustry::arc::math::Mat>) {
        unsafe {
            self.gl.uniform_matrix_3_f32_slice(
                Some(&self.transform_uniform),
                false,
                &matrix
                    .map(|m| m.val)
                    .unwrap_or(mindustry::arc::math::Mat::new().val),
            );
        }
    }
    pub fn draw_displays(&self, world: &mindustry::core::World, draw: &mut DrawList) {
        use mindustry::world::blocks::logic::runtime::{LogicDefinition, LogicState};
        draw.z = mindustry::graphics::Layer::BLOCK_OVER;
        draw.color = Color::WHITE;
        draw.blend = BlendMode::Disabled;
        for (&id, (_, texture)) in &self.displays {
            let building = &world.buildings[&id];
            let LogicDefinition::Display(def) = &world.processors.definitions[&building.block]
            else {
                continue;
            };
            let LogicState::Display(state) = &world.processors.states[&id] else {
                continue;
            };
            if state.root != id {
                continue;
            }
            draw.sprite(
                format!("display-{id}"),
                building.x,
                building.y,
                texture.width as f32 * def.scale_factor * 0.25,
                texture.height as f32 * def.scale_factor * 0.25,
                0.0,
            );
        }
        draw.blend = BlendMode::Normal;
        draw.reset();
    }

    pub fn capture(&self, path: &Path, width: u32, height: u32) -> Result<(), Box<dyn Error>> {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            self.gl.finish();
            self.gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        let mut image = image::RgbaImage::from_raw(width, height, pixels).unwrap();
        image::imageops::flip_vertical_in_place(&mut image);
        image.save(path)?;
        Ok(())
    }

    pub fn set_linear(&mut self, linear: bool) {
        self.linear = linear;
        for texture in self.textures.values() {
            self.filter(*texture);
        }
    }
    pub fn register_rgba(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), Box<dyn Error>> {
        let texture = unsafe { upload(&self.gl, width, height, pixels)? };
        self.filter(texture);
        let path = PathBuf::from(format!("generated://{name}"));
        if let Some(old) = self.textures.insert(path.clone(), texture) {
            unsafe {
                self.gl.delete_texture(old.id);
            }
        }
        self.regions.insert(
            name.into(),
            Region {
                image: path,
                uv: [0.0, 0.0, 1.0, 1.0],
                width: width as f32,
                height: height as f32,
                original: [width as f32, height as f32],
                offset: [0.0; 2],
                splits: None,
                raw_nine: false,
            },
        );
        Ok(())
    }
    pub fn prepare_units(
        &mut self,
        units: &mut std::collections::BTreeMap<
            mindustry::ContentId,
            std::sync::Arc<mindustry::type_::UnitType>,
        >,
    ) -> Result<(), Box<dyn Error>> {
        use mindustry::graphics::unit_icons::{self, RgbaImage};
        let mut images = HashMap::new();
        for (name, region) in &self.regions {
            if region.image.to_string_lossy().starts_with("generated:") {
                continue;
            }
            let image = image::open(&region.image)?.into_rgba8();
            let left = (region.uv[0] * image.width() as f32).round() as u32;
            let top = (region.uv[1] * image.height() as f32).round() as u32;
            let cropped = image::imageops::crop_imm(
                &image,
                left,
                top,
                region.width as u32,
                region.height as u32,
            )
            .to_image();
            images.insert(
                name.clone(),
                RgbaImage {
                    width: cropped.width(),
                    height: cropped.height(),
                    pixels: cropped.into_raw(),
                },
            );
        }
        let mut generated = Vec::new();
        for unit in units.values() {
            generated.extend(unit_icons::generate(
                unit,
                |name| images.get(name).cloned(),
                |name| images.contains_key(name),
            )?);
        }
        self.source_images = images;
        for (name, image) in generated {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
        }
        for unit in units.values_mut() {
            let unit = std::sync::Arc::get_mut(unit)
                .expect("Content assets loaded before sharing unit definitions");
            unit.load_icon(self);
            unit.load_regions(self, self.linear);
        }
        Ok(())
    }
    pub fn prepare_blocks(
        &mut self,
        world: &mut mindustry::core::World,
    ) -> Result<Vec<mindustry::graphics::block_icons::MissingIconRegion>, Box<dyn Error>> {
        for (name, image) in mindustry::graphics::crack_generator::generate_cracks() {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
        }
        let mut generated = Vec::new();
        let mut missing = Vec::new();
        for block in &world.blocks {
            if !block.generate_icons {
                continue;
            }
            let icons = mindustry::graphics::BlockRenderer::generated_icons(world, block.id, self);
            let outlines =
                mindustry::graphics::BlockRenderer::outline_regions(world, block.id, self);
            match mindustry::graphics::block_icons::generate(
                block,
                &icons,
                &[],
                &outlines,
                |name| self.source_images.get(name).cloned(),
            ) {
                Ok(images) => generated.extend(images),
                Err(error) => missing.push(error),
            }
        }
        for (name, image) in generated {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
        }
        for block in &mut world.blocks {
            block.load_icon(self);
        }
        // Original drawer load resolves newly packed outline/name regions.
        mindustry::world::blocks::production::runtime::ProductionRuntime::load(world, self);
        mindustry::world::blocks::defense::turrets::runtime::TurretRuntime::load_drawers(
            world, self,
        );
        Ok(missing)
    }
    pub fn logic_font_metrics(&self) -> (i32, i32, Vec<u16>) {
        let glyphs = (0u16..=u16::MAX)
            .filter(|code| {
                char::from_u32(*code as u32)
                    .is_some_and(|ch| self.fonts.glyph_id(FontKind::Logic, ch).0 != 0)
            })
            .collect();
        (
            self.fonts.advance(FontKind::Logic, ' ', 16.0) as i32,
            self.fonts.line_height(FontKind::Logic, 16.0) as i32,
            glyphs,
        )
    }
    fn filter(&self, texture: Texture) {
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
            let filter = if self.linear {
                glow::LINEAR
            } else {
                glow::NEAREST
            };
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filter as i32);
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, filter as i32);
        }
    }

    pub fn prepare_world(&mut self, world: &mindustry::core::World) -> Result<(), Box<dyn Error>> {
        for floor in world.floors.values() {
            let name = &floor.block.name;
            let edge_name = format!("{name}-edge");
            if floor.blend_group != floor.block.id
                || !floor.block.generate_icons
                || self.regions.contains_key(&edge_name)
            {
                continue;
            }
            let icon = if floor.block.variants > 0 {
                format!("{name}1")
            } else {
                name.clone()
            };
            let icon = self.regions.get(&icon).or_else(|| self.regions.get(name));
            let Some(icon) = icon else {
                continue;
            };
            let stencil_name = format!("{name}-edge-stencil");
            let stencil = self
                .regions
                .get(&stencil_name)
                .unwrap_or(&self.regions["edge-stencil"]);
            let base = image::open(&icon.image)?.into_rgba8();
            let stencil = image::open(&stencil.image)?.into_rgba8();
            let pixels = mindustry::graphics::floor_renderer::FloorRenderer::create_edge_pixels(
                base.as_raw(),
                base.width(),
                base.height(),
                stencil.as_raw(),
                stencil.width(),
                stencil.height(),
            );
            let texture = unsafe { upload(&self.gl, stencil.width(), stencil.height(), &pixels)? };
            self.filter(texture);
            let path = PathBuf::from(format!("generated://{edge_name}"));
            self.textures.insert(path.clone(), texture);
            self.regions.insert(
                edge_name,
                Region {
                    image: path,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    width: stencil.width() as f32,
                    height: stencil.height() as f32,
                    original: [stencil.width() as f32, stencil.height() as f32],
                    offset: [0.0; 2],
                    splits: None,
                    raw_nine: false,
                },
            );
        }
        Ok(())
    }

    fn command(&mut self, command: &DrawCommand) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.gl.uniform_4_f32(
                Some(&self.mix_uniform),
                command.mix.r,
                command.mix.g,
                command.mix.b,
                command.mix.a,
            );
            match command.blend {
                BlendMode::Normal => {
                    self.gl.enable(glow::BLEND);
                    self.gl
                        .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                }
                BlendMode::Additive => {
                    self.gl.enable(glow::BLEND);
                    self.gl.blend_func(glow::SRC_ALPHA, glow::ONE);
                }
                BlendMode::Disabled => self.gl.disable(glow::BLEND),
            }
        }
        match &command.primitive {
            Primitive::BlockBuild {
                region,
                center,
                size,
                rotation,
                progress,
                time,
                alpha,
            } => {
                let (metadata, texture) = self.region(region)?;
                let sx = size[0] / metadata.original[0];
                let sy = size[1] / metadata.original[1];
                let mut points = rect(
                    center[0] - size[0] * 0.5 + metadata.offset[0] * sx,
                    center[1] - size[1] * 0.5 + metadata.offset[1] * sy,
                    metadata.width * sx,
                    metadata.height * sy,
                );
                rotate(&mut points, *center, *rotation);
                let mut viewport = [0i32; 4];
                unsafe {
                    self.gl
                        .get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
                }
                self.construction.draw(
                    &self.gl,
                    &crate::construct_gpu::BlockBuildDraw {
                        texture: texture.id,
                        texture_size: [texture.width, texture.height],
                        uv: metadata.uv,
                        points,
                        color: command.color,
                        progress: *progress,
                        time: *time,
                        alpha: *alpha,
                    },
                    [viewport[2] as f32, viewport[3] as f32],
                    &mindustry::arc::math::Mat::new(),
                );
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
            }
            Primitive::TexturedQuad {
                region,
                points,
                colors,
            } => {
                let (region, texture) = self.region(region)?;
                let uv = region.uv;
                let uvs = [
                    [uv[0], uv[3]],
                    [uv[2], uv[3]],
                    [uv[2], uv[1]],
                    [uv[0], uv[1]],
                ];
                let mut vertices = Vec::with_capacity(48);
                for index in [0, 1, 2, 2, 3, 0] {
                    vertex(&mut vertices, points[index], uvs[index], colors[index]);
                }
                self.submit(&vertices, texture);
            }
            Primitive::Quad(points) => {
                self.quad(*points, [0.0, 0.0, 1.0, 1.0], self.white, command.color)
            }
            Primitive::Polygon(points) => {
                let mut vertices = Vec::new();
                for index in 1..points.len().saturating_sub(1) {
                    for p in [points[0], points[index], points[index + 1]] {
                        vertex(&mut vertices, p, [0.0; 2], command.color);
                    }
                }
                self.submit(&vertices, self.white);
            }
            Primitive::Polyline {
                points,
                stroke,
                closed,
            } => {
                let count = if *closed {
                    points.len()
                } else {
                    points.len().saturating_sub(1)
                };
                for index in 0..count {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let len = dx.hypot(dy);
                    if len == 0.0 {
                        continue;
                    }
                    let offset = [-dy / len * stroke * 0.5, dx / len * stroke * 0.5];
                    self.quad(
                        [
                            [a[0] + offset[0], a[1] + offset[1]],
                            [a[0] - offset[0], a[1] - offset[1]],
                            [b[0] - offset[0], b[1] - offset[1]],
                            [b[0] + offset[0], b[1] + offset[1]],
                        ],
                        [0.0, 0.0, 1.0, 1.0],
                        self.white,
                        command.color,
                    );
                }
            }
            Primitive::Sprite {
                region,
                center,
                size,
                origin,
                rotation,
            } => {
                let (metadata, texture) = self.region(region)?;
                let sx = size[0] / metadata.original[0];
                let sy = size[1] / metadata.original[1];
                let x = center[0] - size[0] * 0.5 + metadata.offset[0] * sx;
                let y = center[1] - size[1] * 0.5 + metadata.offset[1] * sy;
                let mut points = rect(x, y, metadata.width * sx, metadata.height * sy);
                let pivot = [
                    center[0] - size[0] * 0.5 + origin[0],
                    center[1] - size[1] * 0.5 + origin[1],
                ];
                rotate(&mut points, pivot, *rotation);
                self.quad(points, metadata.uv, texture, command.color);
            }
            Primitive::SpriteSlice {
                region,
                crop,
                center,
                size,
                rotation,
            } => {
                let (metadata, texture) = self.region(region)?;
                let [u, v, u2, v2] = metadata.uv;
                let uv = [
                    u + (u2 - u) * crop[0] / metadata.width,
                    v + (v2 - v) * crop[1] / metadata.height,
                    u + (u2 - u) * (crop[0] + crop[2]) / metadata.width,
                    v + (v2 - v) * (crop[1] + crop[3]) / metadata.height,
                ];
                let mut points = rect(
                    center[0] - size[0] * 0.5,
                    center[1] - size[1] * 0.5,
                    size[0],
                    size[1],
                );
                rotate(&mut points, *center, *rotation);
                self.quad(points, uv, texture, command.color);
            }
            Primitive::NinePatch {
                region,
                rect: bounds,
                scale,
            } => self.nine_patch(region, *bounds, *scale, command.color)?,
            Primitive::Text {
                text,
                position,
                scale,
                rotation,
                align,
                font,
            } => self.text(
                text,
                *position,
                *scale,
                *rotation,
                *align,
                *font,
                command.color,
            )?,
            Primitive::TextWrapped {
                text,
                position,
                width,
                scale,
                align,
                font,
            } => self.text_wrapped(
                text,
                *position,
                *width,
                *scale,
                *align,
                *font,
                command.color,
            )?,
            Primitive::PushClip(bounds) => {
                let mut clip = *bounds;
                if let Some(parent) = self.clips.last() {
                    let x = clip[0].max(parent[0]);
                    let y = clip[1].max(parent[1]);
                    let right = (clip[0] + clip[2]).min(parent[0] + parent[2]);
                    let top = (clip[1] + clip[3]).min(parent[1] + parent[3]);
                    clip = [x, y, (right - x).max(0.0), (top - y).max(0.0)];
                }
                self.clips.push(clip);
                self.set_clip();
            }
            Primitive::PopClip => {
                self.clips.pop();
                self.set_clip();
            }
        }
        Ok(())
    }

    fn set_clip(&self) {
        unsafe {
            if let Some(clip) = self.clips.last() {
                self.gl.enable(glow::SCISSOR_TEST);
                self.gl.scissor(
                    clip[0] as i32,
                    clip[1] as i32,
                    clip[2] as i32,
                    clip[3] as i32,
                );
            } else {
                self.gl.disable(glow::SCISSOR_TEST);
            }
        }
    }

    fn region(&mut self, name: &str) -> Result<(Region, Texture), Box<dyn Error>> {
        let mut region = self
            .regions
            .get(name)
            .ok_or_else(|| format!("Missing atlas region: {name}"))?
            .clone();
        if !self.textures.contains_key(&region.image) {
            let image = image::open(&region.image)?.into_rgba8();
            let texture =
                unsafe { upload(&self.gl, image.width(), image.height(), image.as_raw())? };
            self.filter(texture);
            if region.raw_nine {
                let w = image.width();
                let h = image.height();
                let black = |x, y| {
                    let p = image.get_pixel(x, y).0;
                    p[3] != 0 && p[0] == 0 && p[1] == 0 && p[2] == 0
                };
                let horizontal: Vec<_> = (1..w - 1).filter(|x| black(*x, 0)).collect();
                let vertical: Vec<_> = (1..h - 1).filter(|y| black(0, *y)).collect();
                let left = *horizontal
                    .first()
                    .ok_or("NinePatch has no horizontal stretch region")?
                    - 1;
                let right = w - 2 - *horizontal.last().unwrap();
                let top = *vertical
                    .first()
                    .ok_or("NinePatch has no vertical stretch region")?
                    - 1;
                let bottom = h - 2 - *vertical.last().unwrap();
                region.splits = Some([left as f32, right as f32, top as f32, bottom as f32]);
                region.uv = [
                    1.0 / w as f32,
                    1.0 / h as f32,
                    (w - 1) as f32 / w as f32,
                    (h - 1) as f32 / h as f32,
                ];
                region.width = (w - 2) as f32;
                region.height = (h - 2) as f32;
                region.original = [region.width, region.height];
                self.regions.insert(name.into(), region.clone());
            }
            self.textures.insert(region.image.clone(), texture);
        }
        Ok((region.clone(), self.textures[&region.image]))
    }

    fn nine_patch(
        &mut self,
        name: &str,
        bounds: [f32; 4],
        scale: f32,
        color: Color,
    ) -> Result<(), Box<dyn Error>> {
        let (region, texture) = self.region(name)?;
        let Some([left, right, top, bottom]) = region.splits else {
            self.quad(
                rect(bounds[0], bounds[1], bounds[2], bounds[3]),
                region.uv,
                texture,
                color,
            );
            return Ok(());
        };
        let [x, y, w, h] = bounds;
        let xs = [x, x + left * scale, x + w - right * scale, x + w];
        let ys = [y, y + bottom * scale, y + h - top * scale, y + h];
        let [u, v, u2, v2] = region.uv;
        let us = [
            u,
            u + (u2 - u) * left / region.width,
            u2 - (u2 - u) * right / region.width,
            u2,
        ];
        let vs = [
            v2,
            v2 - (v2 - v) * bottom / region.height,
            v + (v2 - v) * top / region.height,
            v,
        ];
        for row in 0..3 {
            for col in 0..3 {
                self.quad(
                    rect(
                        xs[col],
                        ys[row],
                        xs[col + 1] - xs[col],
                        ys[row + 1] - ys[row],
                    ),
                    [us[col], vs[row + 1], us[col + 1], vs[row]],
                    texture,
                    color,
                );
            }
        }
        Ok(())
    }

    fn glyph(&mut self, kind: FontKind, ch: char, size: f32) -> Result<Glyph, Box<dyn Error>> {
        let key = (font_index(kind), ch, size.to_bits());
        if let Some(glyph) = self.glyphs.get(&key) {
            return Ok(*glyph);
        }
        let raster = self.fonts.rasterize(kind, ch, size);
        let texture = if raster.width == 0 || raster.height == 0 {
            None
        } else {
            Some(unsafe { upload(&self.gl, raster.width, raster.height, &raster.pixels)? })
        };
        let glyph = Glyph {
            texture,
            size: [raster.width as f32, raster.height as f32],
            offset: raster.offset,
            advance: raster.advance,
        };
        self.glyphs.insert(key, glyph);
        Ok(glyph)
    }

    fn text(
        &mut self,
        text: &str,
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        alignment: i32,
        kind: FontKind,
        color: Color,
    ) -> Result<(), Box<dyn Error>> {
        self.text_glyphs(
            &markup(text, color),
            position,
            scale,
            rotation,
            alignment,
            kind,
        )
    }
    fn text_wrapped(
        &mut self,
        text: &str,
        position: [f32; 2],
        width: f32,
        scale: f32,
        alignment: i32,
        kind: FontKind,
        color: Color,
    ) -> Result<(), Box<dyn Error>> {
        let size = match kind {
            FontKind::Icon => 30.0,
            FontKind::Monospace | FontKind::Logic => 16.0,
            _ => 18.0,
        } * scale;
        let characters = markup(text, color);
        let mut wrapped: Vec<(char, Color)> = Vec::new();
        let mut line_start = 0;
        let mut line_width = 0.0;
        let mut last_space: Option<usize> = None;
        for (ch, tint) in characters {
            if ch == '\n' {
                wrapped.push((ch, tint));
                line_start = wrapped.len();
                line_width = 0.0;
                last_space = None;
                continue;
            }
            let advance = self.fonts.advance(kind, ch, size);
            if line_width + advance > width && wrapped.len() > line_start {
                if let Some(space) = last_space {
                    wrapped[space].0 = '\n';
                    line_start = space + 1;
                    line_width = wrapped[line_start..]
                        .iter()
                        .map(|(ch, _)| self.fonts.advance(kind, *ch, size))
                        .sum();
                } else {
                    wrapped.push(('\n', tint));
                    line_start = wrapped.len();
                    line_width = 0.0;
                }
                last_space = None;
            }
            if ch.is_whitespace() {
                last_space = Some(wrapped.len());
            }
            wrapped.push((ch, tint));
            line_width += advance;
        }
        self.text_glyphs(&wrapped, position, scale, 0.0, alignment, kind)
    }
    fn text_glyphs(
        &mut self,
        glyphs: &[(char, Color)],
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        alignment: i32,
        kind: FontKind,
    ) -> Result<(), Box<dyn Error>> {
        let base = match kind {
            FontKind::Icon => 30.0,
            FontKind::Monospace | FontKind::Logic => 16.0,
            _ => 18.0,
        };
        let size = base * scale;
        let line_height = self.fonts.line_height(kind, size);
        let lines: Vec<_> = glyphs.split(|(ch, _)| *ch == '\n').collect();
        let height = line_height * lines.len() as f32;
        let top = if alignment & align::TOP != 0 {
            position[1]
        } else if alignment & align::BOTTOM != 0 {
            position[1] + height
        } else {
            position[1] + height * 0.5
        };
        for (line_number, line) in lines.iter().enumerate() {
            let width = line
                .iter()
                .enumerate()
                .map(|(index, (ch, _))| {
                    self.fonts.advance(kind, *ch, size)
                        + if index == 0 {
                            0.0
                        } else {
                            self.fonts.kern(kind, line[index - 1].0, *ch, size)
                        }
                })
                .sum::<f32>();
            let mut x = if alignment & align::LEFT != 0 {
                position[0]
            } else if alignment & align::RIGHT != 0 {
                position[0] - width
            } else {
                position[0] - width * 0.5
            };
            let baseline = top - line_number as f32 * line_height - self.fonts.ascent(kind, size);
            for (index, (ch, tint)) in line.iter().enumerate() {
                if index > 0 {
                    x += self.fonts.kern(kind, line[index - 1].0, *ch, size);
                }
                let glyph = self.glyph(kind, *ch, size)?;
                if let Some(texture) = glyph.texture {
                    let mut points = rect(
                        x + glyph.offset[0],
                        baseline - glyph.offset[1] - glyph.size[1],
                        glyph.size[0],
                        glyph.size[1],
                    );
                    rotate(&mut points, position, rotation);
                    if kind == FontKind::Outline {
                        for (dx, dy) in [(-scale, 0.0), (scale, 0.0), (0.0, -scale), (0.0, scale)] {
                            let mut outline = points;
                            for p in &mut outline {
                                p[0] += dx;
                                p[1] += dy;
                            }
                            self.quad(
                                outline,
                                [0.0, 0.0, 1.0, 1.0],
                                texture,
                                Color {
                                    r: 0.25,
                                    g: 0.25,
                                    b: 0.25,
                                    a: tint.a,
                                },
                            );
                        }
                    }
                    self.quad(points, [0.0, 0.0, 1.0, 1.0], texture, *tint);
                }
                x += glyph.advance;
            }
        }
        Ok(())
    }

    fn quad(&self, points: [[f32; 2]; 4], uv: [f32; 4], texture: Texture, color: Color) {
        let mut vertices = Vec::with_capacity(48);
        let uvs = [
            [uv[0], uv[3]],
            [uv[2], uv[3]],
            [uv[2], uv[1]],
            [uv[0], uv[1]],
        ];
        for index in [0, 1, 2, 2, 3, 0] {
            vertex(&mut vertices, points[index], uvs[index], color);
        }
        self.submit(&vertices, texture);
    }
    fn submit(&self, vertices: &[f32], texture: Texture) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(vertices),
            );
            self.gl
                .buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            self.gl
                .draw_arrays(glow::TRIANGLES, 0, (vertices.len() / 8) as i32);
        }
    }
}

impl RegionSource for Renderer {
    fn region(&self, name: &str) -> TextureRegion {
        let region = self
            .regions
            .get(name)
            .or_else(|| self.regions.get("error"))
            .expect("Official assets contain the error region");
        TextureRegion::new(
            if self.regions.contains_key(name) {
                name
            } else {
                "error"
            },
            region.width,
            region.height,
        )
    }
    fn has_region(&self, name: &str) -> bool {
        self.regions.contains_key(name)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.fog.dispose(&self.gl);
        self.light.dispose(&self.gl);
        self.construction.dispose(&self.gl);
        for (framebuffer, _) in self.displays.values() {
            unsafe {
                self.gl.delete_framebuffer(*framebuffer);
            }
        }
        unsafe {
            for texture in self.textures.values() {
                self.gl.delete_texture(texture.id);
            }
            for glyph in self.glyphs.values() {
                if let Some(texture) = glyph.texture {
                    self.gl.delete_texture(texture.id);
                }
            }
            self.gl.delete_texture(self.white.id);
            self.gl.delete_buffer(self.buffer);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }
    }
}

unsafe fn shader(
    gl: &glow::Context,
    kind: u32,
    source: &str,
) -> Result<glow::Shader, Box<dyn Error>> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader).into());
        }
        Ok(shader)
    }
}
unsafe fn upload(
    gl: &glow::Context,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<Texture, Box<dyn Error>> {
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
            width as i32,
            height as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(pixels)),
        );
        Ok(Texture { id, width, height })
    }
}
fn vertex(vertices: &mut Vec<f32>, point: [f32; 2], uv: [f32; 2], color: Color) {
    vertices.extend_from_slice(&[
        point[0], point[1], uv[0], uv[1], color.r, color.g, color.b, color.a,
    ]);
}
fn rect(x: f32, y: f32, width: f32, height: f32) -> [[f32; 2]; 4] {
    [
        [x, y],
        [x + width, y],
        [x + width, y + height],
        [x, y + height],
    ]
}
fn rotate(points: &mut [[f32; 2]; 4], pivot: [f32; 2], degrees: f32) {
    let (s, c) = degrees.to_radians().sin_cos();
    for p in points {
        let x = p[0] - pivot[0];
        let y = p[1] - pivot[1];
        *p = [pivot[0] + x * c - y * s, pivot[1] + x * s + y * c];
    }
}
fn font_index(kind: FontKind) -> u8 {
    match kind {
        FontKind::Default => 0,
        FontKind::Outline => 1,
        FontKind::Icon => 2,
        FontKind::Tech => 3,
        FontKind::Monospace => 4,
        FontKind::Logic => 5,
    }
}

fn load_regions(assets: &Path) -> Result<HashMap<String, Region>, Box<dyn Error>> {
    let mut result = HashMap::new();
    let packed = assets.join("sprites/sprites.aatls");
    if packed.exists() {
        let atlas = TextureAtlas::load(&packed, false)?;
        for region in &atlas.regions {
            let page = &atlas.pages[region.page];
            result.insert(
                region.name.clone(),
                Region {
                    image: assets.join("sprites").join(&page.image),
                    uv: region.uv(page),
                    width: region.width as f32,
                    height: region.height as f32,
                    original: [region.original_width as f32, region.original_height as f32],
                    offset: [region.offset_x as f32, region.offset_y as f32],
                    splits: region.splits.map(|s| s.map(|x| x as f32)),
                    raw_nine: false,
                },
            );
        }
    } else {
        for directory in [assets.join("sprites-raw"), assets.join("sprites")] {
            for sprite in index_loose_sprites(directory)? {
                result.insert(
                    sprite.name,
                    Region {
                        image: sprite.path,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        width: sprite.width as f32,
                        height: sprite.height as f32,
                        original: [sprite.width as f32, sprite.height as f32],
                        offset: [0.0; 2],
                        splits: None,
                        raw_nine: sprite.nine_patch,
                    },
                );
            }
        }
    }
    Ok(result)
}

pub(crate) fn markup(text: &str, base: Color) -> Vec<(char, Color)> {
    let mut output = Vec::new();
    let mut colors = vec![base];
    let chars: Vec<_> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '[' {
            if chars.get(index + 1) == Some(&'[') {
                output.push(('[', *colors.last().unwrap()));
                index += 2;
                continue;
            }
            if let Some(end) = chars[index + 1..]
                .iter()
                .position(|c| *c == ']')
                .map(|p| index + 1 + p)
            {
                let tag: String = chars[index + 1..end].iter().collect();
                if tag.is_empty() {
                    if colors.len() > 1 {
                        colors.pop();
                    }
                    index = end + 1;
                    continue;
                }
                if let Some(color) = markup_color(&tag, base.a) {
                    colors.push(color);
                    index = end + 1;
                    continue;
                }
            }
        }
        output.push((chars[index], *colors.last().unwrap()));
        index += 1;
    }
    output
}
fn markup_color(tag: &str, alpha: f32) -> Option<Color> {
    let rgb = match tag {
        "accent" | "stat" => 0xffd37f,
        "white" => 0xffffff,
        "lightgray" => 0xbfbfbf,
        "gray" => 0x7f7f7f,
        "darkgray" => 0x3f3f3f,
        "scarlet" => 0xff341c,
        "red" => 0xff0000,
        "green" => 0x00ff00,
        "yellow" => 0xffff00,
        "orange" => 0xffa500,
        "blue" => 0x0000ff,
        "black" => 0x000000,
        "cyan" => 0x00ffff,
        "pink" => 0xff69b4,
        "coral" => 0xff7f50,
        "royal" => 0x4169e1,
        "lime" => 0x32cd32,
        "purple" => 0xa020f0,
        "health" => return Some(Pal::HEALTH),
        _ => {
            let hex = tag.strip_prefix('#')?;
            let value = u32::from_str_radix(hex, 16).ok()?;
            if hex.len() == 8 {
                return Some(Color {
                    r: (value >> 24) as u8 as f32 / 255.0,
                    g: (value >> 16) as u8 as f32 / 255.0,
                    b: (value >> 8) as u8 as f32 / 255.0,
                    a: value as u8 as f32 / 255.0 * alpha,
                });
            }
            if hex.len() != 6 {
                return None;
            }
            value
        }
    };
    Some(Color {
        r: (rgb >> 16) as u8 as f32 / 255.0,
        g: (rgb >> 8) as u8 as f32 / 255.0,
        b: rgb as u8 as f32 / 255.0,
        a: alpha,
    })
}
