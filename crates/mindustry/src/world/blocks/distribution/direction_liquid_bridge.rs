// Source: core/src/mindustry/world/blocks/distribution/DirectionLiquidBridge.java
use super::{
    ItemWorld,
    direction_bridge::{DirectionBridge, DirectionBridgeBuild},
};
use crate::world::blocks::liquid::LiquidWorld;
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
    pub const TIMER_FLOW: usize = 0;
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
    pub fn update(
        &self,
        state: &mut DirectionBridgeBuild,
        world: &mut World,
        position: TilePosition,
    ) {
        let link = self.bridge.find_link(world, position);
        state.last_link = link;
        let b = world.build_at(position).unwrap();
        let rotation = b.rotation;
        let current = b.liquids.as_ref().unwrap().current();
        if let Some(link) = link {
            world.move_liquid(position, link, current);
            DirectionBridge::state_mut(world, link).unwrap().occupied[(rotation % 4) as usize] =
                Some(position);
        } else if world
            .build_at(position)
            .unwrap()
            .liquids
            .as_ref()
            .unwrap()
            .current_amount()
            > 0.0001
        {
            let time = world.time;
            if world
                .build_at_mut(position)
                .unwrap()
                .timer(Self::TIMER_FLOW, 1.0, time)
            {
                LiquidWorld::move_liquid_forward(world, position, false, current);
            }
        }
        state.clean_occupied(world, position);
    }
    pub fn accept_liquid(
        &self,
        state: &DirectionBridgeBuild,
        world: &World,
        position: TilePosition,
        source: TilePosition,
        liquid: ContentId,
    ) -> bool {
        self.accept_liquid_buildings(
            state,
            world,
            world.build_at(position).unwrap(),
            world.build_at(source).unwrap(),
            DirectionBridge::definition(world, source),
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
        liquid: ContentId,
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
        let incoming = crate::world::edges::get_facing_edge(
            &world.tiles,
            world.block(source.block).size,
            source.tile_x(),
            source.tile_y(),
            b.tile_x(),
            b.tile_y(),
        )
        .map_or(-1, |tile| tile.relative_to(b.tile_x(), b.tile_y()) as i32);
        let relative = if incoming == -1 {
            -1
        } else {
            (incoming + 2) % 4
        };
        let fluids = b.liquids.as_ref().unwrap();
        world.block(b.block).has_liquids
            && b.team == source.team
            && (fluids.current() == liquid || fluids.current_amount() < 0.2)
            && relative != b.rotation
            && (state.occupied[((relative + 2) % 4) as usize].is_none()
                || state.occupied[((relative + 2) % 4) as usize] == Some(source.tile))
    }
}
