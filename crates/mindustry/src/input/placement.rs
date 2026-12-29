// Source: core/src/mindustry/input/Placement.java
use super::placement_chain;
pub use super::placement_hooks::BridgeSpec;
use crate::{
    TeamId, TilePosition,
    ai::PathfindQueue,
    arc::math::geom::Point2,
    core::World,
    ctype::ContentRef,
    entities::units::BuildPlanRef,
    world::{
        Block, TILE_SIZE, Tile,
        build::{Build, BuildContext},
    },
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug)]
pub struct NormalizeResult {
    pub x: i32,
    pub y: i32,
    pub x2: i32,
    pub y2: i32,
    pub rotation: i32,
}
#[derive(Clone, Copy, Debug)]
pub struct NormalizeDrawResult {
    pub x: f32,
    pub y: f32,
    pub x2: f32,
    pub y2: f32,
}
pub struct Placement;
impl Placement {
    /// Follows the actual ChainedBuilding receiver, including its retained
    /// conveyor nextc reference, before falling back to the original pathfinder.
    pub fn upgrade_line(
        world: &World,
        units: &crate::entities::UnitWorld,
        selected: Option<&ContentRef>,
        pathfinding: bool,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
    ) -> Vec<Point2> {
        let mut closed = HashSet::new();
        let mut points = vec![Point2::new(start_x, start_y)];
        let mut build = world
            .tile(start_x, start_y)
            .and_then(|tile| tile.build.clone());
        while let Some(reference) = build.as_ref() {
            if !placement_chain::is_chained(world, units, reference) {
                break;
            }
            let building = world.resolve_building_ref(units, reference, None);
            if (building.tile_ref().x() == end_x && building.tile_ref().y() == end_y)
                || !closed.insert(building.id)
            {
                break;
            }
            // Placement.upgradeLine calls next once for the null check and
            // once again for the assignment; it tracks the original entity ID.
            if placement_chain::next(world, units, reference).is_none() {
                return Self::pathfind_line(
                    world,
                    selected,
                    true,
                    pathfinding,
                    start_x,
                    start_y,
                    end_x,
                    end_y,
                );
            }
            build = placement_chain::next(world, units, reference);
            let building = world.resolve_building_ref(units, build.as_ref().unwrap(), None);
            points.push(Point2::new(
                building.tile_ref().x(),
                building.tile_ref().y(),
            ));
        }
        points
    }

