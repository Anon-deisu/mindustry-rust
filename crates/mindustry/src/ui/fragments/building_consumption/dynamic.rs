// Source: core/src/mindustry/world/consumers/ConsumeItemDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumeLiquidsDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumePayloadDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumePayloads.java
// Source: core/src/mindustry/world/consumers/ConsumePayloadFilter.java
// Source: core/src/mindustry/world/blocks/defense/turrets/PayloadAmmoTurret.java
use super::{ConsumptionGroup, Predicate, Requirement};
use crate::{
    content::{Planets, SectorPresets},
    core::Logic,
    ctype::{ContentValue, UnlockableContent},
    type_::{ItemStack, LiquidStack, PayloadSeq, PayloadStack},
    world::{
        Building,
        blocks::{
            defense::turrets::{
                TurretBuild, TurretDefinition, TurretSpecialState, runtime::TurretRuntime,
            },
            payloads::{PayloadContent, PayloadDefinition, PayloadState},
            units::UnitDefinition,
        },
        consumers::{ConsumeItems, Consumer, ConsumerRef, RequirementArray},
    },
};

/// The last Consume*Dynamic to call Table.update owns its sole Runnable.
/// Older groups keep the stack objects captured by their original ReqImages.
pub(super) enum Plan {
    Items(RequirementArray<ItemStack>),
    Liquids(RequirementArray<LiquidStack>),
    Payloads(RequirementArray<PayloadStack>),
}

impl Plan {
    pub fn selected(logic: &Logic, building: &Building, consumer: &Consumer) -> Self {
        let world = &logic.world;
        let rules = &logic.state.rules;
        let definition = world.payloads.definitions[&building.block.object_id()].borrow();
        match (&*definition, payload_state(logic, building)) {
            (PayloadDefinition::Units(config), PayloadState::Units(state)) => {
                let inputs = config.consumption_inputs(state, rules, building.team);
                match consumer {
                    Consumer::ItemDynamic(_) => Self::Items(inputs.items.unwrap()),
                    Consumer::LiquidsDynamic(_) => Self::Liquids(inputs.liquids.unwrap()),
                    Consumer::PayloadDynamic(_) => Self::Payloads(inputs.payloads.unwrap()),
                    _ => unreachable!(),
                }
            }
            (PayloadDefinition::Constructor(config), PayloadState::Producer(state)) => {
                let recipe = state.recipe.as_ref().map(|block| world.resolve_block(block));
                Self::Items(config.producer.requirements(recipe, rules))
            }
            (PayloadDefinition::SingleBlockProducer(config), PayloadState::Producer(_)) => {
                Self::Items(config.producer.requirements(
                    Some(world.resolve_block(&config.result)),
                    rules,
                ))
            }
            _ => unreachable!("dynamic consumer requires its producer plan"),
        }
    }

    pub fn same_array(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Items(a), Self::Items(b)) => a.ptr_eq(b),
            (Self::Liquids(a), Self::Liquids(b)) => a.ptr_eq(b),
            (Self::Payloads(a), Self::Payloads(b)) => a.ptr_eq(b),
            _ => false,
        }
    }

    pub fn build(
        &self,
        logic: &Logic,
        building: &Building,
        consumer: &ConsumerRef,
        planets: &Planets,
        presets: &SectorPresets,
    ) -> (Predicate, ConsumptionGroup) {
        match self {
            Self::Items(stacks) => items(logic, building, consumer, stacks, true),
            Self::Liquids(stacks) => liquids(logic, stacks, true),
            Self::Payloads(stacks) => payloads(logic, building, consumer, stacks, planets, presets),
        }
    }
}

pub(super) fn multiplier(logic: &Logic, building: &Building, consumer: &ConsumerRef) -> f32 {
    consumer_multiplier(logic, building).unwrap_or_else(|| {
        let multiplier = consumer.base().multiplier.clone();
        multiplier.get(building)
    })
}

