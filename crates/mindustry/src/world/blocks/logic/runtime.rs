// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/ConstructBlock.java
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadDeconstructor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/power/LightBlock.java
use super::{
    CanvasBlock, CanvasBuild, LogicBlock, LogicBuild, LogicDisplay, LogicDisplayBuild, MemoryBlock,
    MemoryBuild, MessageBlock, MessageBuild, TileableLogicDisplay, TileableLogicDisplayBuild,
};
use crate::game::objective_markers::TextureReference;
use crate::world::blocks::distribution::runtime::{LogisticsBlock, LogisticsState};
use crate::world::blocks::payloads::PayloadExtraState;
use crate::{
    ContentId, EntityId, TeamId,
    content::ContentRegistry,
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, ContentType},
    entities::unit_world::UnitWorld,
    game::{GameState, Rules, Team},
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
    pub client_control: crate::logic::global_vars::ClientControl,
    pub registry: ContentRegistry,
    pub rendering: LogicRendering,
    pub net_client: bool,
    pub rules: Rules,
    pub delta: f32,
    pub unit_cache: HashMap<(crate::TeamId, ContentId), Vec<crate::entities::unit_ref::UnitRef>>,
    pub unit_timeouts: HashMap<EntityId, f32>,
    /// During the unit and payload passes this slot owns Logic.weather. A
    /// carried world processor reads and mutates that same weather group.
    pub(crate) payload_weather: crate::entities::WeatherWorld,
    pub displays: Vec<EntityId>,
    /// Client presentation state written by privileged cutscene instructions.
    pub cutscene: LogicCutsceneState,
    /// Last logic music request, consumed by the desktop audio update.
    pub music_requests: Vec<(String, bool)>,
}
#[derive(Clone, Copy, Debug)]
pub struct LogicCutsceneState {
    pub active: bool,
    pub pan: [f32; 2],
    pub speed: f32,
    pub zoom: f32,
    pub hide_hud: bool,
}
impl Default for LogicCutsceneState {
    fn default() -> Self {
        Self {
            active: false,
            pan: [0.0, 0.0],
            speed: 0.1,
            zoom: -1.0,
            hide_hud: false,
        }
    }
}
impl LogicCutsceneState {
    fn apply(
        &mut self,
        action: crate::logic::CutsceneAction,
        params: &[VarRef; 4],
        events: &mut Vec<crate::entities::CombatEvent>,
    ) {
        use crate::logic::CutsceneAction;
        // Only the two getters write p1. Other operands may share the same LVar.
        let [p1, p2, p3, _] = params;
        match action {
            CutsceneAction::Active => p1.borrow_mut().setbool(self.active),
            CutsceneAction::Pan => {
                self.active = true;
                self.pan = [p1.borrow().numf_world(), p2.borrow().numf_world()];
                self.speed = p3.borrow().numf();
            }
            CutsceneAction::Zoom => {
                self.active = true;
                self.zoom = crate::arc::math::Mathf::clamp(p1.borrow().numf());
            }
            CutsceneAction::Stop => self.active = false,
            CutsceneAction::Shake => events.push(crate::entities::CombatEvent::ShakeGlobal {
                intensity: p1.borrow().numf(),
                duration: p2.borrow().numf() * 60.0,
            }),
            CutsceneAction::GetHud => p1.borrow_mut().setbool(!self.hide_hud),
            CutsceneAction::SetHud => self.hide_hud = !p1.borrow().bool(),
        }
    }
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
            client_control: Default::default(),
            registry: ContentRegistry::new(),
            rendering: LogicRendering::Headless,
            net_client: false,
            rules: Rules::default(),
            delta: 1.0,
            unit_cache: HashMap::new(),
            unit_timeouts: HashMap::new(),
            payload_weather: Default::default(),
            displays: Vec::new(),
            cutscene: LogicCutsceneState::default(),
            music_requests: Vec::new(),
        }
    }
}
impl LogicRuntime {
    pub(crate) fn update_globals(
        &mut self,
        width: i32,
        height: i32,
        state: &GameState,
        players: &crate::entities::PlayerWorld,
        services: &crate::core::runtime_context::RuntimeServices<'_>,
    ) {
        self.net_client = services.net.client();
        self.globals.update(
            state,
            width,
            height,
            self.net_client,
            services.local_player_id.map(|id| players.player(id)),
            &self.client_control,
        );
    }
    /// LogicFilter's source-phase execution, borrowing the same application
    /// services as the enclosing save/map load. Restore the runtime on errors.
    pub fn run_map_filter(
        filter: &crate::maps::filters::logic_filter::LogicFilter,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        weather: &mut crate::entities::WeatherWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> Result<Option<crate::logic::LExecutor>, crate::logic::LogicError> {
        let mut runtime = std::mem::take(&mut world.processors);
        runtime.update_globals(
            world.width(),
            world.height(),
            frame.state,
            frame.players,
            frame.services,
        );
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
                weather,
            };
            filter.apply(&globals, &mut host, delta)
        };
        world.processors = runtime;
        result
    }
    pub fn handles_building_draw(&self, block: &ContentRef) -> bool {
        matches!(
            self.definitions
                .get(&block.object_id())
                .map(|definition| definition.borrow())
                .as_deref(),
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
            LogicObject::Access(access) => access.name(),
            LogicObject::Team(id) => &Team::all()[*id as usize].name,
            LogicObject::Building(reference) => {
                let base = world.resolve_building_ref(units, reference, None);
                world.resolve_block(&base.block).name.as_str()
            }
            LogicObject::Unit(reference) => units
                .unit_type(units.resolve_ref(world, reference, None).type_id)
                .name
                .as_str(),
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
    // MemoryBlock.sense and MemoryBuild.sense read the enclosing definition,
    // while actual read/write bounds stay tied to the allocated memory arrays.
    pub(crate) fn memory_capacity(&self, block: &ContentRef) -> f64 {
        match self
            .definitions
            .get(&block.object_id())
            .map(|definition| definition.borrow())
            .as_deref()
        {
            Some(LogicDefinition::Memory(definition)) => definition.memory_capacity as f64,
            _ => f64::NAN,
        }
    }
    /// Concrete LogicBlock-family Bullet collision overrides. A missing return
    /// value means this family does not override Building.collide.
    pub fn building_collides(&self, block: &Block) -> Option<bool> {
        match self
            .definitions
            .get(&block.reference().object_id())
            .map(|definition| definition.borrow())
            .as_deref()
        {
            Some(LogicDefinition::Processor(_)) => Some(!block.privileged || block.destructible),
            Some(LogicDefinition::Memory(_) | LogicDefinition::Message(_)) => {
                Some(!block.privileged)
            }
            _ if block.switch.is_some() => Some(!block.privileged),
            _ => None,
        }
    }
    /// Moves the exact subclass state with the building payload. Display
    /// membership is detached just as LogicDisplayBuild.remove(), not serialized.
    pub fn take_payload_state(&mut self, id: EntityId) -> Option<LogicState> {
        let mut state = self.states.remove(&id)?;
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
        match &mut state {
            LogicState::Display(display) => display.remove_buffer(),
            LogicState::Canvas(canvas) => canvas.remove(),
            LogicState::TileableDisplay(display) => display.remove(),
            _ => {}
        }
        Some(state)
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
        &mut self,
        building: &mut crate::world::Building,
        block: &Block,
        input: &mut crate::io::data::Reads<R>,
        revision: i8,
    ) -> std::io::Result<bool> {
        if block.subclass.as_deref() == Some("SwitchBlock") {
            super::SwitchBlock::read_saved(building, input, revision as u8)?;
            return Ok(true);
        }
        if !self
            .definitions
            .contains_key(&block.reference().object_id())
        {
            return Ok(false);
        }
        if !self.states.contains_key(&building.id) {
            self.created(&building.object_ref(), &building.block, block.privileged);
        }
        self.states.get_mut(&building.id).unwrap().read_saved(
            &self.definitions[&block.reference().object_id()].borrow(),
            block,
            input,
            revision as u8,
        )?;
        Ok(true)
    }
    pub fn after_read_all(
        &mut self,
        world: &World,
        rules: &Rules,
        content: &impl Fn(ContentType, ContentId) -> Option<ContentId>,
        unit_exists: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> std::io::Result<()> {
        self.rules = rules.clone();
        for (&id, state) in &mut self.states {
            let base = &world.buildings[&id];
            match state {
                LogicState::Memory(memory) => memory.finish_read(
                    content,
                    &|id| content(ContentType::Block, id).map(|id| world.block_ref(id)),
                    &|pos| world.build_at(pos).map(crate::world::Building::object_ref),
                    unit_exists,
                ),
                LogicState::Processor(processor) => {
                    let definition_guard = self.definitions[&base.block.object_id()].borrow();
                    let LogicDefinition::Processor(def) = &*definition_guard else {
                        unreachable!()
                    };
                    processor
                        .finish_read(def, base, world, rules, &self.globals, content, unit_exists)
                        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
                }
                _ => {}
            }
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
    ) {
        let base = &world.buildings[&id];
        let own = world.resolve_block(&base.block);
        if !LogicBlock::accessible(own, rules) {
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
        let (target_reference, target_x, target_y, target_block, base_reference) = (
            target.object_ref(),
            target.tile_x(),
            target.tile_y(),
            target.block.clone(),
            base.object_ref(),
        );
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
            let target = world
                .buildings
                .get_mut(&target_reference.current_id())
                .unwrap();
            if auto_reset && target.last_disabler.as_ref() == Some(&base_reference) {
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
    pub fn configure_tag(&mut self, id: EntityId, tag: &str, world: &World, rules: &Rules) {
        let base = &world.buildings[&id];
        let block = world.resolve_block(&base.block);
        if !LogicBlock::accessible(block, rules)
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
    pub fn register(&mut self, block: &ContentRef, definition: LogicDefinition) {
        self.definitions.insert(
            block.object_id(),
            Definition::new(block.clone(), definition),
        );
    }
    pub fn register_blocks(
        &mut self,
        blocks: &BlockStore,
        registry: &ContentRegistry,
        units: Option<&UnitWorld>,
    ) {
        self.registry = registry.clone();
        if let Some(units) = units {
            // Base content publishes names before UnitTypes.load. Withdraw only
            // provisional unit bindings, never a same-named sensor or block.
            for unit in units.unit_types.values().filter(|unit| unit.internal) {
                let symbol = format!("@{}", unit.name);
                let value = LogicObject::Content {
                    kind: ContentType::Unit as u8,
                    id: unit.id,
                };
                if self
                    .globals
                    .vars
                    .get(&symbol)
                    .is_some_and(|var| var.borrow().obj() == Some(&value))
                {
                    self.globals.vars.remove(&symbol);
                }
            }
        }
        self.globals
            .register_content(registry, blocks, |kind, id| match kind {
                ContentType::Unit => units.is_none_or(|units| !units.unit_type(id).internal),
                ContentType::Block => blocks[id as usize].legacy.is_none(),
                _ => true,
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
        let state =
            definition
                .borrow()
                .new_saved_state(reference.clone(), privileged, &self.globals);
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
        self.unit_cache.clear();
        for team in 0..256 {
            if let Some(data) = state.teams.get(team as u8) {
                for (kind, sequence) in &data.units_by_type {
                    self.unit_cache
                        .insert((team as u8, *kind), sequence.clone());
                }
            }
        }
        for base in world.buildings.values() {
            if self.definitions.contains_key(&base.block.object_id())
                && !self.states.contains_key(&base.id)
            {
                self.created(
                    &base.object_ref(),
                    &base.block,
                    world.resolve_block(&base.block).privileged,
                );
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
        weather: &mut crate::entities::WeatherWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> Result<(), LogicExecutionError> {
        self.update_globals(
            world.width(),
            world.height(),
            frame.state,
            frame.players,
            frame.services,
        );
        self.begin_update(world, units, frame.state);
        let ids: Vec<_> = self.states.keys().copied().collect();
        for id in ids {
            self.update_one(world, units, combat, weather, frame, id, delta)?;
        }
        Ok(())
    }
    pub fn update_one(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        weather: &mut crate::entities::WeatherWorld,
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
                let building = &world.buildings[&id];
                light.update(building, delta);
                if light.minimap_dirty && let Some(minimap) = frame.services.minimap.as_deref_mut() {
                    minimap.update_tile(
                        world,
                        world.resolve_tile(building.tile_ref()),
                        frame.state.is_game(),
                    );
                    light.minimap_dirty = false;
                }
                return Ok(());
            }
            Some(LogicState::TileableDisplay(_)) => {
                self.update_tileable(id, world, units);
                return Ok(());
            }
            _ => {}
        }
        if !matches!(self.states.get(&id), Some(LogicState::Processor(_))) {
            return Ok(());
        }
        let LogicState::Processor(mut processor) = self.states.remove(&id).unwrap() else {
            unreachable!()
        };
        let building_reference = world.buildings[&id].object_ref();
        let result = self.run_processor(
            world, units, combat, weather, frame, &building_reference, &mut processor, delta,
        );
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

    /// BuildPayload.update leases the original receiver in the reference
    /// store. Only the processor state is moved out while executing its code.
    pub fn update_processor_payload(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
    ) -> Result<(), LogicExecutionError> {
        let mut state = world
            .building_ref_parts_mut(units)
            .find_payload(receiver, None, None)
            .unwrap()
            .logic
            .take()
            .unwrap();
        let LogicState::Processor(processor) = &mut *state else {
            unreachable!()
        };
        let mut runtime = std::mem::take(&mut world.processors);
        let mut weather = std::mem::take(&mut runtime.payload_weather);
        runtime.delta = delta;
        let result = runtime.run_processor(
            world, units, combat, &mut weather, frame, receiver, processor, delta,
        );
        runtime.payload_weather = weather;
        world.processors = runtime;
        world
            .building_ref_parts_mut(units)
            .find_payload(receiver, None, None)
            .unwrap()
            .logic = Some(state);
        result
    }

    fn run_processor(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        weather: &mut crate::entities::WeatherWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building_reference: &BuildingRef,
        processor: &mut LogicBuild,
        delta: f32,
    ) -> Result<(), LogicExecutionError> {
        let base = world.resolve_building_ref(units, building_reference, None);
        let definition = self.definitions[&base.block.object_id()].clone();
        let (current, max_instruction_scale) = {
            let definition = definition.borrow();
            let LogicDefinition::Processor(definition) = &*definition else {
                unreachable!()
            };
            processor
                .finish_read(
                    definition,
                    base,
                    world,
                    &frame.state.rules,
                    &self.globals,
                    &|kind, id| frame.services.registry.name(kind, id).map(|_| id),
                    &|id| units.unit_ref(id),
                )
                .map_err(std::io::Error::other)?;
            processor.executor.team = base.team;
            processor.refresh_links(definition, base, world, units, &frame.state.rules);
            (
                ProcessorView::from_processor(
                    building_reference.clone(),
                    processor,
                    definition,
                    world.resolve_block(&base.block).privileged,
                ),
                definition.max_instruction_scale,
            )
        };
        let enabled = base.enabled;
        if (frame.state.rules.disable_world_processors && processor.executor.privileged)
            || !enabled
            || !processor.executor.initialized()
        {
            return Ok(());
        }
        let globals = self.globals.clone();
        let mut host = WorldLogicHost {
            world,
            units,
            combat,
            frame,
            runtime: self,
            globals: &globals,
            current: Some(current),
            weather,
        };
        // Definition and Building borrows end before running any instruction.
        // The post-instruction edelta reads the same original Building object.
        processor.accumulator = processor
            .accumulator
            .min((max_instruction_scale * processor.ipt) as f32);
        while processor.accumulator >= 1.0 {
            processor.executor.run_once(&mut host, delta)?;
            if let Some(rate) = processor.executor.rate_change.take() {
                processor.ipt = rate;
            }
            if processor.executor.yield_now {
                processor.executor.yield_now = false;
                break;
            }
            processor.accumulator -= 1.0;
        }
        let base = host.world.resolve_building_ref(host.units, building_reference, None);
        processor.accumulator += base.edelta(delta) * processor.ipt as f32;
        Ok(())
    }
}
pub struct ProcessorView {
    pub reference: BuildingRef,
    pub vars: Vec<VarRef>,
    pub links: Vec<Option<BuildingRef>>,
    pub named_links: HashMap<String, Option<BuildingRef>>,
    pub max_instruction_rate: i32,
}
impl ProcessorView {
    fn from_processor(
        reference: BuildingRef,
        processor: &LogicBuild,
        definition: &LogicBlock,
        privileged: bool,
    ) -> Self {
        Self {
            reference,
            vars: processor.executor.vars.clone(),
            links: processor.executor.links.clone(),
            named_links: processor
                .links
                .iter()
                .filter(|link| link.name.as_bytes().last().is_some_and(u8::is_ascii_digit))
                .map(|link| {
                    // optionalLink indexes all names first, then tests the last
                    // matching link. An invalid duplicate hides an earlier one.
                    let target = if link.valid { link.last_build.clone() } else { None };
                    (link.name.clone(), target)
                })
                .collect(),
            max_instruction_rate: if privileged {
                definition.max_instructions_per_tick
            } else {
                definition.instructions_per_tick
            },
        }
    }
    fn read(&self, position: &LVar, output: &mut LVar) {
        if let Some(LogicObject::String(name)) = position.obj() {
            let name = String::from_utf16_lossy(name);
            if let Some(var) = self.vars.iter().find(|v| v.borrow().name == name) {
                if !output.constant {
                    output.set(&var.borrow());
                }
            } else {
                output.setobj(
                    self.named_links
                        .get(name.as_str())
                        .cloned()
                        .flatten()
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
    pub current: Option<ProcessorView>,
    /// Processors, filters and objective scripts all use Logic's weather group.
    pub weather: &'a mut crate::entities::WeatherWorld,
}

/// Applies the authoritative body of `LExecutor.logicExplosion` at the
/// receiving side. The RPC wrapper and the local logic instruction both use
/// this same body so network delivery does not create a second simulation
/// implementation.
pub fn logic_explosion_body(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    team: Option<TeamId>,
    x: f32,
    y: f32,
    radius: f32,
    damage: f32,
    air: bool,
    ground: bool,
    pierce: bool,
    effect: bool,
) -> Result<(), LogicExecutionError> {
    if damage < 0.0 {
        return Ok(());
    }
    combat.damage_area_with(
        world,
        &mut crate::entities::UnitCombatAccess::new(units),
        team,
        x,
        y,
        radius,
        damage,
        pierce,
        air,
        ground,
        frame,
    )?;
    if effect {
        let (name, rotation) = if pierce {
            ("spawnShockwave", radius / crate::world::TILE_SIZE)
        } else {
            ("dynamicExplosion", radius / (crate::world::TILE_SIZE * 8.0))
        };
        frame.emit_plain_effect(
            &world.timers,
            name,
            x,
            y,
            rotation,
            crate::arc::graphics::Color::WHITE,
        );
    }
    Ok(())
}

// LExecutor.SetRuleI writes the underlying sets directly, even in whitelist mode.
// PlacementFragment.rebuild reads these live sets each desktop input update.
fn set_content_ban(rules: &mut Rules, content: Option<&LogicObject>, ban: bool) {
    match content {
        Some(LogicObject::Block(block)) => {
            if ban {
                rules.banned_blocks.insert(block.clone());
            } else {
                rules.banned_blocks.remove(block);
            }
        }
        Some(LogicObject::Content { kind, id }) if *kind == ContentType::Unit as u8 => {
            if ban {
                rules.banned_units.insert(*id);
            } else {
                rules.banned_units.remove(id);
            }
        }
        _ => {}
    }
}

// LExecutor.MakeMarkerI and MapObjectives.registerMarker/registerLegacyMarker.
fn make_marker(
    markers: &mut crate::game::MapMarkers,
    kind: &str,
    id: i32,
    x: f64,
    y: f64,
    replace: bool,
) {
    use crate::game::{MarkerKind, ObjectiveMarker};
    if markers.size() >= 20_000 || (!replace && markers.has(id)) {
        return;
    }
    let kind = match kind {
        "shapeText" | "ShapeText" => MarkerKind::ShapeText(Default::default()),
        "point" | "Point" | "minimap" | "Minimap" => MarkerKind::Point(Default::default()),
        "shape" | "Shape" => MarkerKind::Shape(Default::default()),
        "text" | "Text" => MarkerKind::Text(Default::default()),
        "line" | "Line" => MarkerKind::Line(Default::default()),
        "texture" | "Texture" => MarkerKind::Texture(Default::default()),
        "quad" | "Quad" => MarkerKind::Quad(Default::default()),
        "light" | "Light" => MarkerKind::Light(Default::default()),
        _ => return,
    };
    let mut marker = ObjectiveMarker::new(kind);
    marker.control(crate::logic::LMarkerControl::Pos, x, y, 0.0);
    markers.add(id, marker);
}

struct LogicLocale<'a> {
    locale: &'a str,
    bundle: Option<&'a crate::ui::Bundle>,
    mobile: bool,
}

impl<'a> LogicLocale<'a> {
    fn new(
        services: &'a crate::core::runtime_context::RuntimeServices<'_>,
        globals: &GlobalVars,
    ) -> Self {
        let bundle = services
            .announcement_text
            .map(|source| source.bundle)
            .or(services.script_bundle);
        let configured = services.settings.get_string_or("locale", "default");
        let language = bundle.map_or("en", |bundle| bundle.locale().split('_').next().unwrap());
        Self {
            locale: crate::type_::MapLocales::current_locale(configured, language),
            bundle,
            mobile: globals.vars["@clientMobile"].borrow().bool(),
        }
    }

    // MapObjectives.fetchText considers the bundle's mobile key only after both
    // map keys. LocalePrintI checks the mobile key only in the map.
    fn property(&self, locales: &crate::type_::MapLocales, key: &str, marker: bool) -> String {
        if self.mobile {
            let mobile_key = format!("{key}.mobile");
            if locales.contains_property(self.locale, &mobile_key) {
                return locales.get_with_bundle(self.locale, &mobile_key, self.bundle);
            }
            if marker && !locales.contains_property(self.locale, key) {
                if let Some(value) = self.bundle.and_then(|bundle| bundle.get(&mobile_key)) {
                    return value.to_owned();
                }
            }
        }
        locales.get_with_bundle(self.locale, key, self.bundle)
    }
}

// LExecutor.updateMarkerText and SetMarkerI share ObjectiveMarker.fetchText.
pub(crate) fn update_marker_text(
    state: &mut GameState,
    services: &crate::core::runtime_context::RuntimeServices<'_>,
    globals: &GlobalVars,
    id: i32,
    text: String,
    fetch: bool,
) {
    if let Some(marker) = state.markers.get_mut(id) {
        marker.set_text(text, fetch, |value| {
            let fetched = if let Some(key) = value.strip_prefix('@') {
                LogicLocale::new(services, globals).property(&state.map_locales, key, true)
            } else {
                value.to_owned()
            };
            match services.announcement_text {
                Some(source) => crate::ui::format::format_icons(&fetched, source.icons),
                None => fetched,
            }
        });
    }
}

pub(crate) fn marker_texture(object: Option<&LogicObject>) -> TextureReference {
    use crate::ctype::{ContentKey, ContentValue};
    match object {
        Some(LogicObject::String(value)) => {
            TextureReference::String(String::from_utf16_lossy(value))
        }
        Some(LogicObject::Block(reference)) => {
            TextureReference::Content(ContentValue::Block(reference.clone()))
        }
        Some(LogicObject::Building(reference)) => TextureReference::Building(reference.clone()),
        Some(LogicObject::Content { kind, id }) => {
            TextureReference::Content(ContentValue::Other(ContentKey {
                content_type: ContentType::ALL[*kind as usize],
                id: *id,
            }))
        }
        _ => TextureReference::None,
    }
}

pub(crate) fn set_objective_flag(rules: &mut Rules, flag: &str, add: bool) {
    if add {
        rules.objective_flags.insert(flag.to_owned());
    } else {
        rules.objective_flags.remove(flag);
    }
}

// UnitComp.setProp(payloadType) creates detached objects. This is not a
// pickup from the map: no placement, team-count, spawn or pickup event.
fn set_payload_type(
    world: &mut World,
    units: &mut UnitWorld,
    rules: &Rules,
    receiver: &crate::entities::UnitRef,
    value: Option<&LogicObject>,
) -> std::io::Result<()> {
    use crate::world::blocks::payloads::{BuildPayload, Payload, UnitPayload};
    let carrier = units.resolve_ref(world, receiver, None);
    if !carrier.is_payload_carrier() {
        return Ok(());
    }
    let team = carrier.team;
    let definition = units.unit_type_ref(carrier.type_id);
    let payload = match value {
        Some(LogicObject::Block(block)) if world.resolve_block(block).synthetic() => {
            // The block's constructor runs before canPickup, even if the
            // carrier is full. Use its own state, not a tile at (0, 0).
            let build = BuildPayload::create(world, units, block, team);
            if !units
                .resolve_ref(world, receiver, None)
                .can_pickup_building_state(
                    &definition,
                    world,
                    &build.build,
                    build.logistics.as_deref(),
                )
            {
                world.retain_removed_building(build);
                return Ok(());
            }
            Payload::Build(build)
        }
        Some(LogicObject::Content { kind, id }) if *kind == ContentType::Unit as u8 => {
            let newborn = units.create_detached(*id, team, rules, world)?;
            let carrier = units.resolve_ref(world, receiver, None);
            if !units.can_pickup_unit_payload(world, carrier, &definition, &newborn.unit) {
                return Ok(());
            }
            Payload::Unit(UnitPayload::from_detached(newborn))
        }
        None => {
            if let Some(last) = units.resolve_ref_mut(world, receiver, None).payloads.pop() {
                units.retire_payload(world, last);
            }
            return Ok(());
        }
        _ => return Ok(()),
    };
    units
        .resolve_ref_mut(world, receiver, None)
        .add_payload(payload);
    Ok(())
}

// QueryI intersects each team tree before filtering the combined, unordered
// Seq. Arc's iterator removes a failing entry by swapping in the last entry.
fn query_objects<T>(
    teams: &[TeamId],
    shape: crate::logic::QueryShape,
    mut intersect: impl FnMut(TeamId) -> Vec<T>,
    within: impl Fn(&T) -> bool,
) -> Vec<T> {
    let mut objects = Vec::new();
    for &team in teams {
        objects.extend(intersect(team));
    }
    if shape == crate::logic::QueryShape::Circle {
        let mut index = 0;
        while index < objects.len() {
            if within(&objects[index]) {
                index += 1;
            } else {
                objects.swap_remove(index);
            }
        }
    }
    objects
}

impl LogicHost for WorldLogicHost<'_, '_, '_> {
    fn query(
        &mut self,
        shape: crate::logic::QueryShape,
        kind: crate::logic::QueryType,
        team: &VarRef,
        x: &VarRef,
        y: &VarRef,
        w: &VarRef,
        h: &VarRef,
    ) -> Vec<LogicObject> {
        let team = team.borrow().team();
        let x = x.borrow().numf_world();
        let y = y.borrow().numf_world();
        let w = w.borrow().numf_world();
        let h = h.borrow().numf_world();
        let rect = match shape {
            crate::logic::QueryShape::Circle => {
                crate::arc::math::Rect::new(x - w, y - w, w * 2.0, w * 2.0)
            }
            crate::logic::QueryShape::Rect => crate::arc::math::Rect::new(x, y, w, h),
        };
        let teams = team.as_ref().map_or(
            self.frame.state.teams.present.as_slice(),
            std::slice::from_ref,
        );
        match kind {
            crate::logic::QueryType::Unit => query_objects(
                teams,
                shape,
                |team| self.units.units_in_rect(self.world, Some(team), rect),
                |reference| {
                    let unit = self.units.resolve_ref(self.world, reference, None);
                    crate::arc::math::Mathf::within(unit.x, unit.y, x, y, w + unit.hit_size / 2.0)
                },
            )
            .into_iter()
            .map(LogicObject::Unit)
            .collect(),
            crate::logic::QueryType::Building => query_objects(
                teams,
                shape,
                |team| {
                    self.world
                        .block_indexer
                        .intersect_team_buildings(self.world, team, rect)
                },
                |reference| {
                    let building = self.world.resolve_building_ref(self.units, reference, None);
                    let size = self.world.resolve_block(&building.block).size as f32
                        * crate::world::TILE_SIZE;
                    crate::arc::math::Mathf::within(building.x, building.y, x, y, w + size / 2.0)
                },
            )
            .into_iter()
            .map(LogicObject::Building)
            .collect(),
            crate::logic::QueryType::Bullet => Vec::new(),
        }
    }
    fn spawn(
        &mut self,
        unit_type: &VarRef,
        x: &VarRef,
        y: &VarRef,
        rotation: &VarRef,
        team: &VarRef,
        effect: &VarRef,
    ) -> Result<Option<LogicObject>, LogicExecutionError> {
        if self.frame.services.net.client() {
            return Ok(None);
        }
        let Some(LogicObject::Content { kind, id }) = unit_type.borrow().obj().cloned() else {
            return Ok(None);
        };
        if kind != ContentType::Unit as u8 {
            return Ok(None);
        }
        // SpawnUnitI requires a concrete Team.  A null/object value that is
        // not a team rejects the instruction and leaves its result untouched.
        let Some(team) = team.borrow().team() else {
            return Ok(None);
        };
        let definition = self.units.unit_type(id);
        if definition.internal
            || !self
                .units
                .can_create_payload_unit(self.frame.state, team, id)
        {
            return Ok(None);
        }
        let x = x.borrow().numf_world() + self.world.rng.range(0.01);
        let y = y.borrow().numf_world() + self.world.rng.range(0.01);
        let rotation = rotation.borrow().numf();
        let mut context = crate::entities::unit_creation::UnitCreateContext {
            world: self.world,
            frame: self.frame,
        };
        let reference = self
            .units
            .spawn_ref(id, team, x, y, rotation, &mut context)?;
        let show_effect = effect.borrow().bool();
        if show_effect {
            let wave_team = context.frame.state.rules.wave_team;
            self.units.apply_status_ref(
                context.world,
                &reference,
                crate::content::StatusEffects::UNMOVING,
                30.0,
                wave_team,
                None,
                context.frame,
            );
            self.units.apply_status_ref(
                context.world,
                &reference,
                crate::content::StatusEffects::INVINCIBLE,
                60.0,
                wave_team,
                None,
                context.frame,
            );
        }
        let definition = self.units.unit_type_ref(id);
        self.units
            .with_unit_ref_mut(context.world, &reference, |unit, world| {
                unit.unloaded(&definition, &mut world.rng);
            });
        let mut event = crate::game::event_type::UnitSpawnEvent {
            unit: reference.clone(),
        };
        context
            .frame
            .fire_event(context.world, self.units, &mut event, None, None)?;
        if show_effect {
            crate::ai::WaveSpawner::call_spawn_effect(self.units, &reference, &mut context)?;
        }
        Ok(Some(LogicObject::Unit(reference)))
    }
    fn weather_sense(
        &mut self,
        result: &VarRef,
        weather: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        let active = match weather.borrow().obj() {
            Some(LogicObject::Content { kind, id })
                if *kind == ContentType::Weather as u8 && *id >= 0 =>
            {
                self.weather.is_active(*id)
            }
            _ => false,
        };
        result.borrow_mut().setbool(active);
        Ok(())
    }
    fn weather_set(&mut self, weather: &VarRef, state: &VarRef) -> Result<(), LogicExecutionError> {
        use crate::entities::comp::WeatherState;
        // Only Call.createWeather is server-only. Existing instances are
        // refreshed or faded by SetWeatherI on every peer.
        let Some(LogicObject::Content { kind, id }) = weather.borrow().obj().cloned() else {
            return Ok(());
        };
        if kind != ContentType::Weather as u8 || id < 0 {
            return Ok(());
        }
        let enabled = state.borrow().bool();
        if let Some(instance_id) = self.weather.instance(id).map(|instance| instance.id) {
            let instance = self.weather.states.get_mut(&instance_id).unwrap();
            if enabled || instance.life > WeatherState::FADE_TIME {
                instance.life = WeatherState::FADE_TIME;
            }
        } else if enabled {
            let mut wind = crate::arc::math::Vec2::ZERO;
            wind.set_to_random_direction(&mut self.world.rng);
            let duration = WeatherState::FADE_TIME;
            crate::net::call::create_weather(
                self.frame.services.net,
                id,
                1.0,
                duration,
                wind.x,
                wind.y,
                || {
                    self.weather
                        .create_weather(self.world, id, 1.0, duration, wind);
                    Ok(())
                },
            )?;
        }
        Ok(())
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
        let damage = damage.borrow().numf();
        let team = team.borrow().team();
        let x = x.borrow().numf_world();
        let y = y.borrow().numf_world();
        let radius = radius.borrow().numf().min(100.0) * crate::world::TILE_SIZE;
        let air = air.borrow().bool();
        let ground = ground.borrow().bool();
        let pierce = pierce.borrow().bool();
        crate::world::blocks::logic::runtime::logic_explosion_body(
            self.world,
            self.units,
            self.combat,
            self.frame,
            team,
            x,
            y,
            radius,
            damage,
            air,
            ground,
            pierce,
            effect.borrow().bool(),
        )?;
        crate::net::call::logic_explosion(
            self.frame.services.net,
            team,
            x,
            y,
            radius,
            damage,
            air,
            ground,
            pierce,
            effect.borrow().bool(),
            || Ok(()),
        )?;
        Ok(())
    }
    fn spawn_bullet(
        &mut self,
        result: &VarRef,
        from: &VarRef,
        index: &VarRef,
        x: &VarRef,
        y: &VarRef,
        rotation: &VarRef,
        team: &VarRef,
        owner: &VarRef,
        damage: &VarRef,
        velocity_scale: &VarRef,
        lifetime_scale: &VarRef,
        aim_x: &VarRef,
        aim_y: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        use crate::world::blocks::defense::turrets::TurretDefinition;
        let from = from.borrow().obj().cloned();
        let weapon = index.borrow().obj().cloned();
        let weapon_index = index.borrow().numi();
        let bullet_type = match from {
            Some(LogicObject::Content { kind, id }) if kind == ContentType::Unit as u8 => self
                .units
                .unit_type(id)
                .weapons
                .get(weapon_index as usize)
                .map(|weapon| weapon.bullet),
            Some(LogicObject::Block(block)) => self
                .world
                .defense
                .turrets
                .blocks
                .get(&block.object_id())
                .and_then(|definition| match &*definition.borrow() {
                    TurretDefinition::Item(turret) => match &weapon {
                        Some(LogicObject::Content { kind: 0, id }) => turret.bullet(*id),
                        _ => None,
                    },
                    TurretDefinition::Liquid(turret) => match &weapon {
                        Some(LogicObject::Content { kind: 4, id }) => turret.bullet(*id),
                        _ => None,
                    },
                    TurretDefinition::ContinuousLiquid(turret) => match &weapon {
                        Some(LogicObject::Content { kind: 4, id }) => turret.bullet(*id),
                        _ => None,
                    },
                    TurretDefinition::Power(turret) => Some(turret.shoot_type),
                    TurretDefinition::Continuous(turret) => Some(turret.shoot_type),
                    TurretDefinition::Laser(turret) => Some(turret.power.shoot_type),
                    TurretDefinition::Base(_) | TurretDefinition::PayloadAmmo(_) => None,
                }),
            _ => None,
        };
        let Some(bullet_type) = bullet_type else {
            return Ok(());
        };

        use crate::entities::bullet::BulletOwner;
        let owner = match owner.borrow().obj().cloned() {
            Some(LogicObject::Unit(reference)) => Some(BulletOwner::Unit(reference)),
            Some(LogicObject::Building(reference)) => Some(BulletOwner::Building(reference)),
            Some(LogicObject::Bullet(reference)) => Some(BulletOwner::Bullet(reference)),
            _ => None,
        };
        let spawn_team = team.borrow().team().unwrap_or_else(|| match &owner {
            Some(BulletOwner::Unit(unit)) => self.units.resolve_ref(self.world, unit, None).team,
            Some(BulletOwner::Building(build)) => {
                self.world.resolve_building_ref(self.units, build, None).team
            }
            Some(BulletOwner::Bullet(handle)) => self.combat.captured_bullet_ref(handle).team,
            None => crate::game::team::DERELICT,
        });
        let x = x.borrow().numf_world();
        let y = y.borrow().numf_world();
        let aim =
            crate::arc::math::Vec2::new(aim_x.borrow().numf_world(), aim_y.borrow().numf_world());
        let mut spawn = crate::entities::BulletSpawn::new(
            bullet_type,
            spawn_team,
            x,
            y,
            rotation.borrow().numf(),
        );
        spawn.set_owner(owner);
        spawn.damage = damage.borrow().numf();
        spawn.velocity_scale = velocity_scale.borrow().numf();
        spawn.lifetime_scale = lifetime_scale.borrow().numf();
        spawn.aim = aim;
        let bullet = self.combat.create(
            self.world,
            spawn,
            &mut crate::entities::UnitCombatAccess::new(self.units),
            self.frame,
        )?;
        result.borrow_mut().setobj(bullet.map(LogicObject::Bullet));
        Ok(())
    }
    fn flush_message(
        &mut self,
        kind: crate::logic::MessageType,
        duration: f32,
        text: &[u16],
    ) -> Result<bool, LogicExecutionError> {
        if self.frame.services.headless && kind != crate::logic::MessageType::Mission {
            return Ok(false);
        }
        let text = String::from_utf16_lossy(text);
        let text = if self.frame.services.announcement_text.is_some() {
            let source = self.frame.services.announcement_text.unwrap();
            let mut formatted = crate::ui::format::format_icons(&text, source.icons);
            if let Some(key) = formatted.strip_prefix('@')
                && let Some(value) = source.bundle.get(key)
            {
                formatted = value.to_owned();
            }
            formatted
        } else {
            text
        };
        match kind {
            crate::logic::MessageType::Mission => self.frame.state.rules.mission = Some(text),
            crate::logic::MessageType::Notify => {
                let announcements = self.frame.services.announcements.as_ref().unwrap();
                if announcements.has_toast() {
                    return Ok(true);
                }
                if !self.frame.state.is_menu() {
                    announcements.show_toast(
                        &self.world.app_tasks,
                        crate::ui::fonts::icon_code("info").unwrap(),
                        text,
                    );
                }
            }
            crate::logic::MessageType::Announce => {
                let announcements = self.frame.services.announcements.as_ref().unwrap();
                if announcements.has_announcement() {
                    return Ok(true);
                }
                announcements.announce(text, duration);
            }
            crate::logic::MessageType::Toast => {
                let announcements = self.frame.services.announcements.as_ref().unwrap();
                if announcements.has_announcement() {
                    return Ok(true);
                }
                announcements.toast(text, duration);
            }
        }
        Ok(false)
    }
    fn cutscene(&mut self, action: crate::logic::CutsceneAction, params: &[VarRef; 4]) {
        if !self.frame.services.headless {
            self.runtime
                .cutscene
                .apply(action, params, &mut self.combat.events);
        }
    }
    fn set_prop(
        &mut self,
        target: &LogicObject,
        property: &LogicObject,
        value: &LVar,
    ) -> Result<(), LogicExecutionError> {
        if property == &LogicObject::Access(LAccess::Team) {
            let team = if value.isobj {
                let Some(LogicObject::Team(team)) = value.obj() else {
                    return Ok(());
                };
                *team
            } else {
                // Team.get((int)value) indexes the low unsigned byte.
                value.numval as i32 as TeamId
            };
            match target {
                LogicObject::Unit(reference) if !self.frame.services.net.client() => {
                    if let Some(player) = self.units.set_team_ref(self.world, reference, team) {
                        self.frame.players.resolve_handle_mut(&player).team = team;
                    }
                }
                LogicObject::Building(reference)
                    if self
                        .world
                        .resolve_building_ref(self.units, reference, None)
                        .team
                        != team =>
                {
                    crate::world::blocks::defense::block_unit_world::change_team(
                        self.world,
                        self.combat,
                        self.units,
                        self.frame,
                        reference,
                        team,
                        true,
                        None,
                        None,
                    )?;
                }
                LogicObject::Bullet(reference) => {
                    self.combat.captured_bullet_mut(reference).team = team;
                }
                _ => {}
            }
            return Ok(());
        }
        if let LogicObject::Access(access) = property {
            if value.isobj {
                if *access == LAccess::PayloadType
                    && let LogicObject::Unit(reference) = target
                    && !self.frame.services.net.client()
                {
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    let result = set_payload_type(
                        self.world,
                        self.units,
                        &self.frame.state.rules,
                        reference,
                        value.obj(),
                    );
                    std::mem::swap(&mut self.world.processors, self.runtime);
                    result?;
                }
                return Ok(());
            }
            let number = value.numval;
            match target {
                LogicObject::Unit(reference) => {
                    match access {
                        crate::logic::LAccess::Speed => {
                            self.units.status_speed_ref(
                                self.world,
                                reference,
                                (number as f32).clamp(0.0, 1000.0),
                                self.frame,
                            );
                            return Ok(());
                        }
                        crate::logic::LAccess::Armor => {
                            self.units.status_armor_ref(
                                self.world,
                                reference,
                                (number as f32).max(0.0),
                                self.frame,
                            );
                            return Ok(());
                        }
                        _ => {}
                    }
                    match access {
                        crate::logic::LAccess::Health => {
                            let maximum = self
                                .units
                                .resolve_ref(self.world, reference, None)
                                .health_comp
                                .max_health;
                            let health = (number as f32).clamp(0.0, maximum);
                            self.units
                                .resolve_ref_mut(self.world, reference, None)
                                .health_comp
                                .health = health;
                            if health <= 0.0 {
                                crate::entities::UnitCombatAccess::new(self.units).kill_ref(
                                    self.world,
                                    self.combat,
                                    self.frame,
                                    reference,
                                    None,
                                )?;
                            }
                        }
                        crate::logic::LAccess::Shield => {
                            let unit = self.units.resolve_ref_mut(self.world, reference, None);
                            unit.shield_comp.shield = (number as f32).max(0.0)
                        }
                        LAccess::X | LAccess::Y => {
                            let local = {
                                let unit = self.units.resolve_ref_mut(self.world, reference, None);
                                if *access == LAccess::X {
                                    unit.x = value.numf_world();
                                } else {
                                    unit.y = value.numf_world();
                                }
                                unit.local
                            };
                            if !local {
                                let unit = self.units.resolve_ref(self.world, reference, None);
                                let type_id = unit.type_id;
                                let class = match unit.generated_class {
                                    Some(class) => class,
                                    None => crate::io::entity_save::unit_class(
                                        self.units.unit_type(type_id),
                                    )?,
                                };
                                crate::io::entity_sync::snap_unit_interpolation(
                                    self.units.resolve_ref_mut(self.world, reference, None),
                                    class,
                                    crate::arc::util::Time::millis(),
                                )?;
                            }
                        }
                        LAccess::VelocityX | LAccess::VelocityY => {
                            let unit = self.units.resolve_ref_mut(self.world, reference, None);
                            if *access == LAccess::VelocityX {
                                unit.vel.x = (number * 8.0 / 60.0) as f32;
                            } else {
                                unit.vel.y = (number * 8.0 / 60.0) as f32;
                            }
                        }
                        crate::logic::LAccess::Rotation => {
                            self.units
                                .resolve_ref_mut(self.world, reference, None)
                                .rotation = number as f32
                        }
                        crate::logic::LAccess::Flag => {
                            self.units.resolve_ref_mut(self.world, reference, None).flag = number
                        }
                        _ => {}
                    }
                }
                LogicObject::Building(reference) => match access {
                    crate::logic::LAccess::Shield => {
                        use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
                        with_building_ref(self.world, self.units, reference, |target, world, _| {
                            match target {
                                BuildingRefTarget::Live(id) => {
                                    world
                                        .defense
                                        .set_prop(&world.buildings[&id], *access, number);
                                }
                                BuildingRefTarget::Payload(payload) => {
                                    let Some(definition) =
                                        world.defense.blocks.get(&payload.build.block.object_id())
                                    else {
                                        return;
                                    };
                                    let definition = definition.borrow();
                                    let crate::world::blocks::defense::runtime::DefenseBlock::Force(
                                        config,
                                    ) = &*definition
                                    else {
                                        return;
                                    };
                                    if let Some(crate::world::blocks::defense::runtime::DefensePayloadState {
                                        defense: Some(crate::world::blocks::defense::runtime::DefenseState::Force {
                                            buildup,
                                            phase_heat,
                                            ..
                                        }),
                                        ..
                                    }) = payload.defense.as_deref_mut()
                                    {
                                        *buildup = (config.shield_health
                                            + config.phase_shield_boost * *phase_heat
                                            - number as f32)
                                            .max(0.0);
                                    }
                                }
                            }
                        });
                    }
                    crate::logic::LAccess::Health => {
                        let building = self
                            .world
                            .resolve_building_ref_mut(self.units, reference, None);
                        building.health = (number as f32).clamp(0.0, building.max_health);
                        let killed = building.health <= 0.0;
                        if killed {
                            crate::world::blocks::defense::block_unit_world::kill_building_ref(
                                self.world,
                                self.combat,
                                &mut crate::entities::UnitCombatAccess::new(self.units),
                                self.frame,
                                reference,
                                None,
                                None,
                            )?;
                        } else {
                            crate::world::blocks::defense::block_unit_world::health_changed(
                                self.world,
                                &crate::entities::UnitCombatAccess::new(self.units),
                                self.frame,
                                reference,
                                None,
                                None,
                            );
                        }
                    }
                    crate::logic::LAccess::TotalPower => {
                        let block_ref = self
                            .world
                            .resolve_building_ref(self.units, reference, None)
                            .block
                            .clone();
                        let (buffered, capacity) = self
                            .world
                            .resolve_block(&block_ref)
                            .cons_power
                            .as_ref()
                            .map(|consumer| (consumer.power().buffered, consumer.power().capacity))
                            .unwrap_or((false, 0.0));
                        let building = self
                            .world
                            .resolve_building_ref_mut(self.units, reference, None);
                        if buffered && let Some(power) = building.power.as_mut() {
                            power.status = ((number / capacity as f64) as f32).clamp(0.0, 1.0);
                        }
                    }
                    _ => {}
                },
                LogicObject::Bullet(reference) => {
                    let bullet = self.combat.captured_bullet_mut(reference);
                    match access {
                        crate::logic::LAccess::Health => bullet.damage = number as f32,
                        crate::logic::LAccess::X => bullet.x = value.numf_world(),
                        crate::logic::LAccess::Y => bullet.y = value.numf_world(),
                        crate::logic::LAccess::VelocityX => {
                            bullet.vel.x = (number * 8.0 / 60.0) as f32
                        }
                        crate::logic::LAccess::VelocityY => {
                            bullet.vel.y = (number * 8.0 / 60.0) as f32
                        }
                        crate::logic::LAccess::Rotation => bullet.rotation = number as f32,
                        crate::logic::LAccess::Speed => {
                            bullet.vel.set_length(number as f32 * 8.0);
                        }
                        crate::logic::LAccess::BulletLifetime => bullet.lifetime = number as f32,
                        crate::logic::LAccess::BulletTime => bullet.time = number as f32,
                        _ => {}
                    }
                }
                _ => {}
            }
        } else if let LogicObject::Content { kind, id } = property {
            // SetPropI passes value.num() for unlockables, even for object values.
            let number = value.num();
            match target {
                LogicObject::Unit(reference) => {
                    if *kind == crate::ctype::ContentType::Status as u8 {
                        self.units.set_duration_ref(
                            self.world,
                            reference,
                            *id,
                            number as f32 * 60.0,
                            self.frame.state.rules.wave_team,
                            self.frame,
                        );
                    } else if *kind == crate::ctype::ContentType::Item as u8 {
                        let type_id = self.units.resolve_ref(self.world, reference, None).type_id;
                        let item_capacity = self.units.unit_type(type_id).item_capacity;
                        let unit = self.units.resolve_ref_mut(self.world, reference, None);
                        unit.stack.item = *id;
                        unit.stack.amount = (number as i32).clamp(0, item_capacity);
                    }
                }
                LogicObject::Building(reference) => {
                    let block_ref = self
                        .world
                        .resolve_building_ref(self.units, reference, None)
                        .block
                        .clone();
                    let block = self.world.resolve_block(&block_ref);
                    let liquid_capacity = block.liquid_capacity;
                    match *kind {
                        value if value == crate::ctype::ContentType::Item as u8 => {
                            use crate::world::blocks::distribution::state_refs;
                            let Some(items) = self
                                .world
                                .resolve_building_ref(self.units, reference, None)
                                .items
                                .as_ref()
                            else {
                                return Ok(());
                            };
                            let current = items.get(*id);
                            if matches!(
                                state_refs::state(self.world, self.units, reference, None, None),
                                Some(LogisticsState::Conveyor(_))
                            ) {
                                state_refs::with_build_state(
                                    self.world,
                                    &mut crate::entities::UnitCombatAccess::new(self.units),
                                    reference,
                                    None,
                                    None,
                                    |building, state| {
                                        let Some(LogisticsState::Conveyor(state)) = state else {
                                            unreachable!()
                                        };
                                        state.set_item_amount_building(building, *id, number);
                                    },
                                );
                                return Ok(());
                            }
                            let desired = number as i32;
                            if current < desired {
                                let requested = desired - current;
                                let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                                    self.world,
                                    &crate::entities::UnitCombatAccess::new(self.units),
                                    self.frame,
                                    reference,
                                    *id,
                                    requested,
                                    None,
                                    None,
                                    None,
                                );
                                crate::world::blocks::distribution::stack_refs::handle_stack_ref(
                                    self.world,
                                    self.combat,
                                    &mut crate::entities::UnitCombatAccess::new(self.units),
                                    self.frame,
                                    reference,
                                    *id,
                                    accepted,
                                    None,
                                    None,
                                    None,
                                )?;
                            } else if current != desired && desired >= 0 {
                                crate::world::blocks::distribution::stack_refs::remove_stack_ref(
                                    self.world,
                                    &mut crate::entities::UnitCombatAccess::new(self.units),
                                    self.frame,
                                    reference,
                                    *id,
                                    current - desired,
                                    None,
                                    None,
                                );
                            }
                        }
                        value if value == crate::ctype::ContentType::Liquid as u8 => {
                            let building =
                                self.world.resolve_building_ref(self.units, reference, None);
                            let Some(liquids) = &building.liquids else {
                                return Ok(());
                            };
                            let current = liquids.get(*id);
                            let desired = (number as f32).clamp(0.0, liquid_capacity);
                            let accepts = if desired < current {
                                true
                            } else {
                                let block = self.world.resolve_block(&building.block);
                                (liquids.current() == *id
                                    || liquids.current_amount() <= 0.1
                                    || block.consumes_liquid(*id))
                                    && crate::world::blocks::liquid::transfer_refs::accept_liquid_ref(
                                        self.world,
                                        &mut crate::entities::UnitCombatAccess::new(self.units),
                                        reference,
                                        reference,
                                        *id,
                                        None,
                                        None,
                                    )
                            };
                            if accepts {
                                self.world
                                    .resolve_building_ref_mut(self.units, reference, None)
                                    .liquids
                                    .as_mut()
                                    .unwrap()
                                    .set(*id, desired);
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn play_music(&mut self, name: &LVar, interrupt: bool) {
        if !self.frame.services.headless {
            let name = match name.obj() {
                Some(object) => String::from_utf16_lossy(&self.name(object)),
                _ => "null".to_owned(),
            };
            self.runtime.music_requests.push((name, interrupt));
        }
    }
    fn set_rule(
        &mut self,
        rule: crate::logic::LogicRule,
        value: &VarRef,
        p1: &VarRef,
        p2: &VarRef,
        p3: &VarRef,
        p4: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        // Only setMapArea is a remote call; the other rules run on each peer.
        if rule == crate::logic::LogicRule::MapArea {
            let x = p1.borrow().numi();
            let y = p2.borrow().numi();
            let width = p3.borrow().numi();
            let height = p4.borrow().numi();
            if self.frame.services.net.client() {
                return Ok(());
            }
            // The minimap reads logic light colors from the live processor arena.
            std::mem::swap(&mut self.world.processors, self.runtime);
            let changed = apply_map_area(self.world, self.units, self.frame, [x, y, width, height]);
            std::mem::swap(&mut self.world.processors, self.runtime);
            if !changed {
                return Ok(());
            }
            return crate::net::call::set_map_area(
                self.frame.services.net,
                x,
                y,
                width,
                height,
                || Ok(()),
            )
            .map_err(Into::into);
        }
        let operand = value.borrow();
        let value = operand.num();
        match rule {
            crate::logic::LogicRule::CurrentWaveTime => {
                self.frame.state.wavetime = (value as f32 * 60.0).max(0.0)
            }
            crate::logic::LogicRule::WaveTimer => {
                self.frame.state.rules.wave_timer = operand.bool()
            }
            crate::logic::LogicRule::Waves => self.frame.state.rules.waves = operand.bool(),
            crate::logic::LogicRule::Wave => self.frame.state.wave = (value as i32).max(1),
            crate::logic::LogicRule::WaveSpacing => {
                self.frame.state.rules.wave_spacing = value as f32 * 60.0
            }
            crate::logic::LogicRule::WaveSending => {
                self.frame.state.rules.wave_sending = operand.bool()
            }
            crate::logic::LogicRule::AttackMode => {
                self.frame.state.rules.attack_mode = operand.bool()
            }
            crate::logic::LogicRule::EnemyCoreBuildRadius => {
                self.frame.state.rules.enemy_core_build_radius = value as f32 * 8.0
            }
            crate::logic::LogicRule::DropZoneRadius => {
                self.frame.state.rules.drop_zone_radius = value as f32 * 8.0
            }
            crate::logic::LogicRule::UnitCap => {
                self.frame.state.rules.unit_cap = (value as i32).max(0)
            }
            crate::logic::LogicRule::Lighting => self.frame.state.rules.lighting = operand.bool(),
            crate::logic::LogicRule::CanGameOver => {
                self.frame.state.rules.can_game_over = operand.bool()
            }
            crate::logic::LogicRule::AmbientLight => {
                self.frame.state.rules.ambient_light =
                    crate::arc::graphics::Color::from_double(value)
            }
            crate::logic::LogicRule::UnitLight => {
                self.frame.state.rules.unit_light = operand.bool()
            }
            crate::logic::LogicRule::SolarMultiplier => {
                self.frame.state.rules.solar_multiplier = (value as f32).max(0.0)
            }
            crate::logic::LogicRule::DragMultiplier => {
                self.frame.state.rules.drag_multiplier = (value as f32).max(0.0)
            }
            crate::logic::LogicRule::PauseDisabled => {
                self.frame.state.rules.pause_disabled = operand.bool()
            }
            crate::logic::LogicRule::MusicVolume => {
                self.frame.state.rules.music_volume = (value as f32).clamp(0.0, 1.0)
            }
            crate::logic::LogicRule::BuildSpeed
            | crate::logic::LogicRule::UnitHealth
            | crate::logic::LogicRule::UnitBuildSpeed
            | crate::logic::LogicRule::UnitMineSpeed
            | crate::logic::LogicRule::UnitCost
            | crate::logic::LogicRule::UnitDamage
            | crate::logic::LogicRule::BlockHealth
            | crate::logic::LogicRule::BlockDamage
            | crate::logic::LogicRule::RtsMinWeight
            | crate::logic::LogicRule::RtsMinSquad => {
                let Some(team) = p1.borrow().team() else {
                    return Ok(());
                };
                let team_rule = self.frame.state.rules.teams.get_mut(team);
                match rule {
                    crate::logic::LogicRule::BuildSpeed => {
                        team_rule.build_speed_multiplier = (value as f32).clamp(0.001, 50.0)
                    }
                    crate::logic::LogicRule::UnitHealth => {
                        team_rule.unit_health_multiplier = (value as f32).max(0.001)
                    }
                    crate::logic::LogicRule::UnitBuildSpeed => {
                        team_rule.unit_build_speed_multiplier = (value as f32).clamp(0.0, 50.0)
                    }
                    crate::logic::LogicRule::UnitMineSpeed => {
                        team_rule.unit_mine_speed_multiplier = (value as f32).max(0.0)
                    }
                    crate::logic::LogicRule::UnitCost => {
                        team_rule.unit_cost_multiplier = (value as f32).max(0.0)
                    }
                    crate::logic::LogicRule::UnitDamage => {
                        team_rule.unit_damage_multiplier = (value as f32).max(0.0)
                    }
                    crate::logic::LogicRule::BlockHealth => {
                        team_rule.block_health_multiplier = (value as f32).max(0.001)
                    }
                    crate::logic::LogicRule::BlockDamage => {
                        team_rule.block_damage_multiplier = (value as f32).max(0.0)
                    }
                    crate::logic::LogicRule::RtsMinWeight => {
                        team_rule.rts_min_weight = value as f32
                    }
                    crate::logic::LogicRule::RtsMinSquad => {
                        team_rule.rts_min_squad = operand.numf() as i32
                    }
                    _ => unreachable!(),
                }
            }
            crate::logic::LogicRule::MapArea => unreachable!(),
            crate::logic::LogicRule::Ban | crate::logic::LogicRule::Unban => set_content_ban(
                &mut self.frame.state.rules,
                operand.obj(),
                rule == crate::logic::LogicRule::Ban,
            ),
        }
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
    ) {
        if self.frame.services.headless {
            return;
        }
        let id = id.borrow().numi();
        let pitch = pitch.borrow().numf();
        let volume = volume.borrow().numf();
        let check_frame = limit.borrow().bool();
        self.combat.events.push(if positional {
            crate::entities::CombatEvent::SoundId {
                id,
                x: x.borrow().numf_world(),
                y: y.borrow().numf_world(),
                pitch,
                volume: volume.min(2.0),
                check_frame,
            }
        } else {
            crate::entities::CombatEvent::SoundGlobalId {
                id,
                pitch,
                volume,
                pan: pan.borrow().numf(),
                check_frame,
            }
        });
    }
    fn set_marker(
        &mut self,
        control: crate::logic::LMarkerControl,
        id: &VarRef,
        p1: &VarRef,
        p2: &VarRef,
        p3: &VarRef,
        text_buffer: &mut Vec<u16>,
    ) {
        let id = id.borrow().numi();
        if control == crate::logic::LMarkerControl::Remove {
            self.frame.state.markers.remove(id);
            return;
        }
        if !self.frame.state.markers.has(id) {
            return;
        }
        if control == crate::logic::LMarkerControl::FlushText {
            update_marker_text(
                self.frame.state,
                self.frame.services,
                self.globals,
                id,
                String::from_utf16_lossy(text_buffer),
                p1.borrow().bool(),
            );
            text_buffer.clear();
            return;
        }
        if control == crate::logic::LMarkerControl::Texture {
            let flush = p1.borrow().bool();
            if let Some(holder) = self.frame.state.markers.get_mut(id).unwrap().texture_mut() {
                holder.value = if flush {
                    TextureReference::String(String::from_utf16_lossy(text_buffer))
                } else {
                    marker_texture(p2.borrow().obj())
                };
            }
            if flush {
                text_buffer.clear();
            }
            return;
        }
        if control == crate::logic::LMarkerControl::Uvi && self.frame.services.headless {
            return;
        }
        self.frame.state.markers.control(
            id,
            control,
            p1.borrow().num_or_nan(),
            p2.borrow().num_or_nan(),
            p3.borrow().num_or_nan(),
        );
    }
    fn make_marker(&mut self, kind: &str, id: &VarRef, x: &VarRef, y: &VarRef, replace: &VarRef) {
        make_marker(
            &mut self.frame.state.markers,
            kind,
            id.borrow().numi(),
            x.borrow().num(),
            y.borrow().num(),
            replace.borrow().bool(),
        );
    }
    fn locale_print(&self, key: &str) -> String {
        LogicLocale::new(self.frame.services, self.globals).property(
            &self.frame.state.map_locales,
            key,
            false,
        )
    }
    fn spawn_wave(
        &mut self,
        natural: &VarRef,
        x: &VarRef,
        y: &VarRef,
    ) -> Result<(), LogicExecutionError> {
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
                let mut index = 0;
                while index < self.frame.state.rules.spawns.len() {
                    let group = &self.frame.state.rules.spawns[index];
                    if !group.can_spawn(packed) {
                        index += 1;
                        continue;
                    }
                    let wave = self.frame.state.wave - 1;
                    let spawned = self.frame.state.rules.spawns[index].get_spawned(wave);
                    let group = self.frame.state.rules.spawns[index].clone();
                    for _ in 0..spawned {
                        let mut offset = crate::arc::math::Vec2::ZERO;
                        offset.rnd(&mut self.world.rng, crate::world::TILE_SIZE * 2.0);
                        self.frame.spawner.spawn_unit(
                            self.world,
                            self.frame.state,
                            &group,
                            spawn_x + offset.x,
                            spawn_y + offset.y,
                            &mut host,
                        )?;
                    }
                    index += 1;
                }
            } else {
                self.frame
                    .spawner
                    .spawn_enemies(self.world, self.frame.state, &mut host)?;
                drop(host);
                crate::core::Logic::finish_wave_parts(
                    self.world,
                    self.units,
                    self.combat,
                    self.frame,
                )?;
            }
            Ok(())
        })();
        std::mem::swap(&mut self.world.processors, self.runtime);
        result.map_err(Into::into)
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
                    Some(LogicObject::Content { kind, id }) if *kind == ContentType::Unit as u8 => {
                        data.unit_cache(*id)
                    }
                    _ => Some(data.units.as_slice()),
                };
                output.setobj(
                    units
                        .and_then(|units| units.get(index as usize))
                        .cloned()
                        .map(LogicObject::Unit),
                );
            }
            FetchType::Player => {
                output.setobj(
                    data.players
                        .get(index as usize)
                        .and_then(|id| self.frame.players.player(*id).unit.as_ref())
                        .and_then(|reference| {
                            let unit = self.units.resolve_ref(self.world, reference, None);
                            if unit.entity_kind == crate::type_::UnitEntityKind::Block {
                                self.units
                                    .unit_block_building(reference)
                                    .map(LogicObject::Building)
                            } else {
                                Some(LogicObject::Unit(reference.clone()))
                            }
                        }),
                );
            }
            FetchType::Core => {
                output.setobj(
                    data.cores
                        .get(index as usize)
                        .cloned()
                        .map(LogicObject::Building),
                );
            }
            FetchType::Build => {
                let buildings = match extra {
                    Some(LogicObject::Block(block)) => data.get_buildings(block),
                    _ => std::cell::RefMut::map(data.building_index.borrow_mut(), |index| {
                        &mut index.buildings
                    }),
                };
                output.setobj(
                    buildings
                        .get(index as usize)
                        .map(|id| LogicObject::Building(self.world.buildings[id].object_ref())),
                );
            }
            FetchType::UnitCount => {
                let count = match extra {
                    Some(LogicObject::Content { kind, id }) if *kind == ContentType::Unit as u8 => {
                        data.unit_cache(*id).map_or(0, |units| units.len())
                    }
                    _ => data.units.len(),
                };
                output.setnum(count as f64);
            }
            FetchType::PlayerCount => output.setnum(data.players.len() as f64),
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
    fn status(&mut self, clear: bool, effect: &VarRef, unit: &VarRef, duration: &VarRef) {
        if self.frame.services.net.client() {
            return;
        }
        let reference = match unit.borrow().obj() {
            Some(LogicObject::Unit(reference)) => reference.clone(),
            _ => return,
        };
        let effect = match effect.borrow().obj() {
            Some(LogicObject::Content { kind, id }) if *kind == ContentType::Status as u8 => *id,
            _ => return,
        };
        if clear {
            self.units
                .resolve_ref_mut(self.world, &reference, None)
                .unapply(effect);
        } else {
            let duration = duration.borrow().numf() * 60.0;
            let wave_team = self.frame.state.rules.wave_team;
            self.units.apply_status_ref(
                self.world, &reference, effect, duration, wave_team, None, self.frame,
            );
        }
    }
    fn effect(
        &mut self,
        effect: i32,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        data: Option<LogicObject>,
    ) {
        if self.frame.services.headless {
            return;
        }
        let parent = match &data {
            Some(LogicObject::Building(reference)) => Some(reference.current_id()),
            Some(LogicObject::Unit(unit)) => Some(unit.id()),
            _ => None,
        };
        let data: Option<crate::entities::effect::EffectData> = data.map(|data| match data {
            LogicObject::Block(reference) => {
                std::rc::Rc::new(crate::entities::effect::BlockEffectData { block: reference })
                    as crate::entities::effect::EffectData
            }
            data => std::rc::Rc::new(data) as crate::entities::effect::EffectData,
        });
        let parent_data = data.clone();
        self.frame.effects.create(
            crate::entities::effect::EffectSpawn {
                effect,
                x,
                y,
                rotation,
                color,
                data,
                parent,
            },
            self.frame.services.effect_viewport.unwrap(),
            false,
            self.frame.services.settings.get_bool_or("effects", true),
            &self.world.timers,
            |_| {
                parent_data.as_ref().and_then(|data| {
                    crate::entities::effect::strong_position_parent(
                        data, self.world, self.units, None,
                    )
                })
            },
        );
    }
    fn set_objective_flag(&mut self, name: &[u16], value: bool) -> Result<(), LogicExecutionError> {
        let name = String::from_utf16(name)
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        crate::net::call::set_flag(self.frame.services.net, &name, value, || {
            set_objective_flag(&mut self.frame.state.rules, &name, value);
            Ok(())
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
            .rules
            .objective_flags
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
        Some(amount.clamp(1, self.current.as_ref()?.max_instruction_rate))
    }
    fn sync_variable(
        &mut self,
        processor: &BuildingRef,
        variable: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        let (id, value) = {
            let variable = variable.borrow();
            (
                variable.id,
                crate::logic::value_io::capture_value(&variable),
            )
        };
        crate::net::logic_media_calls::sync_variable_call(
            self.world,
            self.units,
            self.frame.services.net,
            processor,
            id,
            &value,
        )?;
        Ok(())
    }
    fn allow_logic_data(&self) -> bool {
        self.frame.state.rules.allow_logic_data
    }
    fn client_data(
        &mut self,
        channel: &VarRef,
        value: &VarRef,
        reliable: &VarRef,
    ) -> Result<(), LogicExecutionError> {
        let Some(crate::logic::LogicObject::String(channel)) = channel.borrow().obj().cloned()
        else {
            return Ok(());
        };
        let value = {
            let value = value.borrow();
            crate::logic::value_io::capture_value(&value)
        };
        let reliable = reliable.borrow().bool();
        crate::net::logic_media_calls::client_data_call(
            self.world,
            self.units,
            self.frame.services.net,
            &channel,
            &value,
            reliable,
        )?;
        Ok(())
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
            &self.frame.state.rules,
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
            let definition_guard = self
                .runtime
                .definitions
                .get(&processor.block.object_id())
                .map(|definition| definition.borrow());
            let Some(LogicDefinition::Processor(def)) = definition_guard.as_deref() else {
                return Ok(());
            };
            if !def.valid_link(processor, self.world, Some(target), &self.frame.state.rules) {
                return Ok(());
            }
        }
        let logic_configurable = self.world.resolve_block(&target.block).logic_configurable;
        if kind == LAccess::Color {
            if let Some(LogicState::Light(light)) = super::building_state::logic_state_mut(
                self.runtime,
                self.world,
                self.units,
                reference,
            ) {
                light.control_color(params[0].num());
                if let Some(minimap) = self.frame.services.minimap.as_deref_mut() {
                    light.minimap_dirty = false;
                    let building = self.world.resolve_building_ref(self.units, reference, None);
                    minimap.update_tile(
                        self.world,
                        self.world.resolve_tile(building.tile_ref()),
                        self.frame.state.is_game(),
                    );
                }
            }
        }
        if kind == LAccess::Enabled {
            let target = self
                .world
                .resolve_building_ref_mut(self.units, reference, None);
            if params[0].bool() {
                target.no_sleep();
            } else {
                target.last_disabler = access.processor.clone();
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
            self.world
                .resolve_building_ref_mut(self.units, reference, None)
                .enabled = !crate::arc::math::Mathf::zero(params[0].numf());
        }
        if kind == LAccess::Shoot {
            use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
            with_building_ref(self.world, self.units, reference, |target, world, units| {
                let turret = match target {
                    BuildingRefTarget::Live(id) => world.defense.turrets.states.get_mut(&id),
                    BuildingRefTarget::Payload(payload) => payload
                        .defense
                        .as_mut()
                        .and_then(|state| state.turret.as_mut()),
                };
                if let Some(turret) = turret {
                    turret.control_shoot(
                        units,
                        params[0].numf(),
                        params[1].numf(),
                        params[2].num(),
                    );
                }
            });
        }
        if kind == LAccess::Shootp && params[0].isobj {
            let target = match params[0].obj() {
                Some(LogicObject::Unit(reference)) => Some(
                    crate::entities::units::weapon_mount::WeaponTargetRef::Unit(reference.clone()),
                ),
                Some(LogicObject::Building(reference)) => Some(
                    crate::entities::units::weapon_mount::WeaponTargetRef::Building(
                        reference.clone(),
                    ),
                ),
                Some(LogicObject::Bullet(reference)) => Some(
                    crate::entities::units::weapon_mount::WeaponTargetRef::Bullet(reference.clone()),
                ),
                _ => None,
            };
            crate::world::blocks::defense::turrets::runtime::TurretRuntime::control_shoot_target(
                self.world,
                self.units,
                self.combat,
                &self.frame.state.rules,
                reference,
                target,
                params[1].num(),
                self.runtime.delta,
            );
        }
        if kind == LAccess::Config && !params[0].isobj {
            use crate::world::{
                blocks::payloads::runtime::PayloadState,
                building_ref::{BuildingRefTarget, with_building_ref},
            };
            let changed = with_building_ref(
                self.world,
                self.units,
                reference,
                |target, world, _| match target {
                    BuildingRefTarget::Live(id) => match world.payloads.states.get_mut(&id) {
                        Some(PayloadState::Router(router)) => Some(router.control_rotation(
                            world.buildings.get_mut(&id).unwrap(),
                            params[0].num(),
                        )),
                        _ => None,
                    },
                    BuildingRefTarget::Payload(payload) => match payload.payloads.as_deref_mut() {
                        Some(PayloadState::Router(router)) => {
                            Some(router.control_rotation(&mut payload.build, params[0].num()))
                        }
                        _ => None,
                    },
                },
            );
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
                let building = self
                    .world
                    .resolve_building_ref(self.units, &reference, None);
                matches!(
                    self.runtime
                        .definitions
                        .get(&building.block.object_id())
                        .map(|definition| definition.borrow())
                        .as_deref(),
                    Some(LogicDefinition::Processor(_))
                )
            }) {
                return Ok(());
            }
            use crate::io::type_io::Object;
            let value = match params[0].obj() {
                None => Object::Null,
                Some(LogicObject::Block(block)) => Object::Block(block.clone()),
                Some(LogicObject::Content { kind, id }) => {
                    Object::Content(ContentType::ALL[*kind as usize], *id)
                }
                Some(LogicObject::Building(build)) => Object::Building(build.clone()),
                Some(LogicObject::Unit(unit)) => Object::Unit(unit.current_id()),
                Some(LogicObject::String(text)) => Object::StringUtf16(text.to_vec()),
                Some(LogicObject::Boolean(value)) => Object::Boolean(*value),
                Some(LogicObject::Team(team)) => Object::Team(*team),
                Some(LogicObject::Access(access)) => Object::LAccess(*access as i16),
                Some(LogicObject::Data(data)) => data.0.clone().map_buildings(&mut |pos| {
                    self.world.build_at(pos).map(|building| building.object_ref())
                }),
                Some(LogicObject::Bullet(_) | LogicObject::Sequence(_) | LogicObject::Object(_)) => {
                    return Ok(());
                }
            };
            // Logic calls configured(null, value) directly, not tileConfig. This
            // includes copying a non-processor building's registered config.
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
        use crate::net::tile_calls::{TileUpdate, apply_layers};
        if self.frame.services.net.client() {
            return Ok(());
        }
        let Some(tile) = self.world.tile(x, y) else {
            return Ok(());
        };
        let block = self.world.resolve_block(reference);
        let id = block.id;
        let source = tile.object_ref();
        match layer {
            TileLayer::Ore => {
                if (block.is_overlay() || block.is_air()) && &tile.overlay != reference {
                    apply_layers(
                        None,
                        self.world,
                        &source,
                        None,
                        reference.clone(),
                        &mut crate::entities::UnitCombatAccess::new(self.units),
                        self.frame,
                    )?;
                    TileUpdate::Overlay(id).send(self.frame.services.net, source.pos())?;
                }
            }
            TileLayer::Floor => {
                if block.is_floor()
                    && !block.is_overlay()
                    && !block.is_air()
                    && &tile.floor != reference
                {
                    let overlay = crate::content::Blocks::AIR;
                    let air = self.world.block_ref(overlay);
                    apply_layers(
                        None,
                        self.world,
                        &source,
                        Some(reference.clone()),
                        air,
                        &mut crate::entities::UnitCombatAccess::new(self.units),
                        self.frame,
                    )?;
                    TileUpdate::Floor { floor: id, overlay }
                        .send(self.frame.services.net, source.pos())?;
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
                    if let Some(current) = &self.current {
                        if !self
                            .world
                            .buildings
                            .values()
                            .any(|building| building.reference == current.reference)
                        {
                            for linked in current.links.iter().flatten() {
                                let target = self
                                    .world
                                    .resolve_building_ref_mut(self.units, linked, None);
                                if !target.enabled && target.last_disabler.as_ref() == Some(&current.reference) {
                                    target.enabled = true;
                                }
                            }
                        }
                    }
                    result?;
                    TileUpdate::Block {
                        block: id,
                        team,
                        rotation,
                    }
                    .send(self.frame.services.net, source.pos())?;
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
        let display =
            super::building_state::logic_state(self.runtime, self.world, self.units, reference)?
                .display()?;
        Some(
            super::building_state::logic_state(self.runtime, self.world, self.units, &display.root)
                .unwrap()
                .display()
                .unwrap()
                .index,
        )
    }
    fn draw(&mut self, reference: &BuildingRef, commands: &[i64], access: LogicAccess) {
        let building = self.world.resolve_building_ref(self.units, reference, None);
        if !self.world.building_is_valid(building)
            || !LogicDisplayBuild::drawable(
                building,
                self.world.resolve_block(&building.block),
                access,
            )
        {
            return;
        }
        if let Some(root) =
            super::building_state::logic_state(self.runtime, self.world, self.units, reference)
                .and_then(LogicState::display)
                .map(|display| display.root.clone())
        {
            super::building_state::logic_state_mut(self.runtime, self.world, self.units, &root)
                .unwrap()
                .display_mut()
                .unwrap()
                .draw(commands);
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
        let state =
            super::building_state::logic_state(self.runtime, self.world, self.units, reference);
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
        let definition = self
            .runtime
            .definitions
            .get(&base.block.object_id())
            .cloned();
        if let (Some(LogicState::Message(message)), Some(LogicDefinition::Message(def))) = (
            super::building_state::logic_state_mut(self.runtime, self.world, self.units, reference),
            definition
                .as_ref()
                .map(|definition| definition.borrow())
                .as_deref(),
        ) {
            message.print(text, def);
        }
    }
    fn name(&self, object: &LogicObject) -> Vec<u16> {
        self.runtime.object_name(object, self.world, self.units)
    }
    fn emoji(&self, object: &LogicObject) -> Option<u16> {
        let key = object.unlockable_key()?;
        let name = match object {
            LogicObject::Block(reference) => &self.world.resolve_block(reference).name,
            _ => self.frame.services.registry.name(key.content_type, key.id)?,
        };
        // Fonts.getUnicode uses the loaded icon table on both client and
        // dedicated server, and returns zero for content without an icon.
        Some(
            self.frame
                .services
                .announcement_text
                .and_then(|text| text.icons.unicode(name))
                .map_or(0, |code| code as u16),
        )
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
    ) {
        match target {
            LogicObject::Building(reference) => {
                self.sense_building(reference, property, output, access)
            }
            LogicObject::Block(reference) => {
                let block = self.world.resolve_block(reference);
                if let LogicObject::Content { kind: 0, id } = property {
                    let amount = if self.frame.state.rules.infinite_resources {
                        0
                    } else {
                        block
                            .requirements
                            .iter()
                            .find(|stack| stack.item == *id)
                            .map_or(0, |stack| {
                                crate::arc::math::Mathf::round(
                                    stack.amount as f32
                                        * self.frame.state.rules.build_cost_multiplier,
                                )
                            })
                    };
                    output.setnum(amount as f64);
                    return;
                }
                let LogicObject::Access(sensor) = property else {
                    output.setnum(f64::NAN);
                    return;
                };
                if *sensor == LAccess::Name {
                    output.setobj(Some(LogicObject::string(&block.name)));
                    return;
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
                    LAccess::PowerCapacity => block
                        .cons_power
                        .as_ref()
                        .filter(|consumer| consumer.power().buffered)
                        .map_or(0.0, |consumer| consumer.power().capacity as f64),
                    // getLogicId is an ordinal value query, not body resolution.
                    LAccess::Id => self
                        .globals
                        .lookup_logic_id(ContentType::Block as u8, block.id)
                        as f64,
                    _ => f64::NAN,
                });
            }
            LogicObject::Unit(reference) => crate::logic::unit_sense::sense(
                self.units, reference, property, output, self.world, self.frame,
            ),
            LogicObject::Bullet(reference) => {
                let bullet = self.combat.captured_bullet_ref(reference);
                match property {
                    LogicObject::Access(access) => {
                        output.setnum(sense_bullet(bullet, *access, &self.combat.bullet_types))
                    }
                    LogicObject::Block(_) | LogicObject::Content { .. } => output.setnum(0.0),
                    _ => output.setobj(None),
                }
            }
            LogicObject::Team(id) => {
                sense_content(&Team::all()[*id as usize], property, output, self.globals)
            }
            LogicObject::Content { kind: 0, id } => sense_content(
                &self.world.items[*id as usize],
                property,
                output,
                self.globals,
            ),
            LogicObject::Content { kind: 4, id } => sense_content(
                &self.world.liquids[*id as usize],
                property,
                output,
                self.globals,
            ),
            LogicObject::Content { kind: 6, id } => {
                sense_content(self.units.unit_type(*id), property, output, self.globals)
            }
            _ => output.setobj(None),
        }
    }
}

// BulletComp.sense reads the stored rotation, not rotation()'s velocity angle.
// Type fields are read only by their own sensors: a removed, pooled projectile
// can still be queried for @dead after its type reference has been cleared.
fn sense_bullet(
    bullet: &crate::entities::bullet::Bullet,
    access: LAccess,
    types: &[crate::entities::bullet::BulletDefinition],
) -> f64 {
    let definition = || &types[bullet.type_id as usize];
    match access {
        LAccess::Rotation => bullet.rotation as f64,
        LAccess::Health => bullet.damage as f64,
        LAccess::MaxHealth => definition().damage as f64,
        LAccess::X => World::conv(bullet.x) as f64,
        LAccess::Y => World::conv(bullet.y) as f64,
        LAccess::VelocityX => World::conv(bullet.vel.x * 60.0) as f64,
        LAccess::VelocityY => World::conv(bullet.vel.y * 60.0) as f64,
        LAccess::Dead => f64::from(!bullet.added),
        LAccess::Team => bullet.team as f64,
        LAccess::Range => definition().range as f64,
        LAccess::ShootX => World::conv(bullet.aim_x) as f64,
        LAccess::ShootY => World::conv(bullet.aim_y) as f64,
        LAccess::Speed => World::conv(definition().speed * 60.0) as f64,
        LAccess::Size => World::conv(definition().hit_size) as f64,
        LAccess::Color => {
            let mut color = Team::all()[bullet.team as usize].color;
            color.a = 1.0;
            color.to_double_bits()
        }
        LAccess::BulletLifetime => bullet.lifetime as f64,
        LAccess::BulletTime => bullet.time as f64,
        _ => f64::NAN,
    }
}

// LExecutor.checkMapArea normalizes only the origin's lower bound and the
// dimension's upper bound. An unchanged rectangle suppresses the RPC entirely.
fn resize_map_area(
    rules: &mut Rules,
    map_width: i32,
    map_height: i32,
    [x, y, width, height]: [i32; 4],
) -> Option<crate::arc::math::Rect> {
    use crate::arc::math::Rect;
    let (x, y) = (x.max(0), y.max(0));
    let (width, height) = (width.min(map_width), height.min(map_height));
    let full = (x, y, width, height) == (0, 0, map_width, map_height);
    let previous = if rules.limit_map_area {
        if (
            rules.limit_x,
            rules.limit_y,
            rules.limit_width,
            rules.limit_height,
        ) == (x, y, width, height)
        {
            return None;
        }
        Rect::new(
            rules.limit_x as f32,
            rules.limit_y as f32,
            rules.limit_width as f32,
            rules.limit_height as f32,
        )
    } else if full {
        return None;
    } else {
        Rect::new(-1.0, -1.0, 0.0, 0.0)
    };
    rules.limit_map_area = !full;
    if !full {
        rules.limit_x = x;
        rules.limit_y = y;
        rules.limit_width = width;
        rules.limit_height = height;
    }
    Some(previous)
}

/// Shared local body and packet receiver for Call.setMapArea.
pub(crate) fn apply_map_area(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    area: [i32; 4],
) -> bool {
    let Some(previous) =
        resize_map_area(&mut frame.state.rules, world.width(), world.height(), area)
    else {
        return false;
    };
    if !frame.state.rules.limit_map_area {
        update_map_darkness(world, frame);
    }
    world.check_map_area(
        previous,
        &mut crate::entities::UnitCombatAccess::new(units),
        frame,
    );
    if frame.state.rules.limit_map_area {
        update_map_darkness(world, frame);
    }
    true
}

fn update_map_darkness(world: &World, frame: &mut UnitFrameContext<'_, '_>) {
    // Logic filters run before the new world's minimap is allocated. Its
    // WorldLoadEvent performs the full draw using the resulting map rules.
    if world.is_generating() {
        return;
    }
    if let Some(blocks) = frame.services.blocks.as_deref_mut() {
        blocks.update_darkness();
    }
    let Some(minimap) = frame.services.minimap.as_deref_mut() else {
        return;
    };
    let rules = &frame.state.rules;
    let darkness = |x, y| match rules.sector {
        Some(key) => {
            let planet = &frame.services.planets[key.planet as usize];
            world.get_darkness_sector(x, y, rules, &planet.sectors[key.id as usize], planet)
        }
        None => world.get_darkness(x, y, rules),
    };
    minimap.update_all(&crate::graphics::minimap_renderer::MinimapWorld {
        world,
        rules,
        darkness: &darkness,
    });
}

impl WorldLogicHost<'_, '_, '_> {
    fn sense_building(
        &mut self,
        reference: &BuildingRef,
        property: &LogicObject,
        output: &mut LVar,
        _access: LogicAccess,
    ) {
        if let LogicObject::Access(
            sensor @ (LAccess::Controlled
            | LAccess::CameraX
            | LAccess::CameraY
            | LAccess::CameraWidth
            | LAccess::CameraHeight),
        ) = property
        {
            // ControlBlock.unit() creates a Router's proxy lazily, even for a sensor read.
            let Some(unit) = crate::core::runtime_context::RuntimePlayerUnitResolver::new()
                .control_block_unit_ref(
                    self.world,
                    self.units,
                    reference,
                    &self.frame.state.rules,
                    None,
                    None,
                )
                .unwrap()
            else {
                output.setnum(0.0);
                return;
            };
            if *sensor == LAccess::Controlled {
                let player = self.units.resolve_ref(self.world, &unit, None).is_player();
                output.setnum(if player {
                    GlobalVars::CTRL_PLAYER as f64
                } else {
                    0.0
                });
            } else {
                crate::logic::unit_sense::sense(
                    self.units, &unit, property, output, self.world, self.frame,
                );
            }
            return;
        }
        let base = self.world.resolve_building_ref(self.units, reference, None);
        let block = self.world.resolve_block(&base.block);
        let live = self
            .world
            .buildings
            .get(&base.id)
            .is_some_and(|building| building.reference == *reference);
        let payload = if live {
            None
        } else {
            Some(
                self.world
                    .building_ref_parts(self.units)
                    .find_payload(reference)
                    .unwrap(),
            )
        };
        let logic_state =
            super::building_state::logic_state(self.runtime, self.world, self.units, reference);
        let payload_state = match payload {
            Some(payload) => payload.payloads.as_deref(),
            None => self.world.payloads.states.get(&base.id),
        };
        let logistics_state = match payload {
            Some(payload) => payload.logistics.as_deref(),
            None => self.world.logistics.states.get_ref(reference),
        };
        if let Some(value) = sense_storage(
            self.world,
            self.units,
            self.frame.state,
            base.team,
            logistics_state,
            property,
        ) {
            output.setnum(value);
            return;
        }
        let carried_production = payload.and_then(|payload| payload.production.as_deref());
        let production_state = match payload {
            Some(_) => carried_production.map(|production| &production.state),
            None => self.world.production.states.get(&base.id),
        };
        let defense_state = match payload {
            Some(payload) => payload
                .defense
                .as_deref()
                .and_then(|state| state.defense.as_ref()),
            None => self.world.defense.states.get(&base.id),
        };
        let turret_state = match payload {
            Some(payload) => payload
                .defense
                .as_deref()
                .and_then(|state| state.turret.as_ref()),
            None => self.world.defense.turrets.states.get(&base.id),
        };
        use crate::world::blocks::defense::{
            runtime::DefenseRuntime, turrets::runtime::TurretRuntime,
        };
        use crate::world::blocks::payloads::{
            Payload, PayloadContent,
            runtime::{PayloadDefinition, PayloadSlot, PayloadState},
        };
        let payload_definition = self
            .world
            .payloads
            .definitions
            .get(&base.block.object_id())
            .map(|definition| definition.borrow());
        let unit_payload = match (payload_definition.as_deref(), payload_state) {
            (Some(PayloadDefinition::Units(definition)), Some(PayloadState::Units(state))) => {
                Some((definition, state))
            }
            _ => None,
        };
        let payload_sequence = match unit_payload {
            Some((_, state)) => state.get_payloads(),
            None => turret_state.and_then(TurretRuntime::get_payloads_state),
        };
        if let Some(state) = payload_state
            && matches!(property, LogicObject::Block(_) | LogicObject::Content { .. })
        {
            // A deconstructor senses its active payload exclusively. Other payload
            // blocks also consult Building.sense when the carried type differs.
            let active = state.payload_in_slot(PayloadSlot::Deconstructing);
            let matches = match (active.or_else(|| state.payload()), property) {
                (Some(Payload::Build(payload)), LogicObject::Block(block)) => {
                    payload.build.block == *block
                }
                (Some(Payload::Unit(payload)), LogicObject::Content { kind, id }) => {
                    *kind == ContentType::Unit as u8 && payload.unit.type_id == *id
                }
                _ => false,
            };
            if matches || active.is_some() {
                output.setnum(f64::from(matches));
                return;
            }
        }
        if let LogicObject::Block(reference) = property {
            output.setnum(payload_sequence.map_or(f64::NAN, |payloads| {
                payloads.get(&PayloadContent::Block(reference.clone())) as f64
            }));
            return;
        }
        if let LogicObject::Content { kind, id } = property {
            output.setnum(match kind {
                0 => base
                    .items
                    .as_ref()
                    .map_or(f64::NAN, |items| items.get(*id) as f64),
                4 => base
                    .liquids
                    .as_ref()
                    .map_or(f64::NAN, |liquids| liquids.get(*id) as f64),
                6 => payload_sequence.map_or(f64::NAN, |payloads| {
                    payloads.get(&PayloadContent::Unit(*id)) as f64
                }),
                _ => f64::NAN,
            });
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
                LAccess::Progress => {
                    output.setnum(state.sensed_progress());
                    return;
                }
                LAccess::Breaking => {
                    output.setnum(state.sensed_breaking());
                    return;
                }
                LAccess::Building => {
                    output.setobj(Some(LogicObject::Block(state.current.clone())));
                    return;
                }
                LAccess::Solid => {
                    output.setnum(f64::from(block.solid || state.check_solid(&self.world.blocks)));
                    return;
                }
                _ => {}
            }
        }
        if *access == LAccess::Progress {
            let progress = match (payload_state, payload_definition.as_deref()) {
                (Some(PayloadState::Producer(state)), _) => Some(state.progress),
                (Some(PayloadState::Extra(state)), Some(PayloadDefinition::Extra(definition))) => {
                    state.progress(definition)
                }
                _ => None,
            };
            if let Some(progress) = progress {
                output.setnum(progress as f64);
                return;
            }
            if let Some(LogisticsState::LaunchPad(state)) = logistics_state
                && let Some(LogisticsBlock::LaunchPad(config)) =
                    self.world.logistics.definition(&base.block).as_deref()
            {
                output.setnum(state.progress(config) as f64);
                return;
            }
        }
        if *access == LAccess::Heat
            && let Some(heat) = carried_production.and_then(|production| production.heat.as_ref())
        {
            output.setnum(heat.heat as f64);
            return;
        }
        if let Some(value) =
            self.world
                .production
                .sense_state(base, production_state, block, *access)
        {
            output.setnum(value);
            return;
        }
        if let Some((definition, state)) = unit_payload {
            if let crate::logic::senseable::SensedObject::Object(value) =
                definition.sense_object(state, base, self.units, self.frame.state, *access)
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
            self.runtime
                .definitions
                .get(&base.block.object_id())
                .map(|definition| definition.borrow())
                .as_deref(),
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
                    self.runtime,
                    self.world,
                    self.units,
                    &display.root,
                )
                .unwrap()
                .display()
                .unwrap();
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
                LAccess::PayloadCount => {
                    output.setnum(
                        payload_sequence.map_or(0.0, |payloads| payloads.total() as f64)
                            + f64::from(state.payload().is_some()),
                    );
                    return;
                }
                LAccess::PayloadType => {
                    output.setobj(state.payload().map(|payload| match payload {
                        crate::world::blocks::payloads::Payload::Unit(payload) => {
                            LogicObject::Content {
                                kind: 6,
                                id: payload.unit.type_id,
                            }
                        }
                        crate::world::blocks::payloads::Payload::Build(payload) => {
                            LogicObject::Block(payload.build.block.clone())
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
        if let Some(crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state)) =
            defense_state
        {
            if matches!(
                access,
                LAccess::BuildX | LAccess::BuildY | LAccess::Building | LAccess::Breaking
            ) {
                crate::logic::unit_sense::sense(
                    self.units,
                    &state.unit,
                    property,
                    output,
                    self.world,
                    self.frame,
                );
                return;
            }
        }
        if let Some(value) = logistics_state.and_then(|state| state.sense(*access)) {
            output.setnum(value);
            return;
        }
        if let Some(definition) = self
            .world
            .defense
            .turrets
            .blocks
            .get(&base.block.object_id())
        {
            let definition = definition.borrow();
            let turret = turret_state.unwrap();
            if let Some(value) = TurretRuntime::sense_state(&definition, base, turret, *access) {
                output.setnum(value);
                return;
            }
            match access {
                LAccess::Range => {
                    output.setnum(
                        (turret.range(&definition, base, &self.combat.bullet_types) / 8.0) as f64,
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
                let item = first_item(logistics_state, production_state, base.items.as_ref());
                output.setobj(item.map(|id| LogicObject::Content {
                    kind: ContentType::Item as u8,
                    id,
                }));
                return;
            }
            LAccess::Config => {
                use crate::world::blocks::units::CargoState;
                let item = |id| LogicObject::Content {
                    kind: ContentType::Item as u8,
                    id,
                };
                let content = |content: &PayloadContent| match content {
                    PayloadContent::Block(block) => LogicObject::Block(block.clone()),
                    PayloadContent::Unit(id) => LogicObject::Content {
                        kind: ContentType::Unit as u8,
                        id: *id,
                    },
                    PayloadContent::Other(key) => LogicObject::Content {
                        kind: key.content_type as u8,
                        id: key.id,
                    },
                };
                let value = match payload_state {
                    Some(PayloadState::Router(router)) => router.sorted.as_ref().map(content),
                    Some(PayloadState::Extra(PayloadExtraState::Source(source))) => {
                        source.config().as_ref().map(content)
                    }
                    Some(PayloadState::Producer(state))
                        if matches!(
                            payload_definition.as_deref(),
                            Some(PayloadDefinition::Constructor(_))
                        ) =>
                    {
                        state.recipe.clone().map(LogicObject::Block)
                    }
                    _ => match logistics_state {
                        Some(LogisticsState::ItemSource(state)) => state.output_item.map(item),
                        Some(LogisticsState::LiquidSource(state)) => {
                            state.source.map(|id| LogicObject::Content {
                                kind: ContentType::Liquid as u8,
                                id,
                            })
                        }
                        Some(LogisticsState::Sorter(state)) => state.sort_item.map(item),
                        Some(LogisticsState::DuctRouter(state)) => state.sort_item.map(item),
                        Some(LogisticsState::StackRouter(state)) => {
                            state.router.sort_item.map(item)
                        }
                        Some(LogisticsState::Unloader(state)) => state.sort_item.map(item),
                        Some(LogisticsState::DirectionalUnloader(state)) => {
                            state.unload_item.map(item)
                        }
                        Some(LogisticsState::LandingPad(state)) => state.config.map(item),
                        _ => {
                            let cargo = match payload {
                                Some(payload) => payload.cargo.as_ref(),
                                None => self.world.cargo.states.get(&base.id),
                            };
                            cargo.and_then(|cargo| match &*cargo.borrow() {
                                CargoState::UnloadPoint(state) => state.item.map(item),
                                CargoState::Loader(_) => None,
                            })
                        }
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
            LAccess::Range => match self
                .runtime
                .definitions
                .get(&base.block.object_id())
                .map(|definition| definition.borrow())
                .as_deref()
            {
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
            LAccess::ItemCapacity => {
                if block.has_items {
                    block.item_capacity as f64
                } else {
                    0.0
                }
            }
            LAccess::LiquidCapacity => {
                if block.has_liquids {
                    block.liquid_capacity as f64
                } else {
                    0.0
                }
            }
            LAccess::PowerCapacity => block
                .cons_power
                .as_ref()
                .map_or(0.0, |c| c.power().capacity as f64),
            LAccess::PowerNetIn
            | LAccess::PowerNetOut
            | LAccess::PowerNetStored
            | LAccess::PowerNetCapacity => base.power.as_ref().map_or(0.0, |power| {
                let graph = self.world.power_graph(power.graph);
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
                match self
                    .runtime
                    .definitions
                    .get(&base.block.object_id())
                    .map(|definition| definition.borrow())
                    .as_deref()
                {
                    Some(LogicDefinition::Display(def)) => def.display_size as f64,
                    _ => f64::NAN,
                }
            }
            _ => f64::NAN,
        };
        output.setnum(numeric);
    }
}
// CoreBuild.sense and StorageBuild.sense delegate only itemCapacity across the link.
fn sense_storage(
    world: &World,
    units: &UnitWorld,
    state: &GameState,
    team: TeamId,
    logistics: Option<&LogisticsState>,
    property: &LogicObject,
) -> Option<f64> {
    use crate::world::blocks::storage::core_lifecycle::core_state_in_world;
    match (logistics?, property) {
        (LogisticsState::Core(core), LogicObject::Access(LAccess::ItemCapacity)) => {
            Some(core.storage_capacity as f64)
        }
        (
            LogisticsState::Storage {
                linked_core: Some(core),
            },
            LogicObject::Access(LAccess::ItemCapacity),
        ) => Some(core_state_in_world(world, units, core).storage_capacity as f64),
        (LogisticsState::Core(_), LogicObject::Access(LAccess::MaxUnits)) => {
            Some(units.unit_payload_cap(state, team) as f64)
        }
        (LogisticsState::Core(_), LogicObject::Content { kind, id })
            if *kind == ContentType::Unit as u8 =>
        {
            Some(state.teams.get(team).map_or(0, |data| data.count_type(*id)) as f64)
        }
        _ => None,
    }
}

fn first_item(
    logistics: Option<&LogisticsState>,
    production: Option<&crate::world::blocks::production::runtime::ProductionState>,
    items: Option<&crate::world::modules::ItemModule>,
) -> Option<ContentId> {
    use crate::world::blocks::production::runtime::ProductionState;
    if let Some(LogisticsState::Conveyor(state)) = logistics
        && state.len > 0
    {
        return state.first_item();
    }
    match production {
        // DrillBuild.senseObject returns the selected ore even if the inventory is empty.
        Some(ProductionState::Drill { dominant_item, .. })
        | Some(ProductionState::BurstDrill { dominant_item, .. }) => *dominant_item,
        _ => items.and_then(|items| items.first()),
    }
}

fn sense_content(
    content: &impl Senseable,
    property: &LogicObject,
    output: &mut LVar,
    globals: &GlobalVars,
) {
    match property {
        LogicObject::Content { kind, id } => {
            output.setnum(content.sense_content(*kind, *id));
            return;
        }
        LogicObject::Block(block) => {
            output.setnum(content.sense_content(ContentType::Block as u8, block.id()));
            return;
        }
        _ => {}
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::{LAssembler, LExecutor, LInstruction};

    #[test]
    fn team_sensors_read_identity_color_and_content_in_world_logic() -> std::io::Result<()> {
        use crate::{
            arc::settings::Settings,
            core::{
                Logic,
                net_server::NetServer,
                runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
            },
            game::Universe,
            maps::filters::LogicFilter,
            net::{Net, administration::Administration},
            service::AchievementContext,
            world::BlockClass,
        };

        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut registry = ContentRegistry::new();
        registry.register(ContentType::Item, "copper").unwrap();
        let mut logic = Logic::new(World::new(blocks, 1, 0), Vec::new(), 0);
        logic
            .world
            .processors
            .globals
            .register_content(&registry, &logic.world.blocks, |_, _| true);
        let mut settings = Settings::new();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut Net::default(),
            net_server: &mut NetServer::new(Administration::load(&settings)?, true),
            net_client: None,
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 1),
            registry: &registry,
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };
        let filter = LogicFilter {
            code: Some(
                "sensor tid @sharded @id\nsensor tname @sharded @name\n\
                 sensor tint @sharded @color\nsensor dead @sharded @dead\n\
                 sensor amount @sharded @copper\nsensor other @sharded @crux\n\
                 lookup team t 255\nsensor last t @name"
                    .into(),
            ),
            looping: false,
        };
        let exec = LogicRuntime::run_map_filter(
            &filter,
            &mut logic.world,
            &mut logic.units,
            &mut logic.combat,
            &mut logic.weather,
            &mut frame,
            1.0,
        )
        .unwrap()
        .unwrap();
        let var = |name| exec.optional_var_named(name).unwrap().borrow().clone();
        assert_eq!(var("tid").numval, 1.0);
        assert_eq!(var("tname").obj(), Some(&LogicObject::string("sharded")));
        assert_eq!(var("tint").numval.to_bits(), 0xffd37fff);
        assert_eq!(var("amount").num_or_nan(), 0.0);
        assert!(var("dead").num_or_nan().is_nan());
        assert!(var("other").num_or_nan().is_nan());
        assert_eq!(var("last").obj(), Some(&LogicObject::string("team#255")));
        Ok(())
    }

    #[test]
    fn bullet_sensors_distinguish_live_fields_from_type_values_and_removed_state() {
        use crate::entities::bullet::{Bullet, BulletDefinition, BulletType};
        let mut definition = BulletType::new(4.0, 20.0);
        definition.hit_size = 12.0;
        definition.range = 102.0;
        let types = [BulletDefinition::Base(definition)];
        let mut bullet = Bullet::new(81, 0, 1);
        bullet.added = true;
        bullet.damage = 9.0;
        bullet.rotation = 125.0;
        bullet.vel.set(0.0, 2.0);
        bullet.aim_x = 24.0;
        bullet.time = 15.0;
        for (access, expected) in [
            (LAccess::Health, 9.0),
            (LAccess::MaxHealth, 20.0),
            (LAccess::Rotation, 125.0),
            (LAccess::Speed, 30.0),
            (LAccess::VelocityY, 15.0),
            (LAccess::Size, 1.5),
            (LAccess::Range, 102.0),
            (LAccess::ShootX, 3.0),
            (LAccess::BulletTime, 15.0),
            (LAccess::Dead, 0.0),
        ] {
            assert_eq!(
                sense_bullet(&bullet, access, &types),
                expected,
                "{access:?}"
            );
        }
        bullet.reset_generated();
        assert_eq!(sense_bullet(&bullet, LAccess::Dead, &types), 1.0);
    }

    #[test]
    fn setprop_payload_type_creates_and_pops_detached_payloads() -> std::io::Result<()> {
        use crate::{
            entities::comp::unit_comp::Unit,
            game::team::SHARDED,
            type_::{UnitEntityKind, UnitType},
            world::{BlockClass, blocks::payloads::Payload},
        };

        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "payload-wall");
        block.destructible = true;
        let block = blocks.declare(block, BlockClass::Block);
        let mut world = World::new(blocks, 0, 0);
        world.resize(1, 1);
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            crate::game::Teams::default().unit_counts(),
            2,
        );
        let mut carrier_definition = UnitType::new(0, "carrier");
        carrier_definition.constructor = UnitEntityKind::Payload;
        carrier_definition.payload_capacity = 80.0;
        let mut payload_definition = UnitType::new(1, "payload-unit");
        payload_definition.hit_size = 4.0;
        units.unit_types.insert(0, carrier_definition.into());
        units.unit_types.insert(1, payload_definition.into());
        let carrier = Unit::new(100, units.unit_type(0), SHARDED);
        let carrier_ref = carrier.unit_ref();
        units.unit_group.add(carrier_ref.clone());
        units.units.insert(carrier.id, carrier);
        let rules = Rules::default();

        let unit = LogicObject::Content {
            kind: ContentType::Unit as u8,
            id: 1,
        };
        set_payload_type(&mut world, &mut units, &rules, &carrier_ref, Some(&unit))?;
        let payload_ref = {
            let carrier = units.resolve_ref(&world, &carrier_ref, None);
            assert_eq!(carrier.payloads.len(), 1);
            let Payload::Unit(payload) = &carrier.payloads[0] else {
                panic!("the unit type creates a UnitPayload")
            };
            assert!(payload.controller_state.is_some());
            assert!(!payload.unit.added);
            payload.unit.unit_ref()
        };
        assert_eq!(units.resolve_ref(&world, &payload_ref, None).type_id, 1);

        let block = LogicObject::Block(block);
        set_payload_type(&mut world, &mut units, &rules, &carrier_ref, Some(&block))?;
        set_payload_type(&mut world, &mut units, &rules, &carrier_ref, Some(&block))?;
        assert!(matches!(
            units.units[&100].payloads.as_slice(),
            [Payload::Unit(_), Payload::Build(_)]
        ));
        assert!(world.buildings.is_empty());
        set_payload_type(&mut world, &mut units, &rules, &carrier_ref, None)?;
        assert_eq!(
            units.resolve_ref(&world, &carrier_ref, None).payloads.len(),
            1
        );
        set_payload_type(&mut world, &mut units, &rules, &carrier_ref, None)?;
        assert!(
            units
                .resolve_ref(&world, &carrier_ref, None)
                .payloads
                .is_empty()
        );
        assert_eq!(units.resolve_ref(&world, &payload_ref, None).type_id, 1);

        let ordinary = Unit::new(101, units.unit_type(1), SHARDED);
        let ordinary_ref = ordinary.unit_ref();
        units.unit_group.add(ordinary_ref.clone());
        units.units.insert(ordinary.id, ordinary);
        set_payload_type(&mut world, &mut units, &rules, &ordinary_ref, Some(&unit))?;
        assert!(
            units
                .resolve_ref(&world, &ordinary_ref, None)
                .payloads
                .is_empty()
        );

        Ok(())
    }

    #[test]
    fn map_area_normalizes_before_comparing_and_retains_the_last_limits() {
        let mut rules = Rules::default();
        assert!(resize_map_area(&mut rules, 20, 12, [-1, -2, 25, 13]).is_none());
        let before = resize_map_area(&mut rules, 20, 12, [5, -1, 25, 10]).unwrap();
        assert_eq!(
            (before.x, before.y, before.width, before.height),
            (-1., -1., 0., 0.)
        );
        assert!(rules.limit_map_area);
        assert!(resize_map_area(&mut rules, 20, 12, [5, 0, 20, 10]).is_none());
        let before = resize_map_area(&mut rules, 20, 12, [0, 0, 20, 12]).unwrap();
        assert_eq!(
            (before.x, before.y, before.width, before.height),
            (5., 0., 20., 10.)
        );
        assert!(!rules.limit_map_area);
        assert_eq!(
            (
                rules.limit_x,
                rules.limit_y,
                rules.limit_width,
                rules.limit_height
            ),
            (5, 0, 20, 10)
        );
    }

    #[test]
    fn cutscene_pan_accepts_equal_operands_in_tile_coordinates() {
        let code = "cutscene pan 100 100 0.06 0\ncutscene active flag flag flag flag";
        let asm = LAssembler::assemble(code, true, &GlobalVars::new(1)).unwrap();
        let mut cutscene = LogicCutsceneState::default();
        for instruction in &asm.instructions {
            let LInstruction::Cutscene { action, params } = instruction else {
                unreachable!()
            };
            cutscene.apply(*action, params, &mut Vec::new());
        }
        assert_eq!(cutscene.pan, [800.0, 800.0]);
        assert_eq!(cutscene.speed, 0.06);
        assert!(asm.get_var("flag").unwrap().borrow().bool());
    }

    #[test]
    fn cutscene_shake_is_global_and_uses_seconds_without_activating_pan() {
        let asm =
            LAssembler::assemble("cutscene shake 5 0.25 0 0", true, &GlobalVars::new(1)).unwrap();
        let LInstruction::Cutscene { action, params } = &asm.instructions[0] else {
            unreachable!()
        };
        let mut cutscene = LogicCutsceneState::default();
        let mut events = Vec::new();
        cutscene.apply(*action, params, &mut events);
        assert!(!cutscene.active);
        assert!(matches!(
            events.as_slice(),
            [crate::entities::CombatEvent::ShakeGlobal {
                intensity: 5.0,
                duration: 15.0
            }]
        ));
    }

    #[test]
    fn circular_query_swaps_the_last_match_across_team_boundaries() {
        use crate::logic::QueryShape;
        let tree = |team: TeamId| vec![team * 10, team * 10 + 1];
        let teams = [2, 1];
        assert_eq!(
            query_objects(&teams, QueryShape::Rect, tree, |_| unreachable!()),
            [20, 21, 10, 11]
        );
        assert_eq!(
            query_objects(&teams, QueryShape::Circle, tree, |&id| id != 20),
            [11, 21, 10]
        );
    }

    #[test]
    fn mobile_marker_and_localeprint_use_different_bundle_keys() {
        let mut bundle = crate::ui::Bundle::default();
        bundle.put("hint", "bundle");
        bundle.put("hint.mobile", "touch");
        let mut locales = crate::type_::MapLocales::default();
        let locale = LogicLocale {
            locale: "zh",
            bundle: Some(&bundle),
            mobile: true,
        };
        assert_eq!(locale.property(&locales, "hint", false), "bundle");
        assert_eq!(locale.property(&locales, "hint", true), "touch");
        locales
            .entry("zh".into())
            .or_default()
            .insert("hint".into(), "map".into());
        assert_eq!(locale.property(&locales, "hint", true), "map");
        locales
            .entry("en".into())
            .or_default()
            .insert("hint.mobile".into(), "map touch".into());
        assert_eq!(locale.property(&locales, "hint", false), "map touch");
        assert_eq!(locale.property(&locales, "hint", true), "map touch");
    }

    #[test]
    fn linked_storage_shares_only_the_cores_item_capacity() {
        use crate::world::{BlockClass, Building, blocks::storage::CoreBuild};
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let core = Building::new(&Block::new(1, "core"), 1, (0, 0), 0);
        let mut world = World::new(blocks, 0, 0);
        world.logistics.states.insert_for(
            &core.reference,
            core.tile,
            LogisticsState::Core(CoreBuild::new(2500)),
        );
        let mut state = GameState::default();
        let units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            state.teams.unit_counts(),
            3,
        );
        state.rules.unit_cap = 4;
        state
            .teams
            .get_mut(core.team)
            .building_index
            .borrow_mut()
            .unit_cap = 8;
        units.update_count(core.team, 2, 3);
        let linked = LogisticsState::Storage {
            linked_core: Some(core.object_ref()),
        };
        let sensor = |logistics, property| {
            sense_storage(
                &world,
                &units,
                &state,
                core.team,
                Some(logistics),
                &property,
            )
        };
        let data = world.logistics.states.get_ref(&core.reference).unwrap();
        let capacity = LogicObject::Access(LAccess::ItemCapacity);
        let cap = LogicObject::Access(LAccess::MaxUnits);
        let unit = LogicObject::Content {
            kind: ContentType::Unit as u8,
            id: 2,
        };
        assert_eq!(sensor(data, capacity.clone()), Some(2500.0));
        assert_eq!(sensor(&linked, capacity), Some(2500.0));
        assert_eq!(sensor(data, cap.clone()), Some(12.0));
        assert_eq!(sensor(data, unit.clone()), Some(3.0));
        assert_eq!(sensor(&linked, cap), None);
        assert_eq!(sensor(&linked, unit), None);
    }

    #[test]
    fn setrule_ban_and_unban_use_block_identity_and_unit_type() {
        let block = Block::new(1, "wall").reference();
        let mut globals = GlobalVars::new(1);
        globals.put_object("@wall", Some(LogicObject::Block(block.clone())), false);
        globals.put_object(
            "@dagger",
            Some(LogicObject::Content {
                kind: ContentType::Unit as u8,
                id: 2,
            }),
            false,
        );
        let code =
            "setrule ban @wall\nsetrule ban @dagger\nsetrule unban @wall\nsetrule unban @dagger";
        let asm = LAssembler::assemble(code, true, &globals).unwrap();
        let mut rules = Rules::default();
        for (index, instruction) in asm.instructions.iter().enumerate() {
            let LInstruction::SetRule { rule, value, .. } = instruction else {
                unreachable!()
            };
            set_content_ban(
                &mut rules,
                value.borrow().obj(),
                *rule == crate::logic::LogicRule::Ban,
            );
            assert_eq!(rules.is_block_banned(&block), index < 2);
            assert_eq!(rules.is_unit_banned(2), matches!(index, 1 | 2));
        }
    }

    #[test]
    fn drill_first_item_uses_ore_selection_not_inventory_order() {
        use crate::world::blocks::production::runtime::ProductionState;
        let mut items = crate::world::modules::ItemModule::new(3);
        items.add(0, 1);
        let drill = ProductionState::Drill {
            progress: 0.0,
            warmup: 0.0,
            time_drilled: 0.0,
            last_drill_speed: 0.0,
            dominant_item: Some(2),
            dominant_items: 1,
        };
        let carried = ProductionState::BurstDrill {
            progress: 0.0,
            warmup: 0.0,
            time_drilled: 0.0,
            last_drill_speed: 0.0,
            dominant_item: None,
            dominant_items: 0,
            smooth_progress: 0.0,
            invert_time: 0.0,
        };
        assert_eq!(first_item(None, Some(&drill), Some(&items)), Some(2));
        assert_eq!(first_item(None, Some(&carried), Some(&items)), None);
        assert_eq!(first_item(None, None, Some(&items)), Some(0));
    }

    #[test]
    fn transport_sensors_use_front_item_and_live_progress() {
        use crate::world::blocks::distribution::{ConveyorBuild, DuctBuild, MassDriverBuild};
        let mut items = crate::world::modules::ItemModule::new(3);
        items.add(0, 1);
        items.add(2, 1);
        let belt = LogisticsState::Conveyor(ConveyorBuild {
            len: 2,
            ids: [0, 2, 0],
            ys: [0.25, 0.75, 0.0],
            ..Default::default()
        });
        let duct = LogisticsState::Duct(DuctBuild {
            progress: 1.25,
            ..Default::default()
        });
        let driver = LogisticsState::MassDriver(MassDriverBuild {
            reload_counter: 0.75,
            ..Default::default()
        });
        assert_eq!(first_item(Some(&belt), None, Some(&items)), Some(2));
        assert_eq!(belt.sense(LAccess::Progress), Some(0.75));
        assert_eq!(duct.sense(LAccess::Progress), Some(1.25));
        assert_eq!(driver.sense(LAccess::Progress), Some(0.25));
    }

    #[test]
    fn marker_literal_and_weather_operands_keep_java_variable_ids() {
        let code = "makemarker shape mid mx my true\nweathersense active weather";
        let asm = LAssembler::assemble(code, true, &GlobalVars::new(1)).unwrap();
        let exec = LExecutor::load(asm, 0);
        let names: Vec<_> = exec.vars.iter().map(|v| v.borrow().name.clone()).collect();
        assert_eq!(names, ["@counter", "mid", "mx", "my", "weather", "active"]);

        let LInstruction::MakeMarker { kind, .. } = &exec.instructions[0] else {
            unreachable!()
        };
        let mut markers = crate::game::MapMarkers::default();
        make_marker(&mut markers, kind, 7, 3.0, 4.0, true);
        make_marker(&mut markers, "Line", 7, 0.0, 0.0, false);
        let marker = markers.get_mut(7).unwrap();
        assert_eq!(marker.type_name(), "Shape");
        let pos = marker.position_mut().unwrap();
        assert_eq!((pos.x, pos.y), (24.0, 32.0));
        make_marker(&mut markers, "Minimap", 7, 0.0, 0.0, true);
        assert_eq!(markers.get(7).unwrap().type_name(), "Point");
    }
}
