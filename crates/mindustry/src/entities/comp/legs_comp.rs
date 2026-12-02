// Source: core/src/mindustry/entities/comp/LegsComp.java
use crate::{
    ContentId,
    arc::math::{Angles, Mathf, Rand, Vec2},
    type_::UnitType,
};
#[derive(Clone, Debug, Default)]
pub struct Leg {
    pub joint: Vec2,
    pub base: Vec2,
    pub group: i32,
    pub moving: bool,
    pub stage: f32,
}
#[derive(Clone, Debug, Default)]
pub struct LegsComp {
    pub legs: Vec<Leg>,
    pub total_length: f32,
    pub move_space: f32,
    pub base_rotation: f32,
    pub last_deep_floor: Option<ContentId>,
    pub cur_move_offset: Vec2,
}
impl LegsComp {
    pub fn default_leg_angle(&self, index: usize) -> f32 {
        self.base_rotation
            + 360.0 / self.legs.len() as f32 * index as f32
            + 360.0 / self.legs.len() as f32 / 2.0
    }
    pub fn leg_angle(&self, index: usize, def: &UnitType) -> f32 {
        if def.leg_straightness > 0.0 {
            Mathf::slerp(
                self.default_leg_angle(index),
                (if index >= self.legs.len() / 2 {
                    -90.0
                } else {
                    90.0
                }) + self.base_rotation,
                def.leg_straightness,
            )
        } else {
            self.default_leg_angle(index)
        }
    }
    pub fn leg_offset(&self, index: usize, def: &UnitType) -> Vec2 {
        let angle = self.default_leg_angle(index);
        let mut out = Vec2::new(
            Angles::trnsx(angle, def.leg_base_offset),
            Angles::trnsy(angle, def.leg_base_offset),
        );
        if def.leg_straightness > 0.0 {
            let mut straight = Vec2::new(
                Angles::trnsx(angle - self.base_rotation, def.leg_base_offset),
                Angles::trnsy(angle - self.base_rotation, def.leg_base_offset),
            );
            straight.y =
                Mathf::sign(straight.y) as f32 * def.leg_base_offset * def.leg_straight_length;
            straight.rotate(self.base_rotation);
            out.x = Mathf::lerp(out.x, straight.x, def.base_leg_straightness);
            out.y = Mathf::lerp(out.y, straight.y, def.base_leg_straightness);
        }
        out
    }
    pub fn reset(
        &mut self,
        x: f32,
        y: f32,
        rotation: f32,
        def: &UnitType,
        length: f32,
        random: &mut Rand,
    ) {
        self.legs = vec![Leg::default(); def.leg_count as usize];
        if def.lock_leg_base {
            self.base_rotation = rotation;
        }
        for index in 0..self.legs.len() {
            let angle = self.leg_angle(index, def);
            let offset = self.leg_offset(index, def);
            self.legs[index].joint = Vec2::new(
                Angles::trnsx(angle, length / 2.0) + offset.x + x,
                Angles::trnsy(angle, length / 2.0) + offset.y + y,
            );
            self.legs[index].base = Vec2::new(
                Angles::trnsx(angle, length) + offset.x + x,
                Angles::trnsy(angle, length) + offset.y + y,
            );
        }
        self.total_length = random.random_max(100.0);
    }
}
