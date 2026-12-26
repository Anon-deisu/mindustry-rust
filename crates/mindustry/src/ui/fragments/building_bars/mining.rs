// Source: core/src/mindustry/world/blocks/production/Drill.java (setBars)
// Source: core/src/mindustry/world/blocks/production/BurstDrill.java (Drill inheritance)
// Source: core/src/mindustry/world/blocks/production/BeamDrill.java (setBars)
// Source: core/src/mindustry/world/blocks/production/WallCrafter.java (setBars)
// Source: core/src/mindustry/world/blocks/production/Pump.java (setBars)
// Source: core/src/mindustry/world/blocks/production/SolidPump.java (setBars)
// Source: core/src/mindustry/world/blocks/production/Fracker.java (SolidPump inheritance)
//! Mining and pumping bar callbacks sample the same live or carried subtype.
use crate::{
    ContentId,
    arc::{graphics::Color, util::strings},
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar},
    world::{
        Block, Building,
        blocks::production::runtime::{ProductionBlock, ProductionState},
    },
};

#[derive(Clone, Copy, Debug)]
pub(super) enum MiningBarKind {
    DrillSpeed,
    BeamDrillSpeed,
    WallDrillSpeed,
    PumpLiquid,
    PumpSpeed,
}

impl MiningBarKind {
    /// Every bar in these subclasses uses Bar's provider-based constructor.
    pub(super) fn clamp_initial(self) -> bool {
        true
    }

    /// Pump's liquidDrop bar is dynamic and has no unlockedNow visibility gate.
    pub(super) fn liquid(self) -> Option<ContentId> {
        None
    }
}

pub(super) fn overrides(
    world: &World,
    building: &Building,
) -> Vec<(String, Option<MiningBarKind>)> {
    let Some(handle) = world.production.blocks.get(&building.block.object_id()) else {
        return Vec::new();
    };
    let definition = handle.borrow();
    match &*definition {
        ProductionBlock::Drill(_) | ProductionBlock::BurstDrill(_) => {
            vec![("drillspeed".into(), Some(MiningBarKind::DrillSpeed))]
        }
        ProductionBlock::BeamDrill(_) => {
            vec![("drillspeed".into(), Some(MiningBarKind::BeamDrillSpeed))]
        }
        ProductionBlock::WallCrafter(_) => {
            vec![("drillspeed".into(), Some(MiningBarKind::WallDrillSpeed))]
        }
        ProductionBlock::Pump(_) => {
            vec![("liquid".into(), Some(MiningBarKind::PumpLiquid))]
        }
        ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_) => vec![
            ("liquid".into(), Some(MiningBarKind::PumpLiquid)),
            ("efficiency".into(), Some(MiningBarKind::PumpSpeed)),
        ],
        _ => Vec::new(),
    }
}

fn state<'a>(world: &'a World, units: &'a UnitWorld, building: &Building) -> &'a ProductionState {
    if let Some(payload) = world
        .building_ref_parts(units)
        .find_payload(&building.reference)
    {
        &payload.production.as_ref().unwrap().state
    } else {
        &world.production.states[&building.id]
    }
}

/// Returns a sample only. The shared hover cache owns each persistent Bar actor.
pub(super) fn sample(
    kind: MiningBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    _block: &Block,
    bundle: &Bundle,
) -> Bar {
    let state = state(world, units, building);
    let block = world.resolve_block(&building.block);
    match kind {
        MiningBarKind::DrillSpeed => {
            let (speed, warmup) = match state {
                ProductionState::Drill {
                    last_drill_speed,
                    warmup,
                    ..
                }
                | ProductionState::BurstDrill {
                    last_drill_speed,
                    warmup,
                    ..
                } => (*last_drill_speed, *warmup),
                _ => unreachable!(),
            };
            Bar::new(
                bundle.format(
                    "bar.drillspeed",
                    &[&strings::fixed(speed * 60.0 * building.time_scale, 2)],
                ),
                Pal::AMMO,
                warmup,
            )
        }
        MiningBarKind::BeamDrillSpeed => {
            let ProductionState::BeamDrill(state) = state else {
                unreachable!()
            };
            Bar::new(
                bundle.format(
                    "bar.drillspeed",
                    &[&strings::fixed(state.last_drill_speed * 60.0, 2)],
                ),
                Pal::AMMO,
                state.warmup,
            )
        }
        MiningBarKind::WallDrillSpeed => {
            let definition = world.production.blocks[&building.block.object_id()].borrow();
            let ProductionBlock::WallCrafter(config) = &*definition else {
                unreachable!()
            };
            let ProductionState::WallCrafter(state) = state else {
                unreachable!()
            };
            Bar::new(
                bundle.format(
                    "bar.drillspeed",
                    &[&strings::fixed(
                        state.last_efficiency * 60.0 / config.drill_time,
                        2,
                    )],
                ),
                Pal::AMMO,
                state.warmup,
            )
        }
        MiningBarKind::PumpLiquid => {
            let liquid_drop = match state {
                ProductionState::Pump { liquid_drop, .. }
                | ProductionState::SolidPump { liquid_drop, .. }
                | ProductionState::Fracker { liquid_drop, .. } => *liquid_drop,
                _ => unreachable!(),
            };
            match liquid_drop {
                Some(id) => {
                    let liquid = &world.liquids[id as usize];
                    let amount = building.liquids.as_ref().unwrap().get(id);
                    let name = if amount <= 0.001 {
                        bundle.get("bar.liquid").unwrap()
                    } else {
                        &liquid.localized_name
                    };
                    Bar::new(name, liquid.bar_color(), amount / block.liquid_capacity)
                }
                None => Bar::new(bundle.get("bar.liquid").unwrap(), Color::CLEAR, 0.0),
            }
        }
        MiningBarKind::PumpSpeed => {
            let (last_pump, warmup) = match state {
                ProductionState::SolidPump {
                    last_pump, warmup, ..
                }
                | ProductionState::Fracker {
                    last_pump, warmup, ..
                } => (*last_pump, *warmup),
                _ => unreachable!(),
            };
            // I18NBundle.formatFloat delegates to Strings.fixed before format.
            Bar::new(
                bundle.format("bar.pumpspeed", &[&strings::fixed(last_pump * 60.0, 1)]),
                Pal::AMMO,
                warmup * building.efficiency,
            )
        }
    }
}
