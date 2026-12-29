// Source: core/src/mindustry/entities/comp/TimedKillComp.java
use crate::{
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitWorld},
};
use std::io;

impl Unit {
    /// @MethodPriority(100): the final update calls UnitComp.kill, not remove.
    pub(crate) fn update_timed_kill(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        self.time = Mathf::min(self.time + delta, self.lifetime);
        if self.time >= self.lifetime {
            let reference = self.unit_ref();
            UnitCombatAccess::new(units).kill_ref(world, combat, frame, &reference, Some(self))?;
        }
        Ok(())
    }

    pub fn fin(&self) -> f32 {
        self.time / self.lifetime
    }
}
