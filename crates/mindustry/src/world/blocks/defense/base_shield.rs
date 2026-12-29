// Source: core/src/mindustry/world/blocks/defense/BaseShield.java
use super::{force_projector::ShieldBulletSnapshot, lerp_delta, read_f32};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    entities::{entity_pool::EntityHandle, unit_ref::UnitRef},
    graphics::{
        draw::{DrawList, Primitive},
        layer::Layer,
    },
    world::{Block, Building},
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct BaseShield {
    pub radius: f32,
    pub sides: i32,
    pub shield_color: Option<Color>,
}
impl BaseShield {
    pub fn new(block: &mut Block) -> Self {
        block.has_power = true;
        block.update = true;
        block.solid = true;
        block.rebuildable = false;
        block.allowed_in_payloads = false;
        Self {
            radius: 200.0,
            sides: 24,
            shield_color: None,
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        block.clip_size = Mathf::max(block.clip_size, block.size as f32 * 8.0 + self.radius * 2.0);
    }
}
#[derive(Clone, Debug)]
pub struct BaseShieldUnit {
    pub x: f32,
    pub y: f32,
    pub hit_size: f32,
}
pub trait BaseShieldContext {
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityHandle>;
    fn bullet(&self, reference: &EntityHandle) -> ShieldBulletSnapshot;
    fn absorb_bullet(&mut self, reference: &EntityHandle, source: &mut Building) -> std::io::Result<()>;
    /// Enemy team-tree rectangle query in source order; radial inclusion is evaluated live.
    fn nearby_enemies(&self, team: TeamId, x: f32, y: f32, range: f32) -> Vec<UnitRef>;
    fn unit(&self, reference: &UnitRef) -> BaseShieldUnit;
    fn kill_unit(&mut self, unit: &UnitRef) -> std::io::Result<()>;
    /// Calls Unit.move after zeroing velocity, preserving the entity's collision rules.
    fn repel_unit(&mut self, unit: &UnitRef, dx: f32, dy: f32);
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool;
    fn circle_spark(&mut self, unit: &UnitRef, team: TeamId);
}
#[derive(Clone, Debug, Default)]
pub struct BaseShieldBuild {
    pub broken: bool,
    pub hit: f32,
    pub smooth_radius: f32,
}
impl BaseShieldBuild {
    pub fn radius(&self) -> f32 {
        self.smooth_radius
    }
    pub fn in_fog_to(&self, _viewer: TeamId) -> bool {
        false
    }
    pub fn update_tile(
        &mut self,
        building: &mut Building,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
        context: &mut impl BaseShieldContext,
    ) -> std::io::Result<()> {
        self.smooth_radius = lerp_delta(
            self.smooth_radius,
            definition.with_base_shield(|config| config.radius) * building.efficiency,
            0.05,
            delta,
        );
        let radius = self.radius();
        if radius > 1.0 {
            for reference in context.bullets_in_rect(
                building.x - radius,
                building.y - radius,
                radius * 2.0,
                radius * 2.0,
            ) {
                let bullet = context.bullet(&reference);
                if bullet.team != building.team
                    && bullet.absorbable
                    && (bullet.x - building.x).powi(2) + (bullet.y - building.y).powi(2)
                        < radius * radius
                {
                    context.absorb_bullet(&reference, building)?;
                }
            }
            for reference in
                context.nearby_enemies(building.team, building.x, building.y, radius + 10.0)
            {
                let unit = context.unit(&reference);
                let mut offset = Vec2::new(unit.x - building.x, unit.y - building.y);
                if offset.len2() >= (radius + 10.0 + unit.hit_size / 2.0).powi(2) {
                    continue;
                }
                let distance = offset.len();
                let overlap = unit.hit_size / 2.0 + radius - distance;
                if overlap > 0.0 {
                    if overlap > unit.hit_size * 1.5 {
                        context.kill_unit(&reference)?;
                    } else {
                        offset.set_length(overlap + 0.01);
                        context.repel_unit(&reference, offset.x, offset.y);
                        // BaseShield scales the float argument before chanceDelta applies delta again.
                        if context.chance_delta((0.12_f32 * delta) as f64, delta) {
                            context.circle_spark(&reference, building.team);
                        }
                    }
                }
            }
        }
        Ok(())
    }
    pub fn draw_shield(
        &self,
        building: &Building,
        block: &BaseShield,
        team_color: Color,
        animate: bool,
        draw: &mut DrawList,
    ) {
        if !self.broken {
            draw.z = Layer::SHIELDS;
            draw.color = block.shield_color.unwrap_or(team_color);
            draw.color.lerp(Color::WHITE, self.hit.clamp(0.0, 1.0));
            let points: Vec<_> = (0..block.sides)
                .map(|i| {
                    let angle = (360.0 / block.sides as f32 * i as f32).to_radians();
                    [
                        building.x + angle.cos() * self.radius(),
                        building.y + angle.sin() * self.radius(),
                    ]
                })
                .collect();
            if animate {
                draw.push(Primitive::Polygon(points));
            } else {
                draw.color.a = 0.09 + (0.08 * self.hit).clamp(0.0, 1.0);
                draw.push(Primitive::Polygon(points.clone()));
                draw.color.a = 1.0;
                draw.push(Primitive::Polyline {
                    points,
                    stroke: 1.5,
                    closed: true,
                });
            }
        }
        draw.reset();
    }
    pub fn draw_select(
        &self,
        building: &Building,
        block: &BaseShield,
        team_color: Color,
        draw: &mut DrawList,
    ) {
        crate::graphics::Drawf::dash_circle(draw, building.x, building.y, block.radius, team_color);
    }
    pub fn version(&self) -> u8 {
        1
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        let mut output = crate::io::data::Writes::new(write);
        output.write_f32(self.smooth_radius)?;
        output.write_bool(self.broken)
    }
    pub fn read_state(&mut self, read: &mut impl Read, revision: i8) -> std::io::Result<()> {
        if revision >= 1 {
            self.smooth_radius = read_f32(read)?;
            let mut byte = [0];
            read.read_exact(&mut byte)?;
            self.broken = byte[0] != 0;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Definition, blocks::defense::runtime::DefenseBlock};

    #[derive(Default)]
    struct ShieldProbe {
        repelled: usize,
        probabilities: Vec<f64>,
    }

    impl BaseShieldContext for ShieldProbe {
        fn bullets_in_rect(&self, _: f32, _: f32, _: f32, _: f32) -> Vec<EntityHandle> {
            Vec::new()
        }
        fn bullet(&self, _: &EntityHandle) -> ShieldBulletSnapshot {
            unreachable!()
        }
        fn absorb_bullet(&mut self, _: &EntityHandle, _: &mut Building) -> std::io::Result<()> {
            unreachable!()
        }
        fn nearby_enemies(&self, _: TeamId, _: f32, _: f32, _: f32) -> Vec<UnitRef> {
            vec![UnitRef::new(1, 1)]
        }
        fn unit(&self, _: &UnitRef) -> BaseShieldUnit {
            BaseShieldUnit {
                x: 200.0,
                y: 0.0,
                hit_size: 8.0,
            }
        }
        fn kill_unit(&mut self, _: &UnitRef) -> std::io::Result<()> {
            unreachable!()
        }
        fn repel_unit(&mut self, _: &UnitRef, dx: f32, dy: f32) {
            assert!((dx - 4.01).abs() < 0.00001 && dy == 0.0);
            self.repelled += 1;
        }
        fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
            assert_eq!(self.repelled, self.probabilities.len() + 1);
            self.probabilities.push(chance * delta as f64);
            false
        }
        fn circle_spark(&mut self, _: &UnitRef, _: TeamId) {
            unreachable!()
        }
    }

    #[test]
    fn repelling_an_enemy_scales_spark_chance_before_chance_delta() {
        let mut block = Block::new(0, "base-shield");
        let shield = BaseShield::new(&mut block);
        let mut state = BaseShieldBuild {
            smooth_radius: shield.radius,
            ..Default::default()
        };
        let definition = Definition::new(block.reference(), DefenseBlock::BaseShield(shield));
        let mut building = Building::new(&block, 1, (0, 0), 0);
        building.efficiency = 1.0;
        let mut probe = ShieldProbe::default();
        for delta in [0.5, 2.0] {
            state
                .update_tile(&building, &definition, delta, &mut probe)
                .unwrap();
        }
        assert_eq!(probe.probabilities, [0.03_f32 as f64, 0.48_f32 as f64]);
    }
}
