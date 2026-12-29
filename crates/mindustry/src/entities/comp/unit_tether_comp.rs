// Source: core/src/mindustry/entities/comp/UnitTetherComp.java
use crate::{
    EntityId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitRef, UnitWorld, unit_group::UnitGroup},
};
use std::io;

/// Only entities composed with UnitTetherc have this component. No stock
/// generated unit class declares it, so it adds no fields to their wire format.
#[derive(Debug)]
pub struct UnitTetherComp {
    pub spawner: Option<UnitRef>,
    pub spawner_unit_id: EntityId,
}

impl Default for UnitTetherComp {
    fn default() -> Self {
        Self {
            spawner: None,
            spawner_unit_id: -1,
        }
    }
}

impl UnitTetherComp {
    /// Both afterRead and afterSync resolve now, not in afterReadAll. A -1
    /// leaves the transient reference from the previous snapshot untouched.
    pub fn resolve_spawner(&mut self, group: &UnitGroup) {
        if self.spawner_unit_id != -1 {
            self.spawner = group.get_by_id(self.spawner_unit_id);
        }
        self.spawner_unit_id = -1;
    }
}

impl Unit {
    pub fn update_unit_tether(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let Some(tether) = &self.unit_tether else {
            return Ok(());
        };
        let spawner = tether
            .spawner
            .as_ref()
            .map(|reference| units.resolve_ref(world, reference, Some(self)));
        if let Some(spawner) = spawner.filter(|u| u.is_valid() && u.team == self.team) {
            let id = spawner.id;
            self.unit_tether.as_mut().unwrap().spawner_unit_id = id;
            return Ok(());
        }
        let reference = self.unit_ref();
        crate::net::call::unit_despawn_parts(
            world,
            units,
            combat,
            frame,
            Some(&reference),
            Some(self),
        )
    }
}
