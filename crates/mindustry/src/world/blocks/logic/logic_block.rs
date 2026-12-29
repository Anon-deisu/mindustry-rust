// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
use crate::{
    EntityId,
    core::World,
    game::Rules,
    logic::{AssembleError, GlobalVars, LAssembler, LExecutor, LVar, LogicObject, VarRef},
    world::{
        Block, Building, BuildingRef,
        meta::{BlockGroup, env},
    },
};
use std::{collections::HashSet, io};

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
    const MAX_LINK_NAME_LENGTH: usize = 64;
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
    pub fn accessible(block: &Block, rules: &Rules) -> bool {
        !block.privileged || Self::can_edit_privileged(rules)
    }
    pub(crate) fn can_edit_privileged(rules: &Rules) -> bool {
        rules.editor || rules.playtesting || rules.allow_edit_world_processors
    }
    /// LogicBlock.checkForceDark. Privileged processors are darkened while
    /// their editing/configuration path is inaccessible.
    pub fn check_force_dark(block: &Block, rules: &Rules) -> bool {
        !Self::accessible(block, rules)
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
    /// readLinkName uses the unsigned byte count of writeUTF but decodes
    /// with the game's UTF-8 charset. A discarded link still owns its x/y.
    pub(super) fn read_link(
        input: &mut crate::io::data::Reads<impl io::Read>,
    ) -> io::Result<Option<(String, i16, i16)>> {
        let length = input.read_u16()? as usize;
        if length > Self::MAX_LINK_NAME_LENGTH {
            if input.skip_bytes(length + 4)? != length + 4 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            return Ok(None);
        }
        let mut bytes = [0; Self::MAX_LINK_NAME_LENGTH];
        input.read_exact(&mut bytes[..length])?;
        let name = String::from_utf8_lossy(&bytes[..length]).into_owned();
        Ok(Some((name, input.read_i16()?, input.read_i16()?)))
    }
    pub fn decompress(data: &[u8]) -> io::Result<(String, Vec<LogicLink>)> {
        let mut links = None;
        let code = Self::read_program(data, &mut links)?;
        Ok((code, links.unwrap()))
    }
    /// readCompressed clears links only after the complete code body. If a
    /// later link is truncated, the Java building keeps the earlier records.
    pub(super) fn read_program(
        data: &[u8],
        links: &mut Option<Vec<LogicLink>>,
    ) -> io::Result<String> {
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
        let links = links.insert(Vec::new());
        let total = input.read_i32()?.min(Self::MAX_LINKS);
        for _ in 0..total {
            if version == 0 {
                input.read_i32()?;
            } else if let Some((name, x, y)) = Self::read_link(&mut input)? {
                links.push(LogicLink::new(x as i32, y as i32, name, false));
            }
        }
        Ok(code)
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
        let dx = other.x - base.x;
        let dy = other.y - base.y;
        world.building_is_valid(other)
            && (own.privileged
                || !block.privileged
                    && other.team == base.team
                    && dx * dx + dy * dy <= range * range)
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
pub struct LogicBuild {
    pub code: String,
    pub executor: LExecutor,
    pub accumulator: f32,
    pub links: Vec<LogicLink>,
    pub checked_duplicates: bool,
    pub ipt: i32,
    pub tag: Option<Vec<u16>>,
    pub icon_tag: u16,
    pub links_var: Option<VarRef>,
    pub pending_load: Option<LogicSavedState>,
}
pub(super) struct PreparedLogicCode {
    assembler: LAssembler,
    links: Option<(Vec<Option<BuildingRef>>, VarRef)>,
    processor: BuildingRef,
    old_unit: Option<LogicObject>,
    code: String,
    team: crate::TeamId,
}
pub struct LogicSavedState {
    pub variables: Vec<(String, crate::logic::value_io::ResolvedValue)>,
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
        let max = links.len() + 1;
        let mut taken = vec![false; max + 1];
        for link in links {
            if let Some(suffix) = link.name.strip_prefix(name) {
                let index = crate::arc::util::strings::parse_int(suffix, 0);
                if index > 0 && index as usize <= max {
                    taken[index as usize] = true;
                }
            }
        }
        let id = (1..=max).find(|&i| !taken[i]).unwrap();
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
        )?;
        self.apply_code(prepared);
        Ok(())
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
        let mut assembler = match LAssembler::assemble_with_logic_data(
            code,
            privileged,
            globals,
            rules.allow_logic_data,
        ) {
            Ok(assembler) => assembler,
            // LogicBuild.updateCode replaces a syntax error with an empty
            // program before binding links. LExecutor.load keeps the old links.
            Err(AssembleError::Parse(_)) => {
                return Ok(PreparedLogicCode {
                    assembler: LAssembler::new(privileged, globals),
                    links: None,
                    processor: base.object_ref(),
                    old_unit: None,
                    code: String::new(),
                    team: base.team,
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
                link.logic_var = Some(
                    assembler
                        .put_object(&link.name, Some(LogicObject::Building(target.object_ref()))),
                );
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
        assembler
            .get_var("@this")
            .unwrap()
            .borrow_mut()
            .setconst(Some(LogicObject::Building(base.object_ref())));
        assembler.put_number("@thisx", World::conv(base.x) as f64);
        assembler.put_number("@thisy", World::conv(base.y) as f64);
        Ok(PreparedLogicCode {
            assembler,
            links: Some((connections, links_var)),
            processor: base.object_ref(),
            old_unit,
            code: code.to_owned(),
            team: base.team,
        })
    }
    pub(super) fn apply_code(&mut self, prepared: PreparedLogicCode) {
        let PreparedLogicCode {
            assembler,
            links,
            processor,
            old_unit,
            code,
            team,
        } = prepared;
        let binds = std::mem::take(&mut self.executor.binds);
        let yielded = self.executor.yield_now;
        let connections = if let Some((connections, links_var)) = links {
            self.links_var = Some(links_var);
            connections
        } else {
            std::mem::take(&mut self.executor.links)
        };
        self.executor = LExecutor::load(assembler, self.ipt);
        self.executor.binds = binds;
        self.executor.yield_now = yielded;
        self.executor.links = connections;
        self.executor.processor = Some(processor);
        self.executor.team = team;
        self.executor.unit.borrow_mut().setconst(old_unit);
        self.code = code;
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
                    world
                        .resolve_building_ref(units, reference, None)
                        .block
                        .clone()
                });
                if self.links[index].last_build.is_none() {
                    self.links[index].last_build = current_reference.clone();
                }
                if valid != self.links[index].valid
                    || self.links[index].last_build != current_reference
                {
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
    fn optional_link(&self, name: &str) -> Option<BuildingRef> {
        if !name.as_bytes().last().is_some_and(u8::is_ascii_digit) {
            return None;
        }
        // LogicBuild's name -> index map is written in link order. A later
        // invalid link with the same name still shadows the earlier target.
        self.links
            .iter()
            .rfind(|link| link.name == name)
            .filter(|link| link.valid)
            .and_then(|link| link.last_build.clone())
    }
    pub fn read(&self, position: &LVar, output: &mut LVar) {
        if let Some(LogicObject::String(name)) = position.obj() {
            let name = String::from_utf16_lossy(name);
            if let Some(var) = self.executor.optional_var_named(&name) {
                if !output.constant {
                    output.set(&var.borrow());
                }
            } else {
                output.setobj(self.optional_link(&name).map(LogicObject::Building));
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
        content: &crate::io::type_io::ObjectContent<'_>,
        resolve: &impl Fn(crate::io::type_io::WireObject) -> io::Result<crate::io::type_io::Object>,
    ) -> io::Result<()> {
        use crate::io::type_io;
        if revision >= 1 {
            let length = type_io::array_length(input.read_i32()?)?;
            let bytes = input.read_bytes(length)?;
            let mut links = None;
            if let Ok(code) = LogicBlock::read_program(&bytes, &mut links) {
                self.code = code;
            }
            if let Some(links) = links {
                self.links = links;
            }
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
            // TypeIO.readObjectBoxed binds the current content mapper now.
            // Only entity boxes are held for the deferred code update.
            let name = input.read_utf()?;
            let mapped = resolve(type_io::read_object(input)?)?;
            let value = crate::logic::value_io::ResolvedValue::from_runtime(
                mapped, content.items, content.liquids,
            );
            variables.push((name, value));
        }
        let memory = input.read_i32()?;
        input.skip_bytes(memory.wrapping_mul(8).max(0) as usize)?;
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
            self.tag = type_io::read_string_utf16(input)?;
            self.icon_tag = input.read_u16()?;
        }
        let mut waits = Vec::new();
        if revision >= 4 {
            for _ in 0..input.read_u16()? {
                waits.push((input.read_u16()? as usize, input.read_f32()?));
            }
            self.accumulator = input.read_f32()?;
        }
        self.pending_load = Some(LogicSavedState { variables, waits });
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
        type_io::write_string_utf16(output, self.tag.as_deref())?;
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
    pub(super) fn resolve_links(world: &World, links: &mut Vec<LogicLink>) {
        let mut used = HashSet::new();
        links.retain(|link| {
            world
                .build(link.x, link.y)
                .is_none_or(|building| used.insert(building.id))
        });
        for index in 0..links.len() {
            if let Some(building) = world.build(links[index].x, links[index].y) {
                let block = world.resolve_block(&building.block);
                if !links[index].name.starts_with(LogicBlock::link_name(block)) {
                    links[index].name = Self::find_link_name_in(&links[..index], block);
                }
            }
        }
    }
    pub fn finish_read(
        &mut self,
        definition: &LogicBlock,
        base: &Building,
        world: &World,
        rules: &Rules,
        globals: &GlobalVars,
        unit_exists: &impl Fn(EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) -> Result<(), AssembleError> {
        let Some(pending) = self.pending_load.take() else {
            return Ok(());
        };
        Self::resolve_links(world, &mut self.links);
        let mut prepared = Self::prepare_code(
            &self.code,
            false,
            definition,
            base,
            world,
            rules,
            globals,
            &self.executor,
            &mut self.links,
        )?;
        if prepared.links.is_none() {
            self.apply_code(prepared);
            return Ok(());
        }
        for (name, mut value) in pending.variables {
            if let Some(var) = prepared.assembler.get_var(&name) {
                let mut var = var.borrow_mut();
                if !var.constant || name == "@unit" {
                    if let crate::logic::value_io::ResolvedValue::Object(object) = &mut value {
                        crate::logic::value_io::unbox_entity(
                            object,
                            &|position| world.current_build_ref(position),
                            unit_exists,
                        );
                    }
                    value.apply(&mut var);
                }
            }
        }
        let unit = prepared.assembler.get_var("@unit").unwrap();
        if let Some(LogicObject::Unit(reference)) = unit.borrow().obj() {
            prepared.old_unit = Some(LogicObject::Unit(reference.clone()));
        }
        for (index, time) in pending.waits {
            if let Some(crate::logic::LInstruction::Wait { cur_time, .. }) =
                prepared.assembler.instructions.get(index)
            {
                cur_time.set(time);
            }
        }
        self.apply_code(prepared);
        Ok(())
    }
}
