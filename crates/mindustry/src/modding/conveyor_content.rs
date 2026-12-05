// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/ArmoredConveyor.java
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    world::{
        Block,
        blocks::distribution::{Conveyor, runtime::LogisticsBlock},
    },
};

pub(super) fn construct(id: ContentId, name: &str, armored: bool) -> (Block, LogisticsBlock) {
    let mut base = Block::new(id, name);
    let definition = if armored {
        LogisticsBlock::ArmoredConveyor(Conveyor::default())
    } else {
        LogisticsBlock::Conveyor(Conveyor::default())
    };
    base.subclass = Some(
        if armored {
            "ArmoredConveyor"
        } else {
            "Conveyor"
        }
        .into(),
    );
    definition.apply(&mut base);
    (base, definition)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) {
    crate::world::blocks::distribution::transport_init::initialize(world, reference);
}
