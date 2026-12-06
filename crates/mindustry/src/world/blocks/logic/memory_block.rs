// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
use crate::{
    game::Rules,
    logic::{LVar, LogicAccess, LogicObject},
    world::{
        Block, Building,
        meta::{BlockGroup, env},
    },
};

#[derive(Clone, Debug)]
pub struct MemoryBlock {
    pub memory_capacity: usize,
}
impl Default for MemoryBlock {
    fn default() -> Self {
        Self {
            memory_capacity: 32,
        }
    }
}
impl MemoryBlock {
    pub fn apply(&self, block: &mut Block) {
        block.destructible = true;
        block.solid = true;
        block.group = BlockGroup::Logic;
        block.draw_disabled = false;
        block.env_enabled = env::ANY;
        block.can_overdrive = false;
    }
    pub fn accessible(block: &Block, rules: &Rules) -> bool {
        !block.privileged || rules.editor || rules.allow_edit_world_processors
    }
}
/// The enum replaces the Java sentinel without conflating numeric zero and null.
#[derive(Clone, Debug)]
pub enum MemoryValue {
    Number(f64),
    Object(Option<LogicObject>),
}
#[derive(Clone, Debug)]
pub struct MemoryBuild {
    pub memory: Vec<MemoryValue>,
    pub pending_load: Vec<(usize, crate::logic::value_io::SavedValue)>,
}
impl MemoryBuild {
    pub const VERSION: u8 = 1;
    pub fn new(capacity: usize) -> Self {
        Self {
            memory: vec![MemoryValue::Number(0.0); capacity],
            pending_load: Vec::new(),
        }
    }
    pub fn readable(building: &Building, block: &Block, access: LogicAccess) -> bool {
        !building.dead && (access.privileged || building.team == access.team && !block.privileged)
    }
    pub fn read(&self, position: &LVar, output: &mut LVar) {
        let address = position.numi();
        if address < 0 || address as usize >= self.memory.len() {
            output.setobj(None);
            return;
        }
        match &self.memory[address as usize] {
            MemoryValue::Number(number) => output.setnum(*number),
            MemoryValue::Object(object) => output.setobj(object.clone()),
        }
    }
    pub fn write(&mut self, position: &LVar, value: &LVar) {
        let address = position.numi();
        if address < 0 || address as usize >= self.memory.len() {
            return;
        }
        self.memory[address as usize] = if value.isobj {
            MemoryValue::Object(value.objval.clone())
        } else {
            MemoryValue::Number(value.numval)
        };
    }
    /// Version zero contained only doubles; the full payload is consumed even
    /// when loading a larger former block into a smaller current capacity.
    pub fn read_v0(&mut self, input: &mut impl std::io::Read) -> std::io::Result<()> {
        let mut input = crate::io::data::Reads::new(input);
        let amount = input.read_i32()?;
        for i in 0..amount {
            let number = input.read_f64()?;
            if (i as usize) < self.memory.len() {
                self.memory[i as usize] = MemoryValue::Number(number);
            }
        }
        Ok(())
    }
    pub fn read_saved<R: std::io::Read>(
        &mut self,
        input: &mut crate::io::data::Reads<R>,
        revision: u8,
        tech_node: &dyn Fn(crate::ctype::ContentKey) -> std::io::Result<Option<crate::content::TechNodeRef>>,
    ) -> std::io::Result<()> {
        self.pending_load.clear();
        let amount = input.read_i32()?;
        for i in 0..amount {
            let value = if revision == 0 {
                crate::logic::value_io::SavedValue::Number(input.read_f64()?)
            } else {
                crate::logic::value_io::SavedValue::read_memory(input, tech_node)?
            };
            if (i as usize) < self.memory.len() {
                self.pending_load.push((i as usize, value));
            }
        }
        Ok(())
    }
    pub fn finish_read(
        &mut self,
        content: &impl Fn(crate::ctype::ContentType, i16) -> Option<i16>,
        reference: &impl Fn(crate::ctype::ContentType, crate::ContentId) -> Option<crate::ctype::ContentRef>,
        building: &impl Fn(crate::TilePosition) -> Option<crate::world::building_ref::BuildingRef>,
        unit: &impl Fn(crate::EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) {
        for (index, value) in self.pending_load.drain(..) {
            self.memory[index] = match value.resolve(content, reference, building, unit) {
                crate::logic::value_io::ResolvedValue::Number(value) => MemoryValue::Number(value),
                crate::logic::value_io::ResolvedValue::Object(value) => MemoryValue::Object(value),
            };
        }
    }
    pub fn write_saved<W: std::io::Write>(
        &self,
        output: &mut crate::io::data::Writes<W>,
        position: &impl Fn(&crate::world::building_ref::BuildingRef) -> crate::TilePosition,
    ) -> std::io::Result<()> {
        output.write_i32(self.memory.len() as i32)?;
        for value in &self.memory {
            match value {
                MemoryValue::Number(value) => {
                    output.write_u8(11)?;
                    output.write_f64(*value)?;
                }
                MemoryValue::Object(value) => {
                    crate::logic::value_io::write_object(output, value.as_ref(), position)?
                }
            }
        }
        Ok(())
    }
}
