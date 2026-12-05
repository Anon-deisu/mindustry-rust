// Source: core/src/mindustry/world/blocks/defense/turrets/LaserTurret.java
use super::{
    PowerTurret, TurretCoolant,
    turret::{BulletEntry, TurretEvent},
};
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf},
    },
    core::World,
    entities::{CombatWorld, bullet::BulletDefinition},
    world::{Building, consumers::Consumer},
};

#[derive(Debug)]
pub struct LaserTurret {
    pub power: PowerTurret,
    pub firing_move_fract: f32,
    pub shoot_duration: f32,
}
impl std::ops::Deref for LaserTurret {
    type Target = PowerTurret;
    fn deref(&self) -> &PowerTurret {
        &self.power
    }
}
impl std::ops::DerefMut for LaserTurret {
    fn deref_mut(&mut self) -> &mut PowerTurret {
        &mut self.power
    }
}
impl LaserTurret {
    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut power = PowerTurret::new(block);
        power.coolant_multiplier = 1.0;
        Self {
            power,
            firing_move_fract: 0.25,
            shoot_duration: 100.0,
        }
    }
    pub fn init(
        &mut self,
        block: &mut crate::world::Block,
        bullets: &[BulletDefinition],
        initialize_block: impl FnOnce(&mut crate::world::Block),
    ) {
        self.power.init(block, bullets);
        initialize_block(block);
        if self.coolant.is_none() {
            self.power.coolant = block
                .consumers
                .iter()
                .find_map(|consumer| match consumer {
                    Consumer::Liquid(c) => Some(TurretCoolant::Liquid(c.clone())),
                    Consumer::LiquidFilter(c) => Some(TurretCoolant::Filter(c.clone())),
                    Consumer::Coolant(c) => Some(TurretCoolant::Coolant(c.clone())),
                    _ => None,
                });
        }
    }
    pub fn progress(&self, reload_counter: f32) -> f32 {
        1.0 - (reload_counter / self.reload).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct LaserState {
    pub bullets: Vec<BulletEntry>,
}
impl LaserState {
    pub fn handle_bullet(
        &mut self,
        config: &LaserTurret,
        combat: &CombatWorld,
        bullet: Option<EntityId>,
        offset_x: f32,
        offset_y: f32,
        angle_offset: f32,
    ) {
        if let Some(id) = bullet {
            self.bullets.push(BulletEntry {
                bullet: combat.bullet_ref(id).identity.clone(),
                x: offset_x,
                y: offset_y,
                rotation: angle_offset,
                life: config.shoot_duration,
            });
        }
    }
    pub fn update_bullets(
        &mut self,
        config: &LaserTurret,
        building: &Building,
        combat: &mut CombatWorld,
        rotation: f32,
        delta: f32,
    ) -> bool {
        self.bullets.retain(|entry| {
            let bullet = combat.captured_bullet_ref(&entry.bullet);
            bullet.added
                && bullet.type_id >= 0
                && entry.life > 0.0
                && bullet.owner == Some(building.id)
        });
        for entry in &mut self.bullets {
            let type_id = combat.captured_bullet_ref(&entry.bullet).type_id;
            let definition = &combat.bullet_types[type_id as usize];
            let time = definition.lifetime * definition.optimal_life_fract;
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
            bullet.time = time;
            bullet.keep_alive = true;
            entry.life -= delta * building.time_scale / building.efficiency.max(0.00001);
        }
        !self.bullets.is_empty()
    }
    pub fn cool_reload(
        &self,
        config: &LaserTurret,
        building: &mut Building,
        world: &mut World,
        reload_counter: &mut f32,
        delta: f32,
        cheating: bool,
        events: &mut Vec<TurretEvent>,
    ) {
        if *reload_counter > 0.0 {
            if let Some(coolant) = &config.coolant {
                let liquid = building.liquids.as_ref().unwrap().current();
                let max_used = coolant.amount();
                let used = if cheating {
                    max_used
                } else {
                    building.liquids.as_ref().unwrap().get(liquid).min(max_used)
                } * building.delta(delta);
                *reload_counter -=
                    used * world.liquids[liquid as usize].heat_capacity * config.coolant_multiplier;
                building.liquids.as_mut().unwrap().remove(liquid, used);
                if Mathf::chance(&mut world.rng, (0.06 * used) as f64) {
                    let size = world.resolve_block(&building.block).size;
                    events.push(TurretEvent::Effect {
                        name: config.cool_effect.clone(),
                        x: building.x + world.rng.range(size as f32 * 4.0),
                        y: building.y + world.rng.range(size as f32 * 4.0),
                        rotation: 0.0,
                        color: Color::WHITE,
                    });
                }
            } else {
                *reload_counter -= building.edelta(delta);
            }
        }
    }
    pub fn should_consume(&self, is_active: bool, is_shooting: bool) -> bool {
        !self.bullets.is_empty() || is_active || is_shooting
    }
    pub fn should_active_sound(&self) -> bool {
        !self.bullets.is_empty()
    }
    pub fn active_sound_volume(&self) -> f32 {
        1.0
    }
}
