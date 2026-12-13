// Source: core/src/mindustry/world/blocks/defense/ForceProjector.java (setBars)
// Source: core/src/mindustry/world/blocks/defense/OverdriveProjector.java (setBars)
use crate::{
    arc::{graphics::Color, math::Mathf},
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar, dialogs::building_view::defense_state},
    world::{
        Block, Building,
        blocks::defense::runtime::{DefenseBlock, DefenseState},
    },
};

use super::{BarKind, put};

#[derive(Clone, Copy)]
pub(super) enum ProjectorBarKind {
    Shield,
    Boost,
}

impl ProjectorBarKind {
    pub(super) fn clamp_initial(self) -> bool {
        // The shield uses Bar's String/Color constructor; boost uses providers.
        !matches!(self, Self::Shield)
    }
}

pub(super) fn append(kinds: &mut Vec<(String, BarKind)>, world: &World, building: &Building) {
    let Some(handle) = world.defense.blocks.get(&building.block.object_id()) else {
        return;
    };
    let definition = handle.borrow();
    let (key, kind) = match &*definition {
        DefenseBlock::Force(_) => ("shield", ProjectorBarKind::Shield),
        DefenseBlock::Overdrive(_) => ("boost", ProjectorBarKind::Boost),
        _ => return,
    };
    put(kinds, key.to_owned(), BarKind::Projector(kind));
}

pub(super) fn sample(
    kind: ProjectorBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    _block: &Block,
    bundle: &Bundle,
) -> Bar {
    let definition = world.defense.blocks[&building.block.object_id()].borrow();
    let state = defense_state(world, units, &building.reference);
    match kind {
        ProjectorBarKind::Shield => {
            let DefenseBlock::Force(config) = &*definition else {
                unreachable!()
            };
            let DefenseState::Force {
                broken,
                buildup,
                phase_heat,
                ..
            } = state
            else {
                unreachable!()
            };
            let fraction = if *broken {
                0.0
            } else {
                1.0 - buildup / (config.shield_health + config.phase_shield_boost * phase_heat)
            };
            let mut bar = Bar::new(bundle.get("stat.shieldhealth").unwrap(), Pal::ACCENT, fraction);
            bar.blink_color(Color::WHITE);
            bar
        }
        ProjectorBarKind::Boost => {
            let DefenseBlock::Overdrive(config) = &*definition else {
                unreachable!()
            };
            let DefenseState::Overdrive { phase_heat, .. } = state else {
                unreachable!()
            };
            let real_boost =
                (config.speed_boost + phase_heat * config.speed_boost_phase) * building.efficiency;
            let maximum = if config.has_boost {
                config.speed_boost + config.speed_boost_phase
            } else {
                config.speed_boost
            };
            let percent = Mathf::round(Mathf::max(real_boost * 100.0 - 100.0, 0.0));
            Bar::new(
                bundle.format("bar.boost", &[&percent.to_string()]),
                Pal::ACCENT,
                real_boost / maximum,
            )
        }
    }
}
