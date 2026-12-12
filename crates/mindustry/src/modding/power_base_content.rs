// Source: core/src/mindustry/world/blocks/power/{PowerBlock,PowerGenerator}.java
use crate::world::{
    Block, BlockClass,
    blocks::{distribution::runtime::LogisticsBlock, power::{PowerGenerator, power_block}},
};

pub(super) fn construct(class: BlockClass, base: &mut Block) -> (&'static str, Option<LogisticsBlock>) {
    match class {
        BlockClass::PowerBlock => {
            // PowerBlock inherits the ordinary Building created by Block.
            power_block::apply(base);
            ("PowerBlock", None)
        }
        // The shared constructor applies this definition before reading fields.
        BlockClass::PowerGenerator => (
            "PowerGenerator", Some(LogisticsBlock::PowerGenerator(PowerGenerator::default())),
        ),
        _ => unreachable!(),
    }
}
