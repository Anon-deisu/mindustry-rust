// Source: core/src/mindustry/world/blocks/power/Battery.java
use crate::{
    arc::{graphics::Color, math::Mathf},
    world::{
        Block, Building,
        draw::{DrawDefault, DrawPower, Drawer},
        meta::{BlockFlag, BlockStatus},
    },
};
#[derive(Clone, Debug)]
pub struct Battery {
    pub drawer: Option<Drawer>,
    pub empty_light_color: Color,
    pub full_light_color: Color,
}
impl Default for Battery {
    fn default() -> Self {
        Self {
            drawer: None,
            empty_light_color: Color::rgba8888(0xf8c266ff),
            full_light_color: Color::rgba8888(0xfb9567ff),
        }
    }
}
impl Battery {
    pub fn apply(&self, block: &mut Block) {
        super::power_distributor::apply(block);
        block.outputs_power = true;
        block.consumes_power = true;
        block.can_overdrive = false;
        block.flags = vec![BlockFlag::Battery];
        block.env_enabled |= 2;
        block.destructible = true;
        block.update = false;
    }
    pub fn init(&mut self) {
        if self.drawer.is_none() {
            let mut power = DrawPower::default();
            power.empty_light_color = self.empty_light_color;
            power.full_light_color = self.full_light_color;
            self.drawer = Some(Drawer::multi(vec![
                DrawDefault.into(),
                power.into(),
                Drawer::region("-top"),
            ]));
        }
    }
    pub fn overwrite(
        build: &mut Building,
        block: &Block,
        previous: impl IntoIterator<Item = (Building, Block)>,
    ) {
        for (other, other_block) in previous {
            if let (Some(power), Some(cons)) = (other.power, other_block.cons_power) {
                if cons.power().buffered {
                    let amount = cons.power().capacity * power.status;
                    let status = &mut build.power.as_mut().unwrap().status;
                    *status = Mathf::clamp(
                        *status + amount / block.cons_power.as_ref().unwrap().power().capacity,
                    );
                }
            }
        }
    }
    pub fn status(build: &Building) -> BlockStatus {
        let status = build.power.as_ref().unwrap().status;
        if Mathf::equal_tolerance(status, 0.0, 0.001) {
            BlockStatus::NoInput
        } else if Mathf::equal_tolerance(status, 1.0, 0.001) {
            BlockStatus::Active
        } else {
            BlockStatus::NoOutput
        }
    }
}
