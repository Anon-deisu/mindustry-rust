// Source: core/src/mindustry/entities/comp/TankComp.java
use super::unit_comp::Unit;
use crate::{
    arc::math::Mathf,
    core::World,
    type_::{UnitEntityKind, UnitType},
};

impl Unit {
    /// TankComp.update's terrain scan.  The source uses this state both for
    /// movement slowdown and for drowning, so it must run even when the tank
    /// is not currently walking.
    pub(crate) fn update_tank_state(&mut self, def: &UnitType, world: &World) {
        if self.entity_kind != UnitEntityKind::Tank {
            return;
        }
        let radius = (self.hit_size * 0.75 / crate::world::TILE_SIZE).max(0.0) as i32;
        let total = (radius * 2 + 1) * (radius * 2 + 1);
        let mut solids = 0;
        let mut any_non_deep = false;
        self.tank_last_deep_floor = None;
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                let tile = world.tile_world(
                    self.x + dx as f32 * crate::world::TILE_SIZE,
                    self.y + dy as f32 * crate::world::TILE_SIZE,
                );
                let Some(tile) = tile else {
                    solids += 1;
                    any_non_deep = true;
                    continue;
                };
                if world.solid(tile.x as i32, tile.y as i32) {
                    solids += 1;
                }
                let floor = world.floor(&tile.floor).unwrap();
                if floor.is_deep() {
                    self.tank_last_deep_floor = Some(tile.floor.clone());
                } else {
                    any_non_deep = true;
                }
            }
        }
        if any_non_deep {
            self.tank_last_deep_floor = None;
        }
        self.tank_last_slowdown = Mathf::lerp(
            1.0,
            def.crawl_slowdown,
            Mathf::clamp(solids as f32 / total as f32 / def.crawl_slowdown_frac),
        );
    }

    /// TankComp accumulates distance once per simulation tick, including
    /// interpolated movement on clients but not passive impulses on the server.
    pub(crate) fn update_treads(&mut self, client: bool) {
        if self.walked || client {
            self.tread_time += self.hitbox.delta_len();
            self.walked = false;
        }
    }
}
