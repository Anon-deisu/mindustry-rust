// Source: core/src/mindustry/world/blocks/power/LongPowerNode.java
use super::PowerNode;
use crate::{
    arc::{graphics::Color, math::Mathf},
    world::{Block, Building},
};

#[derive(Clone, Debug)]
pub struct LongPowerNode {
    pub node: PowerNode,
    pub glow_color: Color,
    pub glow_scl: f32,
    pub glow_mag: f32,
}

impl Default for LongPowerNode {
    fn default() -> Self {
        Self {
            node: PowerNode {
                draw_range: false,
                ..PowerNode::default()
            },
            glow_color: Color::new(203.0 / 255.0, 253.0 / 255.0, 129.0 / 255.0, 0.45),
            glow_scl: 16.0,
            glow_mag: 0.6,
        }
    }
}

impl LongPowerNode {
    pub fn apply(&self, block: &mut Block) {
        self.node.apply(block);
    }
}

#[derive(Clone, Debug, Default)]
pub struct LongPowerNodeBuild {
    // The Java subclass does not serialize warmup.
    pub warmup: f32,
}

impl LongPowerNodeBuild {
    pub fn update(&mut self, building: &Building, delta: f32) {
        let linked = !building.power.as_ref().unwrap().links.is_empty();
        self.update_links(linked, delta);
    }

    pub fn update_links(&mut self, linked: bool, delta: f32) {
        self.warmup = Mathf::lerp_delta(self.warmup, if linked { 1.0 } else { 0.0 }, 0.05, delta);
    }
}
