// Source: core/src/mindustry/world/blocks/distribution/DirectionBridge.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    TeamId, TilePosition,
    arc::graphics::Color,
    core::World,
    ctype::ContentRef,
    entities::UnitWorld,
    graphics::{DrawList, Drawf, Pal},
    world::{Block, Building, TILE_SIZE, blocks::autotiler::direction, edges, meta::BlockGroup},
};
#[derive(Clone, Debug)]
pub struct DirectionBridge {
    pub range: i32,
}
impl Default for DirectionBridge {
    fn default() -> Self {
        Self { range: 4 }
    }
}
impl DirectionBridge {
    /// Building.relativeToEdge uses the receiver's absolute direction, even across a gap.
    pub(super) fn relative_to_edge(world: &World, receiver: &Building, source: &Building) -> i32 {
        let tile = world.resolve_tile(receiver.tile_ref());
        let source = world.resolve_tile(source.tile_ref());
        let edge = edges::get_facing_edge_tile(world, source, tile);
        tile.absolute_relative_to(
            edge.x as i32,
            edge.y as i32,
            world.resolve_block(&tile.block).size,
        ) as i32
    }
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.rotate = true;
        block.group = BlockGroup::Transportation;
        block.no_update_disabled = true;
        block.priority = -1.0;
        block.env_enabled = 7;
        block.draw_arrow = false;
        block.allow_diagonal = false;
        block.region_rotated1 = 1;
        block.draw_cached = true;
    }
    pub fn init(&self, block: &mut Block) {
        block.clip_size = block
            .clip_size
            .max(block.size as f32 * TILE_SIZE + (self.range as f32 + 0.5) * TILE_SIZE * 2.0);
    }
    pub fn positions_valid(&self, x: i32, y: i32, other_x: i32, other_y: i32) -> bool {
        if x == other_x {
            (y - other_y).abs() <= self.range
        } else if y == other_y {
            (x - other_x).abs() <= self.range
        } else {
            false
        }
    }
    pub fn state(world: &World, position: TilePosition) -> Option<&DirectionBridgeBuild> {
        Self::bridge_state(world.logistics.states.get(&position)?)
    }
    fn bridge_state(state: &LogisticsState) -> Option<&DirectionBridgeBuild> {
        match state {
            LogisticsState::DuctBridge(state) => Some(&state.bridge),
            LogisticsState::DirectionBridge(state)
            | LogisticsState::DirectionLiquidBridge(state) => Some(state),
            _ => None,
        }
    }
    pub fn state_mut(
        world: &mut World,
        position: TilePosition,
    ) -> Option<&mut DirectionBridgeBuild> {
        match world.logistics.states.get_mut(&position)? {
            LogisticsState::DuctBridge(state) => Some(&mut state.bridge),
            LogisticsState::DirectionBridge(state)
            | LogisticsState::DirectionLiquidBridge(state) => Some(state),
            _ => None,
        }
    }
    pub fn definition(world: &World, position: TilePosition) -> Option<std::cell::Ref<'_, Self>> {
        let b = world.build_at(position)?;
        let definition = world.logistics.definition(&b.block)?;
        std::cell::Ref::filter_map(definition, LogisticsBlock::direction_bridge).ok()
    }
    pub fn find_link(&self, world: &World, position: TilePosition) -> Option<TilePosition> {
        self.find_link_building(world, world.build_at(position).unwrap())
    }
    pub fn find_link_building(
        &self,
        world: &World,
        b: &crate::world::Building,
    ) -> Option<TilePosition> {
        Self::find_link_with_range(world, b, self.range)
    }
    pub fn find_link_with_range(
        world: &World,
        b: &crate::world::Building,
        range: i32,
    ) -> Option<TilePosition> {
        Self::nearest(
            world,
            &b.block,
            b.team,
            b.tile_x(),
            b.tile_y(),
            direction(b.rotation),
            range,
        )
        .map(|(other, _)| other.tile)
    }
    fn nearest<'a>(
        world: &'a World,
        block: &ContentRef,
        team: TeamId,
        x: i32,
        y: i32,
        [dx, dy]: [i32; 2],
        range: i32,
    ) -> Option<(&'a Building, i32)> {
        (1..=range).find_map(|distance| {
            let other = world.build(x + dx * distance, y + dy * distance)?;
            (other.block == *block
                && other.team == team
                && Self::state(world, other.tile).is_some())
            .then_some((other, distance))
        })
    }

    pub fn draw_place(
        &self,
        world: &World,
        block: &Block,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
        line: bool,
        draw: &mut DrawList,
    ) {
        let reference = block.reference();
        let radius = block.size as f32 * TILE_SIZE / 2.0 + 2.5;
        if line {
            for dir in 0..4 {
                if dir == (rotation + 2) % 4 {
                    continue;
                }
                let [dx, dy] = direction(dir);
                // The first friendly bridge occludes farther inputs even if it faces away.
                if let Some((from, length)) =
                    Self::nearest(world, &reference, team, x, y, [-dx, -dy], self.range)
                {
                    if from.rotation == dir {
                        bridge_line(draw, Pal::PLACE, from.x, from.y, [dx, dy], length);
                        Drawf::square(
                            draw,
                            from.x,
                            from.y,
                            radius,
                            0.0,
                            Pal::PLACE,
                            Pal::GRAY,
                            1.0,
                        );
                    }
                }
            }
        }
        let axis = direction(rotation);
        let link = Self::nearest(world, &reference, team, x, y, axis, self.range);
        if line || link.is_some() {
            bridge_line(
                draw,
                Pal::PLACING,
                x as f32 * TILE_SIZE,
                y as f32 * TILE_SIZE,
                axis,
                link.map_or(self.range, |(_, length)| length),
            );
        }
        if let Some((other, _)) = link {
            let (radius, angle) = if line { (radius, 0.0) } else { (2.0, 45.0) };
            Drawf::square(
                draw,
                other.x,
                other.y,
                radius,
                angle,
                Pal::ACCENT,
                Pal::GRAY,
                1.0,
            );
        }
    }

    pub fn draw_select(&self, world: &World, units: &UnitWorld, b: &Building, draw: &mut DrawList) {
        self.draw_place(
            world,
            world.resolve_block(&b.block),
            b.team,
            b.tile_x(),
            b.tile_y(),
            b.rotation,
            false,
            draw,
        );
        let state = super::state_refs::state(world, units, &b.reference, None, None)
            .and_then(Self::bridge_state)
            .unwrap();
        for dir in 0..4 {
            if dir == b.rotation {
                continue;
            }
            if let Some(reference) = &state.occupied[((dir + 2) % 4) as usize] {
                let from = world.resolve_building_ref(units, reference, Some(b));
                let length = (from.tile_x() - b.tile_x())
                    .abs()
                    .max((from.tile_y() - b.tile_y()).abs());
                let [dx, dy] = direction(dir);
                bridge_line(draw, Pal::PLACE, from.x, from.y, [-dx, -dy], length);
                Drawf::square(draw, from.x, from.y, 2.0, 45.0, Pal::PLACE, Pal::GRAY, 1.0);
            }
        }
    }
    pub(crate) fn find_link_ref(
        world: &World,
        access: &crate::entities::UnitCombatAccess<'_>,
        source: &crate::world::BuildingRef,
        range: i32,
    ) -> Option<crate::world::BuildingRef> {
        use crate::world::blocks::defense::block_unit_world::resolve_building;
        let building = resolve_building(world, access, source, None, None);
        let [dx, dy] = crate::world::blocks::autotiler::direction(building.rotation);
        for distance in 1..=range {
            let reference = world
                .tile(
                    building.tile_x() + dx * distance,
                    building.tile_y() + dy * distance,
                )
                .and_then(|tile| tile.build.as_ref());
            if let Some(reference) = reference {
                let other = resolve_building(world, access, reference, None, None);
                if other.block == building.block && other.team == building.team {
                    return Some(reference.clone());
                }
            }
        }
        None
    }
}

