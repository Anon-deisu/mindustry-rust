// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
use super::{Payload, PayloadContent, PayloadConveyor, PayloadConveyorState};
use crate::{game::Rules, type_::UnitType, world::Block};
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

    pub fn can_sort_block(
        &self,
        base: &Block,
        block: &Block,
        visible: bool,
        banned: bool,
        environment_buildable: bool,
    ) -> bool {
        visible
            && block.size <= base.size
            && block.subclass.as_deref() != Some("CoreBlock")
            && !banned
            && environment_buildable
    }

    pub fn can_sort_unit(&self, unit: &UnitType, rules: &Rules) -> bool {
        !unit.is_hidden()
            && !rules.is_unit_banned(&unit.unlockable.content.reference())
            && unit.supports_env(rules.env)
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
                payload.unit.type_ref() == id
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
