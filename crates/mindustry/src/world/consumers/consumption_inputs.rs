// Source: core/src/mindustry/world/consumers/ConsumeItemDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumeLiquidsDynamic.java
// Source: core/src/mindustry/world/consumers/ConsumePayloadDynamic.java
//! The original virtual receiver, not a snapshot of its selected requirements.
//! Each built-in Func briefly borrows the canonical definition and returns the
//! shared original array before any subsequent callback is invoked.
use crate::{
    game::Rules,
    type_::{ItemStack, LiquidStack, PayloadStack, PayloadSeq},
    world::{BlockStore, Building, Definition, blocks::{
        units::{UnitDefinition, UnitState},
        payloads::{PayloadDefinition, PayloadState},
    }},
};
use super::{RequirementArray, empty_item_requirements};

#[derive(Default)]
pub struct ConsumptionInputs<'a> {
    pub source: Option<(&'a Definition<PayloadDefinition>, &'a PayloadState, &'a BlockStore)>,
    pub rules: Option<&'a Rules>,
    pub inventory: Option<&'a PayloadSeq>,
}
impl<'a> ConsumptionInputs<'a> {
    pub fn for_payload(definition: &'a Definition<PayloadDefinition>, state: &'a PayloadState,
        blocks: &'a BlockStore, rules: &'a Rules) -> Self {
        Self { source: Some((definition, state, blocks)), rules: Some(rules), inventory: None }
    }
    pub fn multiplier(&self, build: &Building) -> Option<f32> {
        let (definition, _, _) = self.source?;
        matches!(&*definition.borrow(), PayloadDefinition::Units(
            UnitDefinition::Factory(_) | UnitDefinition::Reconstructor(_) | UnitDefinition::Assembler(_)
        )).then(|| self.rules.unwrap().unit_cost(build.team))
    }
    pub fn items(&self, _build: &Building) -> RequirementArray<ItemStack> {
        let (definition, state, blocks) = self.source.unwrap();
        match (&*definition.borrow(), state) {
            (PayloadDefinition::Units(UnitDefinition::Factory(config)), PayloadState::Units(UnitState::Factory(state))) => {
                if state.current_plan == -1 { empty_item_requirements() }
                else { config.plans[state.current_plan.min(config.plans.len() as i32 - 1) as usize].requirements.clone() }
            }
            (PayloadDefinition::Units(UnitDefinition::Assembler(config)), PayloadState::Units(UnitState::Assembler(state))) => state.plan(config).item_req.clone(),
            (PayloadDefinition::Constructor(config), PayloadState::Producer(state)) => config.producer.requirements(
                state.recipe.as_ref().map(|recipe| blocks.resolve(recipe)), self.rules.unwrap()),
            (PayloadDefinition::SingleBlockProducer(config), PayloadState::Producer(_)) => config.producer.requirements(
                Some(blocks.resolve(&config.result)), self.rules.unwrap()),
            _ => unreachable!("dynamic items invoke their original building receiver"),
        }
    }
    pub fn liquids(&self, _build: &Building) -> RequirementArray<LiquidStack> {
        let (definition, state, _) = self.source.unwrap();
        let definition = definition.borrow();
        let (PayloadDefinition::Units(UnitDefinition::Assembler(config)), PayloadState::Units(UnitState::Assembler(state))) = (&*definition, state) else {
            unreachable!("dynamic liquids invoke their original assembler receiver")
        };
        state.plan(config).liquid_req.clone()
    }
    pub fn payloads(&self, _build: &Building) -> RequirementArray<PayloadStack> {
        let (definition, state, _) = self.source.unwrap();
        let definition = definition.borrow();
        let (PayloadDefinition::Units(UnitDefinition::Assembler(config)), PayloadState::Units(UnitState::Assembler(state))) = (&*definition, state) else {
            unreachable!("dynamic payloads invoke their original assembler receiver")
        };
        state.plan(config).requirements.clone()
    }
    pub fn payload_inventory_optional(&self) -> Option<PayloadSeq> {
        match self.source.map(|(_, state, _)| state) {
            Some(PayloadState::Units(UnitState::Assembler(state))) => Some(state.blocks.clone()),
            _ => self.inventory.cloned(),
        }
    }
}
