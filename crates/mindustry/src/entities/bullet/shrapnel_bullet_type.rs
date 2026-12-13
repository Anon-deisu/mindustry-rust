// Source: core/src/mindustry/entities/bullet/ShrapnelBulletType.java
use super::{Bullet, BulletType};
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    entities::damage_laser::{self, LineDamageContext},
    graphics::{DrawList, Drawf, Pal},
};

#[derive(Clone, Debug)]
pub struct ShrapnelBulletType {
    pub base: BulletType,
    pub length: f32,
    pub width: f32,
    pub from_color: Color,
    pub to_color: Color,
    pub hit_large: bool,
    pub serrations: i32,
    pub serration_len_scl: f32,
    pub serration_width: f32,
    pub serration_spacing: f32,
    pub serration_space_offset: f32,
    pub serration_fade_offset: f32,
}

impl ShrapnelBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new(registry)
    }
}

impl ShrapnelBulletType {
    pub fn new(registry: &crate::content::ContentRegistry) -> Self {
        let mut base = BulletType::with_defaults(registry);
        base.speed = 0.0;
        base.hit_effect = "hitLancer".into();
        base.shoot_effect = "lightningShoot".into();
        base.smoke_effect = "lightningShoot".into();
        base.lifetime = 10.0;
        base.despawn_effect = "none".into();
        base.keep_velocity = false;
        base.collides = false;
        base.pierce = true;
        base.hittable = false;
        base.absorbable = false;
        base.light_opacity = 0.6;
        Self {
            base,
            length: 100.0,
            width: 20.0,
            from_color: Color::WHITE,
            to_color: Pal::LANCER_LASER,
            hit_large: false,
            serrations: 7,
            serration_len_scl: 10.0,
            serration_width: 4.0,
            serration_spacing: 8.0,
            serration_space_offset: 80.0,
            serration_fade_offset: 0.5,
        }
    }

    /// BulletDefinition calls BulletType.init before this subclass initialization.
    pub fn initialize(&mut self) {
        self.base.draw_size = self.base.draw_size.max(self.length * 2.0);
        self.base.range = self.calculate_range();
    }

    pub fn calculate_range(&self) -> f32 {
        self.length.max(self.base.max_range)
    }

    /// The runtime calls BulletType.init(Bullet) before this subclass body.
    pub fn collide_after_base_init(
        &self,
        bullet: &mut Bullet,
        context: &mut impl LineDamageContext,
    ) -> std::io::Result<()> {
        damage_laser::collide_laser(
            context,
            bullet,
            &self.base,
            self.length,
            self.hit_large,
            self.base.laser_absorb,
            self.base.pierce_cap,
        )?;
        Ok(())
    }

    pub fn draw(&self, bullet: &Bullet, draw: &mut DrawList) {
        let real_length = bullet.fdata;
        let rotation = bullet.rotation();
        let fout = 1.0 - bullet.fin();
        draw.color = self.from_color;
        draw.color.lerp(self.to_color, bullet.fin());
        for i in 0..(self.serrations as f32 * real_length / self.length) as i32 {
            let mut offset = Vec2::ZERO;
            offset.trns(rotation, i as f32 * self.serration_spacing);
            let serration_length = Mathf::clamp(fout - self.serration_fade_offset)
                * (self.serration_space_offset - i as f32 * self.serration_len_scl);
            Drawf::tri(
                draw,
                bullet.x + offset.x,
                bullet.y + offset.y,
                self.serration_width,
                serration_length,
                bullet.rotation() + 90.0,
            );
            Drawf::tri(
                draw,
                bullet.x + offset.x,
                bullet.y + offset.y,
                self.serration_width,
                serration_length,
                bullet.rotation() - 90.0,
            );
        }
        Drawf::tri(
            draw,
            bullet.x,
            bullet.y,
            self.width * fout,
            real_length + 4.0,
            bullet.rotation(),
        );
        Drawf::tri(
            draw,
            bullet.x,
            bullet.y,
            self.width * fout,
            10.0,
            bullet.rotation() + 180.0,
        );
        draw.reset();
        Drawf::light_line(
            draw,
            bullet.x,
            bullet.y,
            bullet.x + Angles::trnsx(rotation, real_length),
            bullet.y + Angles::trnsy(rotation, real_length),
            self.width * 2.5 * fout,
            self.to_color,
            self.base.light_opacity,
        );
    }
}

impl std::ops::Deref for ShrapnelBulletType {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl std::ops::DerefMut for ShrapnelBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}