pub(super) fn items(
    logic: &Logic,
    building: &Building,
    consumer: &ConsumerRef,
    stacks: &RequirementArray<ItemStack>,
    dynamic: bool,
) -> (Predicate, ConsumptionGroup) {
    let mut captured = Vec::new();
    let requirements = (0..stacks.len())
        .map(|index| {
            let stack = stacks.borrow()[index].clone();
            let (item, amount) = {
                let stack = stack.borrow();
                (stack.item, stack.amount)
            };
            let amount = ConsumeItems::required_amount(amount, multiplier(logic, building, consumer));
            captured.push(stack);
            let item = &logic.world.items[item as usize];
            Requirement::new(item.ui_icon.as_ref().unwrap(), Some(amount), false)
                .with_content(ContentValue::Other(item.key()), &item.localized_name)
        })
        .collect();
    let group = if dynamic {
        ConsumptionGroup::grid_left(requirements)
    } else {
        ConsumptionGroup::grid(requirements)
    };
    (
        Predicate::Items {
            stacks: captured,
            dynamic,
        },
        group,
    )
}

pub(super) fn liquids(
    logic: &Logic,
    stacks: &RequirementArray<LiquidStack>,
    dynamic: bool,
) -> (Predicate, ConsumptionGroup) {
    let stacks = stacks.borrow().clone();
    let requirements = stacks
        .iter()
        .map(|stack| {
            let liquid = &logic.world.liquids[stack.borrow().liquid as usize];
            Requirement::new(liquid.ui_icon.as_ref().unwrap(), None, false)
        })
        .collect();
    (
        Predicate::Liquids { stacks, dynamic },
        ConsumptionGroup::grid(requirements),
    )
}

fn inventory(logic: &Logic, building: &Building) -> PayloadSeq {
    let world = &logic.world;
    if world
        .defense
        .turrets
        .blocks
        .contains_key(&building.block.object_id())
    {
        TurretRuntime::get_payloads_state(turret_state(logic, building))
            .unwrap()
            .clone()
    } else {
        let PayloadState::Units(state) = payload_state(logic, building) else {
            unreachable!("getPayloads requires a payload inventory")
        };
        state.get_payloads().unwrap().clone()
    }
}

pub(super) fn payloads(
    logic: &Logic,
    building: &Building,
    consumer: &ConsumerRef,
    stacks: &RequirementArray<PayloadStack>,
    planets: &Planets,
    presets: &SectorPresets,
) -> (Predicate, ConsumptionGroup) {
    let inventory = inventory(logic, building);
    let mut captured = Vec::new();
    let mut requirements = Vec::new();
    while captured.len() < stacks.len() {
        let stack = stacks.borrow()[captured.len()].clone();
        let (content, amount) = {
            let stack = stack.borrow();
            let content = match &stack.item {
                PayloadContent::Block(reference) => &logic.world.resolve_block(reference).content,
                PayloadContent::Unit(id) => &logic.units.unit_type(*id).unlockable,
                PayloadContent::Other(key) => crate::content::runtime_context::unlockable_content(
                    &logic.world,
                    &logic.units,
                    &logic.weather.definitions,
                    planets,
                    presets,
                    *key,
                ),
            };
            (content, stack.amount)
        };
        let amount = ConsumeItems::required_amount(amount, multiplier(logic, building, consumer));
        requirements.push(
            Requirement::new(content.ui_icon.as_ref().unwrap(), Some(amount), false)
                .with_content(content.content_value(), &content.localized_name),
        );
        captured.push(stack);
    }
    (
        Predicate::Payloads {
            inventory,
            stacks: captured,
        },
        ConsumptionGroup::grid(requirements),
    )
}