pub(super) fn bridge_line(
    draw: &mut DrawList,
    color: Color,
    x: f32,
    y: f32,
    axis: [i32; 2],
    length: i32,
) {
    let [dx, dy] = axis.map(|component| component as f32);
    let start = TILE_SIZE / 2.0 + 2.0;
    let end = length as f32 * TILE_SIZE;
    Drawf::dash_line_auto(
        draw,
        color,
        x + dx * start,
        y + dy * start,
        x + dx * end,
        y + dy * end,
    );
}

#[derive(Clone, Debug, Default)]
pub struct DirectionBridgeBuild {
    pub occupied: [Option<crate::world::BuildingRef>; 4],
    pub last_link: Option<crate::world::BuildingRef>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{BlockClass, BlockStore};

    #[test]
    fn base_bridge_uses_nearest_friendly_link_and_transient_input_occupancy() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let bridge = blocks.declare(Block::new(1, "bridge"), BlockClass::DirectionBridge);
        let mut world = World::new(blocks, 0, 0);
        world.resize(10, 1);
        world
            .register_logistics_block(&bridge, LogisticsBlock::DirectionBridge(Default::default()));
        for (x, team, rotation) in [
            (2, 1, 0),
            (4, 1, 1),
            (5, 1, 0),
            (6, 2, 0),
            (8, 1, 0),
            (9, 1, 0),
        ] {
            let block = world.blocks.resolve(&bridge);
            let mut building = Building::new(block, team, (0, 0), 0);
            building.set_id(x);
            let tile = world.tiles.getn_mut(x, 0);
            tile.block = bridge.clone();
            tile.build = Some(building.object_ref());
            building.set_tile(tile, block, rotation);
            world.buildings.insert(x, building);
            world.initialize_new_logistics_state_for(x);
        }
        let center = world.raw_tile(5, 0).pos();
        let mut draw = DrawList::new();
        {
            let config = DirectionBridge::definition(&world, center).unwrap();
            assert_eq!(
                config.find_link(&world, center),
                Some(world.raw_tile(8, 0).pos())
            );
            config.draw_place(
                &world,
                world.resolve_block(&bridge),
                1,
                5,
                0,
                0,
                true,
                &mut draw,
            );
        }
        assert!(
            draw.commands
                .iter()
                .any(|command| command.color == Pal::PLACING)
        );
        // The nearer west bridge faces north, blocking the eastbound bridge behind it.
        assert!(
            !draw
                .commands
                .iter()
                .any(|command| command.color == Pal::PLACE)
        );
        let input = world.build(2, 0).unwrap().object_ref();
        DirectionBridge::state_mut(&mut world, center)
            .unwrap()
            .occupied[0] = Some(input);
        let units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let config = DirectionBridge::definition(&world, center).unwrap();
        config.draw_select(&world, &units, world.build_at(center).unwrap(), &mut draw);
        assert!(
            draw.commands
                .iter()
                .any(|command| command.color == Pal::PLACE)
        );
        let mut bytes = Vec::new();
        assert_eq!(
            world.logistics.states[&center]
                .write_saved(&mut bytes)
                .unwrap(),
            0
        );
        assert!(bytes.is_empty());
    }
}
