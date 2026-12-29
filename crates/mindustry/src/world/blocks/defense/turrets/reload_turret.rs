// Source: core/src/mindustry/world/blocks/defense/turrets/ReloadTurret.java
use super::base_turret::{BaseTurret, BaseTurretBuild};
use crate::{
    arc::math::{Mathf, Vec2},
    core::World,
    world::Building,
};
#[derive(Debug)]
pub struct ReloadTurret {
    pub base: BaseTurret,
    pub reload: f32,
}
impl ReloadTurret {
    pub fn new(block: &mut crate::world::Block) -> Self {
        Self {
            base: BaseTurret::new(block),
            reload: 10.0,
        }
    }
}
impl std::ops::Deref for ReloadTurret {
    type Target = BaseTurret;
    fn deref(&self) -> &BaseTurret {
        &self.base
    }
}
impl std::ops::DerefMut for ReloadTurret {
    fn deref_mut(&mut self) -> &mut BaseTurret {
        &mut self.base
    }
}
#[derive(Clone, Debug, Default)]
pub struct ReloadTurretBuild {
    pub base: BaseTurretBuild,
    pub reload_counter: f32,
}
impl std::ops::Deref for ReloadTurretBuild {
    type Target = BaseTurretBuild;
    fn deref(&self) -> &BaseTurretBuild {
        &self.base
    }
}
impl std::ops::DerefMut for ReloadTurretBuild {
    fn deref_mut(&mut self) -> &mut BaseTurretBuild {
        &mut self.base
    }
}
impl ReloadTurret {
    pub fn update_cooling(
        &self,
        building: &mut Building,
        delta: f32,
        world: &mut World,
        add_reload: impl FnOnce(&Building, f32),
    ) -> Option<Vec2> {
        let coolant = self.coolant.as_ref()?;
        if coolant.efficiency(building, delta, &world.liquids) > 0.0 && building.efficiency > 0.0 {
            let capacity = coolant.heat_capacity(building, &world.liquids);
            let amount = coolant.amount() * coolant.efficiency(building, delta, &world.liquids);
            coolant.update(building, delta, &world.liquids);
            // Liquid ammo can change during coolant consumption.
            add_reload(
                building,
                amount * building.edelta(delta) * capacity * self.coolant_multiplier,
            );
            if Mathf::chance(&mut world.rng, 0.06 * amount as f64) {
                let radius = world.resolve_block(&building.block).size as f32 * 4.0;
                return Some(Vec2::new(
                    building.x + world.rng.range(radius),
                    building.y + world.rng.range(radius),
                ));
            }
        }
        None
    }
}
