// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
use super::{BufferKey, Renderer};
use glow::HasContext;
use mindustry::{
    core::World,
    entities::{Unit, UnitWorld},
    graphics::{BlockRenderer, DrawList, draw::{BlendMode, PayloadDrawState}},
    world::{Building, BuildingRef, building_ref::{BuildingRefTarget, with_building_ref}, blocks::{
        logic::{
            runtime::{LogicDefinition, LogicState},
            tileable_logic_display::{TileableBuffer, TileableBufferInit},
        },
        payloads::BuildingOwnedState,
    }},
};
use std::{collections::HashMap, error::Error};

pub(super) struct PayloadLogicDraw {
    building: BuildingRef,
    command_index: usize,
    state: PayloadDrawState,
    draw_displays: bool,
}
struct TileableDrawGeometry {
    width: i32,
    height: i32,
    origin_x: i32,
    origin_y: i32,
    frame_size: i32,
    max_dimensions: i32,
    background: mindustry::arc::graphics::Color,
}

impl TileableDrawGeometry {
    // Adjacent TileableLogicDisplay subclasses share a root. The member
    // issuing draw() supplies the frame and the allocation limits.
    fn for_member(
        world: &World, units: &UnitWorld, reference: &BuildingRef,
        state: &mindustry::world::blocks::logic::TileableLogicDisplayBuild,
    ) -> Self {
        let building = world.resolve_building_ref(units, reference, None);
        let definition = world.processors.definitions[&building.block.object_id()].borrow();
        let LogicDefinition::TileableDisplay(member) = &*definition else { unreachable!() };
        Self {
            width: state.tiles_width, height: state.tiles_height,
            origin_x: state.origin_x, origin_y: state.origin_y,
            frame_size: member.frame_size,
            max_dimensions: member.max_display_dimensions,
            background: member.display.background_color,
        }
    }
}

impl Renderer {
    /// ObjectiveMarker.lookupRegion calls rootDisplay.ensureBuffer without
    /// processing its command queue. The later prepareTexture is a separate call.
    pub(in crate::renderer) fn ensure_marker_display(
        &mut self, world: &mut World, units: &mut UnitWorld, receiver: &BuildingRef,
    ) -> Result<String, Box<dyn Error>> {
        let root = logic_state(world, units, receiver).display().unwrap().root.clone();
        with_logic_building(world, units, &root, |building, state, world, _| {
            let definition = world.processors.definitions[&building.block.object_id()].borrow();
            let (buffer, background) = match (&*definition, state) {
                (LogicDefinition::Display(config), LogicState::Display(state)) => (state.ensure_buffer(config).clone(), config.background_color),
                (LogicDefinition::TileableDisplay(config), LogicState::TileableDisplay(state)) => {
                    state.ensure_buffer(config);
                    (state.buffer.as_ref().unwrap().clone(), config.display.background_color)
                }
                _ => unreachable!("A display root retains its original display state"),
            };
            let key = BufferKey(buffer.id);
            if !self.logic_gpu.buffers.contains_key(&key) { self.create_logic_buffer(key, buffer, background)?; }
            Ok(key.region_name())
        })
    }

    pub(in crate::renderer) fn prepare_marker_display(
        &mut self, world: &mut World, units: &mut UnitWorld, receiver: &BuildingRef,
    ) -> Result<bool, Box<dyn Error>> {
        let root = logic_state(world, units, receiver).display().unwrap().root.clone();
        if logic_state(world, units, &root).display().unwrap().buffer.as_ref().is_none_or(|buffer| buffer.is_disposed()) {
            return Ok(false);
        }
        self.process_original_display(world, units, &root, None, &mut HashMap::new())?;
        Ok(true)
    }

    pub(in crate::renderer) fn marker_canvas(
        &mut self, world: &mut World, units: &mut UnitWorld, reference: &BuildingRef, lookup: bool,
    ) -> Result<Option<String>, Box<dyn Error>> {
        with_logic_building(world, units, reference, |building, state, world, _| {
            let LogicState::Canvas(state) = state else { unreachable!("Canvas receiver owns Canvas state"); };
            let name = format!("canvas-{}", building.object_id);
            if !lookup && state.texture.as_ref().and_then(|texture| texture.allocation.as_ref())
                .is_none_or(|allocation| allocation.disposed()) {
                return Ok(None);
            }
            let definition = world.processors.definitions[&building.block.object_id()].borrow();
            let LogicDefinition::Canvas(config) = &*definition else { unreachable!("Canvas receiver keeps Canvas definition"); };
            if state.update_texture(config, false) || state.texture.as_ref().unwrap().allocation.is_none() {
                self.upload_canvas_texture(&name, state.texture.as_mut().unwrap())?;
                self.logic_gpu.canvases.insert(building.object_id);
            }
            Ok(Some(name))
        })
    }

