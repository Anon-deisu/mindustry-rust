// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
use super::{Payload, PayloadConveyor, PayloadConveyorState};
use crate::{ContentId, ctype::ContentType};
#[derive(Clone, Debug)]
pub struct PayloadRouter {
    pub conveyor: PayloadConveyor,
    pub invert: bool,
}
impl PayloadRouter {
    pub fn new(mut conveyor: PayloadConveyor) -> Self {
        conveyor.block.outputs_payload = true;
        conveyor.block.output_facing = false;
        conveyor.block.configurable = true;
        conveyor.block.clear_on_double_tap = true;
        Self {
            conveyor,
            invert: false,
        }
    }
}
pub struct PayloadRouterState {
    pub conveyor: PayloadConveyorState,
    pub sorted: Option<(ContentType, ContentId)>,
    pub rec_dir: i32,
    pub matches: bool,
    pub smooth_rot: f32,
    pub control_time: f32,
}
impl PayloadRouterState {
    pub fn new(rotation: i32) -> Self {
        Self {
            conveyor: PayloadConveyorState::default(),
            sorted: None,
            rec_dir: 0,
            matches: false,
            smooth_rot: rotation as f32 * 90.0,
            control_time: -1.0,
        }
    }
    pub fn check_match(&mut self, block: &PayloadRouter) {
        self.matches = match (&self.conveyor.item, self.sorted) {
            (Some(Payload::Build(payload)), Some((ContentType::Block, id))) => {
                payload.build.block == id
            }
            (Some(Payload::Unit(payload)), Some((ContentType::Unit, id))) => {
                payload.unit.type_id == id
            }
            _ => false,
        };
        if block.invert {
            self.matches = !self.matches;
        }
    }
}
