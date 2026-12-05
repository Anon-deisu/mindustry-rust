// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: core/src/mindustry/world/blocks/power/LightBlock.java
use super::{Region, RegionIdentity, Renderer, Texture, rect, upload};
use glow::HasContext;
use mindustry::{
    EntityId,
    arc::graphics::Color,
    core::World,
    graphics::{
        Layer,
        draw::{BlendMode, DrawList, FontKind, RegionSource},
    },
    world::blocks::logic::{
        logic_display::{DisplayImage, DisplayRenderOp},
        runtime::{LogicDefinition, LogicState},
    },
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum BufferKey {
    Display(u64),
    Tileable(u64),
}
impl BufferKey {
    fn region_name(self) -> String {
        match self {
            Self::Display(id) => format!("display-{id}"),
            Self::Tileable(id) => format!("tile-display-{id}"),
        }
    }
    fn image_path(self) -> PathBuf {
        PathBuf::from(format!("logic-framebuffer://{}", self.region_name()))
    }
}

#[derive(Clone, Copy)]
struct DisplayBuffer {
    framebuffer: glow::Framebuffer,
    texture: Texture,
}

#[derive(Default)]
pub(super) struct LogicGpu {
    buffers: HashMap<BufferKey, DisplayBuffer>,
    canvases: HashSet<u64>,
    frame_id: i64,
}
impl LogicGpu {
    pub(super) fn dispose(&self, gl: &glow::Context) {
        for buffer in self.buffers.values() {
            unsafe {
                gl.delete_framebuffer(buffer.framebuffer);
            }
        }
    }
}

impl Renderer {
    /// Requests are the buildings accepted by BlockRenderer's normal fog and
    /// viewport traversal. Off-screen display dependencies retain their FBOs.
    pub fn process_displays(
        &mut self,
        world: &mut World,
        requests: &[EntityId],
        screen_width: u32,
        screen_height: u32,
    ) -> Result<(), Box<dyn Error>> {
        for &id in requests {
            let building = &world.buildings[&id];
            if let LogicState::Canvas(state) = world.processors.states.get_mut(&id).unwrap() {
                let config = world.processors.definitions[&building.block.object_id()].borrow();
                let LogicDefinition::Canvas(definition) = &*config else {
                    unreachable!("Canvas owns CanvasBuild");
                };
                let dirty = state.update_texture(definition, false);
                drop(config);
                if dirty || !self.logic_gpu.canvases.contains(&building.object_id) {
                    let image = state.texture.as_ref().unwrap();
                    self.upload_logic_rgba(
                        &format!("canvas-{}", building.object_id),
                        image.width as u32,
                        image.height as u32,
                        &image.rgba,
                    )?;
                    self.logic_gpu.canvases.insert(building.object_id);
                }
            }
        }
        let roots: Vec<_> = requests
            .iter()
            .filter_map(|id| {
                world.processors.states[id]
                    .display()
                    .map(|state| state.root)
            })
            .collect();
        for &root in &roots {
            self.ensure_logic_buffer(root, world)?;
        }
        let mut processing = HashSet::new();
        let mut done = HashSet::new();
        for root in roots {
            self.process_display(root, world, &mut processing, &mut done)?;
        }
        // All previous-buffer copies finish before any old framebuffer can be
        // released. Other roots' pending merges still own their references.
        self.collect_logic_resources(world);
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl
                .viewport(0, 0, screen_width as i32, screen_height as i32);
        }
        self.render_commands_to_fbo([screen_width, screen_height], &DrawList::new())?;
        self.set_transform(None);
        Ok(())
    }

    fn ensure_logic_buffer(
        &mut self,
        id: EntityId,
        world: &mut World,
    ) -> Result<(), Box<dyn Error>> {
        let building = &world.buildings[&id];
        let config = world.processors.definitions[&building.block.object_id()].borrow();
        match (
            &*config,
            world.processors.states.get_mut(&id).unwrap(),
        ) {
            (LogicDefinition::Display(definition), LogicState::Display(_)) => {
                let key = BufferKey::Display(building.object_id);
                if !self.logic_gpu.buffers.contains_key(&key) {
                    self.create_logic_buffer(
                        key,
                        [definition.display_size as u32; 2],
                        definition.background_color,
                    )?;
                }
            }
            (LogicDefinition::TileableDisplay(definition), LogicState::TileableDisplay(state)) => {
                if let Some(initialized) = state.prepare_buffer(definition) {
                    let key = BufferKey::Tileable(initialized.buffer.id);
                    let size = [
                        initialized.buffer.width as u32,
                        initialized.buffer.height as u32,
                    ];
                    self.create_logic_buffer(key, size, initialized.background_color)?;
                    let mut previous = DrawList::new();
                    initialized.draw_previous(&mut previous);
                    self.render_commands_to_fbo(size, &previous)?;
                } else if let Some(buffer) = state.buffer {
                    let key = BufferKey::Tileable(buffer.id);
                    if !self.logic_gpu.buffers.contains_key(&key) {
                        self.create_logic_buffer(
                            key,
                            [buffer.width as u32, buffer.height as u32],
                            definition.display.background_color,
                        )?;
                    }
                }
            }
            _ => unreachable!("Display root owns a display definition and state"),
        }
        Ok(())
    }

    fn create_logic_buffer(
        &mut self,
        key: BufferKey,
        size: [u32; 2],
        background: Color,
    ) -> Result<(), Box<dyn Error>> {
        let [width, height] = size;
        let mut texture = unsafe {
            upload(
                &self.gl,
                width,
                height,
                &vec![0; (width * height * 4) as usize],
            )?
        };
        texture.fixed_linear = Some(true);
        self.filter(texture);
        let framebuffer = unsafe {
            let framebuffer = self.gl.create_framebuffer()?;
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            self.gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture.id),
                0,
            );
            if self.gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return Err("Logic display framebuffer incomplete".into());
            }
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl
                .clear_color(background.r, background.g, background.b, background.a);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            framebuffer
        };
        self.logic_gpu.buffers.insert(
            key,
            DisplayBuffer {
                framebuffer,
                texture,
            },
        );
        let path = key.image_path();
        self.textures.insert(path.clone(), texture);
        self.regions.insert(
            key.region_name(),
            Region {
                identity: RegionIdentity::fresh(),
                image: path,
                uv: [0.0, 1.0, 1.0, 0.0],
                width: width as f32,
                height: height as f32,
                original: [width as f32, height as f32],
                offset: [0.0; 2],
                splits: None,
                pads: None,
                raw_nine: false,
            },
        );
        Ok(())
    }

    fn process_display(
        &mut self,
        id: EntityId,
        world: &mut World,
        processing: &mut HashSet<EntityId>,
        done: &mut HashSet<EntityId>,
    ) -> Result<(), Box<dyn Error>> {
        if done.contains(&id) || !processing.insert(id) {
            return Ok(());
        }
        let Some(key) = display_key(world, id) else {
            processing.remove(&id);
            done.insert(id);
            return Ok(());
        };
        let dependencies = world.processors.states[&id]
            .display()
            .unwrap()
            .image_dependencies();
        for index in dependencies {
            if let Some(&dependency) = world.processors.displays.get(index as usize) {
                let root = world.processors.states[&dependency].display().unwrap().root;
                if display_key(world, root)
                    .is_some_and(|key| self.logic_gpu.buffers.contains_key(&key))
                {
                    self.process_display(root, world, processing, done)?;
                }
            }
        }
        let operations = {
            let config = world.processors.definitions[&world.buildings[&id].block.object_id()].borrow();
            let definition = match &*config {
                LogicDefinition::Display(definition) => definition,
                LogicDefinition::TileableDisplay(definition) => &definition.display,
                _ => unreachable!("Display root owns a display definition"),
            };
            world
                .processors
                .states
                .get_mut(&id)
                .unwrap()
                .display_mut()
                .unwrap()
                .process_commands(definition)
        };
        let buffer = self.logic_gpu.buffers[&key];
        let viewport = [buffer.texture.width, buffer.texture.height];
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(buffer.framebuffer));
        }
        self.render_commands_to_fbo(viewport, &DrawList::new())?;
        for operation in operations {
            match operation {
                DisplayRenderOp::Clear(color) => unsafe {
                    self.gl.clear_color(color.r, color.g, color.b, color.a);
                    self.gl.clear(glow::COLOR_BUFFER_BIT);
                },
                DisplayRenderOp::Draw {
                    mut list,
                    transform,
                } => {
                    apply_outer(&mut list, transform.as_ref());
                    self.render_commands_to_fbo(viewport, &list)?;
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
                            .filter(|&&target| target != id)
                            .and_then(|&target| display_key(world, target))
                            .filter(|source_key| {
                                *source_key != key
                                    && self.logic_gpu.buffers.contains_key(source_key)
                            })
                            .map(BufferKey::region_name),
                        DisplayImage::Content { kind, id } => {
                            mindustry::ctype::ContentType::from_ordinal(kind).and_then(|kind| {
                                world.processors.registry.name(kind, id as i16).map(|name| {
                                    let type_name = kind.name();
                                    [
                                        format!("{type_name}-{name}-full"),
                                        format!("{name}-full"),
                                        format!("{type_name}-{name}"),
                                        name.into(),
                                    ]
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
                        apply_outer(&mut list, transform.as_ref());
                        self.render_commands_to_fbo(viewport, &list)?;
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
                            self.quad(
                                rect(
                                    position[0] + glyph.offset[0],
                                    position[1] - glyph.offset[1] - glyph.size[1],
                                    glyph.size[0],
                                    glyph.size[1],
                                ),
                                [0.0, 0.0, 1.0, 1.0],
                                texture,
                                color,
                            );
                        }
                    }
                }
            }
        }
        processing.remove(&id);
        done.insert(id);
        Ok(())
    }

    pub fn draw_displays(
        &mut self,
        world: &mut World,
        requests: &[EntityId],
        draw: &mut DrawList,
        draw_displays: bool,
    ) {
        self.logic_gpu.frame_id = self.logic_gpu.frame_id.wrapping_add(1);
        self.collect_logic_resources(world);
        for &id in requests {
            draw.z = Layer::BLOCK;
            draw.reset();
            let (root_buffer, draw_full) =
                if let LogicState::TileableDisplay(state) = &world.processors.states[&id] {
                    let root = state.display.root;
                    let rectangular = state.rectangular;
                    let LogicState::TileableDisplay(root) =
                        world.processors.states.get_mut(&root).unwrap()
                    else {
                        unreachable!("Tileable display root owns TileableLogicDisplayBuild");
                    };
                    let buffer = root.buffer;
                    let draw_full = draw_displays
                        && rectangular
                        && buffer.is_some()
                        && root.claim_frame(self.logic_gpu.frame_id);
                    (buffer, draw_full)
                } else {
                    (None, false)
                };
            let building = &world.buildings[&id];
            let block = world.resolve_block(&building.block);
            let config = world.processors.definitions[&building.block.object_id()].borrow();
            match (
                &*config,
                &world.processors.states[&id],
            ) {
                (LogicDefinition::Display(definition), LogicState::Display(_)) => {
                    if draw_displays {
                        let key = display_key(world, id).unwrap();
                        let buffer = self.logic_gpu.buffers[&key];
                        draw.z = Layer::BLOCK_OVER;
                        draw.blend = BlendMode::Disabled;
                        draw.sprite(
                            key.region_name(),
                            building.x,
                            building.y,
                            buffer.texture.width as f32 * definition.scale_factor * 0.25,
                            buffer.texture.height as f32 * definition.scale_factor * 0.25,
                            0.0,
                        );
                        draw.blend = BlendMode::Normal;
                    }
                }
                (LogicDefinition::Canvas(definition), LogicState::Canvas(state)) => {
                    state.draw(
                        definition,
                        building,
                        block,
                        draw_displays,
                        &format!("canvas-{}", building.object_id),
                        self,
                        draw,
                    );
                }
                (
                    LogicDefinition::TileableDisplay(definition),
                    LogicState::TileableDisplay(state),
                ) => {
                    state.draw(
                        definition,
                        building,
                        block,
                        root_buffer,
                        draw_full,
                        draw_displays,
                        self,
                        draw,
                    );
                }
                (LogicDefinition::Light(_), LogicState::Light(state)) => {
                    state.draw(building, block, self, draw);
                }
                _ => unreachable!("Logic draw requests contain concrete drawable states"),
            }
        }
        draw.reset();
    }

    /// Building light bounds are independent of the visible block sprite.
    pub fn draw_logic_lights(&self, world: &World, draw: &mut DrawList) {
        for (&id, state) in &world.processors.states {
            if let LogicState::Light(state) = state {
                let building = &world.buildings[&id];
                let config = world.processors.definitions[&building.block.object_id()].borrow();
                let LogicDefinition::Light(definition) = &*config else {
                    unreachable!("LightBlock owns LightBuild");
                };
                state.draw_light(definition, building, world.resolve_block(&building.block), draw);
            }
        }
    }

    fn collect_logic_resources(&mut self, world: &World) {
        let mut buffers = HashSet::new();
        let mut canvases = HashSet::new();
        for (&id, state) in &world.processors.states {
            match state {
                LogicState::Display(_) => {
                    buffers.insert(BufferKey::Display(world.buildings[&id].object_id));
                }
                LogicState::Canvas(_) => {
                    canvases.insert(world.buildings[&id].object_id);
                }
                LogicState::TileableDisplay(state) => {
                    if let Some(buffer) = state.buffer {
                        buffers.insert(BufferKey::Tileable(buffer.id));
                    }
                    buffers.extend(
                        state
                            .prev_buffers
                            .iter()
                            .map(|previous| BufferKey::Tileable(previous.buffer.id)),
                    );
                }
                _ => {}
            }
        }
        let removed: Vec<_> = self
            .logic_gpu
            .buffers
            .keys()
            .filter(|key| !buffers.contains(*key))
            .copied()
            .collect();
        for key in removed {
            let buffer = self.logic_gpu.buffers.remove(&key).unwrap();
            self.regions.remove(&key.region_name());
            self.textures.remove(&key.image_path());
            unsafe {
                self.gl.delete_framebuffer(buffer.framebuffer);
                self.gl.delete_texture(buffer.texture.id);
            }
        }
        let removed: Vec<_> = self
            .logic_gpu
            .canvases
            .difference(&canvases)
            .copied()
            .collect();
        for id in removed {
            self.remove_logic_pixels(&format!("canvas-{id}"));
            self.logic_gpu.canvases.remove(&id);
        }
    }
}

fn display_key(world: &World, id: EntityId) -> Option<BufferKey> {
    let root = world.processors.states[&id].display().unwrap().root;
    match &world.processors.states[&root] {
        LogicState::Display(_) => Some(BufferKey::Display(world.buildings[&root].object_id)),
        LogicState::TileableDisplay(state) => {
            state.buffer.map(|buffer| BufferKey::Tileable(buffer.id))
        }
        _ => unreachable!("Display root owns a display state"),
    }
}

fn apply_outer(list: &mut DrawList, outer: Option<&mindustry::arc::math::Mat>) {
    if let Some(outer) = outer {
        for command in &mut list.commands {
            command.transform.mul_left(outer);
        }
    }
}
