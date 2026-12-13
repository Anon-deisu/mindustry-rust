// Sources: ConsumeItemDynamic.java, ConsumeLiquidsDynamic.java,
// ConsumePayloadDynamic.java; UnitFactory/UnitAssembler/BlockProducer and
// ItemTurret/PayloadAmmoTurret's anonymous Consume.build overrides.
use super::{ConsumptionGroup, Requirement};
use crate::{
    content::{Planets, SectorPresets},
    core::Logic,
    ctype::{ContentRef, UnlockableContent},
    type_::{ItemStackArrayRef, ItemStackRef, LiquidStack, PayloadStack},
    world::{
        Building, BuildingRef,
        blocks::{
            defense::turrets::{TurretBuild, TurretDefinition, TurretSpecialState},
            payloads::{PayloadContent, PayloadDefinition, PayloadState},
            units::{UnitDefinition, UnitState},
        },
        consumers::{ConsumptionInputs, Consumer, ConsumerRef, RequirementArray, RequirementRef},
    },
};

struct CapturedArray<T> {
    array: RequirementArray<T>,
    // Each Java predicate captures its stack object, not an array index.
    stacks: Vec<RequirementRef<T>>,
}

struct CapturedItems {
    array: ItemStackArrayRef,
    stacks: Vec<ItemStackRef>,
}

enum CapturedRequirements {
    Items(Option<CapturedItems>),
    Liquids(Option<CapturedArray<LiquidStack>>),
    Payloads {
        array: Option<CapturedArray<PayloadStack>>,
        inventory: Option<crate::type_::PayloadSeq>,
    },
}

struct DynamicActor {
    consumer: ConsumerRef,
    captured: CapturedRequirements,
}

#[derive(Default)]
pub(super) struct DynamicConsumption {
    /// Constructor-installed dynamic consumers precede content declarations.
    pub before: Vec<ConsumptionGroup>,
    /// Consumers appended by init follow the existing declared consumers.
    pub after: Vec<ConsumptionGroup>,
    actors: Vec<DynamicActor>,
    dynamic_after: bool,
    item_ammo: Vec<ContentRef>,
    payload_ammo: Vec<PayloadContent>,
}

