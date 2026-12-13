// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
use super::{BufferKey, Renderer};
use glow::HasContext;
use mindustry::{
    core::World,
    entities::UnitWorld,
    graphics::{BlockRenderer, DrawList, draw::{
        BlendMode, DisplayPass, PayloadDrawState, WorldDrawKind, WorldDrawRequest,
    }},
    world::{
        Building, BuildingRef, building_ref::{BuildingRefTarget, with_building_ref},
        blocks::logic::runtime::{LogicDefinition, LogicState},
    },
};
use std::{collections::{HashMap, HashSet}, error::Error};

pub(super) struct PayloadLogicDraw {
    building: BuildingRef,
    command_index: usize,
    state: PayloadDrawState,
    draw_displays: bool,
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
        self.process_display_now(world, units, &root)?;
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
        let rectangular = matches!(receiver, LogicState::TileableDisplay(state) if state.rectangular);
        let mut passes = Vec::new();
        if let Some(root) = root_ref.as_ref().filter(|_| draw_displays) {
            let ensure = match receiver {
                LogicState::TileableDisplay(state) => {
                    let member = world.resolve_building_ref(units, reference, None);
                    let config = world.processors.definitions[&member.block.object_id()].borrow();
                    let LogicDefinition::TileableDisplay(config) = &*config else { unreachable!() };
                    logic_state(world, units, root).display().unwrap().buffer.is_none()
                        && !state.display_too_large(config)
                }
                _ => true,
            };
            if ensure { passes.push(DisplayPass::Ensure(reference.clone())); }
            // Draw.draw(ensureBuffer) is still queued when processCommands
            // checks the root and its off-screen image dependencies.
            queue_display_commands(world, units, root, &mut HashSet::new(),
                &mut |source| passes.push(DisplayPass::Process(source)));
        }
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
                (LogicDefinition::Display(_), LogicState::Display(_)) => {
                    BlockRenderer::draw_building_default(building, block, self, draw);
                    if draw_displays {
                        for pass in passes { draw.defer_world(WorldDrawKind::LogicDisplay(pass)); }
                        draw.blend = BlendMode::Disabled;
                        draw.defer_world(WorldDrawKind::LogicDisplay(DisplayPass::Screen {
                            member: reference.clone(), full: true, scale: draw.scale,
                        }));
                        draw.blend = BlendMode::Normal;
                    }
                }
                (LogicDefinition::TileableDisplay(config), LogicState::TileableDisplay(state)) => {
                    for pass in passes { draw.defer_world(WorldDrawKind::LogicDisplay(pass)); }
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

    pub(in crate::renderer) fn run_display_pass(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        pass: &DisplayPass,
        request: &WorldDrawRequest,
        transform: mindustry::arc::math::Mat,
    ) -> Result<(), Box<dyn Error>> {
        match pass {
            DisplayPass::Screen { member, full, scale } => {
                let building = world.resolve_building_ref(units, member, None);
                let state = logic_state(world, units, member);
                let root = &state.display().unwrap().root;
                let buffer = logic_state(world, units, root).display().unwrap().buffer.as_ref();
                let definition = world.processors.definitions[&building.block.object_id()].borrow();
                let mut draw = DrawList::new();
                draw.blend = request.blend;
                draw.color = request.color;
                draw.mix = request.mix;
                match (&*definition, state) {
                    (LogicDefinition::Display(config), LogicState::Display(_)) => {
                        if let Some(buffer) = buffer {
                            draw.sprite(buffer.region_name(), building.x, building.y,
                                buffer.width as f32 * config.scale_factor * 0.25,
                                buffer.height as f32 * config.scale_factor * 0.25, 0.0);
                        }
                    }
                    (LogicDefinition::TileableDisplay(config), LogicState::TileableDisplay(state)) => {
                        if buffer.is_none() { draw.scale = *scale; }
                        state.draw_screen(config, building, world.resolve_block(&building.block),
                            buffer, *full, self, &mut draw);
                    }
                    _ => unreachable!(),
                }
                for command in &draw.commands {
                    self.command_with_transform(command, Some(&transform))?;
                }
                Ok(())
            }
            DisplayPass::Ensure(_) | DisplayPass::Process(_) => {
                // Restore the actual parent pass, including pixelation and clip state.
                let target = super::super::schematic_gpu::TargetState::capture(self);
                let result = match pass {
                    DisplayPass::Ensure(member) => self.ensure_world_display(world, units, member),
                    DisplayPass::Process(root) => self.consume_display_commands(world, units, root),
                    _ => unreachable!(),
                };
                target.restore(self);
                result
            }
        }
    }

    fn ensure_world_display(
        &mut self, world: &mut World, units: &mut UnitWorld, member: &BuildingRef,
    ) -> Result<(), Box<dyn Error>> {
        let LogicState::TileableDisplay(state) = logic_state(world, units, member) else {
            self.ensure_marker_display(world, units, member)?;
            return Ok(());
        };
        let root = state.display.root.clone();
        // Linked members share the root geometry. The member submitting draw()
        // supplies the frame size and background, even across subclasses.
        let block = world.resolve_building_ref(units, member, None).block.object_id();
        with_logic_building(world, units, &root, |_, state, world, _| {
            let LogicState::TileableDisplay(state) = state else { unreachable!() };
            let definition = world.processors.definitions[&block].borrow();
            let LogicDefinition::TileableDisplay(config) = &*definition else { unreachable!() };
            let previous = if let Some(initialized) = state.prepare_buffer(config) {
                let buffer = &initialized.buffer;
                let size = [buffer.width as u32, buffer.height as u32];
                self.create_logic_buffer(BufferKey(buffer.id), buffer.clone(), initialized.background_color)?;
                let mut draw = DrawList::new();
                initialized.draw_previous(&mut draw);
                self.begin_display_pass(size)?;
                self.draw_display_list(&draw, None)?;
                initialized.previous
            } else {
                std::mem::take(&mut state.prev_buffers)
            };
            for old in previous { old.buffer.dispose(); }
            Ok(())
        })
    }

    pub(super) fn prepare_original_logic_display(
        &mut self, world: &mut World, units: &mut UnitWorld, member: &BuildingRef,
    ) -> Result<(), Box<dyn Error>> {
        let receiver = logic_state(world, units, member);
        let Some(display) = receiver.display() else { return Ok(()) };
        let root = display.root.clone();
        if logic_state(world, units, &root).display().unwrap().buffer.is_none() {
            if let LogicState::TileableDisplay(state) = receiver {
                let building = world.resolve_building_ref(units, member, None);
                let config = world.processors.definitions[&building.block.object_id()].borrow();
                let LogicDefinition::TileableDisplay(config) = &*config else { unreachable!() };
                if state.display_too_large(config) { return Ok(()); }
            }
            self.ensure_world_display(world, units, member)
        } else {
            self.process_display_now(world, units, &root)
        }
    }

    fn process_display_now(
        &mut self, world: &mut World, units: &mut UnitWorld, root: &BuildingRef,
    ) -> Result<(), Box<dyn Error>> {
        let mut sources = Vec::new();
        queue_display_commands(world, units, root, &mut HashSet::new(),
            &mut |source| sources.push(source));
        for reference in sources {
            self.consume_display_commands(world, units, &reference)?;
        }
        Ok(())
    }

    fn consume_display_commands(
        &mut self, world: &mut World, units: &mut UnitWorld, root: &BuildingRef,
    ) -> Result<(), Box<dyn Error>> {
        let display = logic_state(world, units, root).display().unwrap();
        let Some(buffer) = &display.buffer else { return Ok(()) };
        if display.commands.is_empty() { return Ok(()) }
        let key = BufferKey(buffer.id);
        // A previous callback may have just created the source. Resolve the
        // packed ordinal again here, even if the prepass found no dependency.
        let mut images = HashMap::new();
        for index in display.image_dependencies() {
            let Some(&id) = world.processors.displays.get(index as usize) else { continue };
            let source = world.processors.states[&id].display().unwrap();
            if source.buffer.is_some() {
                let source = logic_state(world, units, &source.root).display().unwrap();
                images.insert(index, BufferKey(source.buffer.as_ref().unwrap().id));
            }
        }
        let operations = with_logic_building(world, units, root, |building, state, world, _| {
            let config = world.processors.definitions[&building.block.object_id()].borrow();
            let config = match &*config {
                LogicDefinition::Display(config) => config,
                LogicDefinition::TileableDisplay(config) => &config.display,
                _ => unreachable!(),
            };
            state.display_mut().unwrap().process_commands(config)
        });
        self.render_display_operations(world, units, key, operations, &images)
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
// SpriteBatch defers the actual drain. Walk only already allocated sources,
// leaving the queue intact until its first sorted Process callback runs.
fn queue_display_commands(
    world: &World, units: &UnitWorld, root: &BuildingRef,
    processing: &mut HashSet<BuildingRef>, submit: &mut impl FnMut(BuildingRef),
) {
    let display = logic_state(world, units, root).display().unwrap();
    if display.buffer.is_none() || display.commands.is_empty() || !processing.insert(root.clone()) {
        return;
    }
    for index in display.image_dependencies() {
        let Some(&id) = world.processors.displays.get(index as usize) else { continue };
        let source = world.processors.states[&id].display().unwrap();
        if source.buffer.is_some() && world.resolve_building_ref(units, &source.root, None).added {
            queue_display_commands(world, units, &source.root, processing, submit);
        }
    }
    submit(root.clone());
    processing.remove(root);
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
