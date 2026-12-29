// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
use crate::{
    game::Rules,
    io::type_io::{Object, WireObject},
    logic::{
        LVar, LogicAccess, LogicObject,
        value_io::{SavedValue, logic_object},
    },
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
}
impl MemoryBuild {
    pub const VERSION: u8 = 1;
    pub fn new(capacity: usize) -> Self {
        Self {
            memory: vec![MemoryValue::Number(0.0); capacity],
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
        resolve: &impl Fn(WireObject) -> Object,
    ) -> std::io::Result<()> {
        if revision == 0 {
            return self.read_v0(input);
        }
        // A carried MemoryBuild does not receive afterReadAll. Its contents,
        // including boxed references, already belong to the original slots.
        for i in 0..input.read_i32()? {
            let value = match SavedValue::read_memory(input)? {
                SavedValue::Number(value) => MemoryValue::Number(value),
                SavedValue::String(value) => {
                    MemoryValue::Object(Some(LogicObject::String(value.into())))
                }
                SavedValue::Object(value) => MemoryValue::Object(logic_object(resolve(value))),
            };
            if let Some(slot) = self.memory.get_mut(i as usize) {
                *slot = value;
            }
        }
        Ok(())
    }
    pub fn finish_read(
        &mut self,
        building: &impl Fn(crate::TilePosition) -> Option<crate::world::building_ref::BuildingRef>,
        unit: &impl Fn(crate::EntityId) -> Option<crate::entities::unit_ref::UnitRef>,
    ) {
        for slot in &mut self.memory {
            let MemoryValue::Object(Some(LogicObject::Data(data))) = slot else {
                continue;
            };
            let live = match &data.0 {
                Object::BuildingBox(pos) => building(*pos).map(LogicObject::Building),
                Object::UnitBox(id) => unit(*id).map(LogicObject::Unit),
                _ => continue,
            };
            *slot = MemoryValue::Object(live);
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
