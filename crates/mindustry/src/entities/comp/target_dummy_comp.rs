// Source: core/src/mindustry/entities/comp/TargetDummyComp.java
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitWorld},
    world::BuildingRef,
};

impl Unit {
    /// The field is the generated Unit.target_dummy_building, shared with entity IO.
    pub fn update_target_dummy(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let invalid = self.target_dummy_building.as_ref().is_none_or(|reference| {
            let building =
                world.resolve_building_ref_with_detached(units, reference, &[], &[self], &[]);
            *building.tile_ref() != world.empty_tile_ref() && !world.building_is_valid(building)
        });
        if invalid {
            let reference = self.unit_ref();
            crate::net::call::unit_despawn_parts(
                world,
                units,
                combat,
                frame,
                Some(&reference),
                Some(self),
            )?;
        }
        Ok(())
    }
    /// TargetDummyComp replaces rawDamage, after armor and health scaling.
    pub(crate) fn target_dummy_raw_damage(
        world: &mut World,
        units: &mut UnitWorld,
        building: &BuildingRef,
        amount: f32,
        detached: Option<&mut Unit>,
    ) {
        crate::world::building_ref::with_building_ref_detached(
            world,
            units,
            building,
            detached,
            |target, world, _, _| {
                use crate::world::{
                    blocks::defense::runtime::DefenseState,
                    building_ref::BuildingRefTarget,
                };
                let state = match target {
                    BuildingRefTarget::Live(id) => world.defense.states.get_mut(&id),
                    BuildingRefTarget::Payload(payload) => payload
                        .defense
                        .as_mut()
                        .and_then(|state| state.defense.as_mut()),
                };
                if let Some(DefenseState::TargetDummy(dummy)) = state {
                    dummy.dummy_hit(amount);
                }
            },
        );
    }
    pub fn target_dummy_can_land(&self) -> bool {
        true
    }
}
