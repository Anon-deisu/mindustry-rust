// Source: core/src/mindustry/world/blocks/defense/turrets/ReloadTurret.java
use super::base_turret::{BaseTurret, BaseTurretBuild};
use crate::{arc::math::Rand, type_::Liquid, world::Building};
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
impl ReloadTurretBuild {
    pub fn update_cooling(
        &mut self,
        config: &ReloadTurret,
        block: &crate::world::Block,
        building: &mut Building,
        delta: f32,
        ammo_reload_multiplier: f32,
        liquids: &[Liquid],
        random: &mut Rand,
        mut effect: impl FnMut(&str, f32, f32),
    ) {
        if let Some(coolant) = &config.coolant {
            let efficiency = coolant.efficiency(building, delta, liquids);
            if efficiency > 0.0 && building.efficiency > 0.0 {
                let capacity = coolant.heat_capacity(building, liquids);
                let amount = coolant.amount() * efficiency;
                coolant.update(building, delta, liquids);
                self.reload_counter += amount
                    * building.edelta(delta)
                    * capacity
                    * config.coolant_multiplier
                    * ammo_reload_multiplier;
                if random.chance(0.06 * amount as f64) {
                    effect(
                        &config.cool_effect,
                        building.x + random.range(block.size as f32 * 4.0),
                        building.y + random.range(block.size as f32 * 4.0),
                    );
                }
            }
        }
    }
}
