// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
use super::{
    CanvasBlock, CanvasBuild, LogicBlock, LogicBuild, LogicDisplay, LogicDisplayBuild, LogicLink,
    MemoryBlock, MemoryBuild, MessageBlock, MessageBuild, TileableLogicDisplay,
    TileableLogicDisplayBuild, logic_block::LogicLinkMap,
};
use crate::{
    ContentId, EntityId,
    content::ContentRegistry,
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, ContentType},
    entities::unit_world::UnitWorld,
    game::{GameState, Rules, RulesRef, Team},
    logic::{
        AssembleError, GlobalVars, LAccess, LVar, LogicAccess, LogicExecutionError, LogicHost,
        LogicObject, Senseable, VarRef,
    },
    world::{Block, BlockStore, BuildingRef, Definition},
};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug)]
pub enum LogicDefinition {
    Canvas(CanvasBlock),
    TileableDisplay(TileableLogicDisplay),
    Light(crate::world::blocks::power::light_block::LightBlock),
    Processor(LogicBlock),
    Memory(MemoryBlock),
    Message(MessageBlock),
    Display(LogicDisplay),
}
impl LogicDefinition {
    pub fn visit_block_refs(&self, _visit: &mut dyn FnMut(&ContentRef)) {}
}
pub enum LogicState {
    Canvas(CanvasBuild),
    TileableDisplay(TileableLogicDisplayBuild),
    Light(crate::world::blocks::power::light_block::LightBuild),
    Processor(LogicBuild),
    Memory(MemoryBuild),
    Message(MessageBuild),
    Display(LogicDisplayBuild),
}
pub enum LogicRendering {
    Headless,
    Client {
        advance: i32,
        line_height: i32,
        glyphs: HashSet<u16>,
    },
}

