// Source: core/src/mindustry/world/blocks/distribution/DuctBridge.java
use super::{
    ItemWorld,
    direction_bridge::{DirectionBridge, DirectionBridgeBuild},
};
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
    pub fn update(
        &mut self,
        config: &DuctBridge,
        world: &mut World,
        position: TilePosition,
        delta: f32,
    ) {
        let link = config.bridge.find_link(world, position);
        self.bridge.last_link = link;
        let rotation = world.build_at(position).unwrap().rotation;
        if let Some(link) = link {
            DirectionBridge::state_mut(world, link).unwrap().occupied[(rotation % 4) as usize] =
                Some(position);
            let to = world.build_at(link).unwrap();
            let capacity = world.block(to.block).item_capacity;
            if world
                .build_at(position)
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .any()
                && to.items.as_ref().unwrap().total() < capacity
            {
                self.progress += world.build_at(position).unwrap().edelta(delta);
                while self.progress > config.speed {
                    let next = world
                        .build_at_mut(position)
                        .unwrap()
                        .items
                        .as_mut()
                        .unwrap()
                        .take();
                    if let Some(item) = next {
                        if world
                            .build_at(link)
                            .unwrap()
                            .items
                            .as_ref()
                            .unwrap()
                            .total()
                            < capacity
                        {
                            ItemWorld::handle_item(world, link, position, item);
                        }
                    }
                    self.progress -= config.speed;
                }
            }
        } else if world
            .build_at(position)
            .unwrap()
            .items
            .as_ref()
            .unwrap()
            .any()
        {
            let item = world
                .build_at(position)
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .first()
                .unwrap();
            if let Some(to) = world.nearby(position, rotation).map(|b| b.tile) {
                if world.build_at(to).unwrap().team == world.build_at(position).unwrap().team
                    && ItemWorld::accept_item(world, to, position, item)
                {
                    ItemWorld::handle_item(world, to, position, item);
                    world
                        .build_at_mut(position)
                        .unwrap()
                        .items
                        .as_mut()
                        .unwrap()
                        .remove(item, 1);
                }
            }
        }
        self.bridge.clean_occupied(world, position);
    }
    pub fn accept_item(
        &self,
        config: &DuctBridge,
        world: &World,
        position: TilePosition,
        source: TilePosition,
    ) -> bool {
        if config.bridge.find_link(world, position).is_none() {
            return false;
        }
        let incoming = ItemWorld::facing_direction(world, source, position);
        let relative = if incoming == -1 {
            -1
        } else {
            (incoming + 2) % 4
        };
        let b = world.build_at(position).unwrap();
        b.items.as_ref().unwrap().total() < world.block(b.block).item_capacity
            && relative != b.rotation
            && self.bridge.occupied[((relative + 2) % 4) as usize].is_none()
    }
}
