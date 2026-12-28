// Source: core/src/mindustry/world/blocks/defense/turrets/LiquidTurret.java
use super::Turret;
use crate::{ContentId, entities::bullet::BulletDefinition, world::Building};
use crate::world::consumers::{
    TurretLiquidAmmo,
    consume_turret_ammo::{AmmoMultipliers, ammo_multipliers},
};
#[derive(Debug)]
pub struct LiquidTurret {
    pub turret: Turret,
    pub ammo_types: Vec<(ContentId, ContentId)>,
    pub ammo_multipliers: AmmoMultipliers,
    pub extinguish: bool,
}
impl std::ops::Deref for LiquidTurret {
    type Target = Turret;
    fn deref(&self) -> &Turret {
        &self.turret
    }
}
impl std::ops::DerefMut for LiquidTurret {
    fn deref_mut(&mut self) -> &mut Turret {
        &mut self.turret
    }
}
impl LiquidTurret {
    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut turret = Turret::new(block);
        block.has_liquids = true;
        turret.loop_sound = "loopSpray".into();
        turret.shoot_sound = "none".into();
        turret.smoke_effect = Some("none".into());
        turret.shoot_effect = Some("none".into());
        Self {
            turret,
            ammo_types: Vec::new(),
            ammo_multipliers: AmmoMultipliers::default(),
            extinguish: true,
        }
    }
    pub fn bullet(&self, liquid: ContentId) -> Option<ContentId> {
        self.ammo_types
            .iter()
            .find(|entry| entry.0 == liquid)
            .map(|entry| entry.1)
    }
    pub fn init(&mut self, block: &mut crate::world::Block, bullets: &[BulletDefinition]) {
        self.ammo_multipliers = ammo_multipliers(&self.ammo_types, bullets);
        TurretLiquidAmmo::install(block, &self.ammo_multipliers, None);
        for &(_, bullet) in &self.ammo_types {
            if self.turret.target_ground {
                block.place_overlap_range = block.place_overlap_range.max(
                    self.turret.range
                        + bullets[bullet as usize].range_change
                        + self.turret.place_overlap_margin,
                );
            }
        }
        self.turret.init(block);
    }
    pub fn accept_liquid(&self, building: &Building, liquid: ContentId) -> bool {
        let liquids = building.liquids.as_ref().unwrap();
        let current = liquids.current();
        self.bullet(liquid).is_some()
            && (current == liquid
                || self
                    .ammo_multipliers
                    .get(&current)
                    .is_none_or(|mult| liquids.get(current) <= 1.0 / mult + 0.001))
    }
    pub fn ammo_fraction(&self, block: &crate::world::Block, building: &Building) -> f32 {
        building.liquids.as_ref().unwrap().current_amount() / block.liquid_capacity
    }
}
