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
        logic_display::{DisplayImage, DisplayRenderOp, LogicDisplayBuffer},
        runtime::{LogicDefinition, LogicState},
    },
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    path::PathBuf,
};
#[path = "logic_payload_gpu.rs"]
mod payload;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct BufferKey(u64);
impl BufferKey {
    fn region_name(self) -> String {
        format!("display-buffer-{}", self.0)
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
    buffer_owners: HashMap<BufferKey, LogicDisplayBuffer>,
    canvases: HashSet<EntityId>,
    frame_id: i64,
    payload_requests: Vec<payload::PayloadLogicDraw>,
    payload_buffers: HashSet<BufferKey>,
    payload_canvases: HashSet<EntityId>,
}
impl LogicGpu {
    pub(super) fn dispose(&self, gl: &glow::Context) {
        for owner in self.buffer_owners.values() {
            owner.dispose();
        }
        for buffer in self.buffers.values() {
            unsafe {
                gl.delete_framebuffer(buffer.framebuffer);
            }
        }
    }
}

impl Renderer {
    /// Resolve every live Canvas/LogicDisplay owner before marker and minimap
    /// submission.  Marker references are not part of BlockRenderer's visible
    /// request list, so using that list alone leaves an off-screen building's
    /// texture stale.  This prepass owns the same update/upload and display
    /// dependency code as the normal display path.
    pub fn prepare_marker_textures(
        &mut self,
        rules: &mindustry::game::Rules,
        markers: &mindustry::game::MapMarkers,
        world: &mut World,
        units: &mut mindustry::entities::UnitWorld,
    ) -> Result<(), Box<dyn Error>> {
        let mut marker_display_roots = HashSet::new();
        let mut add_marker_root = |marker: &mindustry::game::objective_markers::ObjectiveMarker| {
            let Some(mindustry::game::objective_markers::TextureReference::Building(position)) =
                marker.texture()
            else {
                return;
            };
            let Some(building) = world.build_at(*position) else {
                return;
            };
            if let Some(state) = world.processors.states.get(&building.id) {
                if let Some(display) = state.display() {
                    marker_display_roots.insert(display.root.id());
                }
            }
        };
        let objectives = rules.objectives.all();
        for objective in objectives.iter() {
            let objective = objective.borrow();
            if objective.is_completed()
                || !objective
                    .parents
                    .iter()
                    .all(|parent| parent.borrow().is_completed())
            {
                continue;
            }
            for marker in &objective.markers {
                if marker.common.world != -1
                    || marker.common.minimap != -1
                    || marker.common.light != -1
                {
                    add_marker_root(marker);
                }
            }
        }
        for marker_id in markers
            .world_markers
            .iter()
            .chain(&markers.map_markers)
            .chain(&markers.light_markers)
        {
            add_marker_root(markers.get(*marker_id).unwrap());
        }
        drop(add_marker_root);
        let ids: Vec<EntityId> = world.processors.states.keys().copied().collect();
        for id in ids {
            let Some(building) = world.buildings.get(&id) else {
                continue;
            };
            let reference = building.object_ref();
            match world.processors.states.get(&id) {
                Some(LogicState::Canvas(_)) => {
                    let config = world.processors.definitions[&building.block.object_id()].borrow();
                    let LogicDefinition::Canvas(definition) = &*config else {
                        continue;
                    };
                    let state = world.processors.states.get_mut(&id).unwrap();
                    let LogicState::Canvas(state) = state else {
                        continue;
                    };
                    let dirty = state.update_texture(definition, false);
                    if dirty || !self.logic_gpu.canvases.contains(&building.id) {
                        let image = state.texture.as_ref().unwrap();
                        self.upload_logic_rgba(
                            &format!("canvas-{}", building.id),
                            image.width as u32,
                            image.height as u32,
                            &image.rgba,
                        )?;
                        self.logic_gpu.canvases.insert(building.id);
                    }
                }
                Some(LogicState::Display(_)) | Some(LogicState::TileableDisplay(_)) => {
                    self.prepare_marker_logic_display(
                        world,
                        units,
                        &reference,
                        marker_display_roots.contains(&id),
                    )?;
                }
                _ => {}
            }
        }
        self.collect_logic_resources(world);
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        Ok(())
    }