    /// One actual world frame owns a single Tileable frame claim. GPU resources
    /// remain owned by the same carried/retired LogicState when it is off-screen.
    pub(crate) fn begin_logic_payload_frame(&mut self, world: &World, units: &UnitWorld) {
        self.logic_gpu.frame_id = self.logic_gpu.frame_id.wrapping_add(1);
        self.logic_gpu.payload_buffers.clear();
        self.logic_gpu.payload_canvases.clear();
        self.retain_payload_logic_resources(world, units);
        self.collect_logic_resources(world);
    }

    /// Source Draw.draw callbacks defer GPU mutation. Keep the original receiver,
    /// never a Building/LogicState copy, until its owning slot has been restored.
    pub(crate) fn draw_logic_payload_fields(
        &mut self,
        _world: &World,
        building: &mut Building,
        _state: &mut LogicState,
        draw: &mut DrawList,
        draw_displays: bool,
        _screen_size: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        self.queue_logic_building_draw(&building.object_ref(), draw, draw_displays);
        Ok(())
    }

    pub(crate) fn queue_logic_building_draw(
        &mut self, reference: &BuildingRef, draw: &DrawList, draw_displays: bool,
    ) {
        self.logic_gpu.payload_requests.push(PayloadLogicDraw {
            building: reference.clone(),
            command_index: draw.commands.len(),
            state: PayloadDrawState::capture(draw),
            draw_displays,
        });
    }

    /// Nested payload lists are merged only after their own queued GPU draws.
    /// Lists with no logic payload leave the current GPU target untouched.
    pub(crate) fn flush_nested_logic_payloads(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        draw: &mut DrawList,
        screen_size: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        if !self.logic_gpu.payload_requests.is_empty() {
            self.flush_logic_payloads(world, units, draw, screen_size)?;
        }
        Ok(())
    }

