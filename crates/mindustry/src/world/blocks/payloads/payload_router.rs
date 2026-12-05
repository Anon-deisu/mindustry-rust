// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
use super::{Payload, PayloadContent, PayloadConveyor, PayloadConveyorState};
#[derive(Clone, Debug)]
pub struct PayloadRouter {
    pub conveyor: PayloadConveyor,
    pub invert: bool,
}
impl PayloadRouter {
    pub fn new(block: &mut crate::world::Block) -> Self {
        let conveyor = PayloadConveyor::new(block);
        block.outputs_payload = true;
        block.output_facing = false;
        block.configurable = true;
        block.clear_on_double_tap = true;
        Self {
            conveyor,
            invert: false,
        }
    }
}
pub struct PayloadRouterState {
    pub conveyor: PayloadConveyorState,
    pub sorted: Option<PayloadContent>,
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
        self.matches = match (&self.conveyor.item, &self.sorted) {
            (Some(Payload::Build(payload)), Some(PayloadContent::Block(reference))) => {
                &payload.build.block == reference
            }
            (Some(Payload::Unit(payload)), Some(PayloadContent::Unit(id))) => {
                payload.unit.type_id == *id
            }
            _ => false,
        };
        if block.invert {
            self.matches = !self.matches;
        }
    }
    pub fn control_rotation(&mut self, building: &mut crate::world::Building, value: f64) -> bool {
        let previous = building.rotation;
        building.rotation = (value as i32).rem_euclid(4);
        self.control_time = 60.0 * 6.0;
        previous != building.rotation
    }
}