    /// Requests are the buildings accepted by BlockRenderer's normal fog and
    /// viewport traversal. Off-screen display dependencies retain their FBOs.
    pub fn process_displays(
        &mut self,
        world: &mut World,
        units: &mut mindustry::entities::UnitWorld,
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
                if dirty || !self.logic_gpu.canvases.contains(&building.id) {
                    let image = state.texture.as_ref().unwrap();
                    self.upload_logic_rgba(
                        &format!("canvas-{}", building.id),
                        image.width as u32,
                        image.height as u32,
                        &image.rgba,
                    )?;
                    self.logic_gpu.canvases.insert(building.id);
                }
            }
        }
        for &id in requests {
            let reference = world.buildings[&id].object_ref();
            self.prepare_original_logic_display(world, units, &reference)?;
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

    fn create_logic_buffer(
        &mut self,
        key: BufferKey,
        owner: LogicDisplayBuffer,
        background: Color,
    ) -> Result<(), Box<dyn Error>> {
        let [width, height] = [owner.width as u32, owner.height as u32];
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
        self.logic_gpu.buffer_owners.insert(key, owner);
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

    fn render_display_operations(
        &mut self,
        world: &World,
        key: BufferKey,
        operations: Vec<DisplayRenderOp>,
        image_keys: &HashMap<i32, BufferKey>,
    ) -> Result<(), Box<dyn Error>> {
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
                        DisplayImage::Display(index) => {
                            let source = image_keys.get(&index).copied();
                            source
                                .filter(|source_key| {
                                    *source_key != key
                                        && self.logic_gpu.buffers.contains_key(source_key)
                                })
                                .map(BufferKey::region_name)
                        }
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
        Ok(())
    }

    pub fn draw_displays(
        &mut self,
        world: &mut World,
        units: &mut mindustry::entities::UnitWorld,
        requests: &[EntityId],
        draw: &mut DrawList,
        draw_displays: bool,
    ) {
        self.collect_logic_resources(world);
        for &id in requests {
            draw.z = Layer::BLOCK;
            draw.reset();
            let (root_buffer, draw_full) =
                if let LogicState::TileableDisplay(state) = &world.processors.states[&id] {
                    let root = state.display.root.clone();
                    let rectangular = state.rectangular;
                    payload::with_logic_building(world, units, &root, |_, state, _, _| {
                        let LogicState::TileableDisplay(root) = state else {
                            unreachable!("Tileable display root owns TileableLogicDisplayBuild");
                        };
                        let buffer = root.buffer.clone();
                        let draw_full = draw_displays
                            && rectangular
                            && buffer.is_some()
                            && root.claim_frame(self.logic_gpu.frame_id);
                        (buffer, draw_full)
                    })
                } else {
                    (None, false)
                };
            let building = &world.buildings[&id];
            let block = world.resolve_block(&building.block);
            let config = world.processors.definitions[&building.block.object_id()].borrow();
            match (&*config, &world.processors.states[&id]) {
                (LogicDefinition::Display(definition), LogicState::Display(state)) => {
                    if draw_displays {
                        let root = payload::logic_state(world, units, &state.root)
                            .display()
                            .unwrap();
                        let key = BufferKey(root.buffer.as_ref().unwrap().id);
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
                        &format!("canvas-{}", building.id),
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
                state.draw_light(
                    definition,
                    building,
                    world.resolve_block(&building.block),
                    draw,
                );
            }
        }
    }

    fn collect_logic_resources(&mut self, world: &World) {
        let mut buffers = self.logic_gpu.payload_buffers.clone();
        let mut canvases = self.logic_gpu.payload_canvases.clone();
        for (&id, state) in &world.processors.states {
            match state {
                LogicState::Display(state) => {
                    if let Some(buffer) = &state.buffer {
                        buffers.insert(BufferKey(buffer.id));
                    }
                }
                LogicState::Canvas(_) => {
                    canvases.insert(id);
                }
                LogicState::TileableDisplay(state) => {
                    if let Some(buffer) = &state.buffer {
                        buffers.insert(BufferKey(buffer.id));
                    }
                    buffers.extend(
                        state
                            .prev_buffers
                            .iter()
                            .map(|previous| BufferKey(previous.buffer.id)),
                    );
                }
                _ => {}
            }
        }
        let removed: Vec<_> = self
            .logic_gpu
            .buffers
            .keys()
            .filter(|key| {
                !buffers.contains(*key) || self.logic_gpu.buffer_owners[*key].is_disposed()
            })
            .copied()
            .collect();
        for key in removed {
            let buffer = self.logic_gpu.buffers.remove(&key).unwrap();
            self.logic_gpu.buffer_owners.remove(&key).unwrap().dispose();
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

fn apply_outer(list: &mut DrawList, outer: Option<&mindustry::arc::math::Mat>) {
    if let Some(outer) = outer {
        for command in &mut list.commands {
            command.transform.mul_left(outer);
        }
    }
}
