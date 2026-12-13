// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
use crate::{
    EntityId,
    arc::math::Mathf,
    core::World,
    game::Rules,
    logic::{
        AssembleError, GlobalVars, LAssembler, LExecutor, LVar, LogicObject, VarRef,
    },
    world::{
        Block, Building, BuildingRef,
        meta::{BlockGroup, env},
    },
};
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    io,
};

#[derive(Clone, Debug)]
pub struct LogicBlock {
    pub max_instruction_scale: i32,
    pub instructions_per_tick: i32,
    pub max_instructions_per_tick: i32,
    pub range: f32,
}
impl Default for LogicBlock {
    fn default() -> Self {
        Self {
            max_instruction_scale: 5,
            instructions_per_tick: 1,
            max_instructions_per_tick: 40,
            range: 80.0,
        }
    }
}
impl LogicBlock {
    pub const MAX_BYTE_LEN: usize = 1024 * 100;
    pub const MAX_COMPRESSED_LEN: usize = 16000;
    pub const MAX_LINKS: i32 = 6000;
    pub const MAX_NAME_LENGTH: usize = 32;
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.configurable = true;
        block.group = BlockGroup::Logic;
        block.schematic_priority = 5;
        block.ignore_resize_config = true;
        block.draw_cached = true;
        block.draw_dynamic = false;
        block.env_enabled = env::ANY;
    }
    pub fn accessible(block: &Block, rules: &Rules, playtesting: bool) -> bool {
        !block.privileged || rules.editor || playtesting || rules.allow_edit_world_processors
    }
    pub fn link_name(block: &Block) -> &str {
        let split: Vec<_> = block.name.split('-').collect();
        if split.len() == 1 {
            return &block.name;
        }
        let last = split[split.len() - 1];
        if last == "large"
            || crate::arc::util::strings::parse_float(last, f32::NEG_INFINITY) != f32::NEG_INFINITY
        {
            split[split.len() - 2]
        } else {
            last
        }
    }
    pub fn compress(code: &[u8], links: &[LogicLink]) -> io::Result<Vec<u8>> {
        use crate::io::data::Writes;
        let encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        let mut output = Writes::new(encoder);
        output.write_u8(1)?;
        output.write_i32(code.len() as i32)?;
        output.write_all(code)?;
        output.write_i32(links.len() as i32)?;
        for link in links {
            output.write_utf(&link.name)?;
            output.write_i16(link.x as i16)?;
            output.write_i16(link.y as i16)?;
        }
        output.into_inner().finish()
    }
    pub fn decompress(data: &[u8]) -> io::Result<(String, Vec<LogicLink>)> {
        use crate::io::data::Reads;
        let mut input = Reads::new(flate2::read::ZlibDecoder::new(data));
        let version = input.read_u8()?;
        let amount = usize::try_from(input.read_i32()?)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if amount > Self::MAX_BYTE_LEN {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Malformed logic data! Length: {amount}"),
            ));
        }
        let code = String::from_utf8_lossy(&input.read_bytes(amount)?).into_owned();
        let total = input.read_i32()?.min(Self::MAX_LINKS);
        let mut links = Vec::new();
        for _ in 0..total {
            if version == 0 {
                input.read_i32()?;
            } else {
                let name = input.read_utf()?;
                let x = input.read_i16()?;
                let y = input.read_i16()?;
                links.push(LogicLink::new(x as i32, y as i32, name, false));
            }
        }
        Ok((code, links))
    }
    pub fn valid_link(
        &self,
        base: &Building,
        world: &World,
        other: Option<&Building>,
        rules: &Rules,
    ) -> bool {
        let Some(other) = other else {
            return false;
        };
        let own = world.resolve_block(&base.block);
        let block = world.resolve_block(&other.block);
        let range = self.range + block.size as f32 * 4.0;
        world.building_is_valid(other)
            && (own.privileged
                || !block.privileged
                    && other.team == base.team
                    && Mathf::within(other.x, other.y, base.x, base.y, range))
            && !(own.privileged
                && !rules.world_processor_player_link
                && other.team == rules.default_team)
            && block.subclass.as_deref() != Some("ConstructBlock")
    }
}
#[derive(Clone, Debug)]
pub struct LogicLink {
    pub valid: bool,
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub last_build: Option<BuildingRef>,
    pub logic_var: Option<VarRef>,
}
impl LogicLink {
    pub fn new(x: i32, y: i32, name: String, valid: bool) -> Self {
        Self {
            valid,
            x,
            y,
            name,
            last_build: None,
            logic_var: None,
        }
    }
    pub fn try_set(&mut self, executor: &LExecutor, value: Option<BuildingRef>) {
        if self.logic_var.is_none() {
            self.logic_var = executor.optional_var_named(&self.name);
        }
        if let Some(var) = &self.logic_var {
            var.borrow_mut().setlink(value.map(LogicObject::Building));
        }
    }
    pub fn copy(&self) -> Self {
        Self::new(self.x, self.y, self.name.clone(), self.valid)
    }
}

