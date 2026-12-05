// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java (setBars)
// Source: core/src/mindustry/world/blocks/production/AttributeCrafter.java (setBars)
// Source: core/src/mindustry/world/blocks/production/Separator.java (inherited setBars)
//! Crafter additions to the same ordered building bar map. The actor cache
//! belongs to the parent panel; these callbacks only sample canonical state.
use crate::{
    ContentId,
    arc::math::Mathf,
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar},
    world::{
        Block, Building,
        blocks::{Attributes, production::runtime::{ProductionBlock, ProductionState}},
    },
};

#[derive(Clone, Copy, Debug)]
pub(super) enum CrafterBarKind {
    OutputLiquid(ContentId),
    Efficiency,
    Yield,
}

impl CrafterBarKind {
    pub(super) fn clamp_initial(self) -> bool {
        true
    }

    /// Fixed output-liquid bars use Block.addLiquidBar's construction-time
    /// unlockedNow check after the complete subclass map has been assembled.
    pub(super) fn liquid(self) -> Option<ContentId> {
        match self {
            Self::OutputLiquid(liquid) => Some(liquid),
            Self::Efficiency | Self::Yield => None,
        }
    }
}

pub(super) fn overrides(
    world: &World,
    building: &Building,
) -> Vec<(String, Option<CrafterBarKind>)> {
    let Some(handle) = world.production.blocks.get(&building.block.object_id()) else {
        return Vec::new();
    };
    let definition = handle.borrow();
    let mut result = Vec::new();
    // HeatCrafter and HeatProducer also inherit GenericCrafter. Their own
    // heat registrations are applied by the parent after this shared stage.
    if let Some(crafter) = definition.crafter() {
        if let Some(outputs) = &crafter.output_liquids {
            if !outputs.is_empty() {
                result.push(("liquid".to_owned(), None));
                for output in outputs {
                    result.push((
                        format!("liquid-{}", world.liquids[output.liquid as usize].name),
                        Some(CrafterBarKind::OutputLiquid(output.liquid)),
                    ));
                }
            }
        }
    }
    if let ProductionBlock::AttributeCrafter(config) = &*definition {
        if config.display_efficiency && config.boost_scale > 0.0 {
            result.push(("efficiency".to_owned(), Some(CrafterBarKind::Efficiency)));
        }
        if config.display_scaled_output && config.output_scale > 0.0 {
            result.push(("yield".to_owned(), Some(CrafterBarKind::Yield)));
        }
    }
    // Separator extends Block, not GenericCrafter, and declares no setBars.
    // Neither it nor GenericCrafter declares a progress or warmup bar.
    result
}

fn state<'a>(world: &'a World, units: &'a UnitWorld, building: &Building) -> &'a ProductionState {
    if let Some(payload) = world.building_ref_parts(units).find_payload(&building.reference) {
        &payload.production.as_ref().unwrap().state
    } else {
        &world.production.states[&building.id]
    }
}

pub(super) fn sample(
    kind: CrafterBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    _block: &Block,
    bundle: &Bundle,
    environment_attributes: &Attributes,
) -> Bar {
    let block = world.resolve_block(&building.block);
    match kind {
        CrafterBarKind::OutputLiquid(id) => {
            let liquid = &world.liquids[id as usize];
            Bar::new(
                &liquid.localized_name,
                liquid.bar_color(),
                building.liquids.as_ref().unwrap().get(id) / block.liquid_capacity,
            )
        }
        CrafterBarKind::Efficiency | CrafterBarKind::Yield => {
            let definition = world.production.blocks[&building.block.object_id()].borrow();
            let ProductionBlock::AttributeCrafter(config) = &*definition else {
                unreachable!();
            };
            let ProductionState::Crafter { attrsum, .. } = state(world, units, building) else {
                unreachable!();
            };
            let (key, scale) = match kind {
                CrafterBarKind::Efficiency => ("bar.efficiency", config.boost_scale),
                CrafterBarKind::Yield => ("bar.yield", config.output_scale),
                CrafterBarKind::OutputLiquid(_) => unreachable!(),
            };
            let multiplier = config.base_efficiency
                + Mathf::min(config.max_boost, scale * *attrsum)
                + environment_attributes.get(config.attribute);
            Bar::new(
                bundle.format(key, &[&((multiplier * 100.0) as i32).to_string()]),
                Pal::LIGHT_ORANGE,
                multiplier,
            )
        }
    }
}
