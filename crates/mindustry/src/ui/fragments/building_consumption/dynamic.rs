// Sources: ConsumeItemDynamic.java, ConsumeLiquidsDynamic.java,
// ConsumePayloadDynamic.java; UnitFactory/UnitAssembler/BlockProducer and
// ItemTurret/PayloadAmmoTurret's anonymous Consume.build overrides.
use super::{ConsumptionGroup, Requirement};
use crate::{
    ContentId,
    content::{Planets, SectorPresets},
    core::Logic,
    ctype::{ContentValue, UnlockableContent},
    type_::{ItemStack, LiquidStack, PayloadStack},
    world::{
        Building, BuildingRef,
        blocks::{
            defense::turrets::{TurretBuild, TurretDefinition, TurretSpecialState},
            payloads::{PayloadContent, PayloadDefinition, PayloadState},
            units::{UnitDefinition, UnitState},
        },
        consumers::{RequirementArray, RequirementRef, empty_item_requirements},
    },
};

struct CapturedArray<T> {
    array: RequirementArray<T>,
    // Each Java predicate captures its stack object, not an array index.
    stacks: Vec<RequirementRef<T>>,
}

#[derive(Default)]
pub(super) struct DynamicConsumption {
    /// Constructor-installed dynamic consumers precede content declarations.
    pub before: Vec<ConsumptionGroup>,
    /// Consumers appended by init follow the existing declared consumers.
    pub after: Vec<ConsumptionGroup>,
    items: Option<CapturedArray<ItemStack>>,
    liquids: Option<CapturedArray<LiquidStack>>,
    payloads: Option<CapturedArray<PayloadStack>>,
    payload_inventory: Option<crate::type_::PayloadSeq>,
    item_ammo: Vec<ContentId>,
    payload_ammo: Vec<PayloadContent>,
}

impl DynamicConsumption {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn overrides_consumer(&self, _index: usize) -> bool {
        // The actual Rust anonymous consumers are represented by the subtype
        // runtime rather than additional entries in Block.consumers. Explicit
        // user-declared ItemFilter consumers are not those anonymous instances.
        false
    }

