// Source: core/src/mindustry/world/blocks/logic/SwitchBlock.java
use crate::{
    game::Rules,
    io::data::{Reads, Writes},
    world::{
        Block, Building,
        meta::{BlockGroup, env},
    },
};
/// SwitchBuild keeps its state in Building.enabled; only the definition owns the click sound.
#[derive(Clone, Debug)]
pub struct SwitchBlock {
    pub click_sound: String,
}
impl SwitchBlock {
    pub fn apply(block: &mut Block) {
        block.switch = Some(Box::new(Self {
            click_sound: "click".into(),
        }));
        block.configurable = true;
        block.configure_sound = "none".into();
        block.update = true;
        block.draw_disabled = false;
        block.auto_reset_enabled = false;
        block.group = BlockGroup::Logic;
        block.env_enabled = env::ANY;
    }
    pub fn accessible(block: &Block, rules: &Rules) -> bool {
        !block.privileged || rules.editor || rules.allow_edit_world_processors
    }
    pub fn configure(building: &mut Building, enabled: bool) {
        building.enabled = enabled;
    }
    pub fn tap(building: &mut Building) {
        building.enabled = !building.enabled;
    }
    pub fn read_saved<R: std::io::Read>(
        building: &mut Building,
        input: &mut Reads<R>,
        revision: u8,
    ) -> std::io::Result<()> {
        if revision == 1 {
            building.enabled = input.read_bool()?;
        }
        Ok(())
    }
    pub fn write_saved<W: std::io::Write>(
        building: &Building,
        output: &mut Writes<W>,
    ) -> std::io::Result<()> {
        output.write_bool(building.enabled)
    }
}