    pub fn normalize_line(start_x: i32, start_y: i32, end_x: i32, end_y: i32) -> Vec<Point2> {
        if (start_x - end_x).abs() > (start_y - end_y).abs() {
            (0..=(start_x - end_x).abs())
                .map(|i| Point2::new(start_x + i * (end_x - start_x).signum(), start_y))
                .collect()
        } else {
            (0..=(start_y - end_y).abs())
                .map(|i| Point2::new(start_x, start_y + i * (end_y - start_y).signum()))
                .collect()
        }
    }
    pub fn normalize_rectangle(
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
        size: i32,
    ) -> Vec<Point2> {
        let mut points = Vec::new();
        let mut y = 0;
        while y <= (end_y - start_y).abs() {
            let mut x = 0;
            while x <= (end_x - start_x).abs() {
                points.push(Point2::new(
                    start_x + x * (end_x - start_x).signum(),
                    start_y + y * (end_y - start_y).signum(),
                ));
                x += size;
            }
            y += size;
        }
        points
    }
    pub fn normalize_area(
        mut x: i32,
        mut y: i32,
        mut x2: i32,
        mut y2: i32,
        mut rotation: i32,
        snap: bool,
        max_length: i32,
    ) -> NormalizeResult {
        if snap {
            if (x - x2).abs() > (y - y2).abs() {
                y2 = y
            } else {
                x2 = x
            }
        }
        if max_length > 0 {
            if (x2 - x).abs() > max_length {
                x2 = (x2 - x).signum() * max_length + x;
            }
            if (y2 - y).abs() > max_length {
                y2 = (y2 - y).signum() * max_length + y;
            }
        }
        let (dx, dy) = (x2 - x, y2 - y);
        if dx.abs() > dy.abs() {
            rotation = if dx >= 0 { 0 } else { 2 }
        } else if dx.abs() < dy.abs() {
            rotation = if dy >= 0 { 1 } else { 3 }
        }
        if x2 < x {
            std::mem::swap(&mut x, &mut x2);
        }
        if y2 < y {
            std::mem::swap(&mut y, &mut y2);
        }
        NormalizeResult {
            x,
            y,
            x2,
            y2,
            rotation,
        }
    }
    pub fn normalize_draw_area(
        block: &Block,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        snap: bool,
        max_length: i32,
        scaling: f32,
    ) -> NormalizeDrawResult {
        let area = Self::normalize_area(x, y, x2, y2, 0, snap, max_length);
        let half = block.size as f32 * scaling * TILE_SIZE / 2.0;
        NormalizeDrawResult {
            x: area.x as f32 * TILE_SIZE - half + block.offset,
            y: area.y as f32 * TILE_SIZE - half + block.offset,
            x2: area.x2 as f32 * TILE_SIZE + half + block.offset,
            y2: area.y2 as f32 * TILE_SIZE + half + block.offset,
        }
    }
    pub fn pathfind_line(
        world: &World,
        selected: Option<&ContentRef>,
        conveyors: bool,
        pathfinding: bool,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
    ) -> Vec<Point2> {
        if conveyors && pathfinding {
            match Self::astar(world, selected, x, y, x2, y2) {
                Some(points) => points,
                None => Self::normalize_line(x, y, x2, y2),
            }
        } else {
            let mut points = Vec::new();
            World::raycast_no_diagonal(x, y, x2, y2, |x, y| {
                points.push(Point2::new(x, y));
                false
            });
            points
        }
    }
    fn astar(
        world: &World,
        selected: Option<&ContentRef>,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
    ) -> Option<Vec<Point2>> {
        let start = world.tile(x, y)?;
        let end = world.tile(x2, y2)?;
        if start.pos() == end.pos() {
            return None;
        }
        let block = selected.map(|reference| world.resolve_block(reference));
        let mut costs = HashMap::<TilePosition, f32>::new();
        let mut parents = HashMap::<TilePosition, TilePosition>::new();
        let mut closed = HashSet::new();
        let mut queue = PathfindQueue::new(10);
        queue.add(start.pos(), ((x - x2).abs() + (y - y2).abs()) as f32);
        let mut found = false;
        let mut nodes = 0;
        while !queue.empty() && nodes < 1000 {
            nodes += 1;
            let next = world.tile_at(queue.poll()).unwrap();
            let base = costs.get(&next.pos()).copied().unwrap_or(0.0);
            if next.pos() == end.pos() {
                found = true;
                break;
            }
            closed.insert(next.pos());
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let Some(child) = world.tile(next.x as i32 + dx, next.y as i32 + dy) else {
                    continue;
                };
                let current = world.resolve_block(&child.block);
                let replace = block.is_some_and(|b| Build::can_replace(world, b, current));
                if !(replace || current.always_replace) || !closed.insert(child.pos()) {
                    continue;
                }
                parents.insert(child.pos(), next.pos());
                let cost = if world.floor(&child.floor).unwrap().is_deep() {
                    20.0
                } else if parents.get(&next.pos()).is_some_and(|previous| {
                    let previous = world.tile_at(*previous).unwrap();
                    next.relative_to(previous.x as i32, previous.y as i32)
                        != child.relative_to(next.x as i32, next.y as i32)
                }) {
                    8.0
                } else {
                    1.0
                };
                costs.insert(child.pos(), base + cost);
                queue.add(
                    child.pos(),
                    base + cost
                        + ((child.x as i32 - x2).abs() + (child.y as i32 - y2).abs()) as f32,
                );
            }
        }
        if !found {
            return None;
        }
        let mut position = end.pos();
        let mut points = vec![Point2::new(x2, y2)];
        let mut total = 0;
        while position != start.pos() && total < 1000 {
            total += 1;
            position = *parents.get(&position)?;
            points.push(Point2::new(
                (position >> 16) as i16 as i32,
                position as i16 as i32,
            ));
        }
        points.reverse();
        Some(points)
    }
    pub fn calculate_nodes(
        points: &mut Vec<Point2>,
        mut valid: impl FnMut(Point2) -> bool,
        mut overlap: impl FnMut(Point2, Point2) -> bool,
    ) {
        let base: Vec<_> = points
            .iter()
            .copied()
            .enumerate()
            .filter(|(index, p)| *index == 0 || *index + 1 == points.len() || valid(*p))
            .map(|(_, p)| p)
            .collect();
        let mut result = Vec::new();
        let mut index = 0;
        let mut added_last = false;
        while index < base.len() {
            let point = base[index];
            result.push(point);
            if index + 1 == base.len() {
                added_last = true;
            }
            if let Some(next) = ((index + 1)..base.len())
                .rev()
                .find(|other| overlap(point, base[*other]))
            {
                index = next
            } else {
                index += 1
            }
        }
        if !added_last && !base.is_empty() {
            result.push(*base.last().unwrap());
        }
        *points = result;
    }
    /// Placement.calculateBridges(plans, ItemBridge): no junctions or avoidance.
    pub fn calculate_item_bridges(
        plans: &mut Vec<BuildPlanRef>,
        context: &BuildContext<'_>,
        team: TeamId,
        block: &ContentRef,
    ) {
        let bridge = BridgeSpec::item(context.world, block).unwrap();
        Self::calculate_bridges(plans, context, team, &bridge, false, |_| false);
    }

    /// The ItemBridge and DirectionBridge overloads share their placement gates
    /// and DP while the caller supplies junction availability and avoidance.
    pub fn calculate_bridges(
        plans: &mut Vec<BuildPlanRef>,
        context: &BuildContext<'_>,
        team: TeamId,
        bridge: &BridgeSpec,
        has_junction: bool,
        avoid: impl Fn(&ContentRef) -> bool,
    ) {
        if Self::is_side_place(plans) || plans.is_empty() {
            return;
        }
        let orthogonal = {
            let first = plans[0].borrow();
            let last = plans.last().unwrap().borrow();
            first.x == last.x || first.y == last.y
        };
        if !orthogonal
            || !context
                .world
                .resolve_block(&bridge.block)
                .unlocked_now_rules(
                    context.state.is_campaign(),
                    context.units.network_client,
                    &context.state.rules.researched,
                )
        {
            return;
        }
        Self::smart_calculate_bridges(plans, context, team, bridge, has_junction, avoid);
    }

    fn smart_calculate_bridges(
        plans: &mut Vec<BuildPlanRef>,
        context: &BuildContext<'_>,
        team: TeamId,
        bridge: &BridgeSpec,
        has_junction: bool,
        avoid: impl Fn(&ContentRef) -> bool,
    ) {
        let world = context.world;
        let placeable = |reference: &BuildPlanRef| {
            let plan = reference.borrow();
            let block = plan.block.as_ref().unwrap();
            (Build::valid_place(
                context,
                block,
                team,
                plan.x,
                plan.y,
                plan.rotation,
                true,
                true,
            ) || plan.tile(world).is_some_and(|tile| &tile.block == block))
                && !(!reference.ptr_eq(&plans[0])
                    && plan.build(world).is_some_and(|build| {
                        build.rotation != plan.rotation && avoid(&plan.tile(world).unwrap().block)
                    }))
        };
        const CONVEYOR_COST: i32 = 3;
        const JUNCTION_COST: i32 = 30;
        const BRIDGE_COST: i32 = 200;
        const EMPTY_PENALTY: i32 = 5;
        const INF_COST: i32 = i32::MAX / 2;
        let n = plans.len();
        let mut dp = vec![INF_COST; 2 * n];
        let mut parent = vec![-1_i32; 2 * n];
        dp[0] = 0;
        dp[n] = BRIDGE_COST;

        for i in 1..n {
            let cur = &plans[i];
            let can_place = placeable(cur);
            let need_junction = has_junction
                && cur.borrow().tile(world).is_none_or(|tile| avoid(&tile.block));
            if !can_place && !need_junction {
                continue;
            }
            dp[i] = dp[i - 1].wrapping_add(if can_place {
                CONVEYOR_COST
            } else {
                JUNCTION_COST
            });
            parent[i] = i as i32 - 1;
            if dp[i] < INF_COST && can_place {
                dp[n + i] = dp[i].wrapping_add(BRIDGE_COST);
                parent[n + i] = i as i32 - 1;
            }
            if i >= 2 && can_place {
                let mut empty_penalty = 0_i32;
                if placeable(&plans[i - 1]) {
                    empty_penalty = empty_penalty.wrapping_add(EMPTY_PENALTY);
                }
                for j in (0..=(i - 2)).rev() {
                    let other = &plans[j];
                    let positions_valid = {
                        let cur = cur.borrow();
                        let other = other.borrow();
                        bridge.positions_valid(cur.x, cur.y, other.x, other.y)
                    };
                    if !positions_valid {
                        break;
                    }
                    if placeable(other) {
                        let cost = dp[n + j]
                            .wrapping_add(BRIDGE_COST)
                            .wrapping_add(empty_penalty);
                        if dp[n + i] > cost {
                            dp[n + i] = cost;
                            parent[n + i] = j as i32;
                        }
                        empty_penalty = empty_penalty.wrapping_add(EMPTY_PENALTY);
                    }
                }
            }
            if dp[n + i] < dp[i] {
                dp[i] = dp[n + i];
                parent[i] = parent[n + i];
            }
            if can_place && dp[i] >= INF_COST {
                dp[i] = 0;
                dp[n + i] = BRIDGE_COST;
            }
        }

        let mut result = Vec::new();
        let mut bridge_mode = 0;
        let mut i = n as i32 - 1;
        while i >= 0 {
            let cur = &plans[i as usize];
            let previous = parent[bridge_mode + i as usize];
            if previous == -1 || previous == i - 1 {
                result.push(cur.clone());
                bridge_mode = 0;
                i -= 1;
            } else {
                bridge.apply_to_plans(cur, &plans[previous as usize]);
                result.push(cur.clone());
                i = previous;
                bridge_mode = n;
            }
        }
        result.reverse();
        *plans = result;
    }

    pub fn is_side_place(plans: &[BuildPlanRef]) -> bool {
        if plans.len() < 2 {
            return false;
        }
        let first = plans[0].borrow();
        let second = plans[1].borrow();
        (i32::from(Tile::relative(first.x, first.y, second.x, second.y)) - first.rotation)
            .rem_euclid(2)
            == 1
    }
}