    pub fn prepare(
        &mut self,
        logic: &Logic,
        reference: &BuildingRef,
        rebuild: bool,
        planets: &Planets,
        presets: &SectorPresets,
    ) {
        if rebuild {
            self.clear();
        }
        let world = &logic.world;
        let building = world.resolve_building_ref(&logic.units, reference, None);
        if let Some(definition) = world.payloads.definitions.get(&building.block.object_id()) {
            let config = definition.borrow();
            let state = payload_state(logic, building);
            match (&*config, state) {
                (
                    PayloadDefinition::Units(UnitDefinition::Factory(factory)),
                    PayloadState::Units(UnitState::Factory(state)),
                ) => {
                    let items = if state.current_plan == -1 {
                        empty_item_requirements()
                    } else {
                        factory.plans
                            [state.current_plan.min(factory.plans.len() as i32 - 1) as usize]
                            .requirements
                            .clone()
                    };
                    let multiplier = logic.state.rules.unit_cost(building.team);
                    prepare_items(
                        &mut self.items,
                        &mut self.before,
                        0,
                        items,
                        logic,
                        building,
                        multiplier,
                        true,
                    );
                }
                (
                    PayloadDefinition::Units(UnitDefinition::Assembler(assembler)),
                    PayloadState::Units(UnitState::Assembler(state)),
                ) => {
                    let plan = state.plan(assembler);
                    let multiplier = logic.state.rules.unit_cost(building.team);
                    prepare_payloads(
                        &mut self.payloads,
                        &mut self.payload_inventory,
                        &mut self.after,
                        0,
                        plan.requirements.clone(),
                        logic,
                        &state.blocks,
                        multiplier,
                        planets,
                        presets,
                    );
                    prepare_items(
                        &mut self.items,
                        &mut self.after,
                        1,
                        plan.item_req.clone(),
                        logic,
                        building,
                        multiplier,
                        false,
                    );
                    prepare_liquids(
                        &mut self.liquids,
                        &mut self.after,
                        2,
                        plan.liquid_req.clone(),
                        logic,
                        building,
                    );
                }
                (PayloadDefinition::Constructor(config), PayloadState::Producer(state)) => {
                    let recipe = state
                        .recipe
                        .as_ref()
                        .map(|reference| world.resolve_block(reference));
                    let requirements = config.producer.requirements(recipe, &logic.state.rules);
                    prepare_items(
                        &mut self.items,
                        &mut self.before,
                        0,
                        requirements,
                        logic,
                        building,
                        1.0,
                        true,
                    );
                }
                (PayloadDefinition::SingleBlockProducer(config), PayloadState::Producer(_)) => {
                    let requirements = config.producer.requirements(
                        Some(world.resolve_block(&config.result)),
                        &logic.state.rules,
                    );
                    prepare_items(
                        &mut self.items,
                        &mut self.before,
                        0,
                        requirements,
                        logic,
                        building,
                        1.0,
                        true,
                    );
                }
                _ => {}
            }
        }
        if let Some(definition) = world
            .defense
            .turrets
            .blocks
            .get(&building.block.object_id())
        {
            let config = definition.borrow();
            match &*config {
                TurretDefinition::Item(config) => {
                    let state = turret_state(logic, building);
                    if rebuild {
                        let mut requirements = Vec::new();
                        for item in &world.items {
                            if config.bullet(item.id).is_some() && unlocked(logic, item) {
                                self.item_ammo.push(item.id);
                                let mut requirement =
                                    Requirement::new(item.ui_icon.as_ref().unwrap(), None, false);
                                requirement.stretch = true;
                                requirements.push(requirement);
                            }
                        }
                        self.after.push(ConsumptionGroup::cycle(requirements));
                    }
                    let current = state.ammo.last().map(|entry| entry.item);
                    for (&item, requirement) in
                        self.item_ammo.iter().zip(self.after[0].requirements_mut())
                    {
                        requirement.image.valid = current == Some(item);
                    }
                }
                TurretDefinition::PayloadAmmo(config) => {
                    let state = turret_state(logic, building);
                    let TurretSpecialState::PayloadAmmo(state) = &state.special else {
                        unreachable!("PayloadAmmoTurret keeps its original PayloadAmmoState")
                    };
                    if rebuild {
                        let mut requirements = Vec::new();
                        for block in world.blocks.iter() {
                            let content = PayloadContent::Block(block.reference());
                            if config.bullet(&content).is_some() && unlocked(logic, block) {
                                self.payload_ammo.push(content);
                                let mut requirement =
                                    Requirement::new(block.ui_icon.as_ref().unwrap(), None, false);
                                requirement.stretch = true;
                                requirements.push(requirement);
                            }
                        }
                        for (&id, unit) in &logic.units.unit_types {
                            let content = PayloadContent::Unit(id);
                            if config.bullet(&content).is_some()
                                && unlocked(logic, &unit.unlockable)
                            {
                                self.payload_ammo.push(content);
                                let mut requirement = Requirement::new(
                                    unit.unlockable.ui_icon.as_ref().unwrap(),
                                    None,
                                    false,
                                );
                                requirement.stretch = true;
                                requirements.push(requirement);
                            }
                        }
                        self.after.push(ConsumptionGroup::cycle(requirements));
                    }
                    let current = state.current_ammo(config);
                    for (content, requirement) in self
                        .payload_ammo
                        .iter()
                        .zip(self.after[0].requirements_mut())
                    {
                        requirement.image.valid =
                            !state.payloads.is_empty() && current.as_ref() == Some(content);
                    }
                }
                _ => {}
            }
        }
    }
}

/// These original initCapacities overrides apply to every consumer, including
/// explicit fixed consumers declared by the built-in or a content patch.
pub(super) fn consumer_multiplier(logic: &Logic, reference: &BuildingRef) -> Option<f32> {
    let building = logic
        .world
        .resolve_building_ref(&logic.units, reference, None);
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

fn turret_state<'a>(logic: &'a Logic, building: &Building) -> &'a TurretBuild {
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

fn set_group(groups: &mut Vec<ConsumptionGroup>, index: usize, group: ConsumptionGroup) {
    if index == groups.len() {
        groups.push(group);
    } else {
        groups[index] = group;
    }
}

fn amount(value: i32, multiplier: f32) -> i32 {
    (f64::from(value as f32 * multiplier) + 0.5).floor() as i32
}

fn capture<T>(array: RequirementArray<T>) -> CapturedArray<T> {
    let stacks = array.borrow().iter().cloned().collect();
    CapturedArray { array, stacks }
}

