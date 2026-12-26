// Source: core/src/mindustry/world/blocks/sandbox/PowerSource.java
use crate::world::{Block, Building, blocks::power::PowerNode, meta::env};

#[derive(Clone, Debug)]
pub struct PowerSource {
    pub node: PowerNode,
    pub power_production: f32,
}
impl Default for PowerSource {
    fn default() -> Self {
        Self {
            node: PowerNode {
                max_nodes: 100,
                ..PowerNode::default()
            },
            power_production: 10000.0,
        }
    }
}
impl PowerSource {
    pub fn apply(&self, block: &mut Block) {
        self.node.apply(block);
        block.outputs_power = true;
        block.consumes_power = false;
        block.draw_disabled = true;
        block.env_enabled = env::ANY;
    }
    pub fn power_production(&self, building: &Building) -> f32 {
        if building.enabled {
            self.power_production
        } else {
            0.0
        }
    }
}
