// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
use super::{
    LogicBlock, LogicBuild, LogicDisplay, LogicDisplayBuild, MemoryBlock, MemoryBuild,
    MessageBlock, MessageBuild,
};
use crate::{
    ContentId, EntityId,
    content::ContentRegistry,
    core::World,
    ctype::ContentType,
    entities::unit_world::UnitWorld,
    game::{GameState, Rules, Team},
    logic::{
        AssembleError, GlobalVars, LAccess, LVar, LogicAccess, LogicHost, LogicObject, Senseable,
        VarRef,
    },
    world::Block,
};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug)]
pub enum LogicDefinition {
    Processor(LogicBlock),
    Memory(MemoryBlock),
    Message(MessageBlock),
    Display(LogicDisplay),
}
pub enum LogicState {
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
    pub definitions: BTreeMap<ContentId, LogicDefinition>,
    pub states: BTreeMap<EntityId, LogicState>,
    pub globals: GlobalVars,
    pub registry: ContentRegistry,
    pub rendering: LogicRendering,
    pub net_client: bool,
    pub emoji_codes: HashMap<(u8, ContentId), u16>,
    pub displays: Vec<EntityId>,
    building_names: HashMap<EntityId, String>,
    unit_names: HashMap<EntityId, String>,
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
            emoji_codes: HashMap::new(),
            displays: Vec::new(),
            building_names: HashMap::new(),
            unit_names: HashMap::new(),
        }
    }
}
impl LogicRuntime {
    pub fn configure_link(
        &mut self,
        id: EntityId,
        position: crate::TilePosition,
        world: &mut World,
        rules: &Rules,
    ) {
        let base = world.buildings[&id].clone();
        let own = world.block(base.block);
        if !LogicBlock::accessible(own, rules) {
            return;
        }
        let LogicDefinition::Processor(def) = &self.definitions[&base.block] else {
            unreachable!()
        };
        let target = world.build_at(position);
        if !def.valid_link(&base, world, target, rules) {
            return;
        }
        let target = target.unwrap().clone();
        let LogicState::Processor(processor) = self.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        let old_size = processor.links.len();
        processor.links.retain_mut(|link| {
            let remove = world
                .build(link.x, link.y)
                .is_some_and(|building| building.id == target.id);
            if remove {
                link.try_set(&processor.executor, None);
            }
            !remove
        });
        if old_size > processor.links.len() {
            if world.block(target.block).auto_reset_enabled
                && target.last_disabler == Some(base.tile)
            {
                world.buildings.get_mut(&target.id).unwrap().enabled = true;
            }
        } else {
            let name = processor.find_link_name(world.block(target.block));
            let mut link = super::LogicLink::new(target.tile_x(), target.tile_y(), name, true);
            link.last_build = Some(target.id);
            link.last_block = Some(target.block);
            link.try_set(&processor.executor, Some(target.id));
            processor.links.push(link);
        }
        processor.update_links(world);
    }
    pub fn configure_tag(&mut self, id: EntityId, tag: &str, world: &World, rules: &Rules) {
        let base = &world.buildings[&id];
        let block = world.block(base.block);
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
    pub fn register(&mut self, id: ContentId, definition: LogicDefinition) {
        self.definitions.insert(id, definition);
    }
    /// Subclass data comes from the fixed upstream Blocks.java declarations.
    pub fn register_blocks(&mut self, blocks: &[Block], registry: &ContentRegistry) {
        self.registry = registry.clone();
        self.globals.register_content(registry, |kind, id| {
            kind != ContentType::Block
                || !blocks[id as usize]
                    .subclass
                    .as_deref()
                    .is_some_and(|s| s.starts_with("Legacy"))
        });
        for block in blocks {
            let definition = match block.subclass.as_deref() {
                Some("MemoryBlock") => LogicDefinition::Memory(MemoryBlock {
                    memory_capacity: match block.name.as_str() {
                        "memory-cell" => 64,
                        "memory-bank" | "world-cell" => 512,
                        _ => 32,
                    },
                }),
                Some("MessageBlock") => LogicDefinition::Message(MessageBlock::default()),
                Some("LogicDisplay") => LogicDefinition::Display(LogicDisplay {
                    display_size: match block.name.as_str() {
                        "logic-display" => 80,
                        "large-logic-display" => 176,
                        _ => 64,
                    },
                    ..LogicDisplay::default()
                }),
                Some("LogicBlock") => {
                    let mut definition = LogicBlock::default();
                    match block.name.as_str() {
                        "micro-processor" => definition.instructions_per_tick = 2,
                        "logic-processor" => {
                            definition.instructions_per_tick = 8;
                            definition.range = 176.0;
                        }
                        "hyper-processor" => {
                            definition.instructions_per_tick = 25;
                            definition.range = 336.0;
                        }
                        "world-processor" => {
                            definition.instructions_per_tick = 8;
                            definition.range = f32::MAX;
                            definition.max_instructions_per_tick = 1000;
                        }
                        _ => {}
                    }
                    LogicDefinition::Processor(definition)
                }
                _ => continue,
            };
            self.register(block.id, definition);
        }
    }
    pub fn created(&mut self, id: EntityId, block_id: ContentId, privileged: bool) {
        let Some(definition) = self.definitions.get(&block_id) else {
            return;
        };
        let state = match definition {
            LogicDefinition::Processor(def) => {
                LogicState::Processor(LogicBuild::new(def, privileged, &self.globals))
            }
            LogicDefinition::Memory(def) => {
                LogicState::Memory(MemoryBuild::new(def.memory_capacity))
            }
            LogicDefinition::Message(_) => LogicState::Message(MessageBuild::default()),
            LogicDefinition::Display(_) => {
                let index = self.displays.len() as i32;
                self.displays.push(id);
                LogicState::Display(LogicDisplayBuild::new(id, index))
            }
        };
        self.states.insert(id, state);
    }
    pub fn removed(&mut self, id: EntityId) -> Vec<EntityId> {
        match self.states.remove(&id) {
            Some(LogicState::Processor(processor)) => {
                return processor.executor.links.into_iter().flatten().collect();
            }
            Some(LogicState::Display(display)) => {
                let last = self.displays.pop().unwrap();
                if (display.index as usize) < self.displays.len() {
                    self.displays[display.index as usize] = last;
                    let LogicState::Display(last) = self.states.get_mut(&last).unwrap() else {
                        unreachable!()
                    };
                    last.index = display.index;
                }
            }
            _ => {}
        }
        Vec::new()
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
        let LogicDefinition::Processor(def) = &self.definitions[&base.block] else {
            unreachable!()
        };
        let LogicState::Processor(state) = self.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        state.update_code(code, keep, def, base, world, rules, &self.globals)
    }
    pub fn configure_message(&mut self, id: EntityId, text: &[u16], world: &World, rules: &Rules) {
        let base = &world.buildings[&id];
        let LogicDefinition::Message(def) = &self.definitions[&base.block] else {
            unreachable!()
        };
        let LogicState::Message(state) = self.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        state.configure(text, def, world.block(base.block), rules);
    }
    pub fn update(&mut self, world: &mut World, units: &UnitWorld, state: &GameState, delta: f32) {
        self.globals.update_time(
            state.tick,
            state.wave,
            state.wavetime,
            world.width(),
            world.height(),
        );
        for unit in units.units.values() {
            self.unit_names
                .insert(unit.id, units.unit_type(unit.type_id).name.clone());
        }
        for base in world.buildings.values() {
            self.building_names
                .insert(base.id, world.block(base.block).name.clone());
            if self.definitions.contains_key(&base.block) && !self.states.contains_key(&base.id) {
                self.created(base.id, base.block, world.block(base.block).privileged);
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
        let ids: Vec<_> = self
            .states
            .iter()
            .filter_map(|(id, s)| matches!(s, LogicState::Processor(_)).then_some(*id))
            .collect();
        for id in ids {
            if !world.buildings.contains_key(&id) {
                self.states.remove(&id);
                continue;
            }
            let LogicState::Processor(mut processor) = self.states.remove(&id).unwrap() else {
                unreachable!()
            };
            let base = world.buildings[&id].clone();
            let LogicDefinition::Processor(def) = self.definitions[&base.block].clone() else {
                unreachable!()
            };
            processor.refresh_links(&def, &base, world, &state.rules);
            let current = ProcessorView::from_processor(id, &processor);
            let globals = self.globals.clone();
            let mut host = WorldLogicHost {
                world,
                units,
                runtime: self,
                globals: &globals,
                current: Some(current),
            };
            processor.update(
                &def,
                &base,
                state.rules.disable_world_processors,
                &mut host,
                delta,
            );
            if world.buildings.contains_key(&id) {
                self.states.insert(id, LogicState::Processor(processor));
            }
        }
    }
}
pub struct ProcessorView {
    pub id: EntityId,
    pub vars: Vec<VarRef>,
    pub links: Vec<Option<EntityId>>,
    pub named_links: HashMap<String, EntityId>,
}
impl ProcessorView {
    fn from_processor(id: EntityId, processor: &LogicBuild) -> Self {
        Self {
            id,
            vars: processor.executor.vars.clone(),
            links: processor.executor.links.clone(),
            named_links: processor
                .links
                .iter()
                .filter(|l| l.valid)
                .filter_map(|l| l.last_build.map(|id| (l.name.clone(), id)))
                .collect(),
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
                        .copied()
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
                    .copied()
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
pub struct WorldLogicHost<'a> {
    pub world: &'a mut World,
    pub units: &'a UnitWorld,
    pub runtime: &'a mut LogicRuntime,
    pub globals: &'a GlobalVars,
    pub current: Option<ProcessorView>,
}
impl LogicHost for WorldLogicHost<'_> {
    fn get_block(&self, x: i32, y: i32, layer: crate::logic::TileLayer) -> Option<LogicObject> {
        let tile = self.world.tile(x, y)?;
        match layer {
            crate::logic::TileLayer::Building => tile.build.map(LogicObject::Building),
            crate::logic::TileLayer::Floor => Some(LogicObject::Content {
                kind: 1,
                id: tile.floor,
            }),
            crate::logic::TileLayer::Ore => Some(LogicObject::Content {
                kind: 1,
                id: tile.overlay,
            }),
            crate::logic::TileLayer::Block => Some(LogicObject::Content {
                kind: 1,
                id: tile.block,
            }),
        }
    }
    fn set_block(
        &mut self,
        x: i32,
        y: i32,
        layer: crate::logic::TileLayer,
        id: ContentId,
        team: crate::TeamId,
        rotation: i32,
    ) {
        use crate::logic::TileLayer;
        if self.runtime.net_client {
            return;
        }
        let Some(tile) = self.world.tile(x, y) else {
            return;
        };
        let block = self.world.block(id);
        match layer {
            TileLayer::Ore => {
                if (block.is_overlay() || block.is_air()) && tile.overlay != id {
                    self.world.set_overlay(x, y, id);
                }
            }
            TileLayer::Floor => {
                if block.is_floor() && !block.is_overlay() && !block.is_air() && tile.floor != id {
                    self.world.set_floor(x, y, id);
                }
            }
            TileLayer::Block => {
                if (!block.is_floor() || block.is_air())
                    && (tile.block != id
                        || tile
                            .build
                            .and_then(|id| self.world.buildings.get(&id))
                            .map_or(0, |b| b.team)
                            != team)
                {
                    let privileged = block.privileged;
                    if let Some(created) = self.world.set_block(x, y, id, team, rotation) {
                        self.runtime.created(created, id, privileged);
                    }
                }
            }
            TileLayer::Building => {}
        }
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
    fn display_root_index(&self, id: EntityId) -> Option<i32> {
        match self.runtime.states.get(&id) {
            Some(LogicState::Display(d)) => match self.runtime.states.get(&d.root) {
                Some(LogicState::Display(root)) => Some(root.index),
                _ => None,
            },
            _ => None,
        }
    }
    fn draw(&mut self, id: EntityId, commands: &[i64], access: LogicAccess) {
        let Some(building) = self.world.buildings.get(&id) else {
            return;
        };
        if !LogicDisplayBuild::drawable(building, self.world.block(building.block), access) {
            return;
        }
        if let Some(LogicState::Display(display)) = self.runtime.states.get_mut(&id) {
            display.draw(commands);
        }
    }
    fn read(
        &mut self,
        target: &LogicObject,
        position: &LVar,
        output: &mut LVar,
        access: LogicAccess,
    ) {
        let LogicObject::Building(id) = target else {
            output.setobj(None);
            return;
        };
        let Some(base) = self.world.buildings.get(id) else {
            output.setobj(None);
            return;
        };
        if let Some(LogicState::Message(message)) = self.runtime.states.get(id) {
            if MessageBuild::readable(base) {
                message.read(position, output);
            } else {
                output.setobj(None);
            }
            return;
        }
        if !MemoryBuild::readable(base, self.world.block(base.block), access) {
            output.setobj(None);
            return;
        }
        if let Some(current) = &self.current {
            if current.id == *id {
                current.read(position, output);
                return;
            }
        }
        match self.runtime.states.get(id) {
            Some(LogicState::Memory(memory)) => memory.read(position, output),
            Some(LogicState::Processor(processor)) => processor.read(position, output),
            _ => output.setobj(None),
        }
    }
    fn write(&mut self, target: &LogicObject, position: &LVar, value: &LVar, access: LogicAccess) {
        let LogicObject::Building(id) = target else {
            return;
        };
        let Some(base) = self.world.buildings.get(id) else {
            return;
        };
        if !MemoryBuild::readable(base, self.world.block(base.block), access) {
            return;
        }
        if let Some(current) = &self.current {
            if current.id == *id {
                current.write(position, value);
                return;
            }
        }
        match self.runtime.states.get_mut(id) {
            Some(LogicState::Memory(memory)) => memory.write(position, value),
            Some(LogicState::Processor(processor)) => processor.write(position, value),
            _ => {}
        }
    }
    fn print(&mut self, id: EntityId, text: &[u16], access: LogicAccess) {
        let Some(base) = self.world.buildings.get(&id) else {
            return;
        };
        if !MessageBuild::printable(base, self.world.block(base.block), access) {
            return;
        }
        if let (Some(LogicState::Message(message)), Some(LogicDefinition::Message(def))) = (
            self.runtime.states.get_mut(&id),
            self.runtime.definitions.get(&base.block),
        ) {
            message.print(text, def);
        }
    }
    fn name(&self, object: &LogicObject) -> Vec<u16> {
        let name = match object {
            LogicObject::String(text) => return text.to_vec(),
            LogicObject::Access(access) => access.name(),
            LogicObject::Team(id) => &Team::all()[*id as usize].name,
            LogicObject::Building(id) => self
                .world
                .buildings
                .get(id)
                .map(|base| self.world.block(base.block).name.as_str())
                .unwrap_or_else(|| &self.runtime.building_names[id]),
            LogicObject::Unit(id) => self
                .units
                .units
                .get(id)
                .map(|unit| self.units.unit_type(unit.type_id).name.as_str())
                .unwrap_or_else(|| &self.runtime.unit_names[id]),
            LogicObject::Content { kind, id } => self
                .runtime
                .registry
                .name(ContentType::ALL[*kind as usize], *id)
                .unwrap_or("[content]"),
            _ => "[object]",
        };
        name.encode_utf16().collect()
    }
    fn emoji(&self, kind: u8, id: i16) -> Option<u16> {
        if matches!(kind, 0 | 1 | 4 | 5 | 6 | 7 | 9 | 13) {
            Some(
                self.runtime
                    .emoji_codes
                    .get(&(kind, id))
                    .copied()
                    .unwrap_or(0),
            )
        } else {
            None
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
    ) {
        match target {
            LogicObject::Building(id) => self.sense_building(*id, property, output, access),
            LogicObject::Unit(id) => crate::logic::unit_sense::sense(
                self.units,
                *id,
                property,
                output,
                self.world,
                self.globals,
            ),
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
            _ => output.setobj(None),
        }
    }
}
impl WorldLogicHost<'_> {
    fn sense_building(
        &self,
        id: EntityId,
        property: &LogicObject,
        output: &mut LVar,
        _access: LogicAccess,
    ) {
        let Some(base) = self.world.buildings.get(&id) else {
            output.setobj(None);
            return;
        };
        let block = self.world.block(base.block);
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
                _ => f64::NAN,
            });
            return;
        }
        let LogicObject::Access(access) = property else {
            output.setobj(None);
            return;
        };
        match access {
            LAccess::Type => {
                output.setobj(Some(LogicObject::Content {
                    kind: 1,
                    id: base.block,
                }));
                return;
            }
            LAccess::FirstItem => {
                output.setobj(
                    base.items
                        .as_ref()
                        .and_then(|items| items.first())
                        .map(|id| LogicObject::Content { kind: 0, id }),
                );
                return;
            }
            LAccess::Config => {
                let value = match self.runtime.states.get(&id) {
                    Some(LogicState::Message(message)) => {
                        Some(LogicObject::String(message.message.clone().into()))
                    }
                    _ => None,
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
            LAccess::Dead => f64::from(base.dead),
            LAccess::Solid => f64::from(block.solid || base.check_solid()),
            LAccess::Team => base.team as f64,
            LAccess::Health => base.health as f64,
            LAccess::MaxHealth => base.max_health as f64,
            LAccess::Efficiency => base.efficiency as f64,
            LAccess::Timescale => base.time_scale as f64,
            LAccess::Rotation => base.rotation as f64,
            LAccess::Range => match self.runtime.definitions.get(&base.block) {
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
            LAccess::PowerCapacity => block.cons_power.as_ref().map_or(0.0, |c| c.capacity as f64),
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
            LAccess::Controlled
            | LAccess::PayloadCount
            | LAccess::CameraX
            | LAccess::CameraY
            | LAccess::CameraWidth
            | LAccess::CameraHeight => 0.0,
            LAccess::MemoryCapacity => match self.runtime.states.get(&id) {
                Some(LogicState::Memory(memory)) => memory.memory.len() as f64,
                _ => f64::NAN,
            },
            LAccess::BufferSize => match self.runtime.states.get(&id) {
                Some(LogicState::Message(message)) => message.message.len() as f64,
                Some(LogicState::Display(display)) => display.commands.len() as f64,
                _ => f64::NAN,
            },
            LAccess::Operations => match self.runtime.states.get(&id) {
                Some(LogicState::Display(display)) => display.operations as f64,
                _ => f64::NAN,
            },
            LAccess::DisplayWidth | LAccess::DisplayHeight => {
                match self.runtime.definitions.get(&base.block) {
                    Some(LogicDefinition::Display(def)) => def.display_size as f64,
                    _ => f64::NAN,
                }
            }
            _ => f64::NAN,
        };
        output.setnum(numeric);
    }
}
fn sense_content(
    content: &impl Senseable,
    property: &LogicObject,
    output: &mut LVar,
    globals: &GlobalVars,
) {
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