fn prepare_items(
    captured: &mut Option<CapturedArray<ItemStack>>,
    groups: &mut Vec<ConsumptionGroup>,
    index: usize,
    array: RequirementArray<ItemStack>,
    logic: &Logic,
    building: &Building,
    multiplier: f32,
    refresh: bool,
) {
    if captured
        .as_ref()
        .is_none_or(|old| refresh && !old.array.ptr_eq(&array))
    {
        let current = capture(array);
        let requirements = current
            .stacks
            .iter()
            .map(|stack| {
                let stack = stack.borrow();
                let item = &logic.world.items[stack.item as usize];
                Requirement::new(
                    item.ui_icon.as_ref().unwrap(),
                    Some(amount(stack.amount, multiplier)),
                    false,
                )
                .with_content(ContentValue::Other(item.key()), &item.localized_name)
            })
            .collect();
        set_group(groups, index, ConsumptionGroup::grid_left(requirements));
        *captured = Some(current);
    }
    for (stack, requirement) in captured
        .as_ref()
        .unwrap()
        .stacks
        .iter()
        .zip(groups[index].requirements_mut())
    {
        let stack = stack.borrow();
        requirement.image.valid = building
            .items
            .as_ref()
            .is_some_and(|items| items.get(stack.item) >= amount(stack.amount, multiplier));
    }
}

fn prepare_liquids(
    captured: &mut Option<CapturedArray<LiquidStack>>,
    groups: &mut Vec<ConsumptionGroup>,
    index: usize,
    array: RequirementArray<LiquidStack>,
    logic: &Logic,
    building: &Building,
) {
    if captured
        .as_ref()
        .is_none_or(|old| !old.array.ptr_eq(&array))
    {
        let current = capture(array);
        let requirements = current
            .stacks
            .iter()
            .map(|stack| {
                let stack = stack.borrow();
                let liquid = &logic.world.liquids[stack.liquid as usize];
                Requirement::new(liquid.ui_icon.as_ref().unwrap(), None, false)
            })
            .collect();
        set_group(groups, index, ConsumptionGroup::grid(requirements));
        *captured = Some(current);
    }
    for (stack, requirement) in captured
        .as_ref()
        .unwrap()
        .stacks
        .iter()
        .zip(groups[index].requirements_mut())
    {
        let stack = stack.borrow();
        requirement.image.valid = building
            .liquids
            .as_ref()
            .is_some_and(|liquids| liquids.get(stack.liquid) > 0.0);
    }
}

fn prepare_payloads(
    captured: &mut Option<CapturedArray<PayloadStack>>,
    captured_inventory: &mut Option<crate::type_::PayloadSeq>,
    groups: &mut Vec<ConsumptionGroup>,
    index: usize,
    array: RequirementArray<PayloadStack>,
    logic: &Logic,
    inventory: &crate::type_::PayloadSeq,
    multiplier: f32,
    planets: &Planets,
    presets: &SectorPresets,
) {
    // All three Assembler consumers call Element.update on the SAME outer
    // displayConsumption table. That API replaces its Runnable: the final
    // liquid consumer owns the updater. Payload and item actors remain the
    // original actors built when this table was constructed, even after a tier
    // change. Their predicates still read their captured stack/inventory objects.
    if captured.is_none() {
        let current = capture(array);
        let requirements = current
            .stacks
            .iter()
            .map(|stack| {
                let stack = stack.borrow();
                let content = match &stack.item {
                    PayloadContent::Block(reference) => {
                        &logic.world.resolve_block(reference).content
                    }
                    PayloadContent::Unit(id) => &logic.units.unit_type(*id).unlockable,
                    PayloadContent::Other(key) => {
                        crate::content::runtime_context::unlockable_content(
                            &logic.world,
                            &logic.units,
                            &logic.weather.definitions,
                            planets,
                            presets,
                            *key,
                        )
                    }
                };
                Requirement::new(
                    content.ui_icon.as_ref().unwrap(),
                    Some(amount(stack.amount, multiplier)),
                    false,
                )
                .with_content(content.content_value(), &content.localized_name)
            })
            .collect();
        set_group(groups, index, ConsumptionGroup::grid(requirements));
        *captured = Some(current);
        *captured_inventory = Some(inventory.clone());
    }
    for (stack, requirement) in captured
        .as_ref()
        .unwrap()
        .stacks
        .iter()
        .zip(groups[index].requirements_mut())
    {
        let stack = stack.borrow();
        requirement.image.valid = captured_inventory
            .as_ref()
            .unwrap()
            .contains_amount(&stack.item, amount(stack.amount, multiplier));
    }
}