    /// Called immediately after the mutable payload draw restores its original
    /// fields, before the next world Building or Groups.draw entity is visited.
    pub(crate) fn flush_logic_payloads(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        draw: &mut DrawList,
        screen_size: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        let mut inserted = 0;
        for request in std::mem::take(&mut self.logic_gpu.payload_requests) {
            let mut submission = request.state.draw_list();
            self.draw_original_logic_payload(
                world, units, &request.building, request.draw_displays, &mut submission,
            )?;
            inserted += draw.insert_submission(request.command_index + inserted, submission);
        }
        self.retain_payload_logic_resources(world, units);
        self.collect_logic_resources(world);
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, self.screen_target);
            self.gl.viewport(0, 0, screen_size[0] as i32, screen_size[1] as i32);
        }
        self.render_commands_to_fbo(screen_size, &DrawList::new())?;
        self.set_transform(None);
        Ok(())
    }

    fn draw_original_logic_payload(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        reference: &BuildingRef,
        draw_displays: bool,
        draw: &mut DrawList,
    ) -> Result<(), Box<dyn Error>> {
        let receiver = logic_state(world, units, reference);
        let root_ref = receiver.display().map(|state| state.root.clone());
        let (geometry, rectangular) = match receiver {
            LogicState::TileableDisplay(state) => (
                Some(TileableDrawGeometry::for_member(world, units, reference, state)),
                state.rectangular,
            ),
            _ => (None, false),
        };
        let key = if draw_displays {
            match &root_ref {
                Some(root) => self.process_original_display(world, units, root, geometry.as_ref(), &mut HashMap::new())?,
                None => None,
            }
        } else {
            None
        };
        let (root_buffer, draw_full) = if draw_displays {
            match &root_ref {
                Some(root) => with_logic_building(world, units, root, |_, state, _, _| {
                    match state {
                        LogicState::TileableDisplay(state) => {
                            let buffer = state.buffer.clone();
                            let draw_full = rectangular && buffer.is_some()
                                && state.claim_frame(self.logic_gpu.frame_id);
                            (buffer, draw_full)
                        }
                        _ => (None, false),
                    }
                }),
                None => (None, false),
            }
        } else {
            (None, false)
        };
        with_logic_building(world, units, reference, |building, state, world, _| {
            let definition = world.processors.definitions[&building.block.object_id()].borrow();
            let block = world.resolve_block(&building.block);
            match (&*definition, state) {
                (LogicDefinition::Canvas(config), LogicState::Canvas(state)) => {
                    if draw_displays {
                        let dirty = state.update_texture(config, false);
                        if dirty || state.texture.as_ref().unwrap().allocation.is_none() {
                            self.upload_canvas_texture(&format!("canvas-{}", building.object_id),
                                state.texture.as_mut().unwrap())?;
                            self.logic_gpu.canvases.insert(building.object_id);
                        }
                        self.logic_gpu.payload_canvases.insert(building.object_id);
                    }
                    state.draw(config, building, block, draw_displays,
                        &format!("canvas-{}", building.object_id), self, draw);
                }
                (LogicDefinition::Display(config), LogicState::Display(_)) => {
                    BlockRenderer::draw_building_default(building, block, self, draw);
                    if draw_displays {
                        let key = key.unwrap();
                        let buffer = self.logic_gpu.buffers[&key].clone();
                        draw.blend = BlendMode::Disabled;
                        draw.sprite(key.region_name(), building.x, building.y,
                            buffer.texture.width as f32 * config.scale_factor * 0.25,
                            buffer.texture.height as f32 * config.scale_factor * 0.25, 0.0);
                        draw.blend = BlendMode::Normal;
                    }
                }
                (LogicDefinition::TileableDisplay(config), LogicState::TileableDisplay(state)) => {
                    state.draw(config, building, block, root_buffer, draw_full, draw_displays, self, draw);
                }
                (LogicDefinition::Light(_), LogicState::Light(state)) => state.draw(building, block, self, draw),
                (LogicDefinition::Processor(_), LogicState::Processor(_))
                | (LogicDefinition::Memory(_), LogicState::Memory(_))
                | (LogicDefinition::Message(_), LogicState::Message(_)) => {
                    BlockRenderer::draw_building_default(building, block, self, draw);
                }
                _ => unreachable!("Logic payload preserves its original definition and state"),
            }
            Ok(())
        })
    }

    pub(super) fn prepare_original_logic_display(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        reference: &BuildingRef,
    ) -> Result<Option<BufferKey>, Box<dyn Error>> {
        let receiver = logic_state(world, units, reference);
        let Some(root) = receiver.display().map(|state| state.root.clone()) else { return Ok(None); };
        let geometry = match receiver {
            LogicState::TileableDisplay(state) => {
                Some(TileableDrawGeometry::for_member(world, units, reference, state))
            }
            _ => None,
        };
        self.process_original_display(world, units, &root, geometry.as_ref(), &mut HashMap::new())
    }

    fn process_original_display(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        reference: &BuildingRef,
        geometry: Option<&TileableDrawGeometry>,
        processing: &mut HashMap<BuildingRef, Option<BufferKey>>,
    ) -> Result<Option<BufferKey>, Box<dyn Error>> {
        if let Some(key) = processing.get(reference) { return Ok(*key); }
        with_logic_building(world, units, reference, |building, state, world, units| {
            let definition = world.processors.definitions[&building.block.object_id()].clone();
            let definition = definition.borrow();
            let (key, config) = match (&*definition, &mut *state) {
                (LogicDefinition::Display(config), LogicState::Display(state)) => {
                    let owner = state.ensure_buffer(config).clone();
                    let key = BufferKey(owner.id);
                    if !self.logic_gpu.buffers.contains_key(&key) {
                        self.create_logic_buffer(key, owner, config.background_color)?;
                    }
                    (Some(key), config)
                }
                (LogicDefinition::TileableDisplay(config), LogicState::TileableDisplay(state)) => {
                    let initialized = geometry.filter(|geometry| state.buffer.is_none()
                        && geometry.width <= geometry.max_dimensions
                        && geometry.height <= geometry.max_dimensions).map(|geometry| {
                        let buffer = TileableBuffer::new(geometry.width * 32 - geometry.frame_size * 2,
                            geometry.height * 32 - geometry.frame_size * 2);
                        state.buffer = Some(buffer.clone());
                        TileableBufferInit {
                            buffer, background_color: geometry.background,
                            origin_x: geometry.origin_x, origin_y: geometry.origin_y,
                            previous: std::mem::take(&mut state.prev_buffers),
                        }
                    });
                    if let Some(initialized) = initialized {
                        let key = BufferKey(initialized.buffer.id);
                        let size = [initialized.buffer.width as u32, initialized.buffer.height as u32];
                        self.create_logic_buffer(key, initialized.buffer.clone(), initialized.background_color)?;
                        let mut previous = DrawList::new();
                        initialized.draw_previous(&mut previous);
                        self.begin_display_pass(size)?;
                        self.draw_display_list(&previous, None)?;
                        for previous in &initialized.previous { previous.buffer.dispose(); }
                    } else if let Some(buffer) = state.buffer.as_ref() {
                        let key = BufferKey(buffer.id);
                        if !self.logic_gpu.buffers.contains_key(&key) {
                            self.create_logic_buffer(key, buffer.clone(),
                                config.display.background_color)?;
                        }
                    }
                    (state.buffer.as_ref().map(|buffer| BufferKey(buffer.id)), &config.display)
                }
                _ => unreachable!("Display root retains the original display subtype"),
            };
            let Some(key) = key else { return Ok(None); };
            self.logic_gpu.payload_buffers.insert(key);
            processing.insert(reference.clone(), Some(key));
            let mut images = HashMap::new();
            for index in state.display().unwrap().image_dependencies() {
                let Some(&target) = world.processors.displays.get(index as usize) else { continue };
                if target == building.id { continue; }
                // DisplayCmd.image stores an ordinal into the current live
                // display registry. Active recursion retains its exact object.
                if let Some(key) = processing.iter().find(|(reference, _)| reference.current_id() == target)
                    .and_then(|(_, key)| *key) {
                    images.insert(index, key);
                    continue;
                }
                let target_state = world.processors.states[&target].display().unwrap();
                if target_state.buffer.is_none() { continue; }
                let target_ref = target_state.root.clone();
                if let Some(key) = processing.get(&target_ref).copied().flatten() {
                    images.insert(index, key);
                    continue;
                }
                let target_building = world.resolve_building_ref(units, &target_ref, None);
                let target_key = owned_display_key(logic_state(world, units, &target_ref));
                if let Some(target_key) = target_key.filter(|key| self.logic_gpu.buffers.contains_key(key)) {
                    if target_building.added {
                        self.process_original_display(world, units, &target_ref, None, processing)?;
                    }
                    images.insert(index, target_key);
                }
            }
            let operations = state.display_mut().unwrap().process_commands(config);
            self.render_display_operations(world, units, key, operations, &images)?;
            processing.remove(reference);
            Ok(Some(key))
        })
    }

    fn retain_payload_logic_resources(&mut self, world: &World, units: &UnitWorld) {
        visit_payload_logic(world, units, &mut |building, state| {
            match state {
                LogicState::Display(state) => { if let Some(buffer) = &state.buffer { self.logic_gpu.payload_buffers.insert(BufferKey(buffer.id)); } }
                LogicState::Canvas(state) if state.texture.is_some() => { self.logic_gpu.payload_canvases.insert(building.object_id); }
                LogicState::TileableDisplay(state) => {
                    if let Some(buffer) = &state.buffer { self.logic_gpu.payload_buffers.insert(BufferKey(buffer.id)); }
                    self.logic_gpu.payload_buffers.extend(state.prev_buffers.iter().map(|previous| BufferKey(previous.buffer.id)));
                }
                _ => {}
            }
        });
    }
}

