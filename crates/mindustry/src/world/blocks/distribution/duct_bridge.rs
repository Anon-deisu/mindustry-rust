// Source: core/src/mindustry/world/blocks/distribution/DuctBridge.java
use super::direction_bridge::{DirectionBridge, DirectionBridgeBuild};
use crate::{TilePosition, core::World, world::Block};
#[derive(Clone, Debug)]
pub struct DuctBridge {
    pub bridge: DirectionBridge,
    pub speed: f32,
}
impl Default for DuctBridge {
    fn default() -> Self {
        Self {
            bridge: DirectionBridge::default(),
            speed: 5.0,
        }
    }
}
impl DuctBridge {
    pub fn apply(&self, block: &mut Block) {
        self.bridge.apply(block);
        block.item_capacity = 4;
        block.has_items = true;
        block.under_bullets = true;
        block.is_duct = true;
    }
}
#[derive(Clone, Debug, Default)]
pub struct DuctBridgeBuild {
    pub bridge: DirectionBridgeBuild,
    pub progress: f32,
}
impl DuctBridgeBuild {
    pub fn accept_item(
        &self,
        config: &DuctBridge,
        world: &World,
        position: TilePosition,
        source: TilePosition,
    ) -> bool {
        self.accept_item_buildings(
            config,
            world,
            world.build_at(position).unwrap(),
            world.build_at(source).unwrap(),
        )
    }
    pub fn accept_item_buildings(
        &self,
        config: &DuctBridge,
        world: &World,
        b: &crate::world::Building,
        source: &crate::world::Building,
    ) -> bool {
        if config.bridge.find_link_building(world, b).is_none() {
            return false;
        }
        let relative = DirectionBridge::relative_to_edge(world, b, source);
        b.items.as_ref().unwrap().total() < world.resolve_block(&b.block).item_capacity
            && relative != b.rotation
            && self.bridge.occupied[((relative + 2) % 4) as usize].is_none()
    }
}
