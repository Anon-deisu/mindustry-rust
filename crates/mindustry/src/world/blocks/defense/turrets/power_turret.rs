// Source: core/src/mindustry/world/blocks/defense/turrets/PowerTurret.java
use super::Turret;
use crate::{ContentId, entities::bullet::BulletDefinition, world::Building};
#[derive(Clone, Debug)]
pub struct PowerTurret {
    pub turret: Turret,
    pub shoot_type: ContentId,
}
impl std::ops::Deref for PowerTurret {
    type Target = Turret;
    fn deref(&self) -> &Turret {
        &self.turret
    }
}
impl std::ops::DerefMut for PowerTurret {
    fn deref_mut(&mut self) -> &mut Turret {
        &mut self.turret
    }
}
impl PowerTurret {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut turret = Turret::new(id, name);
        turret.block.has_power = true;
        Self {
            turret,
            shoot_type: 0,
        }
    }
    pub fn init(&mut self, _bullets: &[BulletDefinition]) {
        self.turret.init();
    }
    pub fn limit_range(&self, bullets: &mut [BulletDefinition], margin: f32) {
        self.turret
            .limit_range(&mut bullets[self.shoot_type as usize], margin);
    }
    pub fn ammo_fraction(&self, building: &Building) -> f32 {
        building.power.as_ref().map_or(0.0, |power| power.status)
    }
}
