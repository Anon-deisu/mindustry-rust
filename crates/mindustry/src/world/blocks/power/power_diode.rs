// Source: core/src/mindustry/world/blocks/power/PowerDiode.java

use super::{PowerGraph, PowerWorld};

/// The graph-to-graph transfer portion of PowerDiodeBuild.updateTile.
pub struct PowerDiode;

impl PowerDiode {
    pub fn transfer(
        back: &mut PowerGraph,
        front: &mut PowerGraph,
        world: &mut impl PowerWorld,
    ) -> f32 {
        if back.id() == front.id() {
            return 0.0;
        }
        let back_stored = back.battery_stored(world);
        let back_capacity = back.total_battery_capacity(world);
        let front_stored = front.battery_stored(world);
        let front_capacity = front.total_battery_capacity(world);
        if back_stored / back_capacity <= front_stored / front_capacity {
            return 0.0;
        }
        let target_percentage = (front_stored + back_stored) / (front_capacity + back_capacity);
        let amount = ((target_percentage * front_capacity - front_stored) / 2.0)
            .max(0.0)
            .min(front_capacity - front_stored);
        back.transfer_power(world, -amount);
        front.transfer_power(world, amount);
        amount
    }
}
