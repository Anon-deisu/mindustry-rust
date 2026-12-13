// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
use crate::{
    game::Rules,
    logic::{LVar, LogicAccess},
    world::{
        Block, Building,
        meta::{BlockGroup, env},
    },
};

#[derive(Clone, Debug)]
pub struct MessageBlock {
    pub max_text_length: usize,
    pub max_newlines: i32,
}
impl Default for MessageBlock {
    fn default() -> Self {
        Self {
            max_text_length: 400,
            max_newlines: 24,
        }
    }
}
impl MessageBlock {
    pub fn apply(&self, block: &mut Block) {
        block.configurable = true;
        block.solid = true;
        block.destructible = true;
        block.group = BlockGroup::Logic;
        block.draw_disabled = false;
        block.env_enabled = env::ANY;
    }
    pub fn accessible(block: &Block, rules: &Rules) -> bool {
        !block.privileged || rules.editor || rules.allow_edit_world_processors
    }
}
#[derive(Clone, Debug, Default)]
pub struct MessageBuild {
    pub message: Vec<u16>,
}
impl MessageBuild {
    pub fn configure(
        &mut self,
        text: &[u16],
        definition: &MessageBlock,
        block: &Block,
        rules: &Rules,
    ) {
        if text.len() > definition.max_text_length || !MessageBlock::accessible(block, rules) {
            return;
        }
        self.message.clear();
        let start = text.iter().position(|c| *c > 32).unwrap_or(text.len());
        let end = text
            .iter()
            .rposition(|c| *c > 32)
            .map(|i| i + 1)
            .unwrap_or(start);
        let mut count = 0;
        for &character in &text[start..end] {
            if character == 10 {
                let previous = count;
                count += 1;
                if previous <= definition.max_newlines {
                    self.message.push(10);
                }
            } else {
                self.message.push(character);
            }
        }
    }
    pub fn readable(building: &Building) -> bool {
        !building.dead
    }
    pub fn printable(building: &Building, block: &Block, access: LogicAccess) -> bool {
        !building.dead && (access.privileged || building.team == access.team && !block.privileged)
    }
    pub fn read(&self, position: &LVar, output: &mut LVar) {
        let address = position.numi();
        output.setnum(if address < 0 || address as usize >= self.message.len() {
            f64::NAN
        } else {
            self.message[address as usize] as f64
        });
    }
    pub fn print(&mut self, text: &[u16], definition: &MessageBlock) {
        self.message.clear();
        self.message
            .extend_from_slice(&text[..text.len().min(definition.max_text_length)]);
    }
    pub fn write(&self, output: &mut impl std::io::Write) -> std::io::Result<()> {
        crate::io::data::Writes::new(output).write_utf16(&self.message)
    }
    pub fn read_saved(&mut self, input: &mut impl std::io::Read) -> std::io::Result<()> {
        self.message = crate::io::data::Reads::new(input).read_utf16()?;
        Ok(())
    }
}
