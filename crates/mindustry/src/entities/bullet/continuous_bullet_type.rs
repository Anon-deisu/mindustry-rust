// Source: core/src/mindustry/entities/bullet/ContinuousBulletType.java
use super::{Bullet, BulletType};
use crate::entities::damage_laser::{self, LineDamageContext};

#[derive(Clone, Debug)]
pub struct ContinuousBulletType {
    pub base: BulletType,
    pub length: f32,
    pub shake: f32,
    pub damage_interval: f32,
    pub large_hit: bool,
    pub continuous: bool,
    pub timescale_damage: bool,
}

impl Default for ContinuousBulletType {
    fn default() -> Self {
        Self::new()
    }
}

impl ContinuousBulletType {
    pub fn new() -> Self {
        let mut base = BulletType::default();
        base.remove_after_pierce = false;
        base.pierce_cap = -1;
        base.speed = 0.0;
        base.despawn_effect = "none".into();
        base.shoot_effect = "none".into();
        base.lifetime = 16.0;
        base.impact = true;
        base.keep_velocity = false;
        base.collides = false;
        base.pierce = true;
        base.hittable = false;
        base.absorbable = false;
        Self {
            base,
            length: 220.0,
            shake: 0.0,
            damage_interval: 5.0,
            large_hit: false,
            continuous: true,
            timescale_damage: false,
        }
    }

    pub fn continuous_damage(&self) -> f32 {
        if !self.continuous {
            -1.0
        } else {
            self.damage / self.damage_interval * 60.0
        }
    }

    pub fn estimate_dps(&self, base_dps: impl FnOnce() -> f32) -> f32 {
        if !self.continuous {
            base_dps()
        } else {
            self.damage * 100.0 / self.damage_interval * 3.0
        }
    }

    pub fn calculate_range(&self) -> f32 {
        self.length.max(self.max_range)
    }

    /// Called after BulletType.init by the subtype dispatcher.
    pub fn initialize(&mut self) {
        self.base.draw_size = self.base.draw_size.max(self.length * 2.0);
        self.base.range = self.calculate_range();
    }

    pub fn current_length(&self, _bullet: &Bullet) -> f32 {
        self.length
    }

    /// Arc Interval.get(1, damageInterval), using the simulation Time.time.
    /// A non-continuous bullet's update returns before touching this timer.
    pub fn damage_due(&self, bullet: &mut Bullet, time: f32) -> bool {
        if !self.continuous {
            return false;
        }
        let due = time - bullet.timers[1] >= self.damage_interval || time < bullet.timers[1];
        if due {
            bullet.timers[1] = time;
        }
        due
    }

    /// Reads the original owner only when timescaleDamage is enabled, then
    /// dispatches currentLength after applying that scale, as in applyDamage.
    pub fn apply_damage<C: LineDamageContext>(
        &self,
        bullet: &mut Bullet,
        context: &mut C,
        current_length: impl FnOnce(&Bullet) -> f32,
        owner_building_time_scale: impl FnOnce(&C, &Bullet) -> Option<f32>,
    ) -> std::io::Result<()> {
        let damage = bullet.damage;
        if self.timescale_damage {
            if let Some(time_scale) = owner_building_time_scale(context, bullet) {
                bullet.damage *= time_scale;
            }
        }
        let length = current_length(bullet);
        damage_laser::collide_line(
            context,
            bullet,
            &self.base,
            bullet.x,
            bullet.y,
            bullet.rotation(),
            length,
            self.large_hit,
            self.laser_absorb,
            self.pierce_cap,
        )?;
        bullet.damage = damage;
        Ok(())
    }

    /// The shared BulletType.init(Bullet) body must run before this method.
    pub fn init_after_base<C: LineDamageContext>(
        &self,
        bullet: &mut Bullet,
        context: &mut C,
        current_length: impl FnOnce(&Bullet) -> f32,
        owner_building_time_scale: impl FnOnce(&C, &Bullet) -> Option<f32>,
    ) -> std::io::Result<()> {
        if !self.continuous {
            self.apply_damage(bullet, context, current_length, owner_building_time_scale)?;
        }
        Ok(())
    }
}

impl std::ops::Deref for ContinuousBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl std::ops::DerefMut for ContinuousBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
