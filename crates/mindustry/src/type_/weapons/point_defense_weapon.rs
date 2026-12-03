// Source: core/src/mindustry/type/weapons/PointDefenseWeapon.java
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rect, Vec2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitCombatAccess,
        comp::unit_comp::Unit,
        units::weapon_mount::{WeaponEvent, WeaponMount, WeaponTarget, WeaponTargetId},
    },
    type_::Weapon,
};
use std::io;

#[derive(Clone, Debug)]
pub struct PointDefenseWeapon {
    pub color: Color,
    pub beam_effect: String,
}
impl Default for PointDefenseWeapon {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            beam_effect: "pointBeam".into(),
        }
    }
}
impl PointDefenseWeapon {
    pub fn configure_base(&self, base: &mut Weapon) {
        base.predict_target = false;
        base.auto_target = true;
        base.controllable = false;
        base.rotate = true;
        base.use_attack_range = false;
        base.target_interval = 10.0;
    }
    pub fn find_target(
        &self,
        unit: &Unit,
        x: f32,
        y: f32,
        range: f32,
        combat: &CombatWorld,
    ) -> Option<WeaponTarget> {
        let mut result = None;
        let mut distance = f32::MAX;
        for id in combat.intersect_bullets(Rect::new(x - range, y - range, range * 2.0, range * 2.0)) {
            let bullet = combat.bullet_ref(id);
            let definition = &combat.bullet_types[bullet.type_id as usize];
            if bullet.team == unit.team || !definition.hittable {
                continue;
            }
            let cost = Mathf::dst2(bullet.x, bullet.y, x, y);
            if cost <= distance {
                distance = cost;
                result = Some(snapshot(bullet, bullet.hit_size));
            }
        }
        result
    }
    pub fn resolve_target(&self, id: WeaponTargetId, combat: &CombatWorld) -> Option<WeaponTarget> {
        match id {
            WeaponTargetId::Bullet(id) => combat.bullets.get(&id).map(|bullet| {
                snapshot(
                    bullet,
                    combat.bullet_types[bullet.type_id as usize].hit_size,
                )
            }),
            _ => None,
        }
    }
    pub fn check_target(
        &self,
        unit: &Unit,
        target: &WeaponTarget,
        range: f32,
        combat: &CombatWorld,
    ) -> bool {
        let hittable = match target.id {
            WeaponTargetId::Bullet(id) => combat
                .bullets
                .get(&id)
                .is_some_and(|bullet| combat.bullet_types[bullet.type_id as usize].hittable),
            _ => false,
        };
        !(Mathf::within(unit.x, unit.y, target.position.x, target.position.y, range)
            && target.team != unit.team
            && hittable)
    }
    pub fn shoot(
        &self,
        base: &Weapon,
        unit: &Unit,
        mount: &mut WeaponMount,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        x: f32,
        y: f32,
        rotation: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> io::Result<()> {
        let Some(WeaponTargetId::Bullet(id)) = mount.target else {
            return Ok(());
        };
        let definition = combat.bullet_types[base.bullet as usize].clone();
        let Some(target) = combat.bullets.get_mut(&id) else {
            return Ok(());
        };
        let position = Vec2::new(target.x, target.y);
        let damage = definition.damage * unit.damage_multiplier * frame.state.rules.unit_damage(unit.team);
        if target.damage > damage {
            target.damage -= damage;
        } else {
            combat.remove_bullet(world, id, units, frame)?;
        }
        mount.events.push(WeaponEvent::BeamEffect {
            name: self.beam_effect.clone(),
            x,
            y,
            rotation,
            color: self.color,
            target: position,
        });
        mount.events.push(WeaponEvent::Effect {
            name: definition.shoot_effect.clone(),
            x,
            y,
            rotation,
            color: self.color,
            parent: None,
        });
        mount.events.push(WeaponEvent::Effect {
            name: definition.hit_effect.clone(),
            x: position.x,
            y: position.y,
            rotation: 0.0,
            color: self.color,
            parent: None,
        });
        mount.events.push(WeaponEvent::Sound {
            name: base.shoot_sound.clone(),
            x,
            y,
            pitch: world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
        mount.recoil = 1.0;
        mount.heat = 1.0;
        Ok(())
    }
}
fn snapshot(bullet: &crate::entities::bullet::Bullet, hit_size: f32) -> WeaponTarget {
    WeaponTarget {
        id: WeaponTargetId::Bullet(bullet.id),
        team: bullet.team,
        position: Vec2::new(bullet.x, bullet.y),
        delta: Vec2::new(bullet.x - bullet.last_x, bullet.y - bullet.last_y),
        hit_size,
        priority: 0.0,
        flying: false,
        under_bullets: false,
        valid: bullet.added,
    }
}