pub struct LogicRuntime {
    pub definitions: BTreeMap<u64, Definition<LogicDefinition>>,
    pub states: BTreeMap<EntityId, LogicState>,
    pub globals: GlobalVars,
    pub registry: ContentRegistry,
    pub rendering: LogicRendering,
    pub net_client: bool,
    pub rules: RulesRef,
    pub delta: f32,
    pub unit_timeouts: HashMap<EntityId, f32>,
    pub emoji_codes: HashMap<(u8, ContentId), u16>,
    pub displays: Vec<EntityId>,
}
impl Default for LogicRuntime {
    fn default() -> Self {
        Self {
            definitions: BTreeMap::new(),
            states: BTreeMap::new(),
            globals: GlobalVars::new(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos() as i64,
            ),
            registry: ContentRegistry::new(),
            rendering: LogicRendering::Headless,
            net_client: false,
            rules: RulesRef::new(Rules::default()),
            delta: 1.0,
            unit_timeouts: HashMap::new(),
            emoji_codes: HashMap::new(),
            displays: Vec::new(),
        }
    }
}
impl LogicRuntime {
    /// LogicFilter's source-phase execution, borrowing the same application
    /// services as the enclosing save/map load. Restore the runtime on errors.
    pub fn run_map_filter(
        filter: &crate::maps::filters::logic_filter::LogicFilter,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> Result<Option<crate::logic::LExecutor>, crate::logic::LogicError> {
        let mut runtime = std::mem::take(&mut world.processors);
        runtime.globals.register_sound_constants(&world.declared_sounds);
        runtime.globals.update(frame.state, world, frame.players, frame.services);
        // This facade keeps the original VarRef and Rand handles; it does not
        // snapshot their values while a world instruction changes state.
        let globals = runtime.globals.clone();
        let result = {
            let mut host = WorldLogicHost {
                world,
                units,
                combat,
                frame,
                runtime: &mut runtime,
                globals: &globals,
                current: None,
            };
            filter.apply(&globals, &mut host, delta)
        };
        world.processors = runtime;
        result
    }
    pub fn handles_building_draw(&self, block: &ContentRef) -> bool {
        matches!(
            self.definitions.get(&block.object_id()).map(|definition| definition.borrow()).as_deref(),
            Some(
                LogicDefinition::Canvas(_)
                    | LogicDefinition::TileableDisplay(_)
                    | LogicDefinition::Light(_)
            )
        )
    }
    pub fn object_name(&self, object: &LogicObject, world: &World, units: &UnitWorld) -> Vec<u16> {
        let name = match object {
            LogicObject::String(text) => return text.to_vec(),
            LogicObject::Block(reference) => world.resolve_block(reference).name.as_str(),
            LogicObject::Item(reference) => &world.items.resolve(reference).name,
            LogicObject::Liquid(reference) => &world.liquids.resolve(reference).name,
            LogicObject::Status(reference) => &units.status_effects.resolve(reference).name,
            LogicObject::Weather(reference) => reference.declared_name(),
            LogicObject::TeamEntry(reference) => &world.team_entries.resolve(reference).name,
            LogicObject::Access(access) => access.name(),
            LogicObject::Team(id) => &Team::all()[*id as usize].name,
            LogicObject::Building(reference) => {
                let base = world.resolve_building_ref(units, reference, None);
                world.resolve_block(&base.block).name.as_str()
            },
            LogicObject::Unit(reference) => units
                .resolve_unit_type(units.resolve_ref(world, reference, None).type_ref())
                .name.as_str(),
            LogicObject::UnitType(reference) => units.resolve_unit_type(reference).name.as_str(),
            LogicObject::Content {
                kind: 2 | 3 | 8 | 10 | 11 | 12 | 14,
                ..
            } => "[content]",
            LogicObject::Content { kind, id } => self
                .registry
                .name(ContentType::ALL[*kind as usize], *id)
                .unwrap(),
            _ => "[object]",
        };
        name.encode_utf16().collect()
    }
    /// Concrete LogicBlock-family Bullet collision overrides. A missing return
    /// value means this family does not override Building.collide.
    pub fn building_collides(&self, block: &Block) -> Option<bool> {
        match self.definitions.get(&block.reference().object_id()).map(|definition| definition.borrow()).as_deref() {
            Some(LogicDefinition::Processor(_)) => Some(!block.privileged || block.destructible),
            Some(LogicDefinition::Memory(_) | LogicDefinition::Message(_)) => {
                Some(!block.privileged)
            }
            _ if block.subclass.as_deref() == Some("SwitchBlock") => Some(!block.privileged),
            _ => None,
        }
    }
    /// Moves the exact subclass state with the building payload. Display
    /// membership is detached just as LogicDisplayBuild.remove(), not serialized.
    pub fn take_payload_state(&mut self, id: EntityId) -> Option<LogicState> {
        let mut state = self.states.remove(&id)?;
        self.remove_entity_state(&mut state);
        Some(state)
    }
    /// Generated entity removal leaves the original subtype state on its owner.
    /// LogicDisplay/Canvas overrides still run when Building.added is false.
    pub fn remove_entity(&mut self, id: EntityId) {
        if let Some(mut state) = self.states.remove(&id) {
            self.remove_entity_state(&mut state);
            self.states.insert(id, state);
        }
    }
    /// The caller supplies the actual state, including a carried BuildPayload's
    /// state. Dispose its current allocation and remove its display-list slot.
    pub fn remove_entity_state(&mut self, state: &mut LogicState) {
        if let Some(display) = state.display_mut().filter(|display| display.index != -1) {
            let last = self.displays.pop().unwrap();
            if (display.index as usize) < self.displays.len() {
                self.displays[display.index as usize] = last;
                self.states
                    .get_mut(&last)
                    .unwrap()
                    .display_mut()
                    .unwrap()
                    .index = display.index;
            }
            display.index = -1;
        }
        match state {
            LogicState::Display(display) => display.remove_buffer(),
            LogicState::Canvas(canvas) => canvas.remove(),
            LogicState::TileableDisplay(display) => display.remove(),
            _ => {}
        }
    }
    pub fn restore_payload_state(
        &mut self,
        id: EntityId,
        _new_position: crate::TilePosition,
        state: LogicState,
    ) {
        if self.states.contains_key(&id) {
            let _ = self.removed(id);
        }
        self.states.insert(id, state);
    }
    pub fn read_state<R: std::io::Read>(
        world: &mut World,
        id: EntityId,
        input: &mut crate::io::data::Reads<R>,
        revision: i8,
        rules: &Rules,
        registry: &ContentRegistry,
        content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
        tech_node: &dyn Fn(&World, crate::ctype::ContentKey) -> std::io::Result<Option<crate::content::TechNodeRef>>,
    ) -> std::io::Result<bool> {
        world
            .processors
            .globals
            .register_sound_constants(&world.declared_sounds);
        let building = world.buildings[&id].clone();
        let block = world.blocks.resolve(&building.block);
        let privileged = block.privileged;
        if block.subclass.as_deref() == Some("SwitchBlock") {
            super::SwitchBlock::read_saved(world.buildings.get_mut(&id).unwrap(), input, revision as u8)?;
            return Ok(true);
        }
        let Some(definition) = world.processors.definitions.get(&building.block.object_id()).cloned() else {
            return Ok(false);
        };
        if !world.processors.states.contains_key(&id) {
            world.processors.created(&building.object_ref(), &building.block, privileged);
        }
        let mut state = world.processors.states.remove(&id).unwrap();
        let result = state.read_saved(
            &definition.borrow(),
            &building,
            world,
            rules,
            input,
            revision as u8,
            registry,
            content,
            &|key| tech_node(world, key),
        );
        world.processors.states.insert(id, state);
        result.map(|()| true)
    }
    pub fn after_read_all(
        &mut self,
        world: &World,
        rules: &RulesRef,
        _content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
        unit_exists: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> std::io::Result<()> {
        self.rules = rules.clone();
        self.globals.register_sound_constants(&world.declared_sounds);
        for (&id, state) in &mut self.states {
            let base = &world.buildings[&id];
            state
                .finish_read(
                    &self.definitions[&base.block.object_id()].borrow(),
                    base,
                    world,
                    &rules.borrow(),
                    &self.globals,
                    unit_exists,
                )
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        }
        Ok(())
    }
    pub fn write_state<W: std::io::Write>(
        &self,
        building: &crate::world::Building,
        block: &Block,
        output: &mut crate::io::data::Writes<W>,
        position: &impl Fn(&BuildingRef) -> crate::TilePosition,
    ) -> std::io::Result<Option<u8>> {
        if block.subclass.as_deref() == Some("SwitchBlock") {
            super::SwitchBlock::write_saved(building, output)?;
            return Ok(Some(1));
        }
        let Some(state) = self.states.get(&building.id) else {
            return Ok(None);
        };
        state.write_saved(
            &self.definitions[&block.reference().object_id()].borrow(),
            block.privileged,
            output,
            position,
        )?;
        let version = state.version();
        Ok(Some(version))
    }
    pub fn configure_link(
        &mut self,
        id: EntityId,
        position: crate::TilePosition,
        world: &mut World,
        rules: &Rules,
        playtesting: bool,
    ) {
        let base = &world.buildings[&id];
        let own = world.resolve_block(&base.block);
        if !LogicBlock::accessible(own, rules, playtesting) {
            return;
        }
        let definition_guard = self.definitions[&base.block.object_id()].borrow();
        let LogicDefinition::Processor(def) = &*definition_guard else {
            unreachable!()
        };
        let target = world.build_at(position);
        if !def.valid_link(base, world, target, rules) {
            return;
        }
        let target = target.unwrap();
        let (target_reference, target_x, target_y, target_block, base_tile) =
            (target.object_ref(), target.tile_x(), target.tile_y(), target.block.clone(), base.tile);
        let auto_reset = world.resolve_block(&target_block).auto_reset_enabled;
        let LogicState::Processor(processor) = self.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        let old_size = processor.links.len();
        processor.links.retain_mut(|link| {
            let remove = world
                .build(link.x, link.y)
                .is_some_and(|building| building.object_ref() == target_reference);
            if remove {
                link.try_set(&processor.executor, None);
            }
            !remove
        });
        if old_size > processor.links.len() {
            let target = world.buildings.get_mut(&target_reference.current_id()).unwrap();
            if auto_reset && target.last_disabler == Some(base_tile) {
                target.enabled = true;
            }
        } else {
            let name = processor.find_link_name(world.resolve_block(&target_block));
            let mut link = super::LogicLink::new(target_x, target_y, name, true);
            link.try_set(&processor.executor, Some(target_reference));
            processor.links.push(link);
        }
        processor.update_links(world);
    }
    pub fn configure_tag(&mut self, id: EntityId, tag: &str, world: &World, rules: &Rules, playtesting: bool) {
        let base = &world.buildings[&id];
        let block = world.resolve_block(&base.block);
        if !LogicBlock::accessible(block, rules, playtesting)
            || !block.privileged
            || tag.encode_utf16().count() >= LogicBlock::MAX_NAME_LENGTH
        {
            return;
        }
        let LogicState::Processor(processor) = self.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        processor.tag = Some(tag.to_owned());
    }
    pub fn set_logic_font(
        &mut self,
        advance: i32,
        line_height: i32,
        glyphs: impl IntoIterator<Item = u16>,
    ) {
        self.rendering = LogicRendering::Client {
            advance,
            line_height,
            glyphs: glyphs.into_iter().collect(),
        };
    }
    // Both MemoryBlock.sense and MemoryBuild.sense read the definition.
    // Already placed buildings keep their originally allocated slot arrays.
    fn memory_capacity(&self, reference: &ContentRef) -> f64 {
        match self.definitions.get(&reference.object_id()).map(|handle| handle.borrow()).as_deref() {
            Some(LogicDefinition::Memory(memory)) => memory.memory_capacity as f64,
            _ => f64::NAN,
        }
    }
    pub fn register(&mut self, block: &ContentRef, definition: LogicDefinition) {
        self.definitions.insert(block.object_id(), Definition::new(block.clone(), definition));
    }
    /// Registers content names. Built-ins and declarations install their own typed definitions.
    pub fn register_blocks(&mut self, blocks: &BlockStore, registry: &ContentRegistry) {
        self.registry = registry.clone();
        self.globals.register_content(registry, blocks, |kind, id| {
            kind != ContentType::Block
                || !blocks[id as usize]
                    .subclass
                    .as_deref()
                    .is_some_and(|s| s.starts_with("Legacy"))
        });
    }

    pub fn created(&mut self, reference: &BuildingRef, block: &ContentRef, privileged: bool) {
        self.construct(reference, block, privileged);
        self.added(reference.current_id());
    }
    /// Constructor only; Tile.init must not reconstruct a carried building.
    pub fn construct(&mut self, reference: &BuildingRef, block: &ContentRef, privileged: bool) {
        let Some(definition) = self.definitions.get(&block.object_id()) else {
            return;
        };
        let state = definition.borrow().new_saved_state(reference.clone(), privileged, &self.globals);
        self.states.insert(reference.current_id(), state);
    }
    /// LogicDisplayBuild.add; other implemented logic families inherit Building.add.
    pub fn added(&mut self, id: EntityId) {
        if let Some(display) = self.states.get_mut(&id).and_then(LogicState::display_mut) {
            display.index = self.displays.len() as i32;
            self.displays.push(id);
        }
    }
    pub fn removed(&mut self, id: EntityId) -> Vec<BuildingRef> {
        self.take_removed_state(id).1
    }
    pub fn take_removed_state(&mut self, id: EntityId) -> (Option<LogicState>, Vec<BuildingRef>) {
        let state = self.take_payload_state(id);
        let links = match &state {
            Some(LogicState::Processor(processor)) => {
                processor.executor.links.iter().flatten().cloned().collect()
            }
            _ => Vec::new(),
        };
        (state, links)
    }
    pub fn configure_code(
        &mut self,
        id: EntityId,
        code: &str,
        keep: bool,
        world: &World,
        rules: &Rules,
    ) -> Result<(), AssembleError> {
        self.globals.register_sound_constants(&world.declared_sounds);
        let base = &world.buildings[&id];
        let definition_guard = self.definitions[&base.block.object_id()].borrow();
        let LogicDefinition::Processor(def) = &*definition_guard else {
            unreachable!()
        };
        let LogicState::Processor(state) = self.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        state.update_code(code, keep, def, base, world, rules, &self.globals)
    }
    pub fn configure_message(&mut self, id: EntityId, text: &[u16], world: &World, rules: &Rules) {
        let base = &world.buildings[&id];
        let definition_guard = self.definitions[&base.block.object_id()].borrow();
        let LogicDefinition::Message(def) = &*definition_guard else {
            unreachable!()
        };
        let LogicState::Message(state) = self.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        state.configure(text, def, world.resolve_block(&base.block), rules);
    }
    pub fn begin_update(&mut self, world: &World, _units: &UnitWorld, state: &GameState) {
        self.rules = state.rules.clone();
        for base in world.buildings.values() {
            if self.definitions.contains_key(&base.block.object_id()) && !self.states.contains_key(&base.id) {
                self.created(&base.object_ref(), &base.block, world.resolve_block(&base.block).privileged);
            }
        }
        let removed: Vec<_> = self
            .states
            .keys()
            .filter(|id| !world.buildings.contains_key(id))
            .copied()
            .collect();
        for id in removed {
            let _ = self.removed(id);
        }
    }
    pub fn update(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> Result<(), LogicExecutionError> {
        self.globals.update(frame.state, world, frame.players, frame.services);
        self.begin_update(world, units, frame.state);
        let ids: Vec<_> = self.states.keys().copied().collect();
        for id in ids {
            self.update_one(world, units, combat, frame, id, delta)?;
        }
        Ok(())
    }
    pub fn update_one(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> Result<(), LogicExecutionError> {
        self.delta = delta;
        if !world.buildings.contains_key(&id) {
            self.states.remove(&id);
            return Ok(());
        }
        match self.states.get_mut(&id) {
            Some(LogicState::Light(light)) => {
                light.update(&world.buildings[&id], delta);
                return Ok(());
            }
            Some(LogicState::TileableDisplay(_)) => {
                self.update_tileable(id, world, units);
                return Ok(());
            }
            _ => {}
        }
        let Some(LogicState::Processor(processor)) = self.states.get(&id) else {
            return Ok(());
        };
        // LogicBuild.checkReadCode also runs at the start of updateTile. A read
        // outside the afterReadAll pass leaves the program and waits pending.
        if processor.pending_load.is_some() {
            let reference = world.buildings[&id].object_ref();
            let registry = frame.services.registry;
            self.after_read_building_refs(
                world,
                units,
                &frame.state.rules,
                std::slice::from_ref(&reference),
                &|kind, id| ((id as usize) < registry.count(kind)).then_some(id),
            )?;
        }
        let LogicState::Processor(mut processor) = self.states.remove(&id).unwrap() else {
            unreachable!()
        };
        let base = &world.buildings[&id];
        let building_reference = base.object_ref();
        let definition = self.definitions[&base.block.object_id()].clone();
        let (current, max_instruction_scale) = {
            let definition = definition.borrow();
            let LogicDefinition::Processor(definition) = &*definition else { unreachable!() };
            processor.refresh_links(definition, base, world, units, &frame.state.rules.borrow());
            (
                ProcessorView {
                    reference: building_reference.clone(),
                    vars: processor.executor.vars.clone(),
                    links: processor.executor.links.clone(),
                    logic_links: &processor.links,
                    link_map: &processor.link_map,
                    max_instruction_rate: if world.resolve_block(&base.block).privileged {
                        definition.max_instructions_per_tick
                    } else {
                        definition.instructions_per_tick
                    },
                },
                definition.max_instruction_scale,
            )
        };
        processor.executor.team = base.team;
        let enabled = base.enabled;
        let globals = self.globals.clone();
        let disable_world_processors = frame.state.rules.borrow().disable_world_processors;
        let mut host = WorldLogicHost {
            world,
            units,
            combat,
            frame,
            runtime: self,
            globals: &globals,
            current: Some(current),
        };
        // Definition and Building borrows end before running any instruction.
        // The post-instruction edelta reads the same original Building object.
        let result = (|| {
            if !(disable_world_processors && processor.executor.privileged)
                && enabled && processor.executor.initialized()
            {
                let limit = max_instruction_scale.wrapping_mul(processor.ipt) as f32;
                if processor.accumulator > limit {
                    processor.accumulator = limit;
                }
                while processor.accumulator >= 1.0 {
                    processor.executor.run_once(&mut host, delta)?;
                    if let Some(rate) = processor.executor.rate_change.take() { processor.ipt = rate; }
                    if processor.executor.yield_now {
                        processor.executor.yield_now = false;
                        break;
                    }
                    processor.accumulator -= 1.0;
                }
                let base = host.world.resolve_building_ref(host.units, &building_reference, None);
                processor.accumulator += base.edelta(delta) * processor.ipt as f32;
            }
            Ok(())
        })();
        if world
            .buildings
            .get(&id)
            .is_some_and(|building| building.object_ref() == building_reference)
        {
            self.states.insert(id, LogicState::Processor(processor));
        } else {
            world
                .building_ref_parts_mut(units)
                .find_payload(&building_reference, None, None)
                .unwrap()
                .logic = Some(Box::new(LogicState::Processor(processor)));
        }
        result
    }
}
pub struct ProcessorView<'a> {
    pub reference: BuildingRef,
    pub vars: Vec<VarRef>,
    pub links: Vec<Option<BuildingRef>>,
    logic_links: &'a [LogicLink],
    link_map: &'a LogicLinkMap,
    pub max_instruction_rate: i32,
}
impl ProcessorView<'_> {
    fn read(&self, position: &LVar, output: &mut LVar) {
        if let Some(LogicObject::String(name)) = position.obj() {
            let name = String::from_utf16_lossy(name);
            if let Some(var) = self.vars.iter().find(|v| v.borrow().name == name) {
                if !output.constant {
                    output.set(&var.borrow());
                }
            } else {
                output.setobj(
                    self.link_map
                        .optional_link(self.logic_links, &name)
                        .map(LogicObject::Building),
                );
            }
        } else {
            let index = position.numi();
            output.setobj(if index < 0 {
                None
            } else {
                self.links
                    .get(index as usize)
                    .cloned()
                    .flatten()
                    .map(LogicObject::Building)
            });
        }
    }
    fn write(&self, position: &LVar, value: &LVar) {
        if let Some(LogicObject::String(name)) = position.obj() {
            let name = String::from_utf16_lossy(name);
            if let Some(var) = self.vars.iter().find(|v| v.borrow().name == name) {
                if !var.borrow().constant {
                    var.borrow_mut().set(value);
                }
            }
        }
    }
}
pub struct WorldLogicHost<'a, 'frame, 'services> {
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut crate::entities::CombatWorld,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub runtime: &'a mut LogicRuntime,
    pub globals: &'a GlobalVars,
    pub current: Option<ProcessorView<'a>>,
}
impl LogicHost for WorldLogicHost<'_, '_, '_> {
    fn cutscene(&mut self, action: crate::logic::CutsceneAction, params: &[VarRef; 4]) {
        use crate::logic::CutsceneAction;
        if self.frame.services.headless {
            return;
        }
        let cutscene = self.frame.services.cutscene.as_ref().unwrap();
        match action {
            CutsceneAction::Active => params[0].borrow_mut().setbool(cutscene.active()),
            CutsceneAction::Pan => {
                cutscene.set_active(true);
                let x = params[0].borrow().numf_world();
                let y = params[1].borrow().numf_world();
                cutscene.set_pan(crate::arc::math::Vec2::new(x, y));
                cutscene.set_speed(params[2].borrow().numf());
            }
            CutsceneAction::Zoom => {
                cutscene.set_active(true);
                cutscene.set_zoom(crate::arc::math::Mathf::clamp(params[0].borrow().numf()));
            }
            CutsceneAction::Stop => cutscene.set_active(false),
            CutsceneAction::Shake => {
                let intensity = params[0].borrow().numf();
                let duration = params[1].borrow().numf() * 60.0;
                cutscene.shake(intensity, duration);
            }
            CutsceneAction::GetHud => params[0].borrow_mut().setbool(!cutscene.hide_hud()),
            CutsceneAction::SetHud => cutscene.set_hide_hud(!params[0].borrow().bool()),
        }
    }
    fn explosion(
        &mut self,
        team: &VarRef,
        x: &VarRef,
        y: &VarRef,
        radius: &VarRef,
        damage: &VarRef,
        air: &VarRef,
        ground: &VarRef,
        pierce: &VarRef,
        effect: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        if self.frame.services.net.client() {
            return Ok(());
        }
        let team = team.borrow().team();
        let x = x.borrow().numf_world();
        let y = y.borrow().numf_world();
        let radius = radius.borrow().numf().min(100.0) * 8.0;
        let damage = damage.borrow().numf();
        let air = air.borrow().bool();
        let ground = ground.borrow().bool();
        let pierce = pierce.borrow().bool();
        let effect = effect.borrow().bool();
        // Damage and its synchronous listeners observe the actual processor runtime.
        std::mem::swap(&mut self.world.processors, self.runtime);
        let result = crate::net::logic_calls::logic_explosion(
            self.world, self.units, self.combat, self.frame, team, x, y, radius, damage,
            air, ground, pierce, effect,
        );
        std::mem::swap(&mut self.world.processors, self.runtime);
        result.map_err(Into::into)
    }
    fn spawn_unit(
        &mut self,
        unit_type: &VarRef,
        x: &VarRef,
        y: &VarRef,
        rotation: &VarRef,
        team: &VarRef,
        result: &VarRef,
        effect: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        if self.frame.services.net.client() {
            return Ok(());
        }
        let Some(team) = team.borrow().team() else {
            return Ok(());
        };
        let unit_type = match unit_type.borrow().obj() {
            Some(LogicObject::UnitType(reference)) => reference.clone(),
            _ => return Ok(()),
        };
        if self.units.resolve_unit_type(&unit_type).internal
            || !self.units.can_create_payload_unit_ref(self.frame.state, team, &unit_type)
        {
            return Ok(());
        }
        let x = x.borrow().numf_world() + self.world.rng.range(0.01);
        let y = y.borrow().numf_world() + self.world.rng.range(0.01);
        let rotation = rotation.borrow().numf();
        // Unit creation and synchronous spawn listeners observe the same processor runtime.
        std::mem::swap(&mut self.world.processors, self.runtime);
        let spawned = (|| -> Result<crate::entities::UnitRef, LogicExecutionError> {
            let reference = self.units.spawn_ref_type(
                &unit_type,
                team,
                x,
                y,
                rotation,
                &mut crate::entities::unit_creation::UnitCreateContext {
                    world: &mut *self.world,
                    frame: &mut *self.frame,
                },
            )?;
            let effect = effect.borrow().bool();
            if effect {
                crate::ai::WaveSpawner::prepare_spawn_effect_ref(
                    self.world, self.units, self.combat, &reference, self.frame,
                )?;
                crate::ai::WaveSpawner::send_spawn_effect_ref(
                    self.world, self.units, &reference, self.frame,
                )?;
            } else {
                crate::ai::WaveSpawner::unloaded_spawn_event_ref(
                    self.world, self.units, self.combat, &reference, self.frame,
                )?;
            }
            Ok(reference)
        })();
        std::mem::swap(&mut self.world.processors, self.runtime);
        result.borrow_mut().setobj(Some(LogicObject::Unit(spawned?)));
        Ok(())
    }
    fn spawn_wave(&mut self, natural: &VarRef, x: &VarRef, y: &VarRef) -> Result<(), LogicExecutionError> {
        if self.frame.services.net.client() {
            return Ok(());
        }
        let natural = natural.borrow().bool();
        let point = if natural {
            None
        } else {
            let spawn_x = x.borrow().numf_world();
            let spawn_y = y.borrow().numf_world();
            let packed = crate::arc::math::geom::Point2::pack(x.borrow().numi(), y.borrow().numi());
            Some((spawn_x, spawn_y, packed))
        };
        // Wave callbacks run against the application's actual processor runtime.
        std::mem::swap(&mut self.world.processors, self.runtime);
        let result = (|| -> std::io::Result<()> {
            let mut host = crate::ai::UnitWaveSpawnHost::new(
                self.units,
                &self.frame.state.rules,
                crate::ai::WaveFrame {
                    event_owners: self.frame.event_owners.reborrow(),
                    weather: self.frame.weather,
                    detached_turrets: self.frame.detached_turrets.clone(),
                    combat: self.combat,
                    paths: self.frame.paths,
                    fog: self.frame.fog,
                    players: self.frame.players,
                    effects: self.frame.effects,
                    unit_physics: self.frame.unit_physics,
                    services: self.frame.services,
                },
            );
            if let Some((spawn_x, spawn_y, packed)) = point {
                let groups = self.frame.state.rules.borrow().spawns.clone();
                for group in groups.iter() {
                    if group.borrow().unit_type_ref().is_none() || !group.borrow().can_spawn(packed) {
                        continue;
                    }
                    let wave = self.frame.state.wave - 1;
                    let spawned = group.borrow_mut().get_spawned(wave);
                    for _ in 0..spawned {
                        let mut offset = crate::arc::math::Vec2::ZERO;
                        offset.rnd(&mut self.world.rng, crate::world::TILE_SIZE * 2.0);
                        self.frame.spawner.spawn_unit(
                            self.world, self.frame.state, &group,
                            spawn_x + offset.x, spawn_y + offset.y, &mut host,
                        )?;
                    }
                }
            } else {
                self.frame.spawner.spawn_enemies(self.world, self.frame.state, &mut host)?;
                drop(host);
                crate::core::Logic::finish_wave_parts(
                    self.world, self.units, self.combat, self.frame,
                )?;
            }
            Ok(())
        })();
        std::mem::swap(&mut self.world.processors, self.runtime);
        result.map_err(Into::into)
    }
    fn set_rule(
        &mut self,
        rule: crate::logic::LogicRule,
        value: &crate::logic::VarRef,
        params: &[crate::logic::VarRef; 4],
    ) -> std::io::Result<()> {
        use crate::logic::set_rule::{self, SetRuleAction};
        match set_rule::run(self.frame.state, rule, value, params) {
            SetRuleAction::Complete => {}
            SetRuleAction::MapArea { x, y, width, height } => {
                if !crate::net::map_area_calls::check_map_area(
                    self.world, self.units, self.frame, x, y, width, height, false,
                )? {
                    crate::net::map_area_calls::call_set_map_area(
                        self.world, self.units, self.frame, x, y, width, height,
                    )?;
                }
            }
            SetRuleAction::RebuildPlacement => {
                if !self.frame.services.headless {
                    self.frame.services.placement.as_ref().unwrap()
                        .rebuild_frame(self.world, self.frame);
                }
            }
        }
        Ok(())
    }
    fn query(
        &mut self,
        kind: crate::logic::QueryType,
        team: Option<crate::TeamId>,
        rect: crate::arc::math::geom::Rect,
        circle: Option<(f32, f32, f32)>,
        result: &std::rc::Rc<crate::logic::l_var::LogicSequence>,
    ) {
        use crate::logic::QueryType;
        fn remove_outside<T>(objects: &mut Vec<T>, mut within: impl FnMut(&T) -> bool) {
            // Seq(false).removeAll tests the element swapped into a removed
            // slot next. Stable Vec::retain would change @query's result order.
            let mut index = 0;
            while index < objects.len() {
                if within(&objects[index]) {
                    index += 1;
                } else {
                    objects.swap_remove(index);
                }
            }
        }
        fn query_units(
            world: &World,
            units: &mut UnitWorld,
            team: crate::TeamId,
            rect: crate::arc::math::geom::Rect,
        ) -> Vec<crate::entities::UnitRef> {
            // TeamData.tree() creates this team's original empty tree on demand.
            units.unit_index.teams.entry(team).or_insert_with(|| {
                crate::arc::math::geom::QuadTree::new(world.get_quad_bounds())
            });
            units.units_in_rect(world, Some(team), rect)
        }
        // Query hitboxes and within predicates do not invoke external callbacks.
        // Keep the query's references typed until appending them to the same Seq.
        match kind {
            QueryType::Unit => {
                let mut objects = if let Some(team) = team {
                    self.frame.state.teams.get_mut(team);
                    query_units(self.world, self.units, team, rect)
                } else {
                    let mut objects = Vec::new();
                    for &team in &self.frame.state.teams.present {
                        objects.extend(query_units(self.world, self.units, team, rect));
                    }
                    objects
                };
                if let Some((x, y, radius)) = circle {
                    remove_outside(&mut objects, |reference| {
                        let unit = self.units.resolve_ref(self.world, reference, None);
                        crate::arc::math::Mathf::within(
                            unit.x, unit.y, x, y, radius + unit.hit_size / 2.0,
                        )
                    });
                }
                result.items.borrow_mut().extend(objects.into_iter()
                    .map(|unit| Some(LogicObject::Unit(unit))));
            }
            QueryType::Building => {
                let mut objects = if let Some(team) = team {
                    self.frame.state.teams.get_mut(team);
                    if !self.world.block_indexer.has_building_tree(team) {
                        return;
                    }
                    self.world.block_indexer.intersect_team_buildings(
                        self.world, &crate::ai::block_indexer::BuildingIndexContext::new(self.world, self.units), team, rect,
                    )
                } else {
                    let mut objects = Vec::new();
                    for &team in &self.frame.state.teams.present {
                        objects.extend(self.world.block_indexer.intersect_team_buildings(
                            self.world, &crate::ai::block_indexer::BuildingIndexContext::new(self.world, self.units), team, rect,
                        ));
                    }
                    objects
                };
                if let Some((x, y, radius)) = circle {
                    remove_outside(&mut objects, |reference| {
                        let building = self.world.resolve_building_ref(self.units, reference, None);
                        // BuildingComp.hitSize reads its original Tile's current
                        // block; the quadtree hitbox instead reads building.block.
                        let tile = self.world.resolve_tile(building.tile_ref());
                        crate::arc::math::Mathf::within(
                            building.x, building.y, x, y,
                            radius + self.world.resolve_block(&tile.block).size as f32 * 4.0,
                        )
                    });
                }
                result.items.borrow_mut().extend(objects.into_iter()
                    .map(|building| Some(LogicObject::Building(building))));
            }
            // QueryI deliberately disables bullet queries while bullets are pooled.
            QueryType::Bullet => {}
        }
    }
    fn set_prop(
        &mut self,
        property: &VarRef,
        of: &VarRef,
        value: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        std::mem::swap(&mut self.world.processors, self.runtime);
        let result = crate::logic::set_prop::run(self.world, self.units, self.combat, self.frame, property, of, value);
        std::mem::swap(&mut self.world.processors, self.runtime);
        result
    }
    fn weather_sense(&mut self, weather: &VarRef, result: &VarRef) {
        let weather = match weather.borrow().obj() {
            Some(LogicObject::Weather(reference)) => Some(reference.clone()),
            _ => None,
        };
        let active = weather.as_ref().is_some_and(|weather| self.world.weather_entities.is_active(weather));
        result.borrow_mut().setbool(active);
    }
    fn weather_set(&mut self, weather: &VarRef, state: &VarRef) -> Result<(), LogicExecutionError> {
        use crate::entities::comp::weather_comp::WeatherState;
        let weather = match weather.borrow().obj() {
            Some(LogicObject::Weather(reference)) => reference.clone(),
            _ => return Ok(()),
        };
        if state.borrow().bool() {
            if !self.world.weather_entities.is_active(&weather) {
                let mut wind = crate::arc::math::Vec2::ZERO;
                wind.set_to_random_direction(&mut self.world.rng);
                crate::net::weather_calls::create_weather(
                    self.frame.services.net, self.world, weather, 1.0,
                    WeatherState::FADE_TIME, wind.x, wind.y,
                )?;
            } else {
                let reference = self.world.weather_entities.instance(&weather).unwrap().identity.clone();
                self.world.weather_entities.resolve_mut(&reference).life = WeatherState::FADE_TIME;
            }
        } else if self.world.weather_entities.is_active(&weather)
            && self.world.weather_entities.instance(&weather).unwrap().life > WeatherState::FADE_TIME
        {
            let reference = self.world.weather_entities.instance(&weather).unwrap().identity.clone();
            self.world.weather_entities.resolve_mut(&reference).life = WeatherState::FADE_TIME;
        }
        Ok(())
    }

