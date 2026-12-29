// Source: core/src/mindustry/entities/abilities/MoveLightningAbility.java
use super::{AbilityData, AbilityUnit, AbilityWorld, MoveEffectUnit, StatusFieldWorld};
use crate::{
    ContentId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand},
    },
    graphics::draw::{BlendMode, DrawList, RegionSource},
};

pub trait MoveLightningWorld: StatusFieldWorld {
    fn move_lightning_chance(&mut self, chance: f64) -> bool;
    fn move_lightning(
        &mut self,
        owner: &mut Self::Unit,
        team: TeamId,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    ) -> std::io::Result<()>;
    fn move_lightning_bullet(
        &mut self,
        owner: &mut Self::Unit,
        bullet: ContentId,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> std::io::Result<()>;
}
#[derive(Clone, Debug)]
pub struct MoveLightningAbility {
    pub base: AbilityData,
    pub damage: f32,
    pub chance: f32,
    pub length: i32,
    pub min_speed: f32,
    pub max_speed: f32,
    pub color: Color,
    pub y: f32,
    pub x: f32,
    pub alternate: bool,
    pub heat_region: String,
    pub bullet: Option<ContentId>,
    pub bullet_angle: f32,
    pub bullet_spread: f32,
    pub shoot_effect: String,
    pub parentize_effects: bool,
    pub shoot_sound: String,
    pub side: f32,
}
impl Default for MoveLightningAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            damage: 35.0,
            chance: 0.15,
            length: 12,
            min_speed: 0.8,
            max_speed: 1.2,
            color: Color::rgba8888(0xa9d8ffff),
            y: 0.0,
            x: 0.0,
            alternate: true,
            heat_region: "error".into(),
            bullet: None,
            bullet_angle: 0.0,
            bullet_spread: 0.0,
            shoot_effect: "sparkShoot".into(),
            parentize_effects: false,
            shoot_sound: "shootArc".into(),
            side: 1.0,
        }
    }
}
impl MoveLightningAbility {
    pub fn with_heat_region(
        damage: f32,
        length: i32,
        chance: f32,
        y: f32,
        min_speed: f32,
        max_speed: f32,
        color: Color,
        heat_region: impl Into<String>,
    ) -> Self {
        Self {
            heat_region: heat_region.into(),
            ..Self::new(damage, length, chance, y, min_speed, max_speed, color)
        }
    }
    pub fn new(
        damage: f32,
        length: i32,
        chance: f32,
        y: f32,
        min_speed: f32,
        max_speed: f32,
        color: Color,
    ) -> Self {
        Self {
            damage,
            length,
            chance,
            y,
            min_speed,
            max_speed,
            color,
            ..Self::default()
        }
    }
    fn speed_scale(&self, unit: &impl MoveEffectUnit) -> f32 {
        let (vx, vy) = unit.velocity();
        Mathf::clamp((Mathf::len(vx, vy) - self.min_speed) / (self.max_speed - self.min_speed))
    }
    pub fn update<W: MoveLightningWorld>(
        &mut self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) -> std::io::Result<()>
    where
        W::Unit: MoveEffectUnit,
    {
        let scale = self.speed_scale(unit);
        if world.move_lightning_chance((delta * self.chance * scale) as f64) {
            let (ux, uy) = unit.position();
            let x = ux + Angles::trnsx_xy(unit.rotation(), self.y, self.x * self.side);
            let y = uy + Angles::trnsy_xy(unit.rotation(), self.y, self.x * self.side);
            world.colored_effect(
                unit,
                &self.shoot_effect,
                x,
                y,
                unit.rotation(),
                self.color,
                if self.parentize_effects {
                    Some(unit.unit_ref())
                } else {
                    None
                },
                None,
            );
            world.sound(&self.shoot_sound, x, y, 1.0, 1.0);
            if self.length > 0 {
                let (vx, vy) = unit.velocity();
                let team = unit.team();
                let rotation = unit.rotation();
                world.move_lightning(
                    unit,
                    team,
                    self.color,
                    self.damage,
                    x + vx,
                    y + vy,
                    rotation,
                    self.length,
                )?;
            }
            if let Some(bullet) = self.bullet {
                let angle =
                    unit.rotation() + self.bullet_angle + world.random_signed(self.bullet_spread);
                world.move_lightning_bullet(unit, bullet, x, y, angle)?;
            }
            if self.alternate {
                self.side *= -1.0;
            }
        }
        Ok(())
    }
    pub fn draw(
        &self,
        unit: &impl MoveEffectUnit,
        random: &mut Rand,
        draw: &mut DrawList,
        regions: &impl RegionSource,
    ) {
        let scale = self.speed_scale(unit);
        let region = regions.region(&self.heat_region);
        if regions.is_found(&region) && scale > 0.00001 {
            draw.color = self.color;
            draw.color.a = scale / 2.0;
            draw.blend = BlendMode::Additive;
            let (x, y) = unit.position();
            let x = x + random.range(scale / 2.0);
            let y = y + random.range(scale / 2.0);
            draw.sprite(
                &self.heat_region,
                x,
                y,
                region.width * region.scale,
                region.height * region.scale,
                unit.rotation() - 90.0,
            );
            draw.blend = BlendMode::Normal;
        }
    }
}
