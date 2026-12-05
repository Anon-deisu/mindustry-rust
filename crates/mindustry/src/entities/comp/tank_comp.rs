// Source: core/src/mindustry/entities/comp/TankComp.java
use super::unit_comp::Unit;

impl Unit {
    /// TankComp's transient animation advances from the original last-position
    /// delta only after controlled walking, or for a network client.
    pub fn update_tank_treads(&mut self, client: bool) {
        if self.walked || client {
            self.tread_time += self.hitbox.delta_len();
            self.walked = false;
        }
    }
}
