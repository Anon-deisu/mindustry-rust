// Source: core/src/mindustry/world/blocks/production/HeatCrafter.java (setBars)
// Source: core/src/mindustry/world/blocks/heat/HeatProducer.java (setBars)
// Source: core/src/mindustry/world/blocks/heat/HeatConductor.java (setBars)
//! Heat subclasses append to the same ordered map and persistent hover actors.
use crate::{
    arc::math::Mathf,
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar},
    world::{
        Block, Building,
        blocks::{heat::runtime::HeatState, production::ProductionBlock},
    },
};

#[derive(Clone, Copy, Debug)]
pub(super) enum HeatBarKind {
    Crafter,
    Producer,
    Conductor,
}

impl HeatBarKind {
    pub(super) fn clamp_initial(self) -> bool {
        !matches!(self, Self::Producer)
    }
}

/// GenericCrafter's output-liquid registrations are applied by the common
/// crafter provider before this subclass's single heat entry.
pub(super) fn overrides(
    world: &World,
    building: &Building,
) -> Vec<(String, Option<HeatBarKind>)> {
    let Some(handle) = world.production.blocks.get(&building.block.object_id()) else {
        return Vec::new();
    };
    let definition = handle.borrow();
    let kind = match &*definition {
        ProductionBlock::HeatCrafter(_) => HeatBarKind::Crafter,
        ProductionBlock::HeatProducer(_) => HeatBarKind::Producer,
        ProductionBlock::HeatConductor(_) => HeatBarKind::Conductor,
        _ => return Vec::new(),
    };
    vec![("heat".to_owned(), Some(kind))]
}

fn state<'a>(world: &'a World, units: &'a UnitWorld, building: &Building) -> &'a HeatState {
    if world
        .buildings
        .get(&building.id)
        .is_some_and(|live| live.reference == building.reference)
    {
        &world.production.heat_states[&building.id]
    } else {
        world
            .building_ref_parts(units)
            .find_payload(&building.reference)
            .unwrap()
            .production
            .as_ref()
            .unwrap()
            .heat
            .as_ref()
            .unwrap()
    }
}

/// A read-only value sample; the caller preserves the actual Bar animation.
pub(super) fn sample(
    kind: HeatBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    _block: &Block,
    bundle: &Bundle,
) -> Bar {
    let heat = state(world, units, building).heat;
    let definition = world.production.blocks[&building.block.object_id()].borrow();
    match kind {
        HeatBarKind::Crafter => {
            let ProductionBlock::HeatCrafter(config) = &*definition else {
                unreachable!();
            };
            let over = Mathf::max(heat - config.heat_requirement, 0.0);
            let efficiency = Mathf::min(
                Mathf::clamp(heat / config.heat_requirement)
                    + over / config.heat_requirement * config.overheat_scale,
                config.max_efficiency,
            );
            Bar::new(
                bundle.format(
                    "bar.heatpercent",
                    &[
                        &((heat + 0.01) as i32).to_string(),
                        &((efficiency * 100.0 + 0.01) as i32).to_string(),
                    ],
                ),
                Pal::LIGHT_ORANGE,
                heat / config.heat_requirement,
            )
        }
        HeatBarKind::Producer => {
            let ProductionBlock::HeatProducer(config) = &*definition else {
                unreachable!();
            };
            Bar::new(
                bundle.get("bar.heat").unwrap(),
                Pal::LIGHT_ORANGE,
                heat / config.heat_output,
            )
        }
        HeatBarKind::Conductor => {
            let ProductionBlock::HeatConductor(config) = &*definition else {
                unreachable!();
            };
            Bar::new(
                bundle.format("bar.heatamount", &[&((heat + 0.001) as i32).to_string()]),
                Pal::LIGHT_ORANGE,
                // setBars uses the unsplit ratio, unlike HeatBlock.heatFrac.
                heat / config.visual_max_heat,
            )
        }
    }
}