    fn spawn_bullet(
        &mut self,
        result: &VarRef,
        from: &VarRef,
        weapon: &VarRef,
        x: &VarRef,
        y: &VarRef,
        rotation: &VarRef,
        team: &VarRef,
        owner: &VarRef,
        damage: &VarRef,
        velocity_scl: &VarRef,
        life_scl: &VarRef,
        aim_x: &VarRef,
        aim_y: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        use crate::world::blocks::defense::turrets::TurretDefinition;

        // LExecutor.SpawnBulletI reads these before selecting the bullet type.
        let mut team_value = team.borrow().team();
        let from_value = from.borrow().obj().cloned();
        let owner_value = owner.borrow().obj().cloned();
        let (owner_unit, owner_building, owner_bullet) = match owner_value {
            Some(LogicObject::Unit(reference)) => (Some(reference), None, None),
            Some(LogicObject::Building(reference)) => (None, Some(reference), None),
            Some(LogicObject::Bullet(reference)) => (None, None, Some(reference)),
            _ => (None, None, None),
        };
        if team_value.is_none() {
            team_value = if let Some(reference) = &owner_unit {
                Some(self.units.resolve_ref(self.world, reference, None).team)
            } else if let Some(reference) = &owner_building {
                Some(self.world.resolve_building_ref(self.units, reference, None).team)
            } else {
                owner_bullet.as_ref().map(|reference| self.combat.captured_bullet_ref(reference).team)
            };
        }
        let team_value = team_value.unwrap_or(crate::game::team::DERELICT);

        let bullet_type = match from_value {
            Some(LogicObject::UnitType(reference)) => {
                let index = weapon.borrow().numi();
                let unit_type = self.units.resolve_unit_type(&reference);
                if index < 0 || index as usize >= unit_type.weapons.len() {
                    None
                } else {
                    Some(unit_type.weapons.get(index as usize).read(|weapon| weapon.bullet))
                }
            }
            Some(LogicObject::Block(reference)) => {
                let Some(config) = self.world.defense.turrets.blocks.get(&reference.object_id()) else {
                    return Ok(());
                };
                let config = config.borrow();
                match &*config {
                    TurretDefinition::Item(turret) => match weapon.borrow().obj() {
                        Some(LogicObject::Item(reference)) => {
                            turret.bullet(reference)
                        }
                        _ => None,
                    },
                    TurretDefinition::Liquid(turret) => match weapon.borrow().obj() {
                        Some(LogicObject::Liquid(reference)) => {
                            turret.ammo_types.iter().find_map(|(liquid, bullet)| (liquid == reference).then_some(*bullet))
                        }
                        _ => None,
                    },
                    TurretDefinition::ContinuousLiquid(turret) => match weapon.borrow().obj() {
                        Some(LogicObject::Liquid(reference)) => {
                            turret.ammo_types.iter().find_map(|(liquid, bullet)| (liquid == reference).then_some(*bullet))
                        }
                        _ => None,
                    },
                    TurretDefinition::Power(turret) => Some(turret.shoot_type),
                    TurretDefinition::Laser(turret) => Some(turret.power.shoot_type),
                    TurretDefinition::Continuous(turret) => Some(turret.shoot_type),
                    _ => return Ok(()),
                }
            }
            _ => return Ok(()),
        };
        let Some(bullet_type) = bullet_type else { return Ok(()); };

        // Preserve argument evaluation order, including output/input aliases.
        let x = World::unconv(x.borrow().numf());
        let y = World::unconv(y.borrow().numf());
        let rotation = rotation.borrow().numf();
        let damage = damage.borrow().numf();
        let velocity_scl = velocity_scl.borrow().numf();
        let life_scl = life_scl.borrow().numf();
        let aim_x = World::unconv(aim_x.borrow().numf());
        let aim_y = World::unconv(aim_y.borrow().numf());
        let mut spawn = crate::entities::BulletSpawn::new(bullet_type, team_value, x, y, rotation);
        spawn.owner_unit = owner_unit.clone();
        spawn.shooter_unit = owner_unit;
        spawn.owner_building = owner_building.clone();
        spawn.shooter_building = owner_building;
        spawn.owner_bullet = owner_bullet.clone();
        spawn.shooter_bullet = owner_bullet;
        spawn.damage = damage;
        spawn.velocity_scale = velocity_scl;
        spawn.lifetime_scale = life_scl;
        spawn.aim = crate::arc::math::Vec2::new(aim_x, aim_y);
        let bullet = self.combat.create_ref(
            self.world, spawn,
            &mut crate::entities::UnitCombatAccess::new(self.units), self.frame,
        )?;
        result.borrow_mut().setobj(bullet.map(LogicObject::Bullet));
        Ok(())
    }
    fn allow_logic_data(&self) -> bool {
        self.frame.state.rules.borrow().allow_logic_data
    }
    fn sync_variable(
        &mut self,
        processor: &BuildingRef,
        variable: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        let (id, value) = {
            let variable = variable.borrow();
            (variable.id, crate::logic::value_io::capture_value(&variable))
        };
        crate::net::logic_media_calls::sync_variable_call(
            self.world, self.units, self.frame.services.net, processor, id, &value,
        )?;
        Ok(())
    }
    fn client_data(
        &mut self,
        channel: &VarRef,
        value: &VarRef,
        reliable: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        let Some(LogicObject::String(channel)) = channel.borrow().obj().cloned() else {
            return Ok(());
        };
        let value = crate::logic::value_io::capture_value(&value.borrow());
        let reliable = reliable.borrow().bool();
        crate::net::logic_media_calls::client_data_call(
            self.world, self.units, self.frame.services.net, &channel, &value, reliable,
        )?;
        Ok(())
    }
    fn play_sound(
        &mut self,
        positional: bool,
        id: &VarRef,
        volume: &VarRef,
        pitch: &VarRef,
        pan: &VarRef,
        x: &VarRef,
        y: &VarRef,
        limit: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        // Sounds.getSound precedes all of the selected overload's arguments.
        let id = id.borrow().numi();
        let sound = self.frame.services.logic_sound_id(id);
        if positional {
            let x = World::unconv(x.borrow().numf());
            let y = World::unconv(y.borrow().numf());
            let pitch = pitch.borrow().numf();
            let volume = volume.borrow().numf();
            // Math.min(volume, 2f), including the original NaN behavior.
            let volume = if volume > 2.0 { 2.0 } else { volume };
            let limit = limit.borrow().bool();
            self.frame.services.logic_sound_at(
                &mut self.world.rng, sound, x, y, pitch, volume, limit,
            );
        } else {
            let volume = volume.borrow().numf();
            let volume = volume * self.frame.services.logic_sfx_volume();
            let volume = if volume > 2.0 { 2.0 } else { volume };
            let pitch = pitch.borrow().numf();
            let pan = pan.borrow().numf();
            let limit = limit.borrow().bool();
            self.frame.services.logic_sound_global(
                &mut self.world.rng, sound, volume, pitch, pan, limit,
            );
        }
        Ok(())
    }
    fn play_music(&mut self, name: &VarRef, interrupt: &VarRef) -> Result<(), LogicExecutionError> {
        if self.frame.services.headless {
            return Ok(());
        }
        // PrintI.toString(name.obj()), not PrintI's numeric variable formatting.
        let name = {
            let name = name.borrow();
            match name.obj() {
                Some(object) => self.runtime.object_name(object, self.world, self.units),
                None => "null".encode_utf16().collect(),
            }
        };
        let music = self.frame.services.logic_find_music(&name);
        // Asset resolution may run application code before this value is read.
        let interrupt = interrupt.borrow().bool();
        let volume = self.frame.state.rules.borrow().music_volume;
        self.frame.services.logic_play_music(
            &mut self.world.rng, music, interrupt, volume,
        );
        Ok(())
    }
    fn flush_message(
        &mut self,
        kind: crate::logic::MessageType,
        duration: &VarRef,
        text_buffer: &mut Vec<u16>,
    ) -> Result<bool, LogicExecutionError> {
        Ok(crate::logic::message_runtime::flush_message(
            self.world, self.frame.state, self.frame.services, kind, duration, text_buffer,
        )?)
    }
    fn set_marker(
        &mut self,
        kind: crate::logic::LMarkerControl,
        id: &VarRef,
        params: &[VarRef; 3],
        text_buffer: &mut Vec<u16>,
    ) -> Result<(), LogicExecutionError> {
        let text = self.frame.services.logic_text;
        let locales = &self.frame.state.map_locales;
        let settings = &*self.frame.services.settings;
        let planets = &*self.frame.services.planets;
        let presets = self.frame.services.presets;
        let weathers = &self.frame.weather.definitions;
        let graphics = self.frame.services.marker_graphics.as_mut()
            .map(|graphics| &mut **graphics as &mut dyn crate::graphics::objective_marker_renderer::MarkerGraphics);
        crate::logic::marker_control::set_marker(
            &mut self.frame.state.markers, kind, id, &params[0], &params[1], &params[2],
            text_buffer, self.world, self.units, graphics,
            |value| text.marker(locales, settings, value),
            |value, world, units| crate::logic::marker_control::marker_content_icon(
                value, world, units, weathers, planets, presets,
            ),
        )?;
        Ok(())
    }
    fn make_marker(
        &mut self,
        kind: &str,
        id: &VarRef,
        x: &VarRef,
        y: &VarRef,
        replace: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        crate::logic::marker_control::make_marker(
            &mut self.frame.state.markers, kind, id, x, y, replace,
        );
        Ok(())
    }
    fn is_wait_variable(&self, variable: &VarRef) -> bool {
        std::rc::Rc::ptr_eq(variable, &self.globals.vars["@wait"])
    }
    fn localized_map_text(&self, name: &[u16]) -> Vec<u16> {
        self.frame.services.logic_text.localized(
            &self.frame.state.map_locales, self.frame.services.settings, name,
        )
    }
    fn fetch(
        &mut self,
        kind: crate::logic::FetchType,
        team: crate::TeamId,
        index: i32,
        extra: Option<&LogicObject>,
        output: &mut LVar,
    ) {
        use crate::logic::FetchType;
        let data = self.frame.state.teams.get_mut(team);
        match kind {
            FetchType::Unit => {
                let units = match extra {
                    Some(LogicObject::UnitType(reference)) => {
                        data.unit_cache(reference.id())
                    }
                    _ => Some(data.units.as_slice()),
                };
                output.setobj(units.and_then(|units| units.get(index as usize))
                    .cloned().map(LogicObject::Unit));
            }
            FetchType::Player => {
                output.setobj(data.player_refs.get(index as usize)
                    .and_then(|player| self.frame.players.resolve_handle(player).unit.as_ref())
                    .and_then(|reference| {
                        let unit = self.units.resolve_ref(self.world, reference, None);
                        if unit.entity_kind == crate::type_::UnitEntityKind::Block {
                            self.units.unit_block_building(reference).map(LogicObject::Building)
                        } else {
                            Some(LogicObject::Unit(reference.clone()))
                        }
                    }));
            }
            FetchType::Core => {
                output.setobj(data.cores.get(index as usize).cloned().map(LogicObject::Building));
            }
            FetchType::Build => {
                let block = match extra {
                    Some(LogicObject::Block(block)) => Some(block),
                    _ => None,
                };
                output.setobj(data.building_at(block, index as usize).map(LogicObject::Building));
            }
            FetchType::UnitCount => {
                let count = match extra {
                    Some(LogicObject::UnitType(reference)) => {
                        data.unit_cache(reference.id()).map_or(0, |units| units.len())
                    }
                    _ => data.units.len(),
                };
                output.setnum(count as f64);
            }
            FetchType::PlayerCount => output.setnum(data.player_refs.len() as f64),
            FetchType::CoreCount => output.setnum(data.cores.len() as f64),
            FetchType::BuildCount => {
                let count = match extra {
                    Some(LogicObject::Block(block)) => data.get_buildings(block).len(),
                    _ => data.buildings().len(),
                };
                output.setnum(count as f64);
            }
        }
    }
    fn status(&mut self, clear: bool, effect: &VarRef, unit: &VarRef, duration: &VarRef) -> Result<(), LogicExecutionError> {
        if self.frame.services.net.client() {
            return Ok(());
        }
        let reference = match unit.borrow().obj() {
            Some(LogicObject::Unit(reference)) => reference.clone(),
            _ => return Ok(()),
        };
        let effect = match effect.borrow().obj() {
            Some(LogicObject::Status(reference)) => reference.clone(),
            _ => return Ok(()),
        };
        if clear {
            self.units.resolve_ref_mut(self.world, &reference, None).unapply(&effect);
        } else {
            let duration = duration.borrow().numf() * 60.0;
            let wave_team = self.frame.state.rules.borrow().wave_team;
            // Synchronous status damage and listeners use the active processor runtime.
            std::mem::swap(&mut self.world.processors, self.runtime);
            let result = self.units.apply_status_ref(
                self.world, self.combat, &reference, &effect, duration, wave_team, None, self.frame,
            );
            std::mem::swap(&mut self.world.processors, self.runtime);
            result?;
        }
        Ok(())
    }
    fn effect(&mut self, effect: i32, x: f32, y: f32, rotation: f32, color: crate::arc::graphics::Color, data: Option<LogicObject>) {
        if self.frame.services.headless { return; }
        let parent = match &data {
            Some(LogicObject::Building(reference)) => Some(reference.current_id()),
            Some(LogicObject::Unit(unit)) => Some(unit.id()),
            Some(LogicObject::Bullet(reference)) => Some(reference.id()),
            _ => None,
        };
        let data: Option<crate::entities::effect::EffectData> = data.map(|data| match data {
            LogicObject::Block(reference) => std::rc::Rc::new(crate::entities::effect::BlockEffectData { block: reference }) as crate::entities::effect::EffectData,
            data => std::rc::Rc::new(data) as crate::entities::effect::EffectData,
        });
        let parent_data = data.clone();
        self.frame.effects.create(
            crate::entities::effect::EffectSpawn { effect, x, y, rotation, color, data, parent },
            self.frame.services.effect_viewport.unwrap(), false,
            self.frame.services.settings.get_bool_or("effects", true), &self.world.timers,
            |_| parent_data.as_ref().and_then(|data| {
                crate::entities::effect::strong_bullet_parent(data, self.combat)
                    .or_else(|| crate::entities::effect::strong_position_parent(data, self.world, self.units, None))
            }),
            |random, sound, x, y, pitch, volume| {
                self.frame.services.logic_sound_at(random, sound, x, y, pitch, volume, true);
            },
        );
    }
    fn set_objective_flag(&mut self, name: &[u16], value: bool) -> Result<(), LogicExecutionError> {
        let name = String::from_utf16(name)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        let rules = self.frame.state.rules.clone();
        crate::net::call::set_flag(self.frame.services.net, &name, value, || {
            crate::net::logic_media_calls::set_flag_body(&rules.borrow(), Some(name.clone()), value)
        })?;
        Ok(())
    }
    fn unit_locate(
        &mut self,
        instruction: &crate::logic::unit_locate::UnitLocateInstruction,
        bound: Option<&crate::entities::unit_ref::UnitRef>,
        access: LogicAccess,
    ) {
        instruction.run(
            self.world,
            self.units,
            self.frame.state,
            self.frame.spawner,
            bound,
            access,
        );
    }
    fn objective_flag(&self, name: &[u16]) -> bool {
        self.frame
            .state
            .rules.borrow()
            .objective_flags
            .borrow()
            .iter()
            .any(|flag| flag.encode_utf16().eq(name.iter().copied()))
    }
    fn radar(
        &mut self,
        instruction: &mut crate::logic::radar::RadarInstruction,
        bound: Option<&crate::entities::unit_ref::UnitRef>,
        access: LogicAccess,
    ) {
        instruction.run(
            self.world,
            self.units,
            self.combat,
            self.runtime,
            self.frame.state,
            bound,
            access,
        );
    }
    fn instruction_rate(&self, amount: i32, _access: LogicAccess) -> Option<i32> {
        Some(crate::arc::math::Mathf::clamp_int(amount, 1, self.current.as_ref()?.max_instruction_rate))
    }
    fn unit_bind(
        &mut self,
        kind: &LVar,
        binds: &mut Vec<i32>,
        output: &mut LVar,
        access: LogicAccess,
    ) {
        crate::logic::unit_control::bind(
            self.world,
            self.units,
            self.runtime,
            self.frame.state,
            kind,
            binds,
            output,
            access,
        );
    }
    fn unit_control(
        &mut self,
        unit: &LVar,
        kind: crate::logic::LUnitControl,
        params: &[VarRef; 5],
        access: LogicAccess,
    ) -> Result<(), LogicExecutionError> {
        crate::logic::unit_control::control(
            self.world,
            self.units,
            self.combat,
            self.runtime,
            self.frame,
            unit,
            kind,
            params,
            access,
        )
    }
    fn control(
        &mut self,
        reference: &BuildingRef,
        kind: LAccess,
        params: &[LVar; 4],
        access: LogicAccess,
    ) -> Result<(), LogicExecutionError> {
        let target = self.world.resolve_building_ref(self.units, reference, None);
        if !access.privileged {
            let Some(processor) = access.processor.as_ref() else {
                return Ok(());
            };
            let processor = self.world.resolve_building_ref(self.units, processor, None);
            let definition_guard = self.runtime.definitions.get(&processor.block.object_id()).map(|definition| definition.borrow());
            let Some(LogicDefinition::Processor(def)) = definition_guard.as_deref() else {
                return Ok(());
            };
            if !def.valid_link(processor, self.world, Some(target), &self.frame.state.rules.borrow()) {
                return Ok(());
            }
        }
        let logic_configurable = self.world.resolve_block(&target.block).logic_configurable;
        if kind == LAccess::Color {
            if let Some(LogicState::Light(light)) = super::building_state::logic_state_mut(
                self.runtime, self.world, self.units, reference,
            ) {
                light.control_color(params[0].num());
                if !self.frame.services.headless {
                    light.minimap_dirty = false;
                    let building = self.world.resolve_building_ref(self.units, reference, None);
                    self.frame.services.minimap.as_deref_mut().unwrap().update_tile(
                        self.world, self.world.resolve_tile(building.tile_ref()), self.frame.state.is_game(),
                    );
                }
            }
        }
        if kind == LAccess::Enabled {
            let disabler = access.processor.as_ref().map(|processor| {
                self.world.resolve_building_ref(self.units, processor, None).tile
            });
            let target = self.world.resolve_building_ref_mut(self.units, reference, None);
            if params[0].bool() {
                target.no_sleep();
            } else {
                target.last_disabler = disabler;
            }
        }
        if !kind.is_object() || !params[0].isobj {
            std::mem::swap(&mut self.world.processors, self.runtime);
            let handled = crate::world::blocks::defense::runtime::DefenseRuntime::control_door(
                self.world,
                self.units,
                self.combat,
                self.frame,
                reference,
                kind,
                params[0].num(),
            );
            std::mem::swap(&mut self.world.processors, self.runtime);
            if handled? {
                return Ok(());
            }
        }
        if kind == LAccess::Enabled {
            self.world.resolve_building_ref_mut(self.units, reference, None).enabled =
                !crate::arc::math::Mathf::zero(params[0].numf());
        }
        if kind == LAccess::Shoot {
            use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
            with_building_ref(self.world, self.units, reference, |target, world, _| {
                let turret = match target {
                    BuildingRefTarget::Live(id) => world.defense.turrets.states.get_mut(&id),
                    BuildingRefTarget::Payload(payload) => payload.defense.as_mut().and_then(|state| state.turret.as_mut()),
                };
                if let Some(turret) = turret {
                    turret.control_shoot(params[0].numf(), params[1].numf(), params[2].bool());
                }
            });
        }
        if kind == LAccess::Shootp && params[0].isobj {
            let target = match params[0].obj() {
                Some(LogicObject::Unit(reference)) => Some(
                    crate::entities::units::weapon_mount::WeaponTargetRef::Unit(reference.clone()),
                ),
                Some(LogicObject::Building(reference)) => Some(
                    crate::entities::units::weapon_mount::WeaponTargetRef::Building(reference.clone()),
                ),
                _ => None,
            };
            crate::world::blocks::defense::turrets::runtime::TurretRuntime::control_shoot_target(
                self.world,
                self.units,
                self.combat,
                reference,
                target,
                params[1].bool(),
                self.runtime.delta,
            );
        }
        if kind == LAccess::Config && !params[0].isobj {
            use crate::world::{building_ref::{BuildingRefTarget, with_building_ref}, blocks::payloads::runtime::PayloadState};
            let changed = with_building_ref(self.world, self.units, reference, |target, world, _| {
                match target {
                    BuildingRefTarget::Live(id) => match world.payloads.states.get_mut(&id) {
                        Some(PayloadState::Router(router)) => Some(router.control_rotation(
                            world.buildings.get_mut(&id).unwrap(), params[0].num(),
                        )),
                        _ => None,
                    },
                    BuildingRefTarget::Payload(payload) => match payload.payloads.as_deref_mut() {
                        Some(PayloadState::Router(router)) => Some(router.control_rotation(
                            &mut payload.build, params[0].num(),
                        )),
                        _ => None,
                    },
                }
            });
            if let Some(changed) = changed {
                if changed {
                    crate::world::blocks::payloads::runtime::PayloadRuntime::proximity_updated_ref_detached(
                        self.world, self.units, reference, None,
                    );
                }
                return Ok(());
            }
        }
        if kind == LAccess::Config && logic_configurable && params[0].isobj {
            if params[0].building().is_some_and(|reference| {
                let building = self.world.resolve_building_ref(self.units, &reference, None);
                matches!(
                    self.runtime.definitions.get(&building.block.object_id()).map(|definition| definition.borrow()).as_deref(),
                    Some(LogicDefinition::Processor(_))
                )
            }) {
                return Ok(());
            }
            if let Some(value) = configuration_value(params[0].obj()) {
                // Building.control(config, Object) calls configured(null, value),
                // not configureAny/Call.tileConfig. The shared dispatcher handles
                // content selection and copying another building's configuration.
                std::mem::swap(&mut self.world.processors, self.runtime);
                let result = crate::world::building_configuration::configured_parts(
                    self.world,
                    self.units,
                    self.combat,
                    self.frame,
                    reference,
                    None,
                    &value,
                );
                std::mem::swap(&mut self.world.processors, self.runtime);
                result?;
            }
        }
        Ok(())
    }
    fn get_block(&self, x: i32, y: i32, layer: crate::logic::TileLayer) -> Option<LogicObject> {
        let tile = self.world.tile(x, y)?;
        match layer {
            crate::logic::TileLayer::Building => tile.build.clone().map(LogicObject::Building),
            crate::logic::TileLayer::Floor => Some(LogicObject::Block(tile.floor.clone())),
            crate::logic::TileLayer::Ore => Some(LogicObject::Block(tile.overlay.clone())),
            crate::logic::TileLayer::Block => Some(LogicObject::Block(tile.block.clone())),
        }
    }
    fn set_block(
        &mut self,
        x: i32,
        y: i32,
        layer: crate::logic::TileLayer,
        reference: &ContentRef,
        team: crate::TeamId,
        rotation: i32,
    ) -> Result<(), LogicExecutionError> {
        use crate::logic::TileLayer;
        if self.frame.services.net.client() {
            return Ok(());
        }
        let Some(tile) = self.world.tile(x, y) else {
            return Ok(());
        };
        let block = self.world.resolve_block(reference);
        match layer {
            TileLayer::Ore => {
                if (block.is_overlay() || block.is_air()) && &tile.overlay != reference {
                    let tile = tile.object_ref();
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    let result = crate::net::tile_calls::set_terrain_net(
                        self.world, &tile, None, reference, self.combat,
                        &mut crate::entities::UnitCombatAccess::new(self.units), self.frame,
                    );
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    result?;
                }
            }
            TileLayer::Floor => {
                if block.is_floor() && !block.is_overlay() && !block.is_air() && &tile.floor != reference {
                    let tile = tile.object_ref();
                    let air = self.world.block_ref(crate::content::Blocks::AIR);
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    let result = crate::net::tile_calls::set_terrain_net(
                        self.world, &tile, Some(reference), &air, self.combat,
                        &mut crate::entities::UnitCombatAccess::new(self.units), self.frame,
                    );
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    result?;
                }
            }
            TileLayer::Block => {
                if (!block.is_floor() || block.is_air())
                    && (&tile.block != reference
                        || tile
                            .build_id()
                            .and_then(|id| self.world.buildings.get(&id))
                            .map_or(0, |b| b.team)
                            != team)
                {
                    let current_position = self.current.as_ref().map(|current| {
                        self.world.resolve_building_ref(self.units, &current.reference, None).tile
                    });
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    let result = self.world.set_block_ref(
                        x,
                        y,
                        reference.clone(),
                        team,
                        rotation,
                        self.combat,
                        &mut crate::entities::UnitCombatAccess::new(self.units),
                        self.frame,
                    );
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    // The currently executing processor is on the stack, not in
                    // runtime.states. Its removeFromProximity still resets links.
                    if let (Some(position), Some(current)) = (current_position, &self.current) {
                        if !self.world.buildings.values().any(|building| building.reference == current.reference) {
                            for linked in current.links.iter().flatten() {
                                let target = self.world.resolve_building_ref_mut(self.units, linked, None);
                                if !target.enabled && target.last_disabler == Some(position) {
                                    target.enabled = true;
                                }
                            }
                        }
                    }
                    result?;
                }
            }
            TileLayer::Building => {}
        }
        Ok(())
    }
    fn headless(&self) -> bool {
        matches!(self.runtime.rendering, LogicRendering::Headless)
    }
    fn logic_font_metrics(&self) -> (i32, i32) {
        let LogicRendering::Client {
            advance,
            line_height,
            ..
        } = self.runtime.rendering
        else {
            unreachable!()
        };
        (advance, line_height)
    }
    fn logic_font_has_glyph(&self, character: u16) -> bool {
        let LogicRendering::Client { ref glyphs, .. } = self.runtime.rendering else {
            unreachable!()
        };
        glyphs.contains(&character)
    }
    fn display_root_index(&self, reference: &BuildingRef) -> Option<i32> {
        let display = super::building_state::logic_state(
            self.runtime,
            self.world,
            self.units,
            reference,
        )?
        .display()?;
        Some(super::building_state::logic_state(
            self.runtime, self.world, self.units, &display.root,
        ).unwrap().display().unwrap().index)
    }
    fn draw(&mut self, reference: &BuildingRef, commands: &[i64], access: LogicAccess) {
        let building = self.world.resolve_building_ref(self.units, reference, None);
        if !self.world.building_is_valid(building)
            || !LogicDisplayBuild::drawable(building, self.world.resolve_block(&building.block), access)
        {
            return;
        }
        if let Some(root) = super::building_state::logic_state(
            self.runtime,
            self.world,
            self.units,
            reference,
        )
        .and_then(LogicState::display)
        .map(|display| display.root.clone())
        {
            super::building_state::logic_state_mut(
                self.runtime, self.world, self.units, &root,
            ).unwrap().display_mut().unwrap().draw(commands);
        }
    }
    fn read(
        &mut self,
        target: &LogicObject,
        position: &LVar,
        output: &mut LVar,
        access: LogicAccess,
    ) {
        let LogicObject::Building(reference) = target else {
            output.setobj(None);
            return;
        };
        let base = self.world.resolve_building_ref(self.units, reference, None);
        if !self.world.building_is_valid(base) {
            output.setobj(None);
            return;
        }
        let state = super::building_state::logic_state(
            self.runtime,
            self.world,
            self.units,
            reference,
        );
        if let Some(LogicState::Message(message)) = state {
            if MessageBuild::readable(base) {
                message.read(position, output);
            } else {
                output.setobj(None);
            }
            return;
        }
        if let Some(LogicState::Canvas(canvas)) = state {
            let definition_guard = self.runtime.definitions[&base.block.object_id()].borrow();
            let LogicDefinition::Canvas(definition) = &*definition_guard else {
                unreachable!()
            };
            if CanvasBuild::readable(base, access) {
                canvas.read_pixel(definition, position, output);
            } else {
                output.setobj(None);
            }
            return;
        }
        if !MemoryBuild::readable(base, self.world.resolve_block(&base.block), access) {
            output.setobj(None);
            return;
        }
        if let Some(current) = &self.current {
            if current.reference == *reference {
                current.read(position, output);
                return;
            }
        }
        match state {
            Some(LogicState::Memory(memory)) => memory.read(position, output),
            Some(LogicState::Processor(processor)) => processor.read(position, output),
            _ => output.setobj(None),
        }
    }
    fn write(&mut self, target: &LogicObject, position: &LVar, value: &LVar, access: LogicAccess) {
        let LogicObject::Building(reference) = target else {
            return;
        };
        let base = self.world.resolve_building_ref(self.units, reference, None);
        if !self.world.building_is_valid(base) {
            return;
        }
        if matches!(
            super::building_state::logic_state(self.runtime, self.world, self.units, reference),
            Some(LogicState::Canvas(_))
        ) {
            if CanvasBuild::writable(base, access) {
                let definition = self.runtime.definitions[&base.block.object_id()].clone();
                let definition_guard = definition.borrow();
                let LogicDefinition::Canvas(definition) = &*definition_guard else {
                    unreachable!()
                };
                let Some(LogicState::Canvas(canvas)) = super::building_state::logic_state_mut(
                    self.runtime,
                    self.world,
                    self.units,
                    reference,
                ) else {
                    unreachable!()
                };
                canvas.write_pixel(definition, position, value);
            }
            return;
        }
        if !MemoryBuild::readable(base, self.world.resolve_block(&base.block), access) {
            return;
        }
        if let Some(current) = &self.current {
            if current.reference == *reference {
                current.write(position, value);
                return;
            }
        }
        match super::building_state::logic_state_mut(
            self.runtime,
            self.world,
            self.units,
            reference,
        ) {
            Some(LogicState::Memory(memory)) => memory.write(position, value),
            Some(LogicState::Processor(processor)) => processor.write(position, value),
            _ => {}
        }
    }
    fn print(&mut self, reference: &BuildingRef, text: &[u16], access: LogicAccess) {
        let base = self.world.resolve_building_ref(self.units, reference, None);
        if !self.world.building_is_valid(base)
            || !MessageBuild::printable(base, self.world.resolve_block(&base.block), access)
        {
            return;
        }
        let definition = self.runtime.definitions.get(&base.block.object_id()).cloned();
        if let (Some(LogicState::Message(message)), Some(LogicDefinition::Message(def))) = (
            super::building_state::logic_state_mut(self.runtime, self.world, self.units, reference),
            definition.as_ref().map(|definition| definition.borrow()).as_deref(),
        ) {
            message.print(text, def);
        }
    }
    fn name(&self, object: &LogicObject) -> Vec<u16> {
        self.runtime.object_name(object, self.world, self.units)
    }
    fn emoji(&self, object: &LogicObject) -> Option<u16> {
        match object {
            LogicObject::Block(reference) => {
                let name = &self.world.resolve_block(reference).name;
                Some(self.frame.services.announcement_text
                    .and_then(|text| text.icons.unicode(name))
                    .map_or(0, |code| code as u16))
            }
            LogicObject::TeamEntry(reference) => {
                let entry = self.world.team_entries.resolve(reference);
                Some(self.frame.services.logic_text.icons.unicode(&entry.name).map_or(0, |code| code as u16))
            }
            LogicObject::Weather(reference) => {
                Some(self.frame.services.announcement_text
                    .and_then(|text| text.icons.unicode(reference.declared_name()))
                    .map_or(0, |code| code as u16))
            }
            LogicObject::UnitType(reference) => {
                let name = &self.units.resolve_unit_type(reference).name;
                Some(self.frame.services.announcement_text
                    .and_then(|text| text.icons.unicode(name))
                    .map_or(0, |code| code as u16))
            }
            LogicObject::Item(reference) | LogicObject::Liquid(reference) | LogicObject::Status(reference) => {
                Some(self.frame.services.logic_text.icons.unicode(reference.declared_name()).map_or(0, |code| code as u16))
            }
            LogicObject::Content { kind, id } if matches!(kind, 7 | 9 | 13) => {
                Some(self.runtime.emoji_codes.get(&(*kind, *id)).copied().unwrap_or(0))
            }
            _ => None,
        }
    }
    fn lookup_content(&self, kind: u8, id: i32) -> Option<LogicObject> {
        self.globals.lookup_content(kind, id)
    }
    fn sense(
        &mut self,
        target: &LogicObject,
        property: &LogicObject,
        output: &mut LVar,
        access: LogicAccess,
    ) -> Result<(), LogicExecutionError> {
        match target {
            LogicObject::Building(reference) if matches!(property, LogicObject::Access(
                LAccess::Controlled | LAccess::CameraX | LAccess::CameraY
                    | LAccess::CameraWidth | LAccess::CameraHeight
            )) => {
                let unit = crate::core::runtime_context::RuntimePlayerUnitResolver::new()
                    .control_block_unit_ref(
                        self.world, self.units, reference, &self.frame.state.rules.borrow(), None, None,
                    )?;
                match unit {
                    Some(unit) if matches!(property, LogicObject::Access(LAccess::Controlled)) => {
                        let controlled = self.units.resolve_ref(self.world, &unit, None).is_player();
                        output.setnum(if controlled { GlobalVars::CTRL_PLAYER as f64 } else { 0.0 });
                    }
                    Some(unit) => crate::logic::unit_sense::sense(
                        self.units, &unit, property, output, self.world, self.frame,
                    ),
                    None => output.setnum(0.0),
                }
            }
            LogicObject::Building(reference) => self.sense_building(reference, property, output, access),
            LogicObject::Block(reference) => {
                let block = self.world.resolve_block(reference);
                if let LogicObject::Item(reference) = property {
                    let amount = if self.frame.state.rules.borrow().infinite_resources {
                        0
                    } else {
                        block.requirements.iter().find_map(|stack| {
                                            let stack = stack.borrow();
                            (stack.item.as_ref() == Some(reference)).then(|| crate::arc::math::Mathf::round(
                                stack.amount as f32 * self.frame.state.rules.borrow().build_cost_multiplier,
                            ))
                        }).unwrap_or(0)
                    };
                    output.setnum(amount as f64);
                    return Ok(());
                }
                let LogicObject::Access(sensor) = property else {
                    output.setnum(f64::NAN);
                    return Ok(());
                };
                if *sensor == LAccess::Name {
                    output.setobj(Some(LogicObject::string(&block.name)));
                    return Ok(());
                }
                output.setnum(match sensor {
                    LAccess::Color => block.map_color.to_double_bits(),
                    LAccess::Health | LAccess::MaxHealth => block.health as f64,
                    LAccess::Armor => block.armor as f64,
                    LAccess::Solid => f64::from(block.solid),
                    LAccess::Size => block.size as f64,
                    LAccess::MemoryCapacity => self.runtime.memory_capacity(reference),
                    LAccess::ItemCapacity => block.item_capacity as f64,
                    LAccess::LiquidCapacity => block.liquid_capacity as f64,
                    LAccess::PowerCapacity => block.cons_power.as_ref()
                        .filter(|consumer| consumer.power().buffered)
                        .map_or(0.0, |consumer| consumer.power().capacity as f64),
                    // getLogicId is an ordinal value query, not body resolution.
                    LAccess::Id => self.globals.lookup_logic_id(ContentType::Block as u8, block.id()) as f64,
                    _ => f64::NAN,
                });
            }
            LogicObject::Bullet(reference) => crate::logic::bullet_sense::sense(
                self.combat, reference, property, output,
            ),
            LogicObject::Unit(reference) => crate::logic::unit_sense::sense(
                self.units,
                reference,
                property,
                output,
                self.world,
                self.frame,
            ),
            LogicObject::Team(id) => {
                sense_content(&Team::all()[*id as usize], property, output, self.globals)
            }
            LogicObject::Item(reference) => sense_content(
                self.world.items.resolve(reference),
                property,
                output,
                self.globals,
            ),
            LogicObject::Liquid(reference) => sense_content(
                self.world.liquids.resolve(reference),
                property,
                output,
                self.globals,
            ),
            LogicObject::UnitType(reference) => {
                sense_content(self.units.resolve_unit_type(reference), property, output, self.globals)
            }
            _ => output.setobj(None),
        }
        Ok(())
    }
}
impl WorldLogicHost<'_, '_, '_> {
    fn sense_building(
        &self,
        reference: &BuildingRef,
        property: &LogicObject,
        output: &mut LVar,
        _access: LogicAccess,
    ) {
        let base = self.world.resolve_building_ref(self.units, reference, None);
        let block = self.world.resolve_block(&base.block);
        let live = self.world.buildings.get(&base.id)
            .is_some_and(|building| building.reference == *reference);
        let payload = if live {
            None
        } else {
            Some(self.world.building_ref_parts(self.units).find_payload(reference).unwrap())
        };
        let logic_state = super::building_state::logic_state(
            self.runtime, self.world, self.units, reference,
        );
        let payload_state = match payload {
            Some(payload) => payload.payloads.as_deref(),
            None => self.world.payloads.states.get(&base.id),
        };
        use crate::world::blocks::distribution::runtime::LogisticsState;
        let logistics_state = match payload {
            Some(payload) => payload.logistics.as_deref(),
            None => self.world.logistics.states.get_ref(reference),
        };
        let production_state = match payload {
            Some(payload) => payload.production.as_deref().map(|payload| &payload.state),
            None => self.world.production.states.get(&base.id),
        };
        let defense_state = match payload {
            Some(payload) => payload.defense.as_deref().and_then(|state| state.defense.as_ref()),
            None => self.world.defense.states.get(&base.id),
        };
        let turret_state = match payload {
            Some(payload) => payload.defense.as_deref().and_then(|state| state.turret.as_ref()),
            None => self.world.defense.turrets.states.get(&base.id),
        };
        use crate::world::blocks::defense::{runtime::DefenseRuntime, turrets::runtime::TurretRuntime};
        use crate::world::blocks::payloads::{
            PayloadContent, PayloadExtraState, runtime::{PayloadDefinition, PayloadState},
        };
        let payload_definition = self.world.payloads.definitions.get(&base.block.object_id()).map(|definition| definition.borrow());
        let unit_payload = match (
            payload_definition.as_deref(),
            payload_state,
        ) {
            (Some(PayloadDefinition::Units(definition)), Some(PayloadState::Units(state))) => {
                Some((definition, state))
            }
            _ => None,
        };
        let payload_sequence = match unit_payload {
            Some((_, state)) => state.get_payloads(),
            None => turret_state.and_then(TurretRuntime::get_payloads_state),
        };
        if let Some(state) = payload_state {
            if let PayloadState::Extra(extra @ PayloadExtraState::Deconstructor(_)) = state {
                let content = match property {
                    LogicObject::Block(block) => Some(PayloadContent::Block(block.clone())),
                    LogicObject::UnitType(unit) => Some(PayloadContent::Unit(unit.clone())),
                    _ => None,
                };
                if let Some(value) = content.as_ref().and_then(|content| {
                    extra.sense_content(content, self.world, self.units)
                }) {
                    output.setnum(value);
                    return;
                }
            }
            let matches = state.payload().is_some_and(|payload| match property {
                LogicObject::Block(block) => payload.building_ref().is_some_and(|build| {
                    self.world.resolve_building_ref(self.units, &build, None).block == *block
                }),
                LogicObject::UnitType(reference) => payload.unit_ref().is_some_and(|unit| {
                    self.units.resolve_ref(self.world, &unit, None).type_ref.as_ref() == Some(reference)
                }),
                _ => false,
            });
            if matches {
                output.setnum(1.0);
                return;
            }
        }
        if let LogicObject::Block(reference) = property {
            output.setnum(payload_sequence.map_or(f64::NAN, |payloads| {
                payloads.get(&PayloadContent::Block(reference.clone())) as f64
            }));
            return;
        }
        if let LogicObject::UnitType(reference) = property {
            output.setnum(match logistics_state {
                Some(LogisticsState::Core(_)) => self.frame.state.teams.get(base.team)
                    .map_or(0.0, |team| team.count_type(reference.id()) as f64),
                _ => payload_sequence.map_or(f64::NAN, |payloads| {
                    payloads.get(&PayloadContent::Unit(reference.clone())) as f64
                }),
            });
            return;
        }
        if let LogicObject::Item(item) = property {
            output.setnum(base.items.as_ref().map_or(f64::NAN, |items| items.get(item) as f64));
            return;
        }
        if let LogicObject::Liquid(liquid) = property {
            output.setnum(base.liquids.as_ref().map_or(f64::NAN, |liquids| liquids.get(liquid) as f64));
            return;
        }
        if let LogicObject::Status(_) | LogicObject::Content { .. } = property {
            output.setnum(f64::NAN);
            return;
        }
        let LogicObject::Access(access) = property else {
            output.setobj(None);
            return;
        };
        let construction = match payload {
            Some(payload) => payload.construction.as_deref(),
            None => self.world.construction.states.get(&base.id),
        };
        if let Some(state) = construction {
            match access {
                LAccess::Progress => output.setnum(state.sensed_progress()),
                LAccess::Breaking => output.setnum(state.sensed_breaking()),
                LAccess::Building => output.setobj(Some(LogicObject::Block(state.current.clone()))),
                _ => {}
            }
            if matches!(access, LAccess::Progress | LAccess::Breaking | LAccess::Building) {
                return;
            }
        }
        if *access == LAccess::Heat && self.world.production.blocks.get(&base.block.object_id())
            .is_some_and(|definition| matches!(&*definition.borrow(),
                crate::world::blocks::production::ProductionBlock::HeatCrafter(_)
                | crate::world::blocks::production::ProductionBlock::HeatProducer(_)
                | crate::world::blocks::production::ProductionBlock::HeatConductor(_)))
        {
            // The same building owns its heat even while carried as a payload.
            let heat = match payload {
                Some(payload) => payload.production.as_deref().unwrap().heat.as_ref().unwrap(),
                None => &self.world.production.heat_states[&base.id],
            };
            output.setnum(heat.heat as f64);
            return;
        }
        if let Some(value) = self.world.production.sense_state(base, production_state, block, *access) {
            output.setnum(value);
            return;
        }
        if let Some((definition, state)) = unit_payload {
            if let crate::logic::senseable::SensedObject::Object(value) =
                definition.sense_object(state, base, self.world, self.units, self.frame.state, *access)
            {
                output.setobj(value);
                return;
            }
            if let Some(value) = definition.sense(block, state, base, self.frame.state, *access) {
                output.setnum(value);
                return;
            }
        }
        match (
            logic_state,
            self.runtime.definitions.get(&base.block.object_id()).map(|definition| definition.borrow()).as_deref(),
        ) {
            (Some(LogicState::Light(light)), _) if *access == LAccess::Color => {
                output.setnum(light.sense_color());
                return;
            }
            (Some(LogicState::Canvas(_)), Some(LogicDefinition::Canvas(definition)))
                if matches!(access, LAccess::DisplayWidth | LAccess::DisplayHeight) =>
            {
                output.setnum(definition.canvas_size as f64);
                return;
            }
            (
                Some(LogicState::TileableDisplay(display)),
                Some(LogicDefinition::TileableDisplay(definition)),
            ) => {
                if *access == LAccess::DisplayWidth {
                    output.setnum(display.display_width(definition));
                    return;
                }
                if *access == LAccess::DisplayHeight {
                    output.setnum(display.display_height(definition));
                    return;
                }
            }
            _ => {}
        }
        if matches!(access, LAccess::BufferSize | LAccess::Operations) {
            if let Some(display) = logic_state.and_then(LogicState::display) {
                let root = super::building_state::logic_state(
                    self.runtime, self.world, self.units, &display.root,
                ).unwrap().display().unwrap();
                output.setnum(if *access == LAccess::BufferSize {
                    root.commands.len() as f64
                } else {
                    root.operations as f64
                });
                return;
            }
        }
        if let Some(state) = payload_state {
            match access {
                LAccess::Progress => {
                    let progress = match (state, payload_definition.as_deref()) {
                        (PayloadState::Producer(state), Some(
                            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_),
                        )) => Some(state.progress),
                        (PayloadState::Extra(state), Some(PayloadDefinition::Extra(definition))) => {
                            state.progress(definition)
                        }
                        _ => None,
                    };
                    if let Some(progress) = progress {
                        output.setnum(progress as f64);
                        return;
                    }
                }
                LAccess::PayloadCount => {
                    output.setnum(
                        payload_sequence.map_or(0.0, |payloads| payloads.total() as f64)
                            + f64::from(state.payload().is_some()),
                    );
                    return;
                }
                LAccess::PayloadType => {
                    output.setobj(state.payload().and_then(|payload| {
                        if let Some(unit) = payload.unit_ref() {
                            self.units.resolve_ref(self.world, &unit, None)
                                .type_ref.clone().map(LogicObject::UnitType)
                        } else {
                            let build = payload.building_ref().unwrap();
                            Some(LogicObject::Block(
                                self.world.resolve_building_ref(self.units, &build, None).block.clone(),
                            ))
                        }
                    }));
                    return;
                }
                _ => {}
            }
        }
        if let Some(value) = self.world.defense.sense_state(base, defense_state, *access) {
            output.setnum(value);
            return;
        }
        if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) = defense_state {
            if matches!(access, LAccess::BuildX | LAccess::BuildY | LAccess::Building | LAccess::Breaking) {
                crate::logic::unit_sense::sense(
                    self.units, &state.unit, property, output, self.world, self.frame,
                );
                return;
            }
        }
        if let Some(value) = logistics_state.and_then(|state| state.reactor_sense(*access))
        {
            output.setnum(value);
            return;
        }
        if let Some(definition) = self.world.defense.turrets.blocks.get(&base.block.object_id()) {
            let definition = definition.borrow();
            let turret = turret_state.unwrap();
            if let Some(value) = TurretRuntime::sense_state(&definition, base, turret, *access) {
                output.setnum(value);
                return;
            }
            match access {
                LAccess::Range => {
                    output.setnum(
                        (turret.range(
                            &definition,
                            base,
                            &self.combat.bullet_types,
                        ) / 8.0) as f64,
                    );
                    return;
                }
                LAccess::CurrentAmmoType => {
                    output.setobj(TurretRuntime::ammo_content_state(&definition, base, turret));
                    return;
                }
                _ => {}
            }
        }
        match access {
            LAccess::Type => {
                output.setobj(Some(LogicObject::Block(base.block.clone())));
                return;
            }
            LAccess::FirstItem => {
                use crate::world::blocks::production::runtime::ProductionState;
                let first = match (production_state, logistics_state) {
                    (Some(ProductionState::Drill { dominant_item, .. }
                        | ProductionState::BurstDrill { dominant_item, .. }), _) => dominant_item.clone(),
                    (_, Some(LogisticsState::Conveyor(belt))) if belt.len > 0 => belt.first_item(),
                    _ => base.items.as_ref().and_then(|items| items.first(&self.world.items)),
                };
                output.setobj(first.map(LogicObject::Item));
                return;
            }
            LAccess::MaxUnits if matches!(logistics_state, Some(LogisticsState::Core(_))) => {
                output.setnum(self.units.unit_payload_cap(self.frame.state, base.team) as f64);
                return;
            }
            LAccess::Config => {
                let value = match payload_state {
                    Some(PayloadState::Router(router)) => router.sorted.as_ref().map(|content| match content {
                        PayloadContent::Block(block) => LogicObject::Block(block.clone()),
                        PayloadContent::Unit(reference) => LogicObject::UnitType(reference.clone()),
                        PayloadContent::Other(key) => LogicObject::Content { kind: key.content_type as u8, id: key.id },
                    }),
                    Some(PayloadState::Extra(PayloadExtraState::Source(source))) => {
                        source.config().as_ref().map(|content| match content {
                            PayloadContent::Block(block) => LogicObject::Block(block.clone()),
                            PayloadContent::Unit(reference) => LogicObject::UnitType(reference.clone()),
                            PayloadContent::Other(key) => LogicObject::Content {
                                kind: key.content_type as u8,
                                id: key.id,
                            },
                        })
                    }
                    Some(PayloadState::Producer(state))
                        if matches!(payload_definition.as_deref(), Some(PayloadDefinition::Constructor(_))) =>
                    {
                        state.recipe.clone().map(LogicObject::Block)
                    }
                    // Block.configSenseable exposes content selections, including a cleared null.
                    _ if self.world.cargo.definitions.contains_key(&base.block.object_id()) => {
                        use crate::world::blocks::units::CargoState;
                        let body = self.world.cargo.state_ref(reference);
                        let body = body.borrow();
                        match &*body {
                            CargoState::UnloadPoint(state) => state.item.clone().map(LogicObject::Item),
                            CargoState::Loader(_) => None,
                        }
                    }
                    _ => match logistics_state {
                        Some(LogisticsState::Sorter(state)) => state.sort_item.clone().map(LogicObject::Item),
                        Some(LogisticsState::DuctRouter(state)) => state.sort_item.clone().map(LogicObject::Item),
                        Some(LogisticsState::StackRouter(state)) => state.router.sort_item.clone().map(LogicObject::Item),
                        Some(LogisticsState::Unloader(state)) => state.sort_item.clone().map(LogicObject::Item),
                        Some(LogisticsState::DirectionalUnloader(state)) => state.unload_item.clone().map(LogicObject::Item),
                        Some(LogisticsState::LandingPad(state)) => state.config.clone().map(LogicObject::Item),
                        Some(LogisticsState::ItemSource(state)) => state.output_item.clone().map(LogicObject::Item),
                        Some(LogisticsState::LiquidSource(state)) => state.source.clone().map(LogicObject::Liquid),
                        _ => None,
                    },
                };
                output.setobj(value);
                return;
            }
            LAccess::PayloadType => {
                output.setobj(None);
                return;
            }
            _ => {}
        }
        let numeric = match access {
            LAccess::X => World::conv(base.x) as f64,
            LAccess::Y => World::conv(base.y) as f64,
            LAccess::Color => {
                let mut color = Team::all()[base.team as usize].color;
                color.a = 1.0;
                color.to_double_bits()
            }
            LAccess::Dead => f64::from(!self.world.building_is_valid(base)),
            LAccess::Solid => f64::from(
                block.solid
                    || DefenseRuntime::check_solid_state(defense_state)
                        .unwrap_or_else(|| base.check_solid()),
            ),
            LAccess::Team => base.team as f64,
            LAccess::Health => base.health as f64,
            LAccess::MaxHealth => base.max_health as f64,
            LAccess::Efficiency => base.efficiency as f64,
            LAccess::Timescale => base.time_scale as f64,
            LAccess::Rotation => base.rotation as f64,
            LAccess::Range => match self.runtime.definitions.get(&base.block.object_id()).map(|definition| definition.borrow()).as_deref() {
                Some(LogicDefinition::Processor(def)) => (def.range / 8.0) as f64,
                _ => 0.0,
            },
            LAccess::TotalItems => base.items.as_ref().map_or(0.0, |m| m.total() as f64),
            LAccess::TotalLiquids => base
                .liquids
                .as_ref()
                .map_or(0.0, |m| m.current_amount() as f64),
            LAccess::TotalPower => match (&base.power, &block.cons_power) {
                (Some(power), Some(consumer)) => {
                    let consumer = consumer.power();
                    (power.status
                        * if consumer.buffered {
                            consumer.capacity
                        } else {
                            1.0
                        }) as f64
                }
                _ => 0.0,
            },
            LAccess::ItemCapacity => match logistics_state {
                Some(LogisticsState::Core(core)) => core.storage_capacity as f64,
                Some(LogisticsState::Storage { linked_core: Some(core) }) => {
                    crate::world::blocks::storage::core_lifecycle::core_state_in_world(
                        self.world, self.units, core,
                    ).storage_capacity as f64
                }
                _ if block.has_items => block.item_capacity as f64,
                _ => 0.0,
            },
            LAccess::Progress => match logistics_state {
                Some(LogisticsState::Conveyor(belt)) => belt.progress(),
                Some(LogisticsState::Duct(duct)) => duct.progress as f64,
                Some(LogisticsState::MassDriver(driver)) => driver.progress() as f64,
                Some(LogisticsState::LaunchPad(state)) => {
                    let definition = self.world.logistics.definitions[&base.block.object_id()].borrow();
                    let crate::world::blocks::distribution::runtime::LogisticsBlock::LaunchPad(config) = &*definition
                    else { unreachable!() };
                    state.progress(config) as f64
                }
                _ => f64::NAN,
            },
            LAccess::LiquidCapacity => {
                if block.has_liquids {
                    block.liquid_capacity as f64
                } else {
                    0.0
                }
            }
            LAccess::PowerCapacity => block.cons_power.as_ref().map_or(0.0, |c| c.power().capacity as f64),
            LAccess::PowerNetIn
            | LAccess::PowerNetOut
            | LAccess::PowerNetStored
            | LAccess::PowerNetCapacity => base.power.as_ref().map_or(0.0, |power| {
                let graph = &self.world.logistics.graphs[&power.graph];
                match access {
                    LAccess::PowerNetIn => (graph.last_scaled_power_in() * 60.0) as f64,
                    LAccess::PowerNetOut => (graph.last_scaled_power_out() * 60.0) as f64,
                    LAccess::PowerNetStored => graph.last_power_stored() as f64,
                    _ => graph.last_capacity() as f64,
                }
            }),
            LAccess::Armor => block.armor as f64,
            LAccess::Enabled => f64::from(base.enabled),
            LAccess::Size => block.size as f64,
            LAccess::PayloadCount => {
                payload_sequence.map_or(0.0, |payloads| payloads.total() as f64)
            }
            LAccess::MemoryCapacity => self.runtime.memory_capacity(&base.block),
            LAccess::BufferSize => match logic_state {
                Some(LogicState::Message(message)) => message.message.len() as f64,
                Some(LogicState::Display(display)) => display.commands.len() as f64,
                _ => f64::NAN,
            },
            LAccess::Operations => match logic_state {
                Some(LogicState::Display(display)) => display.operations as f64,
                _ => f64::NAN,
            },
            LAccess::DisplayWidth | LAccess::DisplayHeight => {
                match self.runtime.definitions.get(&base.block.object_id()).map(|definition| definition.borrow()).as_deref() {
                    Some(LogicDefinition::Display(def)) => def.display_size as f64,
                    _ => f64::NAN,
                }
            }
            _ => f64::NAN,
        };
        output.setnum(numeric);
    }
}
/// Parameter classes registered by the original block configuration handlers.
/// Non-configurable classes are ignored, not converted into a null/clear request.
fn configuration_value(value: Option<&LogicObject>) -> Option<crate::io::type_io::Object> {
    use crate::io::type_io::Object;
    Some(match value {
        None => Object::Null,
        Some(LogicObject::Building(reference)) => Object::Building(reference.clone()),
        Some(LogicObject::Item(reference)) => Object::Item(reference.clone()),
        Some(LogicObject::Liquid(reference)) => Object::Liquid(reference.clone()),
        Some(LogicObject::Block(reference)) => Object::Block(reference.clone()),
        Some(LogicObject::UnitType(reference)) => Object::UnitType(reference.clone()),
        Some(LogicObject::String(text)) => Object::from_utf16(text.to_vec()),
        Some(LogicObject::Boolean(value)) => Object::Boolean(*value),
        Some(LogicObject::Content { kind, id })
            if *kind == ContentType::UnitCommand as u8 => Object::UnitCommand(*id as u16),
        Some(LogicObject::Data(data)) => match &data.0 {
            Object::Integer(value) => Object::Integer(*value),
            Object::Point2(value) => Object::Point2(value.clone()),
            Object::Point2Array(value) => Object::Point2Array(value.clone()),
            Object::Ints(value) => Object::Ints(value.clone()),
            Object::Bytes(value) => Object::Bytes(value.clone()),
            Object::UnitCommand(value) => Object::UnitCommand(*value),
            _ => return None,
        },
        _ => return None,
    })
}

fn sense_content(
    content: &impl Senseable,
    property: &LogicObject,
    output: &mut LVar,
    globals: &GlobalVars,
) {
    if let Some(key) = property.content_key() {
        output.setnum(content.sense_content(key.content_type as u8, key.id));
        return;
    }
    let LogicObject::Access(access) = property else {
        output.setobj(None);
        return;
    };
    match content.sense_object(*access) {
        crate::logic::senseable::SensedObject::NoSensed => {
            output.setnum(content.sense(*access, globals))
        }
        crate::logic::senseable::SensedObject::Object(value) => output.setobj(value),
    }
}
