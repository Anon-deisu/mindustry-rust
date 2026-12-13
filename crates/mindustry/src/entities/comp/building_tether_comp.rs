// Source: core/src/mindustry/entities/comp/BuildingTetherComp.java
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitWorld},
};
use std::io;

impl Unit {
    /// Generated BuildingTetherComp.update, after BuilderComp and before HealthComp.
    /// The owning UnitWorld passes the currently detached unit to the real Call body.
    pub fn update_building_tether(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let invalid = self.tether_building.as_ref().is_none_or(|reference| {
            let building =
                world.resolve_building_ref_with_detached(units, reference, &[], &[self], &[]);
            building.dead
                || !world
                    .build_at(building.tile)
                    .is_some_and(|current| current.object_ref() == *reference)
                || building.team != self.team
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
}
