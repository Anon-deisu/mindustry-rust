// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java:remove,dropped
use super::{BuildingOwnedState, Payload, PayloadRef};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitWorld},
    world::{Building, BuildingRef},
};
use std::io;

impl PayloadRef {
    pub fn remove(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        _detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
        detached_owned_state: Option<&mut BuildingOwnedState>,
    ) -> io::Result<()> {
        let reference = match &*self.borrow() {
            Payload::Unit(_) => return Ok(()),
            Payload::Build(payload) => payload.build.clone(),
        };
        if let Some(state) = detached_owned_state.filter(|state| state.build.reference == reference) {
            state.remove(world);
        } else if let Some(building) = detached_building.filter(|building| building.reference == reference) {
            if building.added {
                if let Some(group) = building.update_group.take() { group.remove(building.id); }
                world.building_group.remove(building.id);
                building.added = false;
                world.events.push(crate::core::world::WorldEvent::BuildingRemoved(building.id));
            }
            building.stop_sound_loop();
            world.processors.remove_entity(building.id);
        } else if let Some(id) = world.buildings.iter().find_map(|(&id, building)| {
            (building.reference == reference).then_some(id)
        }) {
            world.remove_building(id);
        } else {
            world.with_building_owned_state_mut(units, &reference, |state, world, _| {
                state.remove(world);
            });
        }
        Ok(())
    }

    /// The wrapper and every holder keep their reference after placement.
    pub fn place(
        &self,
        world: &mut World,
        x: i32,
        y: i32,
        rotation: i32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached_unit: Option<&mut Unit>,
    ) -> io::Result<()> {
        let reference = match &*self.borrow() {
            Payload::Build(payload) => payload.build.clone(),
            Payload::Unit(_) => unreachable!("BuildPayload.place requires a building wrapper"),
        };
        let building = world.resolve_building_ref_with_detached(
            access.world, &reference, &[], detached_unit.as_deref().as_slice(), &[],
        );
        let (block, team) = (building.block.clone(), building.team);
        world.set_block_from_payload(
            x, y, block, team, rotation, self,
            combat, access, frame, detached_unit.as_deref_mut(),
        )?;
        let reference = match &*self.borrow() {
            Payload::Build(payload) => payload.build.clone(),
            Payload::Unit(_) => unreachable!("BuildPayload.place requires a building wrapper"),
        };
        dropped(world, access, frame, &reference)
    }
}

impl World {
    /// Native Control restores a retained building, then invokes its original dropped hook.
    pub fn dropped_building_ref(
        &mut self,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &BuildingRef,
    ) -> io::Result<()> {
        dropped(self, access, frame, reference)
    }
}

/// Building.dropped virtual dispatch keeps the original object after tile callbacks.
pub(crate) fn dropped(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
) -> io::Result<()> {
    use crate::world::blocks::{
        distribution::runtime::LogisticsBlock,
        logic::{canvas_block::CanvasBuild, runtime::LogicState},
    };
    let building = world.resolve_building_ref(access.world, reference, None);
    let block = building.block.clone();
    let canvas = world.processors.definitions.get(&block.object_id()).is_some_and(|definition| {
        matches!(&*definition.borrow(), crate::world::blocks::logic::runtime::LogicDefinition::Canvas(_))
    });
    if canvas {
        world.resolve_building_ref_mut(access.world, reference, None).no_sleep();
        let building = world.resolve_building_ref(access.world, reference, None);
        let blending = CanvasBuild::proximity_blending_with(building, world, |other| {
            let other = world.resolve_building_ref(access.world, other, None);
            (other.block.clone(), other.tile_x(), other.tile_y())
        });
        world.with_building_owned_state_mut(access.world, reference, |state, _, _| {
            let LogicState::Canvas(canvas) = state.logic.as_deref_mut().unwrap() else { unreachable!() };
            canvas.blending = blending;
        });
        return Ok(());
    }
    let stack = matches!(world.logistics.definition(&block).as_deref(), Some(LogisticsBlock::StackConveyor(_)));
    let power = matches!(world.logistics.definition(&block).as_deref(),
        Some(LogisticsBlock::PowerNode(_) | LogisticsBlock::LongPowerNode(_) | LogisticsBlock::PowerSource(_)));
    if stack {
        world.with_building_owned_state_mut(access.world, reference, |state, _, _| {
            let crate::world::blocks::distribution::runtime::LogisticsState::StackConveyor(conveyor) =
                state.logistics.as_deref_mut().unwrap() else { unreachable!() };
            conveyor.dropped(&state.build);
        });
    }
    if power {
        world.resolve_building_ref_mut(access.world, reference, None)
            .power.as_mut().unwrap().links.clear();
        world.power_proximity_added_ref(reference, access, frame);
    }
    Ok(())
}
