// Source: core/src/mindustry/type/weapons/PointDefenseBulletWeapon.java
use crate::{
    arc::math::{Mathf, Rect, Vec2},
    entities::{
        CombatWorld,
        comp::unit_comp::Unit,
        units::weapon_mount::{WeaponTarget, WeaponTargetRef},
    },
    type_::Weapon,
};

/// Fires an InterceptorBulletType, retaining the selected bullet as its data.
#[derive(Clone, Debug)]
pub struct PointDefenseBulletWeapon {
    pub damage_target_weight: f32,
}

impl Default for PointDefenseBulletWeapon {
    fn default() -> Self {
        Self {
            damage_target_weight: 10.0,
        }
    }
}

impl PointDefenseBulletWeapon {
    pub fn configure_base(&self, base: &mut Weapon) {
        base.auto_target = true;
        base.controllable = false;
        base.rotate = true;
        base.use_attack_range = false;
        base.target_interval = 5.0;
        base.target_switch_interval = 5.0;
    }

    pub fn find_target(
        &self,
        unit: &Unit,
        x: f32,
        y: f32,
        range: f32,
        combat: &CombatWorld,
    ) -> Option<WeaponTargetRef> {
        let mut result = None;
        let mut minimum = f32::MAX;
        for reference in
            combat.intersect_bullet_refs(Rect::new(x - range, y - range, range * 2.0, range * 2.0))
        {
            let bullet = combat.captured_bullet_ref(&reference);
            let definition = &combat.bullet_types[bullet.type_id as usize];
            if bullet.team != unit.team
                && definition.hittable
                && !(definition.collides_air && !definition.collides_tiles)
            {
                let score = Mathf::dst2(bullet.x, bullet.y, x, y)
                    - bullet.damage * self.damage_target_weight;
                if score <= minimum {
                    minimum = score;
                    result = Some(WeaponTargetRef::Bullet(reference.clone()));
                }
            }
        }
        result
    }

    pub fn resolve_target(
        &self,
        target: &WeaponTargetRef,
        combat: &CombatWorld,
    ) -> Option<WeaponTarget> {
        let WeaponTargetRef::Bullet(reference) = target else {
            return None;
        };
        let bullet = combat.captured_bullet_ref(reference);
        Some(WeaponTarget {
            reference: WeaponTargetRef::Bullet(reference.clone()),
            team: bullet.team,
            position: Vec2::new(bullet.x, bullet.y),
            delta: Vec2::new(bullet.delta_x, bullet.delta_y),
            hit_size: bullet.hit_size,
            priority: 0.0,
            flying: false,
            under_bullets: false,
            valid: bullet.added,
        })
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
}
