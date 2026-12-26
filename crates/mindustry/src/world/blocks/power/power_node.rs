// Source: core/src/mindustry/world/blocks/power/PowerNode.java
use crate::world::blocks::distribution::runtime::LogisticsBlock;
use crate::{
    TilePosition,
    arc::graphics::Color,
    core::World,
    world::{Block, Building, TILE_SIZE},
};
use std::{cell::Ref, collections::BTreeSet};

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
    pub fn overlaps(source: &Building, other: &Building, other_block: &Block, range: f32) -> bool {
        let half = other_block.size as f32 * TILE_SIZE / 2.0;
        let nearest_x = source.x.clamp(other.x - half, other.x + half);
        let nearest_y = source.y.clamp(other.y - half, other.y + half);
        let dx = source.x - nearest_x;
        let dy = source.y - nearest_y;
        dx * dx + dy * dy < range * range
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
            let half = block.size as f32 * TILE_SIZE / 2.0;
            let nearest_x = source
                .x
                .clamp(tile.drawx(block) - half, tile.drawx(block) + half);
            let nearest_y = source
                .y
                .clamp(tile.drawy(block) - half, tile.drawy(block) + half);
            let dx = source.x - nearest_x;
            let dy = source.y - nearest_y;
            dx * dx + dy * dy < range * range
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
        let mut graphs = BTreeSet::new();
        graphs.insert(source.power.as_ref().unwrap().graph);
        for neighbor in &source.proximity {
            if let Some(power) =
                &crate::world::blocks::distribution::runtime::world_power_building(world, neighbor)
                    .power
            {
                graphs.insert(power.graph);
            }
        }
        let mut candidates: Vec<_> = world
            .buildings
            .values()
            .filter(|other| {
                let block = world.resolve_block(&other.block);
                other.tile != position
                    && other.power.is_some()
                    && block.connected_power
                    && other.team == source.team
                    && (block.outputs_power
                        || block.consumes_power
                        || Self::definition(world, other.tile).is_some())
                    && Self::overlaps(source, other, block, self.laser_range * TILE_SIZE)
                    && !source.proximity.contains(&other.object_ref())
                    && !Self::insulated(world, position, other.tile)
                    && Self::definition(world, other.tile).is_none_or(|node| {
                        other.power.as_ref().unwrap().links.len() < node.max_nodes as usize
                    })
            })
            .map(|other| other.tile)
            .collect();
        candidates.sort_by(|a, b| {
            let an = Self::definition(world, *a).is_some();
            let bn = Self::definition(world, *b).is_some();
            bn.cmp(&an).then_with(|| {
                let a = world.build_at(*a).unwrap();
                let b = world.build_at(*b).unwrap();
                let ax = a.x - source.tile_x() as f32 * TILE_SIZE;
                let ay = a.y - source.tile_y() as f32 * TILE_SIZE;
                let bx = b.x - source.tile_x() as f32 * TILE_SIZE;
                let by = b.y - source.tile_y() as f32 * TILE_SIZE;
                (ax * ax + ay * ay).total_cmp(&(bx * bx + by * by))
            })
        });
        let mut result = Vec::new();
        for candidate in candidates {
            let graph = world
                .build_at(candidate)
                .unwrap()
                .power
                .as_ref()
                .unwrap()
                .graph;
            if graphs.insert(graph) && result.len() < self.max_nodes as usize {
                result.push(candidate);
            }
        }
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
            let x = source.worldx() + block.offset;
            let y = source.worldy() + block.offset;
            let center_x = target.worldx() + block.offset;
            let center_y = target.worldy() + block.offset;
            let half = block.size as f32 * TILE_SIZE / 2.0;
            let dx = x - x.clamp(center_x - half, center_x + half);
            let dy = y - y.clamp(center_y - half, center_y + half);
            let range = self.laser_range * TILE_SIZE;
            dx * dx + dy * dy < range * range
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
