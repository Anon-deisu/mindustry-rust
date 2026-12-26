// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java (setBars)
// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java (setBars)
// Source: core/src/mindustry/world/blocks/campaign/Accelerator.java (setBars)
use crate::{
    ContentId,
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar, format::format_amount},
    world::{
        Block, Building,
        blocks::distribution::runtime::{LogisticsBlock, LogisticsState},
    },
};

#[derive(Clone, Copy)]
pub(super) enum CampaignBarKind {
    Items,
    Liquid(ContentId),
    LaunchProgress,
    LandingCooldown,
    AcceleratorPower,
}

impl CampaignBarKind {
    pub(super) fn liquid(self) -> Option<ContentId> {
        match self {
            Self::Liquid(id) => Some(id),
            _ => None,
        }
    }

    pub(super) fn clamp_initial(self) -> bool {
        !matches!(self, Self::LandingCooldown)
    }
}

pub(super) fn overrides(
    world: &World,
    building: &Building,
) -> Vec<(String, Option<CampaignBarKind>)> {
    let Some(definition) = world.logistics.definition(&building.block) else {
        return Vec::new();
    };
    match &*definition {
        LogisticsBlock::LaunchPad(_) => vec![
            ("items".into(), Some(CampaignBarKind::Items)),
            ("progress".into(), Some(CampaignBarKind::LaunchProgress)),
        ],
        LogisticsBlock::LandingPad(config) => vec![
            (
                format!(
                    "liquid-{}",
                    world.liquids[config.consume_liquid as usize].name
                ),
                Some(CampaignBarKind::Liquid(config.consume_liquid)),
            ),
            ("cooldown".into(), Some(CampaignBarKind::LandingCooldown)),
        ],
        LogisticsBlock::Accelerator(config) if config.power_buffer_requirement > 0.0 => vec![(
            "powerBufferRequirement".into(),
            Some(CampaignBarKind::AcceleratorPower),
        )],
        _ => Vec::new(),
    }
}

fn state<'a>(world: &'a World, units: &'a UnitWorld, building: &Building) -> &'a LogisticsState {
    if let Some(state) = world.logistics.states.get_ref(&building.reference) {
        state
    } else {
        world
            .building_ref_parts(units)
            .find_payload(&building.reference)
            .unwrap()
            .logistics
            .as_deref()
            .unwrap()
    }
}

pub(super) fn sample(
    kind: CampaignBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    block: &Block,
    bundle: &Bundle,
) -> Bar {
    match kind {
        CampaignBarKind::Items => {
            let total = building.items.as_ref().unwrap().total();
            Bar::new(
                bundle.format("bar.items", &[&total.to_string()]),
                Pal::ITEMS,
                total as f32 / block.item_capacity as f32,
            )
        }
        CampaignBarKind::Liquid(id) => {
            let liquid = &world.liquids[id as usize];
            Bar::new(
                &liquid.localized_name,
                liquid.bar_color(),
                building.liquids.as_ref().unwrap().get(id) / block.liquid_capacity,
            )
        }
        CampaignBarKind::LaunchProgress => {
            let definition = world.logistics.definitions[&building.block.object_id()].borrow();
            let LogisticsBlock::LaunchPad(config) = &*definition else {
                unreachable!()
            };
            let LogisticsState::LaunchPad(state) = state(world, units, building) else {
                unreachable!()
            };
            Bar::new(
                bundle.get("bar.launchcooldown").unwrap(),
                Pal::AMMO,
                state.progress(config),
            )
        }
        CampaignBarKind::LandingCooldown => {
            let LogisticsState::LandingPad(state) = state(world, units, building) else {
                unreachable!()
            };
            Bar::new(
                bundle.get("bar.cooldown").unwrap(),
                Pal::LIGHT_ORANGE,
                state.cooldown,
            )
        }
        CampaignBarKind::AcceleratorPower => {
            let definition = world.logistics.definitions[&building.block.object_id()].borrow();
            let LogisticsBlock::Accelerator(config) = &*definition else {
                unreachable!()
            };
            let stored = world
                .power_graph(building.power.as_ref().unwrap().graph)
                .battery_stored(world);
            Bar::new(
                bundle.format(
                    "bar.powerbuffer",
                    &[
                        &format_amount(stored as i64, bundle),
                        &format_amount(config.power_buffer_requirement as i64, bundle),
                    ],
                ),
                Pal::POWER_BAR,
                stored / config.power_buffer_requirement,
            )
        }
    }
}
