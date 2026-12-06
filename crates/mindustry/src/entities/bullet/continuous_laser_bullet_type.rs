// Source: core/src/mindustry/entities/bullet/ContinuousLaserBulletType.java
use super::{Bullet, continuous_bullet_type::ContinuousBulletType};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    entities::damage_laser::{self, LineQueryContext},
    graphics::{DrawList, Drawf},
};

#[derive(Clone, Debug)]
pub struct ContinuousLaserBulletType {
    pub continuous_base: ContinuousBulletType,
    pub fade_time: f32,
    pub light_stroke: f32,
    pub divisions: i32,
    pub colors: Vec<Color>,
    pub stroke_from: f32,
    pub stroke_to: f32,
    pub pointy_scaling: f32,
    pub back_length: f32,
    pub front_length: f32,
    pub width: f32,
    pub osc_scl: f32,
    pub osc_mag: f32,
}

impl ContinuousLaserBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(1.0, registry)
    }
}

impl ContinuousLaserBulletType {
    pub fn new(damage: f32, registry: &crate::content::ContentRegistry) -> Self {
        let colors = vec![
            Color::rgba8888(0xec745855),
            Color::rgba8888(0xec7458aa),
            Color::rgba8888(0xff9c5aff),
            Color::WHITE,
        ];
        let mut continuous = ContinuousBulletType::new(registry);
        continuous.shake = 1.0;
        continuous.large_hit = true;
        continuous.hit_effect = "hitBeam".into();
        continuous.hit_size = 4.0;
        continuous.draw_size = 420.0;
        continuous.lifetime = 16.0;
        continuous.hit_color = colors[2];
        continuous.incend_amount = 1;
        continuous.incend_spread = 5.0;
        continuous.incend_chance = 0.4;
        continuous.light_color = Color::ORANGE;
        continuous.light_opacity = 0.7;
        continuous.damage = damage;
        Self {
            continuous_base: continuous,
            fade_time: 16.0,
            light_stroke: 40.0,
            divisions: 13,
            colors,
            stroke_from: 2.0,
            stroke_to: 0.5,
            pointy_scaling: 0.75,
            back_length: 7.0,
            front_length: 35.0,
            width: 9.0,
            osc_scl: 0.8,
            osc_mag: 1.5,
        }
    }

    pub fn fade(&self, bullet: &Bullet) -> f32 {
        Mathf::clamp(if bullet.time > bullet.lifetime - self.fade_time {
            1.0 - (bullet.time - (self.lifetime - self.fade_time)) / self.fade_time
        } else {
            1.0
        })
    }

    pub fn current_length(&self, bullet: &Bullet) -> f32 {
        self.length * self.fade(bullet)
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

    /// `real_length` is the result of find_draw_length against the live world.
    /// This draw emits the beam's light; the source drawLight override is empty.
    pub fn draw(&self, bullet: &Bullet, draw: &mut DrawList, time: f32, real_length: f32) {
        let fout = self.fade(bullet);
        let rotation = bullet.rotation();
        for (i, &color) in self.colors.iter().enumerate() {
            draw.color = color;
            draw.color.mul(1.0 + Mathf::absin(time, 1.0, 0.1));
            let color_fin = i as f32 / (self.colors.len() - 1) as f32;
            let base_stroke = Mathf::lerp(self.stroke_from, self.stroke_to, color_fin);
            let stroke =
                (self.width + Mathf::absin(time, self.osc_scl, self.osc_mag)) * fout * base_stroke;
            let ellipse_len_scl = Mathf::lerp(
                1.0 - i as f32 / self.colors.len() as f32,
                1.0,
                self.pointy_scaling,
            );
            draw.stroke = stroke;
            let line_length = (real_length - self.front_length).max(0.0);
            Self::line_angle_uncapped(draw, bullet.x, bullet.y, rotation, line_length);
            Drawf::flame_front(
                draw,
                bullet.x,
                bullet.y,
                self.divisions,
                rotation + 180.0,
                self.back_length,
                stroke / 2.0,
            );
            let mut endpoint = Vec2::ZERO;
            endpoint.trns_exact(rotation, line_length);
            Drawf::flame_front(
                draw,
                bullet.x + endpoint.x,
                bullet.y + endpoint.y,
                self.divisions,
                rotation,
                self.front_length * ellipse_len_scl,
                stroke / 2.0,
            );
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

    // Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (lineAngle/line, cap=false)
    fn line_angle_uncapped(draw: &mut DrawList, x: f32, y: f32, angle: f32, length: f32) {
        let mut vector = Vec2::ZERO;
        vector.trns(angle, length);
        let x2 = x + vector.x;
        let y2 = y + vector.y;
        let half_stroke = draw.stroke / 2.0;
        let length = Mathf::len(x2 - x, y2 - y);
        let diff_x = (x2 - x) / length * half_stroke;
        let diff_y = (y2 - y) / length * half_stroke;
        draw.quad([
            [x - diff_y, y + diff_x],
            [x + diff_y, y - diff_x],
            [x2 + diff_y, y2 - diff_x],
            [x2 - diff_y, y2 + diff_x],
        ]);
    }
}

impl std::ops::Deref for ContinuousLaserBulletType {
    type Target = ContinuousBulletType;
    fn deref(&self) -> &Self::Target {
        &self.continuous_base
    }
}

impl std::ops::DerefMut for ContinuousLaserBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.continuous_base
    }
}
