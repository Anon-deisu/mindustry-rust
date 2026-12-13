// Source: core/src/mindustry/world/Block.java (getPlanConfigs)
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java (getPlanConfigs)
// Source: core/src/mindustry/world/blocks/payloads/Constructor.java (getPlanConfigs)
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java (getPlanConfigs)
// Source: core/src/mindustry/world/blocks/payloads/PayloadSource.java (getPlanConfigs)
//! Plan configuration reads the original block definition without a Building.
use crate::{
    ContentId,
    core::World,
    ctype::ContentValue,
    entities::UnitWorld,
    game::Rules,
    world::{
        Block,
        blocks::{
            distribution::runtime::LogisticsBlock,
            payloads::{
                PayloadContent, PayloadDefinition, PayloadExtraDefinition,
                payload_source::PayloadSourceSelection,
            },
            units::{CargoDefinition, UnitDefinition},
        },
        meta::VisibilityContext,
    },
};

pub struct PlanConfigurationContext<'a> {
    pub rules: &'a Rules,
    pub visibility: Option<&'a VisibilityContext>,
    pub advanced_launch_pad_unlocked: bool,
    pub planet: Option<ContentId>,
    pub sun: ContentId,
}

/// Block.getPlanConfigs and its four overrides, in original content order.
/// ItemSelection performs the separate unlock/hidden/planet filtering.
pub fn get_plan_configs(
    block: &Block,
    world: &World,
    units: &UnitWorld,
    context: &PlanConfigurationContext<'_>,
) -> Vec<ContentValue> {
    let visible = |candidate: &Block| {
        candidate.is_visible(
            context.rules,
            context.visibility,
            context.advanced_launch_pad_unlocked,
        )
    };
    if let Some(definition) = world
        .payloads
        .definitions
        .get(&block.reference().object_id())
    {
        match &*definition.borrow() {
            PayloadDefinition::Units(UnitDefinition::Factory(factory)) => {
                return factory
                    .plan_configs(context.rules)
                    .map(ContentValue::Unit)
                    .collect();
            }
            PayloadDefinition::Constructor(constructor) => {
                // getPlanConfigs always applies canProduce, including when a
                // constructor has an explicit filter; buildConfiguration differs.
                return world
                    .blocks
                    .iter()
                    .filter(|candidate| {
                        constructor.can_produce(
                            candidate,
                            visible(candidate),
                            context.rules.is_block_banned(&candidate.reference()),
                            candidate.environment_buildable(context.planet, context.sun),
                        )
                    })
                    .map(|candidate| ContentValue::Block(candidate.reference()))
                    .collect();
            }
            PayloadDefinition::Router(router) => {
                return world
                    .blocks
                    .iter()
                    .filter(|candidate| {
                        router.can_sort_block(
                            block,
                            candidate,
                            visible(candidate),
                            context.rules.is_block_banned(&candidate.reference()),
                            candidate.environment_buildable(context.planet, context.sun),
                        )
                    })
                    .map(|candidate| ContentValue::Block(candidate.reference()))
                    .chain(
                        units
                            .unit_types
                            .values()
                            .filter(|unit| router.can_sort_unit(unit, context.rules))
                            .map(|unit| ContentValue::Unit(unit.unlockable.content.reference())),
                    )
                    .collect();
            }
            PayloadDefinition::Extra(PayloadExtraDefinition::Source(source)) => {
                return source
                    .plan_configs(
                        block,
                        world,
                        units,
                        &PayloadSourceSelection {
                            rules: context.rules,
                            visibility: context.visibility,
                            advanced_launch_pad_unlocked: context.advanced_launch_pad_unlocked,
                            planet: context.planet,
                            sun: context.sun,
                        },
                    )
                    .into_iter()
                    .map(|content| match content {
                        PayloadContent::Block(reference) => ContentValue::Block(reference),
                        PayloadContent::Unit(reference) => ContentValue::Unit(reference),
                        PayloadContent::Other(key) => ContentValue::Other(key),
                    })
                    .collect();
            }
            _ => {}
        }
    }

    // These concrete definitions own the Item.class/Liquid.class registrations
    // in the fixed constructors; StackRouter inherits DuctRouter's registration.
    let mut items = false;
    let mut liquids = false;
    if let Some(definition) = world
        .logistics
        .definitions
        .get(&block.reference().object_id())
    {
        match &*definition.borrow() {
            LogisticsBlock::Sorter(_)
            | LogisticsBlock::DuctRouter(_)
            | LogisticsBlock::StackRouter(_)
            | LogisticsBlock::Unloader(_)
            | LogisticsBlock::DirectionalUnloader(_)
            | LogisticsBlock::LandingPad(_)
            | LogisticsBlock::ItemSource(_) => items = true,
            LogisticsBlock::LiquidSource(_) => liquids = true,
            _ => {}
        }
    }
    if let Some(definition) = world.cargo.definitions.get(&block.reference().object_id()) {
        if matches!(&*definition.borrow(), CargoDefinition::UnloadPoint(_)) {
            items = true;
        }
    }
    let mut options = Vec::new();
    if items {
        options.extend(
            world
                .items
                .iter()
                .map(|item| item.unlockable.content_value()),
        );
    }
    if liquids {
        options.extend(
            world
                .liquids
                .iter()
                .map(|liquid| liquid.unlockable.content_value()),
        );
    }
    options
}
