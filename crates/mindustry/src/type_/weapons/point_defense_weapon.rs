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
        units::weapon_mount::{WeaponEvent, WeaponMountRef, WeaponTarget, WeaponTargetRef},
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
    pub fn shoot(
        &self,
        base: &Weapon,
        unit: &mut Unit,
        handle: &WeaponMountRef,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        x: f32,
        y: f32,
        rotation: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> io::Result<()> {
        let Some(WeaponTargetRef::Bullet(reference)) = handle.borrow().target.clone() else {
            return Ok(());
        };
        let damage = combat.bullet_types[base.bullet as usize].damage
            * unit.damage_multiplier
            * frame.state.rules.unit_damage(unit.team);
        let target = combat.captured_bullet_mut(&reference);
        if target.damage > damage {
            target.damage -= damage;
        } else {
            combat.remove_captured_bullet_detached(
                world,
                &reference,
                units.reborrow(),
                frame,
                Some(unit),
                None,
            )?;
        }
        // Bullet.remove may execute callbacks. Java reads this same target's
        // coordinates afterwards, rather than a pre-removal position snapshot.
        let target = combat.captured_bullet_ref(&reference);
        let position = Vec2::new(target.x, target.y);
        frame.emit_effect_data(
            &world.timers,
            &self.beam_effect,
            x,
            y,
            rotation,
            self.color,
            Some(std::rc::Rc::new(position)),
            None,
            None,
        );
        frame.emit_plain_effect(
            &world.timers,
            &combat.bullet_types[base.bullet as usize].shoot_effect,
            x,
            y,
            rotation,
            self.color,
        );
        let target = combat.captured_bullet_ref(&reference);
        frame.emit_plain_effect(
            &world.timers,
            &combat.bullet_types[base.bullet as usize].hit_effect,
            target.x,
            target.y,
            0.0,
            self.color,
        );
        let pitch = world.rng.random(0.9, 1.1);
        if !frame.services.headless {
            units.weapon_events.push(WeaponEvent::Sound {
                name: base.shoot_sound.clone(),
                x,
                y,
                pitch,
                volume: 1.0,
            });
        }
        let mut mount = handle.borrow_mut();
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
