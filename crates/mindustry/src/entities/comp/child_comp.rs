// Source: core/src/mindustry/entities/comp/ChildComp.java
use crate::{EntityId, arc::math::Vec2};

#[derive(Clone, Copy, Debug)]
pub struct ParentTransform {
    pub position: Vec2,
    pub rotation: Option<f32>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct ChildComp {
    pub parent: Option<EntityId>,
    pub rot_with_parent: bool,
    pub offset_x: f32,
    pub offset_y: f32,
    pub offset_pos: f32,
    pub offset_rot: f32,
}
impl ChildComp {
    pub fn add(&mut self, position: Vec2, rotation: f32, parent: Option<ParentTransform>) {
        if let Some(parent) = parent {
            self.offset_x = position.x - parent.position.x;
            self.offset_y = position.y - parent.position.y;
            if self.rot_with_parent {
                if let Some(parent_rotation) = parent.rotation {
                    self.offset_pos = -parent_rotation;
                    self.offset_rot = rotation - parent_rotation;
                }
            }
        }
    }
    pub fn update(&self, position: &mut Vec2, rotation: &mut f32, parent: Option<ParentTransform>) {
        if let Some(parent) = parent {
            if self.rot_with_parent {
                if let Some(parent_rotation) = parent.rotation {
                    let angle = parent_rotation + self.offset_pos;
                    let mut offset = Vec2::new(self.offset_x, self.offset_y);
                    offset.rotate(angle);
                    position.x = parent.position.x + offset.x;
                    position.y = parent.position.y + offset.y;
                    *rotation = parent_rotation + self.offset_rot;
                }
            } else {
                position.x = parent.position.x + self.offset_x;
                position.y = parent.position.y + self.offset_y;
            }
        }
    }
}
