// Source: core/src/mindustry/entities/comp/BuildingComp.java (updateConsumption)
// Source: core/src/mindustry/world/consumers/ConsumeItemExplode.java
use super::{ConsumeItemExplodeContext, ConsumerContext, ConsumerRef, ConsumptionInputs};
use crate::{
    arc::graphics::Color,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    game::event_type::Trigger,
    world::{
        Building, BuildingRef,
        blocks::defense::{block_unit_world, runtime::DefenseState},
        building_ref::BuildingRefPartsMut,
    },
};
use std::io;

/// The remainder of the current Building.updateConsumption call. Only a
/// consumer that invokes world callbacks needs to end the owner's local borrow.
/// Java's enhanced for loop retains the original array through reinitialization.
pub struct ConsumptionPass {
    pub receiver: BuildingRef,
    delta: f32,
    consumers: Vec<ConsumerRef>,
    inputs: ConsumptionInputs,
}

impl ConsumptionPass {
    pub(crate) fn begin(
        building: &mut Building,
        consumers: &[ConsumerRef],
        delta: f32,
        content: ConsumerContext<'_>,
        inputs: ConsumptionInputs,
    ) -> Option<Box<Self>> {
        for (index, consumer) in consumers.iter().enumerate() {
            if consumer.is_item_explode() {
                return Some(Box::new(Self {
                    receiver: building.object_ref(),
                    delta,
                    consumers: consumers[index..].to_vec(),
                    inputs,
                }));
            }
            Self::local(consumer, building, delta, content, &inputs);
        }
        None
    }

    fn local(
        consumer: &ConsumerRef,
        building: &mut Building,
        delta: f32,
        content: ConsumerContext<'_>,
        inputs: &ConsumptionInputs,
    ) {
        if consumer.is_liquids_dynamic() {
            inputs.update_liquids(consumer, building, delta);
        } else {
            consumer.update_with_multiplier(building, delta, content, inputs.multiplier);
        }
    }

    /// Resume immediately, before evaluating enabled/noUpdateDisabled or
    /// invoking updateTile. Detached arguments are the actual leased objects.
    pub fn finish(
        self: Box<Self>,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.finish_with_defense(
            world,
            combat,
            access,
            frame,
            detached_unit,
            detached_building,
            None,
        )
    }

    pub(crate) fn finish_with_defense(
        self: Box<Self>,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached_unit: Option<&mut Unit>,
        mut detached_building: Option<&mut Building>,
        mut detached_defense: Option<&mut DefenseState>,
    ) -> io::Result<()> {
        for consumer in &self.consumers {
            if consumer.is_item_explode() {
                consumer.update_item_explode(&mut ExplodeContext {
                    world,
                    combat,
                    access,
                    frame,
                    reference: &self.receiver,
                    delta: self.delta,
                    detached_unit: detached_unit.as_deref_mut(),
                    detached_building: detached_building.as_deref_mut(),
                    detached_defense: detached_defense.as_deref_mut(),
                })?;
            } else {
                // Damage or a trigger may have moved or removed this object.
                let units = &mut *access.world;
                let building = BuildingRefPartsMut {
                    buildings: &mut world.buildings,
                    retired_buildings: &mut world.retired_buildings,
                    payloads: &mut world.payloads.states,
                    units: &mut units.units,
                    block_units: &mut units.block_units,
                    retired_units: &mut units.retired_units,
                }
                .resolve_with_detached(
                    &self.receiver,
                    detached_building.as_deref_mut(),
                    detached_unit.as_deref_mut(),
                    None,
                );
                let content = ConsumerContext {
                    items: &world.items,
                    liquids: &world.liquids,
                };
                Self::local(consumer, building, self.delta, content, &self.inputs);
            }
        }
        Ok(())
    }
}

struct ExplodeContext<'a, 'units, 'frame, 'services> {
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    access: &'a mut UnitCombatAccess<'units>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    reference: &'a BuildingRef,
    delta: f32,
    detached_unit: Option<&'a mut Unit>,
    detached_building: Option<&'a mut Building>,
    detached_defense: Option<&'a mut DefenseState>,
}
impl ConsumeItemExplodeContext for ExplodeContext<'_, '_, '_, '_> {
    fn building(&self) -> &Building {
        block_unit_world::resolve_building(
            self.world,
            self.access,
            self.reference,
            self.detached_unit.as_deref(),
            self.detached_building.as_deref(),
        )
    }
    fn items(&self) -> &[crate::type_::Item] {
        &self.world.items
    }
    fn delta(&self) -> f32 {
        self.building().delta(self.delta)
    }
    fn block_size(&self) -> i32 {
        self.world.resolve_block(&self.building().block).size
    }
    fn reactor_explosions(&self) -> bool {
        self.frame.state.rules.reactor_explosions
    }
    fn next_float(&mut self) -> f32 {
        self.world.rng.next_float()
    }
    fn damage(&mut self, amount: f32) -> io::Result<()> {
        block_unit_world::damage_building_direct_ref_with_defense(
            self.world,
            self.combat,
            self.access,
            self.frame,
            self.reference,
            amount,
            self.detached_unit.as_deref_mut(),
            self.detached_building.as_deref_mut(),
            self.detached_defense.as_deref_mut(),
        )
    }
    fn effect(&mut self, name: &str, x: f32, y: f32) {
        self.frame
            .emit_plain_effect(&self.world.timers, name, x, y, 0.0, Color::WHITE);
    }
    fn blast_generator(&mut self) -> io::Result<()> {
        self.frame.fire_trigger_with_detached(
            self.world,
            self.access,
            Trigger::BlastGenerator,
            self.detached_unit.as_deref_mut(),
            self.detached_building.as_deref_mut(),
        )
    }
}
