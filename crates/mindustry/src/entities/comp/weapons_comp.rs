// Source: core/src/mindustry/entities/comp/WeaponsComp.java
use super::unit_comp::Unit;
use crate::entities::{CombatWorld, units::weapon_mount::WeaponEvent};

impl Unit {
    /// Generated WeaponsComp.remove hook, shared by ordinary removal and payload capture.
    pub(crate) fn remove_weapons(
        &mut self,
        combat: &mut CombatWorld,
        events: &mut Vec<WeaponEvent>,
    ) {
        let owner = self.unit_ref();
        let mounts = self.mounts.clone();
        for mount_ref in mounts.iter() {
            let weapon = mount_ref.borrow().weapon.clone();
            let continuous = weapon.borrow().continuous;
            let mut mount = mount_ref.borrow_mut();
            events.append(&mut mount.events);
            if continuous {
                if let Some(handle) = &mount.bullet {
                    let bullet = combat.captured_bullet_mut(handle);
                    if bullet.owner_unit.as_ref() == Some(&owner) {
                        bullet.time = bullet.lifetime - 10.0;
                        mount.bullet = None;
                    }
                }
            }
            if let Some(sound) = &mut mount.sound {
                sound.stop_local();
            }
        }
    }
}
