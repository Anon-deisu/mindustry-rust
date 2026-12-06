// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
use super::PayloadRef;
use crate::{
    arc::math::{Mathf, Vec2},
    core::World,
    entities::{Unit, UnitWorld},
    world::{
        meta::{env, BlockGroup},
        Block, Building, TILE_SIZE,
    },
};

#[derive(Clone, Debug)]
pub struct PayloadConveyor {
    pub move_time: f32,
    pub move_force: f32,
    pub interp: fn(f32) -> f32,
    pub payload_limit: f32,
    pub push_units: bool,
}
impl PayloadConveyor {
    pub fn new(block: &mut Block) -> Self {
        block.group = BlockGroup::Payloads;
        block.size = 3;
        block.rotate = true;
        block.update = true;
        block.outputs_payload = true;
        block.accepts_unit_payloads = true;
        block.priority = -1.0;
        block.env_enabled |= env::SPACE | env::UNDERWATER;
        block.sync = true;
        block.under_bullets = true;
        Self {
            move_time: 45.0,
            move_force: 201.0,
            interp: |value| {
                if value <= 0.5 {
                    (value * 2.0).powi(5) / 2.0
                } else {
                    ((value - 1.0) * 2.0).powi(5) / 2.0 + 1.0
                }
            },
            payload_limit: 3.0,
            push_units: true,
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        block.clip_size = block.clip_size.max(block.size as f32 * TILE_SIZE * 2.1);
    }
}
pub struct PayloadConveyorState {
    pub item: Option<PayloadRef>,
    pub progress: f32,
    pub item_rotation: f32,
    pub animation: f32,
    pub cur_interp: f32,
    pub last_interp: f32,
    pub next: Option<crate::world::BuildingRef>,
    pub blocked: bool,
    pub step: i32,
    pub step_accepted: i32,
}
impl Default for PayloadConveyorState {
    fn default() -> Self {
        Self {
            item: None,
            progress: 0.0,
            item_rotation: 0.0,
            animation: 0.0,
            cur_interp: 0.0,
            last_interp: 0.0,
            next: None,
            blocked: false,
            step: -1,
            step_accepted: -1,
        }
    }
}
impl PayloadConveyorState {
    pub fn unit_movement(
        &self,
        block: &PayloadConveyor,
        building: &Building,
        base: &Block,
        mass: f32,
    ) -> Option<Vec2> {
        if !block.push_units || !building.enabled || self.last_interp == 0.0 {
            return None;
        }
        let delta = (self.cur_interp - self.last_interp) * base.size as f32 * TILE_SIZE;
        let mut movement = Vec2::ZERO;
        movement
            .trns(building.rotation as f32 * 90.0, delta * block.move_force)
            .scl(1.0 / mass.max(201.0));
        Some(movement)
    }
    pub fn cur_step(block: &PayloadConveyor, time: f32) -> i32 {
        (time / block.move_time) as i32
    }
    pub fn fract(&self, block: &PayloadConveyor) -> f32 {
        (block.interp)(self.progress / block.move_time)
    }
    pub fn accept_payload(
        &self,
        block: &PayloadConveyor,
        building: &Building,
        source_is_self: bool,
        payload: &PayloadRef,
        world: &World,
        units: &UnitWorld,
        detached_unit: Option<&Unit>,
    ) -> bool {
        self.item.is_none()
            && payload.fits_with_detached(block.payload_limit, world, units, detached_unit, Some(building))
            && (source_is_self || (building.enabled && self.progress <= 5.0))
    }
    /// The caller applies payload_transform through PayloadRef.set after this field phase.
    pub fn handle_payload_fields(
        &mut self,
        block: &PayloadConveyor,
        building: &Building,
        base: &Block,
        source_is_self: bool,
        source_position: (f32, f32),
        payload: PayloadRef,
        time: f32,
    ) {
        self.item = Some(payload);
        self.step_accepted = Self::cur_step(block, time);
        self.item_rotation = if source_is_self {
            building.rotation as f32 * 90.0
        } else {
            Mathf::angle(
                building.x - source_position.0,
                building.y - source_position.1,
            )
        };
        self.animation = 0.0;
    }
    /// Update conveyor animation and expose the immediately following Payload.set arguments.
    pub fn payload_transform(
        &mut self,
        block: &PayloadConveyor,
        building: &Building,
        base: &Block,
    ) -> Option<(PayloadRef, f32, f32, f32)> {
        let fraction = self.fract(block);
        if self.item.is_some() {
            if self.animation > fraction {
                self.animation += (0.8 - self.animation) * 0.15;
            }
            self.animation = self.animation.max(fraction);
            let fraction = self.animation;
            let rotation = Mathf::slerp(
                self.item_rotation,
                building.rotation as f32 * 90.0,
                fraction,
            );
            let (angle, distance) = if fraction < 0.5 {
                (
                    self.item_rotation + 180.0,
                    (0.5 - fraction) * TILE_SIZE * base.size as f32,
                )
            } else {
                (
                    building.rotation as f32 * 90.0,
                    (fraction - 0.5) * TILE_SIZE * base.size as f32,
                )
            };
            Some((
                self.item.as_ref().unwrap().clone(),
                building.x + Mathf::cos_deg(angle) * distance,
                building.y + Mathf::sin_deg(angle) * distance,
                rotation,
            ))
        } else {
            None
        }
    }
}
