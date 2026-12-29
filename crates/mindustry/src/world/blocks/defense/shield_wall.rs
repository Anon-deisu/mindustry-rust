// Source: core/src/mindustry/world/blocks/defense/ShieldWall.java
use super::{Wall, WallBuild, lerp_delta, read_f32};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::{
        Drawf,
        draw::{DrawList, TextureRegion},
        drawf::line_poly,
        layer::Layer,
    },
    world::Block,
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct ShieldWall {
    pub wall: Wall,
    pub shield_health: f32,
    pub break_cooldown: f32,
    pub regen_speed: f32,
    pub glow_color: Color,
    pub glow_mag: f32,
    pub glow_scl: f32,
}
impl ShieldWall {
    pub fn new(block: &mut Block) -> Self {
        let wall = Wall::new(block);
        block.update = true;
        Self {
            wall,
            shield_health: 900.0,
            break_cooldown: 600.0,
            regen_speed: 2.0,
            glow_color: Color::new(1.0, 117.0 / 255.0, 49.0 / 255.0, 0.5),
            glow_mag: 0.6,
            glow_scl: 8.0,
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        self.wall.init(block);
        block.draw_dynamic = true;
    }
}

pub struct ShieldWallBuild {
    pub wall: WallBuild,
    pub shield: f32,
    pub shield_radius: f32,
    pub break_timer: f32,
}
impl ShieldWallBuild {
    pub fn new(wall: WallBuild, block: &ShieldWall) -> Self {
        Self {
            wall,
            shield: block.shield_health,
            shield_radius: 0.0,
            break_timer: 0.0,
        }
    }
    pub fn broken(&self, can_consume: bool) -> bool {
        self.break_timer > 0.0 || !can_consume
    }
    pub fn update_tile(&mut self, block: &ShieldWall, delta: f32, can_consume: bool) {
        if self.break_timer > 0.0 {
            self.break_timer -= delta;
        } else {
            self.shield = Mathf::clamp_range(
                self.shield + block.regen_speed * self.wall.base.edelta(delta),
                0.0,
                block.shield_health,
            );
        }
        if self.wall.hit > 0.0 {
            self.wall.hit = Mathf::max(self.wall.hit - delta / 10.0, 0.0);
        }
        self.shield_radius = lerp_delta(
            self.shield_radius,
            if self.broken(can_consume) { 0.0 } else { 1.0 },
            0.12,
            delta,
        );
    }
    pub fn picked_up(&mut self) {
        self.shield_radius = 0.0;
    }
    pub fn draw(
        &self,
        block: &ShieldWall,
        base: &Block,
        glow: &TextureRegion,
        team_color: Color,
        time: f32,
        animate: bool,
        draw: &mut DrawList,
    ) {
        Self::draw_fields(
            &self.wall.base,
            block,
            base,
            self.wall.hit,
            self.shield_radius,
            glow,
            team_color,
            time,
            animate,
            draw,
        );
    }
    pub fn draw_fields(
        building: &crate::world::Building,
        block: &ShieldWall,
        base: &Block,
        hit: f32,
        shield_radius: f32,
        glow: &TextureRegion,
        team_color: Color,
        time: f32,
        animate: bool,
        draw: &mut DrawList,
    ) {
        if shield_radius > 0.0 {
            let radius = shield_radius * 8.0 * base.size as f32 / 2.0;
            let (x, y) = (building.x, building.y);
            draw.z = Layer::SHIELDS;
            draw.color = team_color;
            draw.color.lerp(Color::WHITE, Mathf::clamp(hit));
            if !animate {
                draw.stroke = 1.5;
                draw.color.a = 0.09 + Mathf::clamp(0.08 * hit);
            }
            draw.rect(x - radius, y - radius, radius * 2.0, radius * 2.0);
            if !animate {
                draw.color.a = 1.0;
                line_poly(draw, x, y, 4, radius, 45.0);
            }
            draw.reset();
            Drawf::additive(
                draw,
                glow,
                block.glow_color,
                (1.0 - block.glow_mag + Mathf::absin(time, block.glow_scl, block.glow_mag))
                    * shield_radius,
                x,
                y,
                0.0,
                Layer::BLOCK_ADDITIVE,
            );
        }
    }
    /// Returns the residual damage for the inherited Building::damage path.
    pub fn absorb_damage(&mut self, block: &ShieldWall, damage: f32, can_consume: bool) -> f32 {
        Self::absorb_damage_fields(
            block, damage, can_consume, &mut self.shield, &mut self.wall.hit, &mut self.break_timer,
        )
    }
    pub(super) fn absorb_damage_fields(
        block: &ShieldWall,
        damage: f32,
        can_consume: bool,
        shield: &mut f32,
        hit: &mut f32,
        break_timer: &mut f32,
    ) -> f32 {
        let taken = if *break_timer > 0.0 || !can_consume {
            0.0
        } else {
            Mathf::min(*shield, damage)
        };
        *shield -= taken;
        if taken > 0.0 {
            *hit = 1.0;
        }
        if *shield <= 0.00001 && taken > 0.0 {
            *break_timer = block.break_cooldown;
        }
        damage - taken
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.shield.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        self.shield = read_f32(read)?;
        if self.shield > 0.0 {
            self.shield_radius = 1.0;
        }
        Ok(())
    }
}
