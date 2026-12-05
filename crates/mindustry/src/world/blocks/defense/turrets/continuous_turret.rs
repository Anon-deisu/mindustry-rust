// Source: core/src/mindustry/world/blocks/defense/turrets/ContinuousTurret.java
use super::{Turret, turret::BulletEntry};
use crate::{
    ContentId, EntityId,
    arc::math::{Angles, Mathf, Vec2},
    entities::{CombatWorld, bullet::BulletDefinition},
    game::Rules,
    world::{Building, consumers::Consumer, meta::env},
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct ContinuousTurret {
    pub turret: Turret,
    pub shoot_type: ContentId,
    pub aim_change_speed: f32,
    pub scale_damage_efficiency: bool,
}
impl std::ops::Deref for ContinuousTurret {
    type Target = Turret;
    fn deref(&self) -> &Turret {
        &self.turret
    }
}
impl std::ops::DerefMut for ContinuousTurret {
    fn deref_mut(&mut self) -> &mut Turret {
        &mut self.turret
    }
}
impl ContinuousTurret {
    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut turret = Turret::new(block);
        turret.coolant_multiplier = 1.0;
        block.env_enabled |= env::SPACE;
        turret.display_ammo_multiplier = false;
        Self {
            turret,
            shoot_type: 0,
            aim_change_speed: f32::INFINITY,
            scale_damage_efficiency: false,
        }
    }
    pub fn init(&mut self, block: &mut crate::world::Block, _bullets: &[BulletDefinition]) {
        self.turret.init(block);
    }
    pub fn estimate_dps(&self, bullets: &[BulletDefinition], has_ammo: bool) -> f32 {
        if !has_ammo {
            return 0.0;
        }
        let bullet = &bullets[self.shoot_type as usize];
        bullet.damage * 60.0 / bullet.continuous_type().map_or(5.0, |c| c.damage_interval)
    }
    pub fn ammo_fraction(&self, block: &crate::world::Block, building: &Building) -> f32 {
        let mut fraction = building.efficiency;
        // findConsumer returns the first ConsumeLiquidBase, not the first ConsumeLiquid.
        let liquid = block.find_consumer(super::TurretCoolant::is_liquid_base);
        if let Some(liquid) = liquid {
            let liquid = match &*liquid.borrow() {
                Consumer::Liquid(consumer) => Some(consumer.liquid),
                Consumer::LandingPadLiquid(consumer) => Some(consumer.liquid.liquid),
                _ => None,
            };
            if let Some(liquid) = liquid {
                fraction = fraction.min(
                    building.liquids.as_ref().unwrap().get(liquid) / block.liquid_capacity,
                );
            }
        }
        fraction
    }
}

/// Subclass fields only; TurretBuild owns the inherited build state.
#[derive(Clone, Debug)]
pub struct ContinuousState {
    pub bullets: Vec<BulletEntry>,
    pub last_length: f32,
}
impl ContinuousState {
    pub fn new(block: &crate::world::Block) -> Self {
        Self {
            bullets: Vec::new(),
            last_length: block.size as f32 * 4.0,
        }
    }
    pub fn handle_bullet(
        &mut self,
        config: &ContinuousTurret,
        building: &Building,
        combat: &mut CombatWorld,
        bullet: Option<EntityId>,
        rotation: f32,
        offset_x: f32,
        offset_y: f32,
        angle_offset: f32,
    ) {
        if let Some(id) = bullet {
            let handle = combat.bullet_ref(id).identity.clone();
            self.bullets.push(BulletEntry {
                bullet: handle.clone(),
                x: offset_x,
                y: offset_y,
                rotation: angle_offset,
                life: 0.0,
            });
            let bullet = combat.captured_bullet_mut(&handle);
            bullet.aim_x = building.x + Angles::trnsx(rotation, config.shoot_y + self.last_length);
            bullet.aim_y = building.y + Angles::trnsy(rotation, config.shoot_y + self.last_length);
        }
    }
    pub fn retain_bullets(&mut self, building: &Building, combat: &CombatWorld) {
        self.bullets.retain(|entry| {
            let bullet = combat.captured_bullet_ref(&entry.bullet);
            bullet.added
                && bullet.type_id >= 0
                && bullet.owner_building.as_ref() == Some(&building.reference)
        });
    }
    /// Called after retain_bullets and the subclass's virtual hasAmmo check.
    pub fn update_bullets(
        &mut self,
        config: &ContinuousTurret,
        building: &Building,
        combat: &mut CombatWorld,
        rotation: f32,
        target_pos: Vec2,
        shoot_warmup: f32,
        is_shooting: bool,
        has_ammo: bool,
        delta: f32,
        rules: &Rules,
    ) -> bool {
        for entry in &self.bullets {
            let type_id = combat.captured_bullet_ref(&entry.bullet).type_id;
            let definition = &combat.bullet_types[type_id as usize];
            let damage = definition.damage;
            let optimal_life_fract = definition.optimal_life_fract;
            let bullet = combat.captured_bullet_mut(&entry.bullet);
            bullet.set_rotation(rotation + entry.rotation);
            bullet.x = building.x
                + Angles::trnsx_xy(
                    rotation - 90.0,
                    config.shoot_x + entry.x,
                    config.shoot_y + entry.y,
                );
            bullet.y = building.y
                + Angles::trnsy_xy(
                    rotation - 90.0,
                    config.shoot_x + entry.x,
                    config.shoot_y + entry.y,
                );
            let shoot_length =
                Mathf::dst(building.x, building.y, target_pos.x, target_pos.y).min(config.range);
            let current_length = Mathf::dst(building.x, building.y, bullet.aim_x, bullet.aim_y);
            self.last_length =
                Mathf::approach_delta(current_length, shoot_length, config.aim_change_speed, delta);
            bullet.aim_x = building.x + Angles::trnsx(rotation, self.last_length);
            bullet.aim_y = building.y + Angles::trnsy(rotation, self.last_length);
            if config.scale_damage_efficiency {
                bullet.damage = damage
                    * building.efficiency.min(1.0)
                    * building.time_scale
                    * rules.block_damage(bullet.team);
            }
            if is_shooting && has_ammo {
                bullet.time =
                    bullet.lifetime * optimal_life_fract * shoot_warmup.min(building.efficiency);
                bullet.keep_alive = true;
            }
        }
        !self.bullets.is_empty()
    }
    pub fn should_active_sound(&self) -> bool {
        !self.bullets.is_empty()
    }
    pub fn active_sound_volume(&self) -> f32 {
        1.0
    }
    pub fn version(&self) -> i8 {
        3
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.last_length.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read, revision: i8) -> std::io::Result<()> {
        if revision >= 3 {
            self.last_length = super::super::read_f32(read)?;
        }
        Ok(())
    }
}
