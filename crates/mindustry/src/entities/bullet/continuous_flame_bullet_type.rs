// Source: core/src/mindustry/entities/bullet/ContinuousFlameBulletType.java
use super::{Bullet, continuous_bullet_type::ContinuousBulletType};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    entities::damage_laser::{self, LineQueryContext},
    graphics::{DrawList, Drawf, layer::Layer},
};

#[derive(Clone, Debug)]
pub struct ContinuousFlameBulletType {
    pub continuous_base: ContinuousBulletType,
    pub light_stroke: f32,
    pub width: f32,
    pub osc_scl: f32,
    pub osc_mag: f32,
    pub divisions: i32,
    pub draw_flare: bool,
    pub flare_color: Color,
    pub flare_width: f32,
    pub flare_inner_scl: f32,
    pub flare_length: f32,
    pub flare_inner_len_scl: f32,
    pub flare_layer: f32,
    pub flare_rot_speed: f32,
    pub rotate_flare: bool,
    pub length_interp: fn(f32) -> f32,
    pub length_width_pans: Vec<f32>,
    pub colors: Vec<Color>,
}

impl ContinuousFlameBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, registry)
    }
}

impl ContinuousFlameBulletType {
    pub fn new(damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        let colors = vec![
            Color {
                a: 0.55,
                ..Color::rgba8888(0xeb7abeff)
            },
            Color {
                a: 0.7,
                ..Color::rgba8888(0xe189f5ff)
            },
            Color {
                a: 0.8,
                ..Color::rgba8888(0x907ef7ff)
            },
            Color::rgba8888(0x91a4ffff),
            Color::WHITE,
        ];
        let mut continuous = ContinuousBulletType::new(registry);
        continuous.optimal_life_fract = 0.5;
        continuous.length = 120.0;
        continuous.hit_effect = "hitFlameBeam".into();
        continuous.hit_size = 4.0;
        continuous.draw_size = 420.0;
        continuous.lifetime = 16.0;
        continuous.hit_color = Color {
            a: 1.0,
            ..colors[1]
        };
        continuous.light_color = continuous.hit_color;
        continuous.light_opacity = 0.7;
        continuous.laser_absorb = false;
        continuous.ammo_multiplier = 1.0;
        continuous.pierce_armor = true;
        continuous.damage = damage;
        Self {
            continuous_base: continuous,
            light_stroke: 40.0,
            width: 3.7,
            osc_scl: 1.2,
            osc_mag: 0.02,
            divisions: 25,
            draw_flare: true,
            flare_color: Color::rgba8888(0xe189f5ff),
            flare_width: 3.0,
            flare_inner_scl: 0.5,
            flare_length: 40.0,
            flare_inner_len_scl: 0.5,
            flare_layer: Layer::BULLET - 0.0001,
            flare_rot_speed: 1.2,
            rotate_flare: false,
            length_interp: Mathf::slope,
            length_width_pans: vec![
                1.12, 1.3, 0.32, 1.0, 1.0, 0.3, 0.8, 0.9, 0.2, 0.5, 0.8, 0.15, 0.25, 0.7, 0.1,
            ],
            colors,
        }
    }

    pub fn current_length(&self, bullet: &Bullet) -> f32 {
        self.length * (self.length_interp)(bullet.fin())
    }

    pub fn find_draw_length(&self, bullet: &Bullet, context: &mut impl LineQueryContext) -> f32 {
        damage_laser::find_length(
            context,
            bullet,
            &self.continuous_base.base,
            self.current_length(bullet),
            self.laser_absorb,
            self.pierce_cap,
        )
    }

    /// `real_length` comes from find_draw_length against the live world.
    /// The light is emitted here, not by BulletType.drawLight.
    pub fn draw(&self, bullet: &Bullet, draw: &mut DrawList, time: f32, real_length: f32) {
        let mult = (self.length_interp)(bullet.fin());
        let sin = Mathf::sin_scaled(time, self.osc_scl, self.osc_mag);
        for (i, &color) in self.colors.iter().enumerate() {
            draw.color = color;
            draw.color.mul(0.9).mul(1.0 + Mathf::absin(time, 1.0, 0.1));
            Drawf::flame(
                draw,
                bullet.x,
                bullet.y,
                self.divisions,
                bullet.rotation(),
                real_length * self.length_width_pans[i * 3] * (1.0 - sin),
                self.width * self.length_width_pans[i * 3 + 1] * mult * (1.0 + sin),
                self.length_width_pans[i * 3 + 2],
            );
        }
        if self.draw_flare {
            draw.color = self.flare_color;
            draw.z = self.flare_layer;
            let angle = time * self.flare_rot_speed
                + if self.rotate_flare {
                    bullet.rotation()
                } else {
                    0.0
                };
            for i in 0..4 {
                Drawf::tri(
                    draw,
                    bullet.x,
                    bullet.y,
                    self.flare_width,
                    self.flare_length * (mult + sin),
                    i as f32 * 90.0 + 45.0 + angle,
                );
            }
            draw.color = Color::WHITE;
            for i in 0..4 {
                Drawf::tri(
                    draw,
                    bullet.x,
                    bullet.y,
                    self.flare_width * self.flare_inner_scl,
                    self.flare_length * self.flare_inner_len_scl * (mult + sin),
                    i as f32 * 90.0 + 45.0 + angle,
                );
            }
        }
        let mut endpoint = Vec2::ZERO;
        endpoint.trns(bullet.rotation(), real_length * 1.1);
        Drawf::light_line(
            draw,
            bullet.x,
            bullet.y,
            bullet.x + endpoint.x,
            bullet.y + endpoint.y,
            self.light_stroke,
            self.light_color,
            self.light_opacity,
        );
        draw.reset();
    }
}

impl std::ops::Deref for ContinuousFlameBulletType {
    type Target = ContinuousBulletType;
    fn deref(&self) -> &Self::Target {
        &self.continuous_base
    }
}

impl std::ops::DerefMut for ContinuousFlameBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.continuous_base
    }
}
