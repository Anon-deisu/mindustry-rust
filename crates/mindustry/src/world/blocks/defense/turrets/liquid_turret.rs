// Source: core/src/mindustry/world/blocks/defense/turrets/LiquidTurret.java
use super::Turret;
use crate::{ContentId, entities::bullet::BulletDefinition, world::Building};
use std::collections::BTreeMap;
#[derive(Clone, Debug)]
pub struct LiquidTurret {
    pub turret: Turret,
    pub ammo_types: Vec<(ContentId, ContentId)>,
    pub ammo_multipliers: BTreeMap<ContentId, f32>,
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
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut turret = Turret::new(id, name);
        turret.block.has_liquids = true;
        turret.loop_sound = "loopSpray".into();
        turret.shoot_sound = "none".into();
        turret.smoke_effect = Some("none".into());
        turret.shoot_effect = Some("none".into());
        Self {
            turret,
            ammo_types: Vec::new(),
            ammo_multipliers: BTreeMap::new(),
            extinguish: true,
        }
    }
    pub fn bullet(&self, liquid: ContentId) -> Option<ContentId> {
        self.ammo_types
            .iter()
            .find(|entry| entry.0 == liquid)
            .map(|entry| entry.1)
    }
    pub fn init(&mut self, bullets: &[BulletDefinition]) {
        for &(liquid, bullet) in &self.ammo_types {
            self.ammo_multipliers
                .insert(liquid, bullets[bullet as usize].ammo_multiplier);
            if self.turret.target_ground {
                self.turret.block.place_overlap_range = self.turret.block.place_overlap_range.max(
                    self.turret.range
                        + bullets[bullet as usize].range_change
                        + self.turret.place_overlap_margin,
                );
            }
        }
        self.turret.init();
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
    pub fn ammo_fraction(&self, building: &Building) -> f32 {
        building.liquids.as_ref().unwrap().current_amount() / self.block.liquid_capacity
    }
}
