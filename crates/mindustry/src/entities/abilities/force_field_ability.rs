// Source: core/src/mindustry/entities/abilities/ForceFieldAbility.java
use super::{Ability, AbilityData, AbilityUnit, AbilityWorld, ShieldEffectData};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, geom::Intersector},
    },
    graphics::{
        draw::{DrawList, Primitive},
        layer::Layer,
    },
};

#[derive(Clone, Debug)]
pub struct ForceFieldAbility {
    pub base: AbilityData,
    pub radius: f32,
    pub regen: f32,
    pub max: f32,
    pub cooldown: f32,
    pub sides: i32,
    pub rotation: f32,
    pub break_sound: String,
    pub hit_sound: String,
    pub hit_sound_volume: f32,
    pub radius_scale: f32,
    pub alpha: f32,
    pub was_broken: bool,
}
impl Default for ForceFieldAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            radius: 60.0,
            regen: 0.1,
            max: 200.0,
            cooldown: 60.0 * 5.0,
            sides: 6,
            rotation: 0.0,
            break_sound: "shieldBreakSmall".into(),
            hit_sound: "shieldHit".into(),
            hit_sound_volume: 0.12,
            radius_scale: 0.0,
            alpha: 0.0,
            was_broken: true,
        }
    }
}
impl ForceFieldAbility {
    fn exchange_active<W: AbilityWorld>(&mut self, unit: &mut W::Unit, world: &W) {
        let Ability::ForceField(field) = world.active_ability(unit) else {
            unreachable!()
        };
        std::mem::swap(field, self);
    }
    pub fn new(radius: f32, regen: f32, max: f32, cooldown: f32) -> Self {
        Self {
            radius,
            regen,
            max,
            cooldown,
            ..Self::default()
        }
    }
    pub fn with_polygon(
        radius: f32,
        regen: f32,
        max: f32,
        cooldown: f32,
        sides: i32,
        rotation: f32,
    ) -> Self {
        Self {
            radius,
            regen,
            max,
            cooldown,
            sides,
            rotation,
            ..Self::default()
        }
    }
    pub fn created(&self, unit: &mut impl AbilityUnit, _world: &impl AbilityWorld) {
        // ForceFieldAbility.created uses the configured maximum directly. The
        // campaign unit-health rule only scales damage received by the shield;
        // it does not scale the stored shield capacity (unlike ShieldArc).
        unit.set_shield(self.max);
    }
    pub fn update<W: AbilityWorld>(
        &mut self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) -> std::io::Result<()> {
        let (x, y) = unit.position();
        if unit.shield() <= 0.0 && !self.was_broken {
            unit.set_shield(unit.shield() - self.cooldown * self.regen);
            world.colored_effect(
                unit,
                "shieldBreak",
                x,
                y,
                self.radius,
                world.unit_shield_color(unit),
                None,
                Some(ShieldEffectData::ForceField {
                    sides: self.sides,
                    rotation: self.rotation,
                }),
            );
            world.sound(&self.break_sound, x, y, 1.0, 1.0);
        }
        if unit.shield() < self.max {
            unit.set_shield(unit.shield() + delta * self.regen);
        }
        self.was_broken = unit.shield() <= 0.0;
        self.alpha = (self.alpha - delta / 10.0).max(0.0);
        if unit.shield() > 0.0 {
            self.radius_scale = Mathf::lerp_delta(self.radius_scale, 1.0, 0.06, delta);
            let radius = self.radius_scale * self.radius;
            for handle in world.bullets_in_rect(x - radius, y - radius, radius * 2.0, radius * 2.0)
            {
                let bullet = world.shield_bullet(&handle);
                if bullet.team != unit.team()
                    && bullet.absorbable
                    && Intersector::is_in_regular_polygon(
                        self.sides,
                        x,
                        y,
                        radius,
                        self.rotation,
                        bullet.x,
                        bullet.y,
                    )
                    && unit.shield() > 0.0
                {
                    // Bullet removal may synchronously run UnitComp.destroy.
                    self.exchange_active(unit, world);
                    let result = world.absorb_bullet(unit, &handle);
                    self.exchange_active(unit, world);
                    result?;
                    let bullet = world.shield_bullet(&handle);
                    world.effect(unit, "absorb", bullet.x, bullet.y, 0.0, None);
                    let pitch = 1.0 + world.random_signed(0.1);
                    world.sound(
                        &self.hit_sound,
                        bullet.x,
                        bullet.y,
                        pitch,
                        self.hit_sound_volume,
                    );
                    let damage = bullet.shield_damage / world.unit_health_multiplier(unit.team());
                    unit.set_shield(unit.shield() - damage);
                    self.alpha = 1.0;
                }
            }
        } else {
            self.radius_scale = 0.0;
        }
        Ok(())
    }
    pub fn death<W: AbilityWorld>(&self, unit: &W::Unit, world: &mut W) {
        if unit.shield() > 0.0 && !self.was_broken {
            let (x, y) = unit.position();
            world.colored_effect(
                unit,
                "shieldBreak",
                x,
                y,
                self.radius,
                world.unit_shield_color(unit),
                None,
                // Death passes the boxed side count, not the ability used on cooldown.
                Some(ShieldEffectData::Integer(self.sides)),
            );
            world.sound(&self.break_sound, x, y, 1.0, 1.0);
        }
    }
    pub fn shield_fraction(&self, unit: &impl AbilityUnit, _world: &impl AbilityWorld) -> f32 {
        unit.shield() / self.max
    }
    pub fn draw(
        &self,
        unit: &impl AbilityUnit,
        draw: &mut DrawList,
        animate: bool,
        shield_color: Color,
    ) {
        if unit.shield() > 0.0 {
            let (x, y) = unit.position();
            draw.color = shield_color;
            draw.color.lerp(Color::WHITE, Mathf::clamp(self.alpha));
            let points = |radius: f32| {
                (0..self.sides)
                    .map(|i| {
                        let angle = i as f32 * 360.0 / self.sides as f32 + self.rotation;
                        [
                            x + Mathf::cos_deg(angle) * radius,
                            y + Mathf::sin_deg(angle) * radius,
                        ]
                    })
                    .collect::<Vec<_>>()
            };
            if animate {
                draw.z = Layer::SHIELDS + 0.001 * self.alpha;
                draw.push(Primitive::Polygon(points(self.radius_scale * self.radius)));
            } else {
                draw.z = Layer::SHIELDS;
                draw.stroke = 1.5;
                draw.color.a = 0.09;
                draw.push(Primitive::Polygon(points(self.radius)));
                draw.color.a = 1.0;
                let half = draw.stroke / 2.0 / Mathf::cos_deg(180.0 / self.sides as f32);
                let inside = points(self.radius - half);
                let outside = points(self.radius + half);
                for i in 0..self.sides as usize {
                    let next = (i + 1) % self.sides as usize;
                    draw.quad([inside[i], inside[next], outside[next], outside[i]]);
                }
            }
        }
    }
}