pub(super) fn payload_filter(
    logic: &Logic,
    building: &Building,
    fitting: &[PayloadContent],
) -> (Predicate, ConsumptionGroup) {
    let inventory = inventory(logic, building);
    let mut contents = Vec::new();
    let mut requirements = Vec::new();
    // The base build method iterates blocks only; the turret override adds units.
    for block in logic.world.blocks.active() {
        let content = PayloadContent::Block(block.reference());
        if fitting.contains(&content) && unlocked(logic, block) {
            contents.push(content);
            requirements.push(
                Requirement::new(block.ui_icon.as_ref().unwrap(), Some(1), false)
                    .with_content(block.content_value(), &block.localized_name),
            );
        }
    }
    (
        Predicate::PayloadFilter {
            inventory,
            contents,
        },
        ConsumptionGroup::cycle(requirements),
    )
}

pub(super) fn payload_ammo(
    logic: &Logic,
    building: &Building,
) -> (super::Predicate, ConsumptionGroup) {
    let world = &logic.world;
    let definition = world.defense.turrets.blocks[&building.block.object_id()].borrow();
    let TurretDefinition::PayloadAmmo(config) = &*definition else {
        unreachable!()
    };
    let mut contents = Vec::new();
    let mut requirements = Vec::new();
    let mut display = |content: PayloadContent, item: &UnlockableContent| {
        if config.bullet(&content).is_some() && unlocked(logic, item) {
            contents.push(content);
            let mut requirement = Requirement::new(item.ui_icon.as_ref().unwrap(), None, false);
            requirement.stretch = true;
            requirements.push(requirement);
        }
    };
    for block in world.blocks.iter() {
        display(PayloadContent::Block(block.reference()), block);
    }
    for (&id, unit) in &logic.units.unit_types {
        display(PayloadContent::Unit(id), &unit.unlockable);
    }
    (
        super::Predicate::TurretPayloadAmmo(contents),
        ConsumptionGroup::cycle(requirements),
    )
}

pub(super) fn current_payload_ammo(logic: &Logic, building: &Building) -> Option<PayloadContent> {
    let definition = logic.world.defense.turrets.blocks[&building.block.object_id()].borrow();
    let TurretDefinition::PayloadAmmo(config) = &*definition else {
        unreachable!()
    };
    let TurretSpecialState::PayloadAmmo(state) = &turret_state(logic, building).special else {
        unreachable!()
    };
    if state.payloads.is_empty() {
        None
    } else {
        state.current_ammo(config)
    }
}

/// These original initCapacities overrides apply to every consumer, including
/// explicit fixed consumers declared by the built-in or a content patch.
fn consumer_multiplier(logic: &Logic, building: &Building) -> Option<f32> {
    let definition = logic
        .world
        .payloads
        .definitions
        .get(&building.block.object_id())?;
    let config = definition.borrow();
    match &*config {
        PayloadDefinition::Units(
            UnitDefinition::Factory(_)
            | UnitDefinition::Reconstructor(_)
            | UnitDefinition::Assembler(_),
        ) => Some(logic.state.rules.unit_cost(building.team)),
        _ => None,
    }
}

fn unlocked(logic: &Logic, content: &UnlockableContent) -> bool {
    content.unlocked_now_rules(
        logic.state.is_campaign(),
        logic.units.network_client,
        &logic.state.rules.researched,
    )
}

fn payload_state<'a>(logic: &'a Logic, building: &Building) -> &'a PayloadState {
    if let Some(payload) = logic
        .world
        .building_ref_parts(&logic.units)
        .find_payload(&building.reference)
    {
        payload.payloads.as_deref().unwrap()
    } else {
        &logic.world.payloads.states[&building.id]
    }
}

pub(super) fn turret_state<'a>(logic: &'a Logic, building: &Building) -> &'a TurretBuild {
    if let Some(payload) = logic
        .world
        .building_ref_parts(&logic.units)
        .find_payload(&building.reference)
    {
        payload.defense.as_deref().unwrap().turret.as_ref().unwrap()
    } else {
        &logic.world.defense.turrets.states[&building.id]
    }
}