impl DynamicConsumption {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn prepare(
        &mut self,
        logic: &Logic,
        reference: &BuildingRef,
        rebuild: bool,
        planets: &Planets,
        presets: &SectorPresets,
        mut build_static: impl FnMut(&ConsumerRef),
    ) {
        if rebuild {
            self.clear();
        }
        let world = &logic.world;
        let building = world.resolve_building_ref(&logic.units, reference, None);
        if let Some(definition) = world.payloads.definitions.get(&building.block.object_id()) {
            let state = payload_state(logic, building);
            let inputs = ConsumptionInputs::for_payload(definition, state, &world.blocks, &logic.state.rules);
            let after = matches!(state, PayloadState::Units(UnitState::Assembler(_)));
            self.prepare_consumers(logic, building, &inputs, rebuild, after, planets, presets, &mut build_static);
        } else {
            self.prepare_consumers(
                logic, building, &ConsumptionInputs::default(), rebuild, false, planets, presets, &mut build_static,
            );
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
                            if config.bullet(&item.reference()).is_some() && unlocked(logic, item) {
                                self.item_ammo.push(item.reference());
                                let mut requirement =
                                    Requirement::new(item.ui_icon.as_ref().unwrap(), None, false);
                                requirement.stretch = true;
                                requirements.push(requirement);
                            }
                        }
                        self.after.push(ConsumptionGroup::cycle(requirements));
                    }
                    let current = state.ammo.last().map(|entry| &entry.item);
                    for (item, requirement) in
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
                        for unit in logic.units.unit_types.values() {
                            let content = PayloadContent::Unit(unit.reference());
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

    /// Captured Consume.build receivers in the original block-consumer order.
    /// The caller can interleave these groups with fixed consumers without
    /// re-reading the current Block after a content patch.
    pub(super) fn consumer_groups(&self) -> impl Iterator<Item = (&ConsumerRef, &ConsumptionGroup)> {
        let groups = if self.dynamic_after { &self.after } else { &self.before };
        self.actors.iter().zip(groups).map(|(actor, group)| (&actor.consumer, group))
    }

    /// Zero-based occurrence preserves distinct actors when one consumer object
    /// was added to Block.consumeBuilder more than once.
    pub(super) fn consumer_index(&self, reference: &ConsumerRef, occurrence: usize) -> Option<usize> {
        self.actors.iter().enumerate()
            .filter(|(_, actor)| actor.consumer.ptr_eq(reference))
            .nth(occurrence).map(|(index, _)| index)
    }

    pub(super) fn group(&self, index: usize) -> &ConsumptionGroup {
        if self.dynamic_after { &self.after[index] } else { &self.before[index] }
    }

    /// The outer table updater has already run. The parent calls this at the
    /// actor's original position amongst fixed and dynamic requirement groups.
    pub(super) fn update_predicates(&mut self, index: usize, logic: &Logic, building: &Building) {
        let actor = &self.actors[index];
        let group = if self.dynamic_after { &mut self.after[index] } else { &mut self.before[index] };
        match &actor.captured {
            CapturedRequirements::Items(captured) => {
                for (stack, requirement) in captured.as_ref().unwrap().stacks.iter().zip(group.requirements_mut()) {
                    requirement.image.valid = if let Some(inventory) = &building.items {
                        let inventory = inventory.share();
                        let (item, count) = { let stack = stack.borrow(); (stack.item.clone(), stack.amount) };
                        let required = amount(count, predicate_multiplier(&actor.consumer, logic, building));
                        inventory.has_amount(item.as_ref().unwrap(), required)
                    } else { false };
                }
            }
            CapturedRequirements::Liquids(captured) => {
                for (stack, requirement) in captured.as_ref().unwrap().stacks.iter().zip(group.requirements_mut()) {
                    requirement.image.valid = building.liquids.as_ref()
                        .is_some_and(|inventory| inventory.get(&stack.borrow().liquid) > 0.0);
                }
            }
            CapturedRequirements::Payloads { array, inventory } => {
                for (stack, requirement) in array.as_ref().unwrap().stacks.iter().zip(group.requirements_mut()) {
                    let (content, count) = {
                        let stack = stack.borrow(); (stack.item.clone(), stack.amount)
                    };
                    let required = amount(count, predicate_multiplier(&actor.consumer, logic, building));
                    requirement.image.valid = inventory.as_ref().unwrap().contains_amount(&content, required);
                }
            }
        }
    }

    pub(super) fn extra_groups(&self) -> impl Iterator<Item = &ConsumptionGroup> {
        self.after.iter().skip(if self.dynamic_after { self.actors.len() } else { 0 })
    }

    pub(super) fn act(&mut self, delta: f32) {
        for group in self.before.iter_mut().chain(&mut self.after) {
            group.act(delta);
        }
    }

    fn prepare_consumers(
        &mut self,
        logic: &Logic,
        building: &Building,
        inputs: &ConsumptionInputs<'_>,
        rebuild: bool,
        after: bool,
        planets: &Planets,
        presets: &SectorPresets,
        build_static: &mut impl FnMut(&ConsumerRef),
    ) {
        if rebuild {
            self.dynamic_after = after;
            let groups = if self.dynamic_after { &mut self.after } else { &mut self.before };
            for reference in &logic.world.resolve_block(&building.block).consumers {
                let captured = {
                    let consumer = reference.borrow();
                    if consumer.base().optional && consumer.base().booster { continue; }
                    match &*consumer {
                        Consumer::ItemDynamic(_) => Some(CapturedRequirements::Items(None)),
                        Consumer::LiquidsDynamic(_) => Some(CapturedRequirements::Liquids(None)),
                        Consumer::PayloadDynamic(_) => Some(CapturedRequirements::Payloads { array: None, inventory: None }),
                        _ => None,
                    }
                };
                if let Some(captured) = captured {
                    let mut actor = DynamicActor { consumer: reference.clone(), captured };
                    prepare_actor(
                        &mut actor, groups, self.actors.len(), inputs, logic, building, false, planets, presets,
                    );
                    self.actors.push(actor);
                } else {
                    build_static(reference);
                }
            }
        }
        let groups = if self.dynamic_after { &mut self.after } else { &mut self.before };
        if !rebuild {
            let length = self.actors.len();
            for (index, actor) in self.actors.iter_mut().enumerate() {
                // Element.update replaces the one Runnable on displayConsumption's
                // outer Table. Only the final dynamic consumer receives updates.
                prepare_actor(
                    actor, groups, index, inputs, logic, building, index + 1 == length, planets, presets,
                );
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
        ) => Some(logic.state.rules.borrow().unit_cost(building.team)),
        _ => None,
    }
}

fn unlocked(logic: &Logic, content: &UnlockableContent) -> bool {
    content.unlocked_now_rules(
        logic.state.is_campaign(),
        logic.units.network_client,
        &logic.state.rules.borrow().researched,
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

fn prepare_actor(
    actor: &mut DynamicActor,
    groups: &mut Vec<ConsumptionGroup>,
    index: usize,
    inputs: &ConsumptionInputs<'_>,
    logic: &Logic,
    building: &Building,
    refresh: bool,
    planets: &Planets,
    presets: &SectorPresets,
) {
    match &mut actor.captured {
        CapturedRequirements::Items(captured) => prepare_items(
            captured, groups, index, &actor.consumer, inputs, logic, building, refresh,
        ),
        CapturedRequirements::Liquids(captured) => prepare_liquids(
            captured, groups, index, &actor.consumer, inputs, logic, building, refresh,
        ),
        CapturedRequirements::Payloads { array, inventory } => prepare_payloads(
            array, inventory, groups, index, &actor.consumer, inputs,
            logic, building, refresh, planets, presets,
        ),
    }
}

fn predicate_multiplier(consumer: &ConsumerRef, logic: &Logic, building: &Building) -> f32 {
    consumer_multiplier(logic, &building.reference).unwrap_or_else(|| {
        let multiplier = consumer.base().multiplier.clone();
        multiplier.get(building)
    })
}

fn multiplier(consumer: &ConsumerRef, building: &Building, inputs: &ConsumptionInputs<'_>) -> f32 {
    inputs.multiplier(building).unwrap_or_else(|| {
        let multiplier = consumer.base().multiplier.clone();
        multiplier.get(building)
    })
}

fn item_requirements(consumer: &ConsumerRef, building: &Building, inputs: &ConsumptionInputs<'_>) -> ItemStackArrayRef {
    let callback = {
        let consumer = consumer.borrow();
        let Consumer::ItemDynamic(consumer) = &*consumer else { unreachable!("ConsumeItemDynamic actor") };
        consumer.items.clone()
    };
    callback.get(building, inputs)
}

fn liquid_requirements(consumer: &ConsumerRef, building: &Building, inputs: &ConsumptionInputs<'_>) -> RequirementArray<LiquidStack> {
    let callback = {
        let consumer = consumer.borrow();
        let Consumer::LiquidsDynamic(consumer) = &*consumer else { unreachable!("ConsumeLiquidsDynamic actor") };
        consumer.liquids.clone()
    };
    callback.get(building, inputs)
}

fn payload_requirements(consumer: &ConsumerRef, building: &Building, inputs: &ConsumptionInputs<'_>) -> RequirementArray<PayloadStack> {
    let callback = {
        let consumer = consumer.borrow();
        let Consumer::PayloadDynamic(consumer) = &*consumer else { unreachable!("ConsumePayloadDynamic actor") };
        consumer.payloads.clone()
    };
    callback.get(building, inputs)
}

fn update_capture<T>(
    captured: &mut Option<CapturedArray<T>>,
    refresh: bool,
    mut get: impl FnMut() -> RequirementArray<T>,
    mut rebuild: impl FnMut() -> Vec<RequirementRef<T>>,
) {
    if captured.is_none() {
        let array = get();
        let stacks = rebuild();
        *captured = Some(CapturedArray { array, stacks });
    } else if refresh && !captured.as_ref().unwrap().array.ptr_eq(&get()) {
        let stacks = rebuild();
        let array = get();
        *captured = Some(CapturedArray { array, stacks });
    }
}

fn prepare_items(
    captured: &mut Option<CapturedItems>,
    groups: &mut Vec<ConsumptionGroup>,
    index: usize,
    consumer: &ConsumerRef,
    inputs: &ConsumptionInputs<'_>,
    logic: &Logic,
    building: &Building,
    refresh: bool,
) {
    let mut rebuild = || {
        let array = item_requirements(consumer, building, inputs);
        let mut stacks = Vec::new();
        let mut requirements = Vec::new();
        let length = array.len();
        for index in 0..length {
            let reference = array.get(index).unwrap();
            let (item, count) = { let stack = reference.borrow(); (stack.item.clone(), stack.amount) };
            let required = amount(count, multiplier(consumer, building, inputs));
            let item = logic.world.items.resolve(item.as_ref().unwrap());
            requirements.push(Requirement::new(item.ui_icon.as_ref().unwrap(), Some(required), false)
                .with_content(item.content_value(), &item.localized_name));
            stacks.push(reference);
        }
        set_group(groups, index, ConsumptionGroup::grid_left(requirements));
        stacks
    };
    // ConsumeItemDynamic compares the original array before rebuilding, then
    // calls the provider again to store the array used for the next comparison.
    if captured.is_none() {
        let array = item_requirements(consumer, building, inputs);
        let stacks = rebuild();
        *captured = Some(CapturedItems { array, stacks });
    } else if refresh && !captured.as_ref().unwrap().array.ptr_eq(&item_requirements(consumer, building, inputs)) {
        let stacks = rebuild();
        let array = item_requirements(consumer, building, inputs);
        *captured = Some(CapturedItems { array, stacks });
    }
}

fn prepare_liquids(
    captured: &mut Option<CapturedArray<LiquidStack>>,
    groups: &mut Vec<ConsumptionGroup>,
    index: usize,
    consumer: &ConsumerRef,
    inputs: &ConsumptionInputs<'_>,
    logic: &Logic,
    building: &Building,
    refresh: bool,
) {
    update_capture(captured, refresh, || liquid_requirements(consumer, building, inputs), || {
        let array = liquid_requirements(consumer, building, inputs);
        let mut stacks = Vec::new();
        let mut requirements = Vec::new();
        let length = array.len();
        for index in 0..length {
            let reference = array.borrow()[index].clone();
            let liquid = logic.world.liquids.resolve(&reference.borrow().liquid);
            requirements.push(Requirement::new(liquid.ui_icon.as_ref().unwrap(), None, false));
            stacks.push(reference);
        }
        set_group(groups, index, ConsumptionGroup::grid(requirements));
        stacks
    });
}

fn prepare_payloads(
    captured: &mut Option<CapturedArray<PayloadStack>>,
    captured_inventory: &mut Option<crate::type_::PayloadSeq>,
    groups: &mut Vec<ConsumptionGroup>,
    index: usize,
    consumer: &ConsumerRef,
    inputs: &ConsumptionInputs<'_>,
    logic: &Logic,
    building: &Building,
    refresh: bool,
    planets: &Planets,
    presets: &SectorPresets,
) {
    update_capture(captured, refresh, || payload_requirements(consumer, building, inputs), || {
        // ConsumePayloadDynamic.rebuild captures getPayloads before calling the
        // requirements function, and its predicates retain that inventory.
        let inventory = super::payload_inventory(logic, building);
        let array = payload_requirements(consumer, building, inputs);
        let mut stacks = Vec::new();
        let mut requirements = Vec::new();
        let mut index_in_array = 0;
        while index_in_array < array.len() {
            let reference = array.borrow()[index_in_array].clone();
            let (content, count) = { let stack = reference.borrow(); (stack.item.clone(), stack.amount) };
            let required = amount(count, multiplier(consumer, building, inputs));
            let content = match &content {
                PayloadContent::Block(reference) => &logic.world.resolve_block(reference).content,
                PayloadContent::Unit(reference) => &logic.units.resolve_unit_type(reference).unlockable,
                PayloadContent::Other(key) => crate::content::runtime_context::unlockable_content(
                    &logic.world, &logic.units, &logic.weather.definitions, planets, presets, *key,
                ),
            };
            requirements.push(Requirement::new(content.ui_icon.as_ref().unwrap(), Some(required), false)
                .with_content(content.content_value(), &content.localized_name));
            stacks.push(reference);
            index_in_array += 1;
        }
        set_group(groups, index, ConsumptionGroup::grid(requirements));
        *captured_inventory = inventory;
        stacks
    });
}
