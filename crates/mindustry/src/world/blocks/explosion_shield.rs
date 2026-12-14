use super::defense::ForceProjector;
use crate::arc::math::geom::Intersector;

/// Absorbs an explosion at a point and records its damage on the shield.
pub trait ExplosionShield {
    fn absorb_explosion(&mut self, config: &ForceProjector, x: f32, y: f32, damage: f32) -> bool;
}

/// Borrowed ForceProjector state used by worlds that store buildings and block state separately.
pub(crate) struct ForceShieldState<'a> {
    pub center_x: f32,
    pub center_y: f32,
    pub broken: &'a mut bool,
    pub buildup: &'a mut f32,
    pub hit: &'a mut f32,
    pub radius_scale: f32,
    pub phase_heat: f32,
}

impl ExplosionShield for ForceShieldState<'_> {
    fn absorb_explosion(&mut self, config: &ForceProjector, x: f32, y: f32, damage: f32) -> bool {
        let radius = (config.radius + self.phase_heat * config.phase_radius_boost) * self.radius_scale;
        let absorb = !*self.broken
            && Intersector::is_in_regular_polygon(
                config.sides,
                self.center_x,
                self.center_y,
                radius,
                config.shield_rotation,
                x,
                y,
            );
        if absorb {
            *self.hit = 1.0;
            *self.buildup += damage * config.crash_damage_multiplier;
        }
        absorb
    }
}
