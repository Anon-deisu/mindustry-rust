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
        units::weapon_mount::{WeaponMountRef, WeaponTarget, WeaponTargetRef},
    },
    type_::{Weapon, weapon::WeaponBehavior, weapon_ref::{WeaponRef, WeaponColorRef}},
};
use std::io;

#[derive(Clone, Debug)]
pub struct PointDefenseWeapon {
    pub color: WeaponColorRef,
    pub beam_effect: String,
}
impl Default for PointDefenseWeapon {
    fn default() -> Self {
        Self {
            color: Color::WHITE.into(),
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
        for reference in
            combat.intersect_bullet_refs(Rect::new(x - range, y - range, range * 2.0, range * 2.0))
        {
            let bullet = combat.captured_bullet_ref(&reference);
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
    pub fn resolve_target(
        &self,
        reference: &WeaponTargetRef,
        combat: &CombatWorld,
    ) -> Option<WeaponTarget> {
        match reference {
            WeaponTargetRef::Bullet(reference) => {
                let bullet = combat.captured_bullet_ref(reference);
                Some(snapshot(bullet, bullet.hit_size))
            }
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
        let WeaponTargetRef::Bullet(reference) = &target.reference else {
            return true;
        };
        let bullet = combat.captured_bullet_ref(reference);
        !(Mathf::within(unit.x, unit.y, bullet.x, bullet.y, range)
            && bullet.team != unit.team
            && bullet.type_id != -1
            && combat.bullet_types[bullet.type_id as usize].hittable)
    }
    fn read_config<R>(base: &WeaponRef, read: impl FnOnce(&Self) -> R) -> R {
        base.read(|base| {
            let WeaponBehavior::PointDefense(config) = &base.behavior else {
                unreachable!("PointDefenseWeapon method receiver");
            };
            read(config)
        })
    }
    pub fn shoot(
        base: &WeaponRef,
        unit: &mut Unit,
        mount: &WeaponMountRef,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        x: f32,
        y: f32,
        rotation: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> io::Result<()> {
        let target = mount.borrow().target.clone();
        let Some(WeaponTargetRef::Bullet(reference)) = target else {
            return Ok(());
        };
        let bullet_id = base.read(|base| base.bullet);
        let damage = combat.bullet_types[bullet_id as usize].damage
            * unit.damage_multiplier
            * frame.state.rules.borrow().unit_damage(unit.team);
        let target = combat.captured_bullet_mut(&reference);
        if target.damage > damage {
            target.damage -= damage;
        } else {
            // Bullet.remove runs despawn damage/fragments while the defender is detached.
            combat.remove_captured_bullet_with_owner(world, &reference, units, unit, frame)?;
        }
        // remove and each effect may patch the same Weapon or mutate its mount.
        // Read each subsequent source expression from that original receiver.
        let beam_effect = Self::read_config(base, |config| config.beam_effect.clone());
        let color = Self::read_config(base, |config| config.color.get());
        let position = {
            let target = combat.captured_bullet_ref(&reference);
            Vec2::new(target.x, target.y)
        };
        frame.emit_effect_data(
            &world.timers,
            &beam_effect,
            x,
            y,
            rotation,
            color,
            Some(std::rc::Rc::new(position)),
            None,
            None,
        );
        let bullet_id = base.read(|base| base.bullet);
        let shoot_effect = combat.bullet_types[bullet_id as usize].shoot_effect.clone();
        let color = Self::read_config(base, |config| config.color.get());
        frame.emit_plain_effect(&world.timers, &shoot_effect, x, y, rotation, color);
        let bullet_id = base.read(|base| base.bullet);
        let hit_effect = combat.bullet_types[bullet_id as usize].hit_effect.clone();
        let (target_x, target_y) = {
            let target = combat.captured_bullet_ref(&reference);
            (target.x, target.y)
        };
        let color = Self::read_config(base, |config| config.color.get());
        frame.emit_plain_effect(&world.timers, &hit_effect, target_x, target_y, 0.0, color);
        let sound = base.read(|base| base.shoot_sound.clone());
        let pitch = world.rng.random(0.9, 1.1);
        frame.services.sound_at(&mut world.rng, &sound, x, y, pitch, 1.0);
        let mut mount = mount.borrow_mut();
        mount.recoil = 1.0;
        mount.heat = 1.0;
        Ok(())
    }

}
fn snapshot(bullet: &crate::entities::bullet::Bullet, hit_size: f32) -> WeaponTarget {
    WeaponTarget {
        reference: WeaponTargetRef::Bullet(bullet.identity.clone()),
        team: bullet.team,
        position: Vec2::new(bullet.x, bullet.y),
        delta: Vec2::new(bullet.delta_x, bullet.delta_y),
        hit_size,
        priority: 0.0,
        flying: false,
        under_bullets: false,
        valid: bullet.added,
    }
}