pub(in crate::renderer) fn logic_state<'a>(world: &'a World, units: &'a UnitWorld, reference: &BuildingRef) -> &'a LogicState {
    if let Some(building) = world.buildings.values().find(|building| building.reference == *reference) {
        &world.processors.states[&building.id]
    } else {
        world.building_owned_state(reference).unwrap().logic.as_deref().unwrap()
    }
}
pub(in crate::renderer) fn with_logic_building<R>(world: &mut World, units: &mut UnitWorld, reference: &BuildingRef,
    action: impl FnOnce(&Building, &mut LogicState, &mut World, &mut UnitWorld) -> R) -> R
{
    with_building_ref(world, units, reference, |target, world, units| match target {
        BuildingRefTarget::Live(id) => {
            let building = world.buildings.remove(&id).unwrap();
            let mut state = world.processors.states.remove(&id).unwrap();
            let result = action(&building, &mut state, world, units);
            world.processors.states.insert(id, state);
            world.buildings.insert(id, building);
            result
        }
        BuildingRefTarget::Payload(payload) => action(&payload.build, payload.logic.as_deref_mut().unwrap(), world, units),
    })
}
fn owned_display_key(state: &LogicState) -> Option<BufferKey> {
    match state {
        LogicState::Display(state) => state.buffer.as_ref().map(|buffer| BufferKey(buffer.id)),
        LogicState::TileableDisplay(state) => state.buffer.as_ref().map(|buffer| BufferKey(buffer.id)),
        _ => unreachable!("Display root owns a display state"),
    }
}
fn visit_payload_logic(world: &World, _units: &UnitWorld, visit: &mut impl FnMut(&Building, &LogicState)) {
    // Wrapper references no longer own nested bodies. Every removed building's
    // actual GPU state is rooted once by the sole canonical allocation owner.
    for owned in world.retired_buildings.values() {
        if let Some(state) = owned.logic.as_deref() {
            visit(&owned.build, state);
        }
    }
}
