// Source: core/src/mindustry/world/blocks/power/PowerNode.java
use crate::world::blocks::distribution::runtime::{LogisticsBlock, world_power_building};
use crate::{
    TilePosition,
    arc::{
        graphics::Color,
        math::geom::{Circle, Intersector, Rect},
    },
    core::World,
    world::{Block, Building, TILE_SIZE},
};
use std::cell::Ref;

#[derive(Clone, Debug)]
pub struct PowerNode {
    pub laser_range: f32,
    pub max_nodes: i32,
    pub autolink: bool,
    pub draw_range: bool,
    pub same_block_connection: bool,
    pub laser_scale: f32,
    pub use_lod: bool,
    pub power_layer: f32,
    pub laser_color1: Color,
    pub laser_color2: Color,
}
impl Default for PowerNode {
    fn default() -> Self {
        Self {
            laser_range: 6.0,
            max_nodes: 3,
            autolink: true,
            draw_range: true,
            same_block_connection: false,
            laser_scale: 0.25,
            use_lod: true,
            power_layer: crate::graphics::Layer::POWER,
            laser_color1: Color::WHITE,
            laser_color2: crate::graphics::Pal::POWER_LIGHT,
        }
    }
}
impl PowerNode {
    pub fn apply(&self, block: &mut Block) {
        super::power_block::apply(block);
        block.configurable = true;
        block.ignore_resize_config = true;
        block.consumes_power = false;
        block.outputs_power = false;
        block.can_overdrive = false;
        block.swap_diagonal_placement = true;
        block.schematic_priority = -10;
        block.draw_disabled = false;
        block.env_enabled |= 2;
        block.destructible = true;
        block.delay_landing_config = true;
        block.draw_cached = true;
        block.update = false;
    }
    pub fn init(&self, block: &mut Block) {
        block.clip_size = block.clip_size.max(self.laser_range * TILE_SIZE);
    }
    pub fn definition(world: &World, position: TilePosition) -> Option<Ref<'_, Self>> {
        Self::definition_ref(world, &world.build_at(position)?.block)
    }
    pub fn definition_ref<'a>(
        world: &'a World,
        block: &crate::ctype::ContentRef,
    ) -> Option<Ref<'a, Self>> {
        let definition = world.logistics.definitions.get(&block.object_id())?;
        Ref::filter_map(definition.borrow(), LogisticsBlock::power_node).ok()
    }
    pub(super) fn overlaps_at(
        x: f32,
        y: f32,
        other_x: f32,
        other_y: f32,
        other_block: &Block,
        range: f32,
    ) -> bool {
        let mut hitbox = Rect::default();
        hitbox.set_centered_square(other_x, other_y, other_block.size as f32 * TILE_SIZE);
        Intersector::overlaps_circle_rect(Circle::new(x, y, range), hitbox)
    }
    pub fn overlaps(source: &Building, other: &Building, other_block: &Block, range: f32) -> bool {
        Self::overlaps_at(source.x, source.y, other.x, other.y, other_block, range)
    }
    pub fn link_valid(
        &self,
        world: &World,
        position: TilePosition,
        link: TilePosition,
        check_max: bool,
    ) -> bool {
        let source = world.build_at(position).unwrap();
        let Some(other) = world.build_at(link) else {
            return false;
        };
        self.link_valid_buildings(world, source, other, check_max)
    }
    /// Validates the supplied original objects; neither endpoint is replaced
    /// by the building currently occupying its remembered position.
    pub fn link_valid_buildings(
        &self,
        world: &World,
        source: &Building,
        other: &Building,
        check_max: bool,
    ) -> bool {
        let other_block = world.resolve_block(&other.block);
        if source.reference == other.reference
            || !other_block.has_power
            || !other_block.connected_power
            || source.team != other.team
            || (self.same_block_connection && source.block != other.block)
        {
            return false;
        }
        let other_node = Self::definition_ref(world, &other.block);
        // PowerNode.overlaps(Building, Building) reads other.tile.getHitbox.
        // A retained Tile can now have a different block than other.block.
        let overlaps = |source: &Building, other: &Building, range: f32| {
            let tile = world.tiles.resolve(other.tile_ref());
            let block = world.resolve_block(&tile.block);
            Self::overlaps_at(
                source.x,
                source.y,
                tile.drawx(block),
                tile.drawy(block),
                block,
                range,
            )
        };
        if overlaps(source, other, self.laser_range * TILE_SIZE)
            || other_node
                .as_deref()
                .is_some_and(|node| overlaps(other, source, node.laser_range * TILE_SIZE))
        {
            if check_max {
                if let Some(node) = other_node {
                    return (other.power.as_ref().unwrap().links.len() as i32) < node.max_nodes
                        || other.power.as_ref().unwrap().links.contains(&source.pos());
                }
            }
            true
        } else {
            false
        }
    }
    pub fn insulated(world: &World, position: TilePosition, link: TilePosition) -> bool {
        let a = world.build_at(position).unwrap();
        let b = world.build_at(link).unwrap();
        World::raycast(a.tile_x(), a.tile_y(), b.tile_x(), b.tile_y(), |x, y| {
            world
                .build(x, y)
                .is_some_and(|tile| world.resolve_block(&tile.block).insulated)
        })
    }
    pub fn potential_links(&self, world: &World, position: TilePosition) -> Vec<TilePosition> {
        if !self.autolink {
            return Vec::new();
        }
        let source = world.build_at(position).unwrap();
        let mut result = Vec::new();
        super::placement_callbacks::each_potential_link(
            world,
            |reference| world_power_building(world, reference),
            source.tile_ref(),
            &source.block,
            source.team,
            |reference| result.push(world_power_building(world, reference).pos()),
        );
        result
    }
    pub fn change_placement_path(
        &self,
        world: &World,
        block: &Block,
        points: &mut Vec<crate::arc::math::geom::Point2>,
        valid: impl FnMut(crate::arc::math::geom::Point2) -> bool,
    ) {
        crate::input::placement::Placement::calculate_nodes(points, valid, |point, other| {
            let (Some(source), Some(target)) =
                (world.tile(point.x, point.y), world.tile(other.x, other.y))
            else {
                // PowerNode.overlaps(nullable Tile, nullable Tile) accepts an absent tile.
                return true;
            };
            Self::overlaps_at(
                source.drawx(block),
                source.drawy(block),
                target.drawx(block),
                target.drawy(block),
                block,
                self.laser_range * TILE_SIZE,
            )
        });
    }
    pub fn laser_endpoints(a: &Building, b: &Building, size_a: i32, size_b: i32) -> [[f32; 2]; 2] {
        Self::laser_endpoints_at(a.x, a.y, b.x, b.y, size_a, size_b)
    }
    pub fn laser_endpoints_at(
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        size_a: i32,
        size_b: i32,
    ) -> [[f32; 2]; 2] {
        let angle = crate::arc::math::Angles::angle_between(x1, y1, x2, y2);
        let cos = crate::arc::math::Mathf::cos_deg(angle);
        let sin = crate::arc::math::Mathf::sin_deg(angle);
        let length_a = size_a as f32 * TILE_SIZE / 2.0 - 1.5;
        let length_b = size_b as f32 * TILE_SIZE / 2.0 - 1.5;
        [
            [x1 + cos * length_a, y1 + sin * length_a],
            [x2 - cos * length_b, y2 - sin * length_b],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        BlockClass, BlockStore, Definition,
        blocks::environment::{AirBlock, EnvironmentBlock},
    };

    #[test]
    fn reconnect_preserves_tree_ties_and_skips_graphs_on_the_tile_edges() {
        let mut blocks = BlockStore::new();
        let mut air = Block::new(0, "air");
        let floor = AirBlock::new(&mut air);
        let air = blocks.declare(air, BlockClass::AirBlock);
        let node = blocks.declare(Block::new(1, "power-node"), BlockClass::PowerNode);
        let mut world = World::new(blocks, 0, 0);
        world.environment.definitions.insert(
            air.object_id(),
            Definition::new(air, EnvironmentBlock::Air(floor)),
        );
        world.register_logistics_block(
            &node,
            LogisticsBlock::PowerNode(PowerNode {
                max_nodes: 1,
                ..PowerNode::default()
            }),
        );
        world.resize(13, 13);

        // The left and right nodes are equidistant, but the right node has
        // the smaller entity ID. Map loading indexes the left tile first.
        for (id, x) in [(1, 9), (2, 7), (3, 3), (4, 6)] {
            let block = world.resolve_block(&node);
            let mut building = Building::new(block, 1, (0, 0), id);
            building.set_id(id);
            building.set_tile(world.raw_tile(x, 6), block, 0);
            let tile = world.tiles.getn_mut(x, 6);
            tile.block = node.clone();
            tile.build = Some(building.object_ref());
            world.buildings.insert(id, building);
        }
        let mut index = crate::ai::BlockIndexer::default();
        index.bind_team_indices(std::array::from_fn(|_| Default::default()));
        index.world_loaded(&world, &[]);
        world.block_indexer = index;
        let reconnect = |world: &World| {
            let pos = world.raw_tile(6, 6).pos();
            PowerNode::definition(world, pos)
                .unwrap()
                .potential_links(world, pos)
        };
        assert_eq!(reconnect(&world), [world.raw_tile(3, 6).pos()]);

        // The adjacent node now conducts to the left graph. No proximity
        // refresh is needed: getPotentialLinks reads the actual edge tiles.
        world.build_mut(7, 6).unwrap().power.as_mut().unwrap().graph = 3;
        assert_eq!(reconnect(&world), [world.raw_tile(9, 6).pos()]);
    }
}