/// LogicBuild.optionalLink caches list positions, not Building objects.
/// Only updateCode resets the map; updateLinks changes the entries it addresses.
#[derive(Default)]
pub(super) struct LogicLinkMap(OnceCell<HashMap<String, usize>>);

impl LogicLinkMap {
    pub(super) fn optional_link(&self, links: &[LogicLink], name: &str) -> Option<BuildingRef> {
        if !name.as_bytes().last().is_some_and(u8::is_ascii_digit) {
            return None;
        }
        let indices = self.0.get_or_init(|| {
            let mut indices = HashMap::new();
            for (index, link) in links.iter().enumerate() {
                indices.insert(link.name.clone(), index);
            }
            indices
        });
        let link = links.get(*indices.get(name)?)?;
        if link.valid { link.last_build.clone() } else { None }
    }
}

pub struct LogicBuild {
    pub code: String,
    pub executor: LExecutor,
    pub accumulator: f32,
    pub links: Vec<LogicLink>,
    pub(super) link_map: LogicLinkMap,
    pub checked_duplicates: bool,
    pub ipt: i32,
    pub tag: Option<String>,
    pub icon_tag: u16,
    pub links_var: Option<VarRef>,
    pub pending_load: Option<LogicSavedState>,
}
pub(super) struct PreparedLogicCode {
    assembler: LAssembler,
    processor: BuildingRef,
    team: crate::TeamId,
    program: Option<PreparedProgram>,
}
struct PreparedProgram {
    connections: Vec<Option<BuildingRef>>,
    links_var: VarRef,
    old_unit: Option<LogicObject>,
    code: String,
}
pub struct LogicSavedState {
    pub compressed: bool,
    pub variables: Vec<(String, crate::logic::value_io::SavedValue)>,
    pub waits: Vec<(usize, f32)>,
}
impl LogicBuild {
    pub fn new(definition: &LogicBlock, privileged: bool, globals: &GlobalVars) -> Self {
        Self {
            code: String::new(),
            executor: LExecutor::load(
                LAssembler::new(privileged, globals),
                definition.instructions_per_tick,
            ),
            accumulator: 0.0,
            links: Vec::new(),
            link_map: LogicLinkMap::default(),
            checked_duplicates: false,
            ipt: definition.instructions_per_tick,
            tag: None,
            icon_tag: 0,
            links_var: None,
            pending_load: None,
        }
    }
    pub fn find_link_name(&self, block: &Block) -> String {
        Self::find_link_name_in(&self.links, block)
    }
    pub(super) fn find_link_name_in(links: &[LogicLink], block: &Block) -> String {
        let name = LogicBlock::link_name(block);
        let taken: HashSet<i32> = links
            .iter()
            .filter_map(|link| {
                link.name
                    .strip_prefix(name)
                    .and_then(|number| number.parse().ok())
            })
            .collect();
        let mut id = 1;
        while taken.contains(&id) {
            id += 1;
        }
        format!("{name}{id}")
    }
    pub fn update_code(
        &mut self,
        code: &str,
        keep: bool,
        definition: &LogicBlock,
        base: &Building,
        world: &World,
        rules: &Rules,
        globals: &GlobalVars,
    ) -> Result<(), AssembleError> {
        let prepared = Self::prepare_code(
            code,
            keep,
            definition,
            base,
            world,
            rules,
            globals,
            &self.executor,
            &mut self.links,
        );
        self.apply_code(prepared)
    }
    pub(super) fn prepare_code(
        code: &str,
        keep: bool,
        definition: &LogicBlock,
        base: &Building,
        world: &World,
        rules: &Rules,
        globals: &GlobalVars,
        previous: &LExecutor,
        links: &mut [LogicLink],
    ) -> Result<PreparedLogicCode, AssembleError> {
        let privileged = world.resolve_block(&base.block).privileged;
        let assembled = LAssembler::assemble(code, privileged, globals, rules.allow_logic_data);
        let mut assembler = match assembled {
            Ok(assembler) => assembler,
            // LogicBuild.updateCode skips link and unit injection on malformed input.
            Err(AssembleError::Parse(_)) => {
                return Ok(PreparedLogicCode {
                    assembler: LAssembler::new(privileged, globals),
                    processor: base.object_ref(),
                    team: base.team,
                    program: None,
                });
            }
            Err(error) => return Err(error),
        };
        let mut connections = Vec::new();
        for link in links {
            let target = world.build(link.x, link.y);
            link.valid = definition.valid_link(base, world, target, rules);
            if link.valid {
                let target = target.unwrap();
                link.logic_var = Some(assembler.put_object(
                    &link.name,
                    Some(LogicObject::Building(target.object_ref())),
                ));
                connections.push(Some(target.object_ref()));
            }
        }
        let links_var = assembler.put_number("@links", connections.len() as f64);
        assembler.put_number("@ipt", definition.instructions_per_tick as f64);
        let old_unit = if keep {
            for var in &previous.vars {
                let var = var.borrow();
                if !var.constant {
                    if let Some(dest) = assembler.get_var(&var.name) {
                        if !dest.borrow().constant {
                            dest.borrow_mut().set(&var);
                        }
                    }
                }
            }
            previous.unit.borrow().objval.clone()
        } else {
            None
        };
        let processor = base.object_ref();
        assembler
            .get_var("@this")
            .unwrap()
            .borrow_mut()
            .setconst(Some(LogicObject::Building(processor.clone())));
        assembler.put_number("@thisx", World::conv(base.x) as f64);
        assembler.put_number("@thisy", World::conv(base.y) as f64);
        Ok(PreparedLogicCode {
            assembler,
            processor,
            team: base.team,
            program: Some(PreparedProgram {
                connections,
                links_var,
                old_unit,
                code: code.to_owned(),
            }),
        })
    }
    pub(super) fn apply_code(
        &mut self,
        prepared: Result<PreparedLogicCode, AssembleError>,
    ) -> Result<(), AssembleError> {
        self.link_map = LogicLinkMap::default();
        let prepared = prepared?;
        let mut executor = LExecutor::load(prepared.assembler, self.ipt);
        executor.binds = std::mem::take(&mut self.executor.binds);
        executor.yield_now = self.executor.yield_now;
        executor.processor = Some(prepared.processor);
        executor.team = prepared.team;
        if let Some(program) = prepared.program {
            executor.links = program.connections;
            executor.unit.borrow_mut().setconst(program.old_unit);
            self.links_var = Some(program.links_var);
            self.code = program.code;
        } else {
            // LExecutor.load leaves the connection array and LogicBuild.linksVar intact.
            executor.links = std::mem::take(&mut self.executor.links);
            self.code.clear();
        }
        self.executor = executor;
        Ok(())
    }
    pub fn refresh_links(
        &mut self,
        definition: &LogicBlock,
        base: &Building,
        world: &World,
        units: &crate::entities::UnitWorld,
        rules: &Rules,
    ) {
        if !self.checked_duplicates {
            self.checked_duplicates = true;
            let mut used = HashSet::new();
            self.links.retain(|link| {
                world
                    .build(link.x, link.y)
                    .is_none_or(|b| used.insert(b.id))
            });
        }
        let mut changed = false;
        loop {
            let mut restart = false;
            for index in 0..self.links.len() {
                let current = world.build(self.links[index].x, self.links[index].y);
                let valid = definition.valid_link(base, world, current, rules);
                let current_reference = current.map(Building::object_ref);
                let last_block = self.links[index].last_build.as_ref().map(|reference| {
                    world.resolve_building_ref(units, reference, None).block.clone()
                });
                if self.links[index].last_build.is_none() {
                    self.links[index].last_build = current_reference.clone();
                }
                if valid != self.links[index].valid || self.links[index].last_build != current_reference {
                    changed = true;
                    self.links[index].valid = valid;
                    self.links[index].last_build = current_reference;
                    self.links[index].try_set(&self.executor, None);
                    if valid {
                        let current = current.unwrap();
                        let block = world.resolve_block(&current.block);
                        if last_block.as_ref().is_some_and(|old| old != &current.block)
                            || last_block.is_none()
                                && !self.links[index]
                                    .name
                                    .starts_with(LogicBlock::link_name(block))
                        {
                            self.links[index].logic_var = None;
                            self.links[index].name.clear();
                            self.links[index].name = self.find_link_name(block);
                        }
                        let removed_before = self.links[..index]
                            .iter()
                            .filter(|other| {
                                world
                                    .build(other.x, other.y)
                                    .is_some_and(|b| b.object_ref() == current.object_ref())
                            })
                            .count();
                        let mut link = self.links.remove(index);
                        self.links.retain_mut(|other| {
                            let remove = world
                                .build(other.x, other.y)
                                .is_some_and(|b| b.object_ref() == current.object_ref());
                            if remove {
                                other.try_set(&self.executor, None);
                            }
                            !remove
                        });
                        link.try_set(&self.executor, Some(current.object_ref()));
                        self.links.insert(index - removed_before, link);
                        restart = true;
                        break;
                    }
                }
            }
            if !restart {
                break;
            }
        }
        if changed {
            self.update_links(world);
        }
    }
    pub fn update_links(&mut self, world: &World) {
        if let Some(var) = &self.links_var {
            self.executor.links = self
                .links
                .iter()
                .filter(|link| link.valid)
                .map(|link| world.build(link.x, link.y).map(Building::object_ref))
                .collect();
            var.borrow_mut().numval = self.executor.links.len() as f64;
        }
    }
    pub fn read(&self, position: &LVar, output: &mut LVar) {
        if let Some(LogicObject::String(name)) = position.obj() {
            let name = String::from_utf16_lossy(name);
            if let Some(var) = self.executor.optional_var_named(&name) {
                if !output.constant {
                    output.set(&var.borrow());
                }
            } else {
                output.setobj(
                    self.link_map
                        .optional_link(&self.links, &name)
                        .map(LogicObject::Building),
                );
            }
        } else {
            let index = position.numi();
            output.setobj(if index < 0 {
                None
            } else {
                self.executor
                    .links
                    .get(index as usize)
                    .cloned()
                    .flatten()
                    .map(LogicObject::Building)
            });
        }
    }
    pub fn write(&mut self, position: &LVar, value: &LVar) {
        if let Some(LogicObject::String(name)) = position.obj() {
            if let Some(var) = self
                .executor
                .optional_var_named(&String::from_utf16_lossy(name))
            {
                if !var.borrow().constant {
                    var.borrow_mut().set(value);
                }
            }
        }
    }
    pub fn relative_connections(&self, base: &Building) -> Vec<LogicLink> {
        self.links
            .iter()
            .map(|link| {
                let mut link = link.copy();
                link.x -= base.tile_x();
                link.y -= base.tile_y();
                link
            })
            .collect()
    }
    pub fn config(&self, base: &Building) -> io::Result<Vec<u8>> {
        LogicBlock::compress(self.code.as_bytes(), &self.relative_connections(base))
    }
    pub const VERSION: u8 = 5;
    pub fn read_saved<R: io::Read>(
        &mut self,
        input: &mut crate::io::data::Reads<R>,
        revision: u8,
        definition: &LogicBlock,
        privileged: bool,
        tech_node: &dyn Fn(crate::ctype::ContentKey) -> io::Result<Option<crate::content::TechNodeRef>>,
    ) -> io::Result<()> {
        use crate::io::type_io;
        if revision >= 1 {
            let length = type_io::array_length(input.read_i32()?)?;
            let bytes = input.read_bytes(length)?;
            (self.code, self.links) = LogicBlock::decompress(&bytes)?;
        } else {
            self.code = input.read_utf()?;
            self.links.clear();
            for _ in 0..input.read_i16()? {
                input.read_i32()?;
            }
        }
        let var_count = type_io::array_length(input.read_i32()?)?;
        let mut variables = Vec::with_capacity(var_count);
        for _ in 0..var_count {
            variables.push((
                input.read_utf()?,
                crate::logic::value_io::SavedValue::read(input, tech_node)?,
            ));
        }
        let memory = input.read_i32()?;
        input.skip_bytes(memory.wrapping_mul(8) as usize)?;
        if privileged && revision >= 2 {
            self.ipt = (input.read_i16()? as i32).clamp(1, definition.max_instructions_per_tick);
        }
        if !privileged && revision >= 5 {
            let value = input.read_i16()?;
            if value != 0 {
                self.ipt = (value as i32).clamp(1, definition.instructions_per_tick);
            }
        }
        if revision >= 3 {
            self.tag = type_io::read_string(input)?;
            self.icon_tag = input.read_u16()?;
        }
        let mut waits = Vec::new();
        if revision >= 4 {
            for _ in 0..input.read_u16()? {
                waits.push((input.read_u16()? as usize, input.read_f32()?));
            }
            self.accumulator = input.read_f32()?;
        }
        self.pending_load = Some(LogicSavedState {
            compressed: revision >= 1,
            variables,
            waits,
        });
        Ok(())
    }
    pub fn write_saved<W: io::Write>(
        &self,
        output: &mut crate::io::data::Writes<W>,
        definition: &LogicBlock,
        privileged: bool,
        position: &impl Fn(&BuildingRef) -> crate::TilePosition,
    ) -> io::Result<()> {
        use crate::io::type_io;
        use crate::logic::value_io;
        let compressed = LogicBlock::compress(self.code.as_bytes(), &self.links)?;
        output.write_i32(compressed.len() as i32)?;
        output.write_all(&compressed)?;
        let write_unit = self.executor.unit.borrow().objval.is_some();
        let vars: Vec<_> = self
            .executor
            .vars
            .iter()
            .filter(|v| {
                let v = v.borrow();
                !(v.isobj && v.objval.is_none())
            })
            .collect();
        output.write_i32(vars.len() as i32 + i32::from(write_unit))?;
        if write_unit {
            output.write_utf("@unit")?;
            value_io::write_object(
                output,
                self.executor.unit.borrow().objval.as_ref(),
                position,
            )?;
        }
        for var in vars {
            let var = var.borrow();
            output.write_utf(&var.name)?;
            value_io::write_var(output, &var, position)?;
        }
        output.write_i32(0)?;
        output.write_i16(if privileged {
            self.ipt.clamp(1, definition.max_instructions_per_tick)
        } else if self.ipt == definition.instructions_per_tick {
            0
        } else {
            self.ipt.clamp(1, definition.instructions_per_tick)
        } as i16)?;
        type_io::write_string(output, self.tag.as_deref())?;
        output.write_u16(self.icon_tag)?;
        let waits: Vec<_> = self
            .executor
            .instructions
            .iter()
            .enumerate()
            .filter_map(|(i, instruction)| match instruction {
                crate::logic::LInstruction::Wait { cur_time, .. } => Some((i, cur_time.get())),
                _ => None,
            })
            .collect();
        output.write_u16(waits.len() as u16)?;
        for (index, time) in waits {
            output.write_u16(index as u16)?;
            output.write_f32(time)?;
        }
        output.write_f32(self.accumulator)
    }
    pub fn finish_read(
        &mut self,
        definition: &LogicBlock,
        base: &Building,
        world: &World,
        rules: &Rules,
        globals: &GlobalVars,
        content: &impl Fn(crate::ctype::ContentType, i16) -> Option<i16>,
        reference: &impl Fn(crate::ctype::ContentType, i16) -> Option<crate::ctype::ContentRef>,
        unit_exists: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> Result<(), AssembleError> {
        let Some(pending) = self.pending_load.take() else {
            return Ok(());
        };
        let mut used = HashSet::new();
        self.links.retain(|link| {
            world
                .build(link.x, link.y)
                .is_none_or(|building| used.insert(building.id))
        });
        for index in 0..self.links.len() {
            if let Some(building) = world.build(self.links[index].x, self.links[index].y) {
                let block = world.resolve_block(&building.block);
                if !self.links[index]
                    .name
                    .starts_with(LogicBlock::link_name(block))
                {
                    // readCompressed names each link before appending it. Later
                    // entries must not reserve suffixes during saved-link repair.
                    self.links[index].name = Self::find_link_name_in(&self.links[..index], block);
                }
            }
        }
        let prepared = Self::prepare_code(
            &self.code,
            false,
            definition,
            base,
            world,
            rules,
            globals,
            &self.executor,
            &mut self.links,
        );
        let malformed = matches!(&prepared, Ok(PreparedLogicCode { program: None, .. }));
        self.apply_code(prepared)?;
        if malformed {
            // Only readCompressed runs updateCode before the deferred saved-variable pass.
            if !pending.compressed {
                return Ok(());
            }
            self.update_code("", false, definition, base, world, rules, globals)?;
        }
        for (name, value) in pending.variables {
            let var = if name == "@unit" {
                Some(self.executor.unit.clone())
            } else {
                self.executor.optional_var_named(&name)
            };
            if let Some(var) = var {
                let mut var = var.borrow_mut();
                if !var.constant || name == "@unit" {
                    value
                        .resolve(
                            content,
                            reference,
                            &|position| world.build_at(position).map(Building::object_ref),
                            unit_exists,
                        )
                        .apply(&mut var);
                }
            }
        }
        for (index, time) in pending.waits {
            if let Some(crate::logic::LInstruction::Wait { cur_time, .. }) =
                self.executor.instructions.get(index)
            {
                cur_time.set(time);
            }
        }
        Ok(())
    }
}
