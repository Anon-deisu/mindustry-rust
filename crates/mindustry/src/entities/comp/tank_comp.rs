// Source: core/src/mindustry/entities/comp/TankComp.java
use super::unit_comp::Unit;

impl Unit {
    /// TankComp accumulates distance once per simulation tick, including
    /// interpolated movement on clients but not passive impulses on the server.
    pub(crate) fn update_treads(&mut self, client: bool) {
        if self.walked || client {
            self.tread_time += self.hitbox.delta_len();
            self.walked = false;
        }
    }
}
