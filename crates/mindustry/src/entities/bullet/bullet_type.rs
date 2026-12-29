// Source: core/src/mindustry/entities/bullet/BulletType.java
//! Bullet definition state and projectile algorithms. Visual effects, unit spawning,
//! homing, splash/status application and polymorphic hit hooks are supplied by BulletContext.
use crate::arc::graphics::Color;
use crate::entities::comp::bullet_comp::Bullet;
use crate::entities::part::{DrawPart, PartParams};
use crate::graphics::{Pal, Trail, draw::{DrawList, RegionSource}, layer::Layer};
use crate::{
    ContentId,
    arc::math::{Mathf, Rand, Vec2},
};

#[derive(Clone, Debug)]
pub struct BulletType {
    pub show_stats: bool,
    pub stat_liquid_consumed: f32,
    pub(crate) cached_dps: std::cell::Cell<f32>,
    pub lifetime: f32,
    pub speed: f32,
    pub damage: f32,
    pub hit_size: f32,
    pub draw_size: f32,
    pub parts: Vec<DrawPart>,
    pub drag: f32,
    pub accel: f32,
    pub pierce: bool,
    pub pierce_building: bool,
    pub pierce_cap: i32,
    pub pierce_damage_factor: f32,
    pub remove_after_pierce: bool,
    pub laser_bullet: bool,
    pub laser_absorb: bool,
    pub collides_tiles: bool,
    pub collides_team: bool,
    pub collides_air: bool,
    pub collides_ground: bool,
    pub collides: bool,
    pub collide_floor: bool,
    pub collide_terrain: bool,
    pub hittable: bool,
    pub reflectable: bool,
    pub absorbable: bool,
    pub hit_under: bool,
    pub sticky: bool,
    pub sticky_extra_lifetime: f32,
    pub underwater: bool,
    pub building_damage_multiplier: f32,
    pub shield_damage_multiplier: f32,
    pub max_range: f32,
    pub range_override: f32,
    pub range: f32,
    pub heal_percent: f32,
    pub heal_amount: f32,
    pub heal_color: Color,
    pub heal_effect: String,
    pub heal_sound: String,
    pub heal_sound_volume: f32,
    pub frag_bullet: Option<ContentId>,
    pub frag_on_absorb: bool,
    pub frag_on_hit: bool,
    pub frag_on_despawn: bool,
    pub frag_bullets: i32,
    pub frag_random_spread: f32,
    pub frag_spread: f32,
    pub frag_angle: f32,
    pub frag_velocity_min: f32,
    pub frag_velocity_max: f32,
    pub frag_life_min: f32,
    pub frag_life_max: f32,
    pub frag_offset_min: f32,
    pub frag_offset_max: f32,
    pub pierce_frag_cap: i32,
    pub weave_mag: f32,
    pub weave_scale: f32,
    pub weave_random: bool,
    pub rotate_speed: f32,
    pub circle_shooter: bool,
    pub circle_shooter_radius: f32,
    pub circle_shooter_radius_smooth: f32,
    pub circle_shooter_rotate_speed: f32,
    pub angle_offset: f32,
    pub random_angle_offset: f32,
    pub create_chance: f32,
    pub ignore_spawn_angle: bool,
    pub life_scale_rand_min: f32,
    pub life_scale_rand_max: f32,
    pub velocity_scale_rand_min: f32,
    pub velocity_scale_rand_max: f32,
    pub keep_velocity: bool,
    pub scale_keep_velocity: bool,
    pub kill_shooter: bool,
    pub instant_disappear: bool,
    pub pierce_armor: bool,
    pub armor_multiplier: f32,
    pub block_armor_multiplier: f32,
    pub despawn_hit: bool,
    pub hit_effect: String,
    pub despawn_effect: String,
    pub interval_bullet: Option<ContentId>,
    pub bullet_interval: f32,
    pub interval_bullets: i32,
    pub interval_delay: f32,
    pub interval_random_spread: f32,
    pub interval_spread: f32,
    pub interval_angle: f32,
    pub homing_power: f32,
    pub homing_range: f32,
    pub homing_delay: f32,
    pub follow_aim_speed: f32,
    pub suppression_range: f32,
    pub suppression_duration: f32,
    pub suppression_effect_chance: f32,
    pub suppress_color: Color,
    pub splash_damage: f32,
    pub splash_damage_radius: f32,
    pub splash_damage_pierce: bool,
    pub spawn_bullets: Vec<ContentId>,
    pub spawn_unit: Option<ContentId>,
    pub despawn_unit: Option<ContentId>,
    pub despawn_unit_chance: f32,
    pub despawn_unit_count: i32,
    pub despawn_unit_radius: f32,
    pub face_outwards: bool,
    pub puddles: i32,
    pub puddle_range: f32,
    pub puddle_amount: f32,
    pub puddle_liquid: Option<ContentId>,
    pub spawn_bullet_random_spread: f32,
    pub layer: f32,
    pub trail_length: i32,
    pub trail_width: f32,
    pub trail_color: Color,
    pub trail_sin_mag: f32,
    pub trail_sin_scl: f32,
    pub trail_interp: fn(f32) -> f32,
    pub set_defaults: bool,
    pub scale_life: bool,
    pub inaccuracy: f32,
    pub recoil: f32,
    pub optimal_life_fract: f32,
    pub charge_effect: String,
    pub shoot_effect: String,
    pub smoke_effect: String,
    pub hit_color: Color,
    pub max_damage_fraction: f32,
    pub lifesteal: f32,
    pub knockback: f32,
    pub impact: bool,
    pub status: ContentId,
    pub status_duration: f32,
    pub status_chance: f32,
    pub ammo_multiplier: f32,
    pub hit_sound: String,
    pub hit_sound_volume: f32,
    pub hit_sound_pitch: f32,
    pub hit_sound_pitch_range: f32,
    pub despawn_sound: String,
    pub light_color: Color,
    pub light_opacity: f32,
    pub light_radius: f32,
    pub trail_chance: f32,
    pub trail_interval: f32,
    pub trail_min_velocity: f32,
    pub trail_effect: String,
    pub trail_spread: f32,
    pub trail_param: f32,
    pub trail_rotation: bool,
    pub range_change: f32,
    pub min_range_change: f32,
    pub extra_range_margin: f32,
    pub reload_multiplier: f32,
    pub target_blocks: bool,
    pub target_missiles: bool,
    pub shoot_pattern: Option<crate::entities::pattern::Pattern>,
    pub shoot_sound: String,
    pub unit_sort: crate::entities::unit_sorts::UnitSort,
    pub scaled_splash_damage: bool,
    pub hit_shake: f32,
    pub despawn_shake: f32,
    pub lightning_type: Option<ContentId>,
    pub lightning: i32,
    pub lightning_length: i32,
    pub lightning_length_rand: i32,
    pub lightning_damage: f32,
    pub lightning_cone: f32,
    pub lightning_angle: f32,
    pub lightning_color: Color,
    pub make_fire: bool,
    pub delay_frags: bool,
    pub display_ammo_multiplier: bool,
    pub incend_amount: i32,
    pub incend_spread: f32,
    pub incend_chance: f32,
}
impl Default for BulletType {
    fn default() -> Self {
        Self {
            show_stats: false,
            stat_liquid_consumed: 0.0,
            cached_dps: std::cell::Cell::new(-1.0),
            lifetime: 40.0,
            speed: 1.0,
            damage: 1.0,
            hit_size: 4.0,
            draw_size: 40.0,
            parts: Vec::new(),
            drag: 0.0,
            accel: 0.0,
            pierce: false,
            pierce_building: false,
            pierce_cap: -1,
            pierce_damage_factor: 0.0,
            remove_after_pierce: true,
            laser_bullet: false,
            laser_absorb: true,
            collides_tiles: true,
            collides_team: false,
            collides_air: true,
            collides_ground: true,
            collides: true,
            collide_floor: false,
            collide_terrain: false,
            hittable: true,
            reflectable: true,
            absorbable: true,
            hit_under: false,
            sticky: false,
            sticky_extra_lifetime: 0.0,
            underwater: false,
            building_damage_multiplier: 1.0,
            shield_damage_multiplier: 1.0,
            max_range: -1.0,
            range_override: -1.0,
            range: 0.0,
            heal_percent: 0.0,
            heal_amount: 0.0,
            heal_color: Pal::HEAL,
            heal_effect: "healBlockFull".into(),
            heal_sound: "blockHeal".into(),
            heal_sound_volume: 0.9,
            frag_bullet: None,
            frag_on_absorb: true,
            frag_on_hit: true,
            frag_on_despawn: true,
            frag_bullets: 9,
            frag_random_spread: 360.0,
            frag_spread: 0.0,
            frag_angle: 0.0,
            frag_velocity_min: 0.2,
            frag_velocity_max: 1.0,
            frag_life_min: 1.0,
            frag_life_max: 1.0,
            frag_offset_min: 1.0,
            frag_offset_max: 7.0,
            pierce_frag_cap: -1,
            weave_mag: 0.0,
            weave_scale: 1.0,
            weave_random: true,
            rotate_speed: 0.0,
            circle_shooter: false,
            circle_shooter_radius: 13.0,
            circle_shooter_radius_smooth: 10.0,
            circle_shooter_rotate_speed: 0.3,
            angle_offset: 0.0,
            random_angle_offset: 0.0,
            create_chance: 1.0,
            ignore_spawn_angle: false,
            life_scale_rand_min: 1.0,
            life_scale_rand_max: 1.0,
            velocity_scale_rand_min: 1.0,
            velocity_scale_rand_max: 1.0,
            keep_velocity: true,
            scale_keep_velocity: false,
            kill_shooter: false,
            instant_disappear: false,
            pierce_armor: false,
            armor_multiplier: 1.0,
            block_armor_multiplier: 1.0,
            despawn_hit: false,
            hit_effect: "hitBulletSmall".into(),
            despawn_effect: "hitBulletSmall".into(),
            interval_bullet: None,
            bullet_interval: 20.0,
            interval_bullets: 1,
            interval_delay: -1.0,
            interval_random_spread: 360.0,
            interval_spread: 0.0,
            interval_angle: 0.0,
            homing_power: 0.0,
            homing_range: 50.0,
            homing_delay: -1.0,
            follow_aim_speed: 0.0,
            suppression_range: -1.0,
            suppression_duration: 60.0 * 8.0,
            suppression_effect_chance: 50.0,
            suppress_color: Pal::SAP_BULLET,
            splash_damage: 0.0,
            splash_damage_radius: -1.0,
            splash_damage_pierce: false,
            spawn_bullets: Vec::new(),
            spawn_unit: None,
            despawn_unit: None,
            despawn_unit_chance: 1.0,
            despawn_unit_count: 1,
            despawn_unit_radius: 0.1,
            face_outwards: false,
            puddles: 0,
            puddle_range: 0.0,
            puddle_amount: 5.0,
            puddle_liquid: Some(crate::content::Liquids::WATER),
            spawn_bullet_random_spread: 0.0,
            layer: Layer::BULLET,
            trail_length: -1,
            trail_width: 2.0,
            trail_color: Pal::MISSILE_YELLOW_BACK,
            trail_sin_mag: 0.0,
            trail_sin_scl: 3.0,
            trail_interp: |_| 1.0,
            set_defaults: true,
            scale_life: false,
            inaccuracy: 0.0,
            recoil: 0.0,
            optimal_life_fract: 0.0,
            charge_effect: "none".into(),
            shoot_effect: "shootSmall".into(),
            smoke_effect: "shootSmallSmoke".into(),
            hit_color: Color::WHITE,
            max_damage_fraction: -1.0,
            lifesteal: 0.0,
            knockback: 0.0,
            impact: false,
            status: 0,
            status_duration: 60.0 * 8.0,
            status_chance: 1.0,
            ammo_multiplier: 2.0,
            hit_sound: "none".into(),
            hit_sound_volume: 1.0,
            hit_sound_pitch: 1.0,
            hit_sound_pitch_range: 0.1,
            despawn_sound: "none".into(),
            light_color: Pal::POWER_LIGHT,
            light_opacity: 0.3,
            light_radius: -1.0,
            trail_chance: -0.0001,
            trail_interval: 0.0,
            trail_min_velocity: 0.0,
            trail_effect: "missileTrail".into(),
            trail_spread: 0.0,
            trail_param: 2.0,
            trail_rotation: false,
            range_change: 0.0,
            min_range_change: 0.0,
            extra_range_margin: 0.0,
            reload_multiplier: 1.0,
            target_blocks: true,
            target_missiles: true,
            shoot_pattern: None,
            shoot_sound: "none".into(),
            unit_sort: crate::entities::unit_sorts::UnitSort::Closest,
            scaled_splash_damage: false,
            hit_shake: 0.0,
            despawn_shake: 0.0,
            lightning_type: None,
            lightning: 0,
            lightning_length: 5,
            lightning_length_rand: 0,
            lightning_damage: -1.0,
            lightning_cone: 360.0,
            lightning_angle: 0.0,
            lightning_color: Pal::SURGE,
            make_fire: false,
            incend_amount: 0,
            incend_spread: 8.0,
            incend_chance: 1.0,
            delay_frags: false,
            display_ammo_multiplier: true,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Fragment {
    pub bullet_type: ContentId,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub velocity_scale: f32,
    pub lifetime_scale: f32,
}
impl BulletType {
    pub fn new(speed: f32, damage: f32) -> Self {
        Self {
            speed,
            damage,
            ..Self::default()
        }
    }
    pub fn heals(&self) -> bool {
        self.heal_percent > 0.0 || self.heal_amount > 0.0
    }
    pub fn test_collision(
        &self,
        bullet_team: crate::TeamId,
        building_team: crate::TeamId,
        health_fraction: f32,
    ) -> bool {
        !self.heals() || building_team != bullet_team || health_fraction < 1.0
    }
    /// Unit-based range is resolved from the UnitType registry by the caller.
    pub fn calculate_range(&self, spawned_unit_range: Option<f32>) -> f32 {
        if self.range_override > 0.0 {
            return self.range_override;
        }
        if let Some(range) = spawned_unit_range {
            return range;
        }
        let range = if Mathf::zero(self.drag) {
            self.speed * self.lifetime
        } else {
            self.speed * (1.0 - Mathf::pow(1.0 - self.drag, self.lifetime)) / self.drag
        };
        if range.is_nan() || self.max_range.is_nan() {
            f32::NAN
        } else {
            range.max(self.max_range)
        }
    }
    #[must_use]
    pub fn handle_pierce(&self, bullet: &mut Bullet, initial_health: f32) -> bool {
        let subtract = if Mathf::zero(self.pierce_damage_factor) {
            0.0
        } else {
            Mathf::max_zero(initial_health * self.pierce_damage_factor)
        };
        bullet.damage -= if subtract.is_nan() {
            bullet.damage
        } else {
            bullet.damage.min(subtract)
        };
        if self.remove_after_pierce && bullet.damage <= 0.0 {
            bullet.hit = true;
            true
        } else {
            false
        }
    }
    pub fn create_frags(
        &self,
        bullet: &mut Bullet,
        x: f32,
        y: f32,
        random: &mut Rand,
        emit: &mut dyn FnMut(Fragment, &mut Rand),
    ) {
        if let Some(bullet_type) = self.frag_bullet {
            if (self.frag_on_absorb || !bullet.absorbed)
                && (self.pierce_frag_cap < 0 || bullet.frags < self.pierce_frag_cap)
            {
                for i in 0..self.frag_bullets {
                    let length = random.random(self.frag_offset_min, self.frag_offset_max);
                    let angle = bullet.rotation()
                        + random.range(self.frag_random_spread / 2.0)
                        + self.frag_angle
                        + self.frag_spread * i as f32
                        - (self.frag_bullets - 1) as f32 * self.frag_spread / 2.0;
                    let velocity_scale =
                        random.random(self.frag_velocity_min, self.frag_velocity_max);
                    let lifetime_scale = random.random(self.frag_life_min, self.frag_life_max);
                    emit(
                        Fragment {
                            bullet_type,
                            x: x + Mathf::cos_deg(angle) * length,
                            y: y + Mathf::sin_deg(angle) * length,
                            angle,
                            velocity_scale,
                            lifetime_scale,
                        },
                        random,
                    );
                }
                bullet.frags += 1;
            }
        }
    }
    pub fn update_weaving(&self, bullet: &mut Bullet, delta: f32) {
        if self.weave_mag != 0.0 {
            let sign = if self.weave_random && Mathf::random_seed_int(bullet.id as i64, 0, 1) == 1 {
                -1.0
            } else {
                1.0
            };
            let angle = ((bullet.time as f64
                + std::f64::consts::PI * self.weave_scale as f64 / 2.0)
                / self.weave_scale as f64)
                .sin() as f32
                * self.weave_mag
                * sign
                * delta
                * Mathf::DEG_RAD;
            bullet.vel.rotate_rad_exact(angle);
        }
        if self.rotate_speed != 0.0 {
            bullet.vel.rotate(self.rotate_speed * delta);
        }
    }
    /// Final step of BulletType.updateWeaving, after weave and constant rotation.
    pub(crate) fn update_circle_shooter(&self, bullet: &mut Bullet, mut owner: Vec2, delta: f32) {
        owner.sub_xy(bullet.x, bullet.y);
        let turn = 1.0
            - Mathf::clamp(
                (owner.len() - self.circle_shooter_radius) / self.circle_shooter_radius_smooth,
            );
        owner
            .rotate(90.0 * turn)
            .limit(self.speed * self.circle_shooter_rotate_speed * delta);
        bullet.vel.add(owner).limit(self.speed);
    }
    pub fn building_damage(&self, bullet: &Bullet) -> f32 {
        bullet.damage * bullet.building_damage_multiplier
    }
    pub fn shield_damage(&self, bullet: &Bullet) -> f32 {
        bullet.damage * self.shield_damage_multiplier
    }
    pub fn update_trail(&self, bullet: &mut Bullet, delta: f32, time: f32, headless: bool) {
        if !headless && self.trail_length > 0 {
            let fraction = bullet.fin();
            let trail = bullet
                .trail
                .get_or_insert_with(|| Trail::new(self.trail_length));
            trail.length = self.trail_length;
            let width = (self.trail_interp)(fraction)
                * (1.0
                    + if self.trail_sin_mag > 0.0 {
                        Mathf::absin(time, self.trail_sin_scl, self.trail_sin_mag)
                    } else {
                        0.0
                    });
            trail.update_width(bullet.x, bullet.y, width, delta);
        }
    }
    pub fn load_parts(&mut self) {
        for part in &mut self.parts {
            part.turret_shading = false;
            // RegionPart.load(null) uses Java's "null" + suffix for unnamed parts.
            part.load("null");
        }
    }
    pub fn draw(&self, bullet: &Bullet, draw: &mut DrawList, regions: &dyn RegionSource, time: f32) {
        self.draw_trail(bullet, draw);
        if !self.parts.is_empty() {
            let params = PartParams {
                warmup: bullet.fin(),
                life: bullet.fin(),
                x: bullet.x,
                y: bullet.y,
                rotation: bullet.rotation(),
                ..PartParams::default()
            };
            for part in &self.parts {
                part.draw(&params, regions, draw, time);
            }
        }
    }
    pub fn draw_trail(&self, bullet: &Bullet, draw: &mut DrawList) {
        if self.trail_length > 0 {
            if let Some(trail) = &bullet.trail {
                let z = draw.z;
                draw.z = z - 0.0001;
                trail.draw(draw, self.trail_color, self.trail_width);
                draw.z = z;
            }
        }
    }
    pub fn init(&mut self) {
        if self.light_radius <= -1.0 {
            self.light_radius = 18.0f32.max(self.hit_size * 5.0);
        }
        if self.pierce_cap >= 1 {
            self.pierce = true;
        }
        if self.set_defaults
            && (self.frag_bullet.is_some() || self.splash_damage_radius > 0.0 || self.lightning > 0)
        {
            self.despawn_hit = true;
        }
        if self.set_defaults && self.lightning > 0 && self.status == 0 {
            self.status = crate::content::StatusEffects::SHOCKED;
        }
        self.draw_size = self
            .draw_size
            .max(self.trail_length as f32 * self.speed * 2.0);
        self.range = self.calculate_range(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_shooter_turns_tangentially_near_owner_and_inwards_at_range() {
        let mut definition = BulletType::new(4.0, 1.0);
        definition.circle_shooter = true;
        definition.circle_shooter_rotate_speed = 0.5;
        let mut bullet = Bullet::new(1, 0, 0);
        bullet.x = 12.0;
        bullet.y = 6.0;

        definition.update_circle_shooter(&mut bullet, Vec2::new(25.0, 6.0), 0.5);
        assert_eq!(bullet.vel, Vec2::new(0.0, 1.0));

        bullet.vel = Vec2::ZERO;
        definition.update_circle_shooter(&mut bullet, Vec2::new(30.0, 6.0), 1.0);
        assert!((bullet.vel.x - std::f32::consts::SQRT_2).abs() < 0.001);
        assert!((bullet.vel.y - std::f32::consts::SQRT_2).abs() < 0.001);

        bullet.vel = Vec2::new(3.0, 0.0);
        definition.update_circle_shooter(&mut bullet, Vec2::new(35.0, 6.0), 1.0);
        assert_eq!(bullet.vel, Vec2::new(4.0, 0.0));
    }
}
