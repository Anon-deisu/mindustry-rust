// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
use super::{BufferKey, Renderer};
use crate::gl_profiler as glow;
use mindustry::{
    content::ContentRegistry,
    core::{Logic, World},
    ctype::{ContentType, UnlockableContent},
    entities::{Unit, UnitWorld},
    graphics::{
        BlockRenderer, DrawList,
        draw::{BlendMode, PayloadDrawState},
    },
    type_::{Planet, SectorPreset},
    world::{
        Building, BuildingRef,
        blocks::{
            logic::{
                LogicDisplay,
                runtime::{LogicDefinition, LogicState},
                tileable_logic_display::{TileableBuffer, TileableBufferInit, TileableDraw},
            },
            payloads::{BuildPayload, Payload, PayloadSlot, PayloadState},
        },
        building_ref::{BuildingRefTarget, with_building_ref},
    },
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
}

impl Renderer {
    /// One actual world frame owns a single Tileable frame claim. GPU resources
    /// remain owned by the same carried/retired LogicState when it is off-screen.
    pub(crate) fn begin_logic_payload_frame(
        &mut self,
        logic: &Logic,
        planets: &[Planet],
        presets: &[SectorPreset],
        content: &ContentRegistry,
    ) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.logic_gpu.paused_buffers.clear();
        self.logic_gpu.frame_id = self.logic_gpu.frame_id.wrapping_add(1);
        self.logic_gpu.payload_buffers.clear();
        self.logic_gpu.payload_canvases.clear();
        self.retain_payload_logic_resources(&logic.world, &logic.units);
        // These four content kinds are owned outside World and UnitWorld.
        // Keep their current fullIcon regions, including overrides and patches.
        self.logic_gpu.external_icons.clear();
        let mut add = |value: &UnlockableContent| {
            if let Some(icon) = &value.full_icon {
                self.logic_gpu
                    .external_icons
                    .insert(value.key(), icon.clone());
            }
        };
        for weather in &logic.weather.definitions {
            add(&weather.unlockable);
        }
        for planet in planets {
            add(&planet.unlockable);
        }
        for preset in presets {
            add(&preset.unlockable);
        }
        for index in 0..content.count(ContentType::Team) {
            add(&content.team_entry_ref(index as i16).unlockable);
        }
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
        self.logic_gpu.payload_requests.push(PayloadLogicDraw {
            building: building.object_ref(),
            command_index: draw.commands.len(),
            state: PayloadDrawState::capture(draw),
            draw_displays,
        });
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
                world,
                units,
                &request.building,
                request.draw_displays,
                &mut submission,
            )?;
            inserted += draw.insert_submission(request.command_index + inserted, submission);
        }
        self.retain_payload_logic_resources(world, units);
        self.collect_logic_resources(world);
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl
                .viewport(0, 0, screen_size[0] as i32, screen_size[1] as i32);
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
                Some(TileableDrawGeometry {
                    width: state.tiles_width,
                    height: state.tiles_height,
                    origin_x: state.origin_x,
                    origin_y: state.origin_y,
                }),
                state.rectangular,
            ),
            _ => (None, false),
        };
        let key = if draw_displays {
            match &root_ref {
                Some(root) => self.process_original_display(
                    world,
                    units,
                    root,
                    geometry.as_ref(),
                    &mut HashMap::new(),
                )?,
                None => None,
            }
        } else {
            None
        };
        let (root_buffer, display_draw) = if draw_displays {
            match &root_ref {
                Some(root) => {
                    with_logic_building(world, units, root, |_, state, _, _| match state {
                        LogicState::TileableDisplay(state) => {
                            self.logic_gpu
                                .tileable_draw(state, draw_displays, rectangular)
                        }
                        _ => (None, TileableDraw::Tile),
                    })
                }
                None => (None, TileableDraw::Tile),
            }
        } else {
            (None, TileableDraw::Tile)
        };
        with_logic_building(world, units, reference, |building, state, world, _| {
            let definition = world.processors.definitions[&building.block.object_id()].borrow();
            let block = world.resolve_block(&building.block);
            match (&*definition, state) {
                (LogicDefinition::Canvas(config), LogicState::Canvas(state)) => {
                    if draw_displays {
                        let dirty = state.update_texture(config, false);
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
                        self.logic_gpu.payload_canvases.insert(building.id);
                    }
                    state.draw(
                        config,
                        building,
                        block,
                        draw_displays,
                        &format!("canvas-{}", building.id),
                        self,
                        draw,
                    );
                }
                (LogicDefinition::Display(config), LogicState::Display(_)) => {
                    BlockRenderer::draw_building_default(building, block, self, draw);
                    if draw_displays {
                        let key = key.unwrap();
                        let buffer = self.logic_gpu.buffers[&key];
                        draw.blend = BlendMode::Disabled;
                        draw.sprite(
                            key.region_name(),
                            building.x,
                            building.y,
                            buffer.texture.width as f32 * config.scale_factor * 0.25,
                            buffer.texture.height as f32 * config.scale_factor * 0.25,
                            0.0,
                        );
                        draw.blend = BlendMode::Normal;
                    }
                }
                (LogicDefinition::TileableDisplay(config), LogicState::TileableDisplay(state)) => {
                    state.draw(
                        config,
                        building,
                        block,
                        root_buffer,
                        display_draw,
                        draw_displays,
                        self,
                        draw,
                    );
                }
                (LogicDefinition::Light(_), LogicState::Light(state)) => {
                    state.draw(building, block, self, draw)
                }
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
        let Some(root) = receiver.display().map(|state| state.root.clone()) else {
            return Ok(None);
        };
        let geometry = match receiver {
            LogicState::TileableDisplay(state) => Some(TileableDrawGeometry {
                width: state.tiles_width,
                height: state.tiles_height,
                origin_x: state.origin_x,
                origin_y: state.origin_y,
            }),
            _ => None,
        };
        self.process_original_display(world, units, &root, geometry.as_ref(), &mut HashMap::new())
    }

    /// MapObjectives.lookupRegion calls ensureBuffer synchronously, bypassing
    /// both the ordinary draw-size limit and the queued merge of old buffers.
    pub(super) fn prepare_marker_logic_display(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        reference: &BuildingRef,
    ) -> Result<Option<BufferKey>, Box<dyn Error>> {
        let receiver = logic_state(world, units, reference);
        let Some(root) = receiver.display().map(|state| state.root.clone()) else {
            return Ok(None);
        };
        with_logic_building(world, units, &root, |building, state, world, _| {
            let definition = world.processors.definitions[&building.block.object_id()].borrow();
            match (&*definition, state) {
                (LogicDefinition::Display(config), LogicState::Display(state)) => {
                    state.ensure_buffer(config);
                }
                (LogicDefinition::TileableDisplay(config), LogicState::TileableDisplay(state)) => {
                    state.ensure_buffer(config);
                }
                _ => unreachable!("Display root retains the original display subtype"),
            }
        });
        self.process_original_display(world, units, &root, None, &mut HashMap::new())
    }

    fn process_original_display(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        reference: &BuildingRef,
        geometry: Option<&TileableDrawGeometry>,
        processing: &mut HashMap<BuildingRef, BufferKey>,
    ) -> Result<Option<BufferKey>, Box<dyn Error>> {
        if let Some(key) = processing.get(reference) {
            return Ok(Some(*key));
        }
        with_logic_building(world, units, reference, |building, state, world, units| {
            let definition = world.processors.definitions[&building.block.object_id()].clone();
            let definition = definition.borrow();
            let queued_allocation = state.display().unwrap().buffer.is_none();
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
                    let initialized = geometry
                        .filter(|geometry| {
                            state.buffer.is_none()
                                && geometry.width <= config.max_display_dimensions
                                && geometry.height <= config.max_display_dimensions
                        })
                        .map(|geometry| {
                            let buffer = TileableBuffer::new(
                                geometry.width * 32 - config.frame_size * 2,
                                geometry.height * 32 - config.frame_size * 2,
                            );
                            state.buffer = Some(buffer.clone());
                            TileableBufferInit {
                                buffer,
                                background_color: config.display.background_color,
                                origin_x: geometry.origin_x,
                                origin_y: geometry.origin_y,
                                previous: std::mem::take(&mut state.prev_buffers),
                            }
                        });
                    if let Some(initialized) = initialized {
                        let key = BufferKey(initialized.buffer.id);
                        let size = [
                            initialized.buffer.width as u32,
                            initialized.buffer.height as u32,
                        ];
                        self.create_logic_buffer(
                            key,
                            initialized.buffer.clone(),
                            initialized.background_color,
                        )?;
                        let mut previous = DrawList::new();
                        initialized.draw_previous(&mut previous);
                        self.render_commands_to_fbo(size, &previous)?;
                        for previous in &initialized.previous {
                            previous.buffer.dispose();
                        }
                    } else if let Some(buffer) = state.buffer.as_ref() {
                        let key = BufferKey(buffer.id);
                        if !self.logic_gpu.buffers.contains_key(&key) {
                            self.create_logic_buffer(
                                key,
                                buffer.clone(),
                                config.display.background_color,
                            )?;
                        }
                    }
                    (
                        state.buffer.as_ref().map(|buffer| BufferKey(buffer.id)),
                        &config.display,
                    )
                }
                _ => unreachable!("Display root retains the original display subtype"),
            };
            let Some(key) = key else {
                return Ok(None);
            };
            self.logic_gpu.payload_buffers.insert(key);
            // Draw.sort(true) queues ordinary ensureBuffer calls. Until the
            // sorted draw runs the root (and any recursively visited source)
            // still has no buffer for processCommands to enqueue.
            if queued_allocation {
                self.logic_gpu.deferred_buffers.insert(key);
            }
            if self.logic_gpu.deferred_buffers.contains(&key) {
                return Ok(Some(key));
            }
            if !state
                .display_mut()
                .unwrap()
                .claim_commands(self.logic_gpu.frame_id)
            {
                return Ok(Some(key));
            }
            let source_depth = processing.len();
            processing.insert(reference.clone(), key);
            let mut images = HashMap::new();
            for index in state.display().unwrap().image_dependencies() {
                let Some(&target) = world.processors.displays.get(index as usize) else {
                    continue;
                };
                if target == building.id {
                    continue;
                }
                // DisplayCmd.image stores an ordinal into the current live
                // display registry. Active recursion retains its exact object.
                if let Some(key) = processing
                    .iter()
                    .find(|(reference, _)| reference.current_id() == target)
                    .map(|(_, key)| *key)
                {
                    images.insert(index, key);
                    continue;
                }
                let target_state = world.processors.states[&target].display().unwrap();
                if target_state.buffer.is_none() {
                    continue;
                }
                let target_ref = target_state.root.clone();
                if let Some(&key) = processing.get(&target_ref) {
                    images.insert(index, key);
                    continue;
                }
                let target_building = world.resolve_building_ref(units, &target_ref, None);
                let target_key = owned_display_key(logic_state(world, units, &target_ref));
                if let Some(target_key) =
                    target_key.filter(|key| self.logic_gpu.buffers.contains_key(key))
                {
                    if target_building.added
                        && source_depth < LogicDisplay::MAX_SOURCE_DEPTH
                        && !self.logic_gpu.deferred_buffers.contains(&target_key)
                    {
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
        visit_payload_logic(world, units, &mut |building, state| match state {
            LogicState::Display(state) => {
                if let Some(buffer) = &state.buffer {
                    self.logic_gpu.payload_buffers.insert(BufferKey(buffer.id));
                }
            }
            LogicState::Canvas(state) if state.texture.is_some() => {
                self.logic_gpu.payload_canvases.insert(building.id);
            }
            LogicState::TileableDisplay(state) => {
                if let Some(buffer) = &state.buffer {
                    self.logic_gpu.payload_buffers.insert(BufferKey(buffer.id));
                }
                self.logic_gpu.payload_buffers.extend(
                    state
                        .prev_buffers
                        .iter()
                        .map(|previous| BufferKey(previous.buffer.id)),
                );
            }
            _ => {}
        });
    }
}

pub(super) fn logic_state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> &'a LogicState {
    if let Some(building) = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
    {
        &world.processors.states[&building.id]
    } else {
        world
            .building_ref_parts(units)
            .find_payload(reference)
            .unwrap()
            .logic
            .as_deref()
            .unwrap()
    }
}
pub(super) fn with_logic_building<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    action: impl FnOnce(&Building, &mut LogicState, &mut World, &mut UnitWorld) -> R,
) -> R {
    with_building_ref(
        world,
        units,
        reference,
        |target, world, units| match target {
            BuildingRefTarget::Live(id) => {
                let building = world.buildings.remove(&id).unwrap();
                let mut state = world.processors.states.remove(&id).unwrap();
                let result = action(&building, &mut state, world, units);
                world.processors.states.insert(id, state);
                world.buildings.insert(id, building);
                result
            }
            BuildingRefTarget::Payload(payload) => action(
                &payload.build,
                payload.logic.as_deref_mut().unwrap(),
                world,
                units,
            ),
        },
    )
}
fn owned_display_key(state: &LogicState) -> Option<BufferKey> {
    match state {
        LogicState::Display(state) => state.buffer.as_ref().map(|buffer| BufferKey(buffer.id)),
        LogicState::TileableDisplay(state) => {
            state.buffer.as_ref().map(|buffer| BufferKey(buffer.id))
        }
        _ => unreachable!("Display root owns a display state"),
    }
}
fn visit_payload_logic(
    world: &World,
    units: &UnitWorld,
    visit: &mut impl FnMut(&Building, &LogicState),
) {
    for unit in units
        .units
        .values()
        .chain(units.block_units.values().map(|unit| &unit.unit))
        .chain(units.retired_units.values())
    {
        visit_unit(unit, visit);
    }
    for state in world.payloads.states.values() {
        visit_state(state, visit);
    }
    for payload in world.retired_buildings.values() {
        visit_build(payload, visit);
    }
}
fn visit_unit(unit: &Unit, visit: &mut impl FnMut(&Building, &LogicState)) {
    for payload in &unit.payloads {
        visit_payload(payload, visit);
    }
}
fn visit_state(state: &PayloadState, visit: &mut impl FnMut(&Building, &LogicState)) {
    for slot in PayloadSlot::ALL {
        if let Some(payload) = state.payload_in_slot(slot) {
            visit_payload(payload, visit);
        }
    }
}
fn visit_payload(payload: &Payload, visit: &mut impl FnMut(&Building, &LogicState)) {
    match payload {
        Payload::Build(payload) => visit_build(payload, visit),
        Payload::Unit(payload) => visit_unit(&payload.unit, visit),
    }
}
fn visit_build(payload: &BuildPayload, visit: &mut impl FnMut(&Building, &LogicState)) {
    if let Some(state) = payload.logic.as_deref() {
        visit(&payload.build, state);
    }
    if let Some(state) = payload.payloads.as_deref() {
        visit_state(state, visit);
    }
}
