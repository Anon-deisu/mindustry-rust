// Source: core/src/mindustry/world/blocks/distribution/DirectionLiquidBridge.java
use super::{
    direction_bridge::{DirectionBridge, DirectionBridgeBuild},
};
use crate::{
    ContentId, TilePosition,
    core::World,
    world::{Block, meta::BlockGroup},
};
#[derive(Clone, Debug)]
pub struct DirectionLiquidBridge {
    pub bridge: DirectionBridge,
    pub speed: f32,
    pub liquid_padding: f32,
}
impl Default for DirectionLiquidBridge {
    fn default() -> Self {
        Self {
            bridge: DirectionBridge::default(),
            speed: 5.0,
            liquid_padding: 1.0,
        }
    }
}
impl DirectionLiquidBridge {
    pub const TIMER_FLOW: usize = 1;
    pub fn apply(&self, block: &mut Block) {
        self.bridge.apply(block);
        block.timers += 1;
        block.outputs_liquid = true;
        block.group = BlockGroup::Liquids;
        block.can_overdrive = false;
        block.liquid_capacity = 20.0;
        block.has_liquids = true;
        block.region_rotated1 = 2;
    }
    pub fn accept_liquid(
        &self,
        state: &DirectionBridgeBuild,
        world: &World,
        position: TilePosition,
        source: TilePosition,
        liquid: &crate::ctype::ContentRef,
    ) -> bool {
        self.accept_liquid_buildings(
            state,
            world,
            world.build_at(position).unwrap(),
            world.build_at(source).unwrap(),
            DirectionBridge::definition(world, source).as_deref(),
            liquid,
        )
    }
    pub fn accept_liquid_buildings(
        &self,
        state: &DirectionBridgeBuild,
        world: &World,
        b: &crate::world::Building,
        source: &crate::world::Building,
        source_config: Option<&DirectionBridge>,
        liquid: &crate::ctype::ContentRef,
    ) -> bool {
        let link = self.bridge.find_link_building(world, b);
        if link.is_none()
            && !source_config.is_some_and(|config| {
                config
                    .find_link_building(world, source)
                    .is_some_and(|tile| world.build_at(tile).unwrap().reference == b.reference)
            })
        {
            return false;
        }
        let edge = crate::world::edges::get_facing_edge(
            &world.tiles,
            world.resolve_block(&source.block).size,
            source.tile_x(),
            source.tile_y(),
            b.tile_x(),
            b.tile_y(),
        )
        .unwrap();
        let tile = world.resolve_tile(b.tile_ref());
        // relativeToEdge is receiver-to-source, including non-adjacent bridge links.
        let relative = tile.absolute_relative_to(
            edge.x as i32,
            edge.y as i32,
            world.resolve_block(&tile.block).size,
        ) as i32;
        let fluids = b.liquids.as_ref().unwrap();
        world.resolve_block(&b.block).has_liquids
            && b.team == source.team
            && (fluids.current() == liquid || fluids.current_amount() < 0.2)
            && relative != b.rotation
            && (state.occupied[((relative + 2) % 4) as usize].is_none()
                || state.occupied[((relative + 2) % 4) as usize].as_ref() == Some(&source.object_ref()))
    }
}
