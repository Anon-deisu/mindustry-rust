// Source: core/src/mindustry/world/blocks/sandbox/PowerSource.java
use crate::{
    graphics::draw::{RegionSource, TextureRegion},
    world::{Block, Building, blocks::power::PowerNode, meta::env},
};

#[derive(Clone, Debug)]
pub struct PowerSource {
    pub node: PowerNode,
    pub power_production: f32,
    pub(crate) declared_regions: Vec<String>,
    pub(crate) laser_regions: Option<(TextureRegion, TextureRegion)>,
}
impl Default for PowerSource {
    fn default() -> Self {
        Self {
            node: PowerNode {
                max_nodes: 100,
                ..PowerNode::default()
            },
            power_production: 10000.0,
            declared_regions: Vec::new(),
            laser_regions: None,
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
    pub(crate) fn load_regions(&mut self, block: &Block, atlas: &dyn RegionSource) {
        // The declaration reader has no atlas. Resolve its sprite names once
        // at the first atlas pass, before ContentRegions.loadRegions replaces them.
        for name in self.declared_regions.drain(..) {
            if !atlas.is_found(&atlas.region(&name)) {
                eprintln!("Sprite not found: '{name}'");
            }
        }
        // PowerNode.@Load, inherited by PowerSource. Each suffix has a
        // separate TextureAtlas.find(name, defaultName) lookup.
        let find = |suffix: &str| {
            let region = atlas.region(&format!("{}-{suffix}", block.name));
            if atlas.is_found(&region) { region } else { atlas.region(suffix) }
        };
        self.laser_regions = Some((find("laser"), find("laser-end")));
    }
    pub fn power_production(&self, building: &Building) -> f32 {
        if building.enabled {
            self.power_production
        } else {
            0.0
        }
    }
}
