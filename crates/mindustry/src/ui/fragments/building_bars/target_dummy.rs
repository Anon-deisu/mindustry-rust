// Source: core/src/mindustry/world/blocks/defense/TargetDummy.java (setBars)
use super::{put, BarKind};
use crate::{
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{bar::Bar, Bundle},
    world::{
        blocks::defense::{
            runtime::{DefenseBlock, DefenseState},
            target_dummy::TargetDummyDisplay,
        },
        Block, Building,
    },
};

#[derive(Clone, Copy)]
pub(super) enum TargetDummyBarKind {
    Dps,
}

pub(super) fn append(kinds: &mut Vec<(String, BarKind)>, world: &World, building: &Building) {
    if let Some(definition) = world.defense.blocks.get(&building.block.object_id()) {
        if matches!(&*definition.borrow(), DefenseBlock::TargetDummy(_)) {
            put(
                kinds,
                "dps".to_owned(),
                BarKind::TargetDummy(TargetDummyBarKind::Dps),
            );
        }
    }
}

struct Display<'a>(&'a Bundle);

impl TargetDummyDisplay for Display<'_> {
    fn format(&self, key: &str, values: &[String]) -> String {
        self.0
            .format(key, &values.iter().map(String::as_str).collect::<Vec<_>>())
    }
}

pub(super) fn sample(
    kind: TargetDummyBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    _block: &Block,
    bundle: &Bundle,
) -> Bar {
    let definition = world.defense.blocks[&building.block.object_id()].borrow();
    let DefenseBlock::TargetDummy(config) = &*definition else {
        unreachable!()
    };
    let DefenseState::TargetDummy(state) =
        crate::ui::dialogs::building_view::defense_state(world, units, &building.reference)
    else {
        unreachable!()
    };
    match kind {
        TargetDummyBarKind::Dps => Bar::new(
            state.display_dps(config, false, &Display(bundle)),
            Pal::AMMO,
            1.0 - state.reset / state.reset_time,
        ),
    }
}
