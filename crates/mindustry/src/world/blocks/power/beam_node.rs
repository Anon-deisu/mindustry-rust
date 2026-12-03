// Source: core/src/mindustry/world/blocks/power/BeamNode.java
use crate::{
    TeamId,
    arc::{graphics::Color, math::Rect},
    core::World,
    entities::{Unit, UnitCombatAccess},
    world::{
        Block, Building, BuildingRef, TILE_SIZE, TileRef,
        blocks::{
            defense::block_unit_world::{resolve_building, resolve_building_mut},
            distribution::{
                runtime::{LogisticsBlock, LogisticsState},
                state_refs,
            },
        },
    },
};

pub const MAX_RANGE: i32 = 30;
const DIRECTIONS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

#[derive(Clone, Debug)]
pub struct BeamNode {
    pub range: i32,
    pub laser: String,
    pub laser_end: String,
    pub laser_color1: Color,
    pub laser_color2: Color,
    pub pulse_scl: f32,
    pub pulse_mag: f32,
    pub laser_width: f32,
}
impl Default for BeamNode {
    fn default() -> Self {
        Self {
            range: 5,
            laser: "power-beam".into(),
            laser_end: "power-beam-end".into(),
            laser_color1: Color::WHITE,
            laser_color2: Color::new(1.0, 217.0 / 255.0, 194.0 / 255.0, 1.0),
            pulse_scl: 7.0,
            pulse_mag: 0.05,
            laser_width: 0.4,
        }
    }
}
impl BeamNode {
    pub fn apply(&self, block: &mut Block) {
        super::power_block::apply(block);
        block.consumes_power = false;
        block.outputs_power = false;
        block.draw_disabled = false;
        block.env_enabled |= 2;
        block.allow_diagonal = false;
        block.under_bullets = true;
        block.priority = -1.0;
    }
    pub fn init(&self, block: &mut Block) {
        block.clip_size = block
            .clip_size
            .max(block.size as f32 * TILE_SIZE + (self.range + 1) as f32 * TILE_SIZE * 2.0);
    }
}

#[derive(Clone, Debug)]
pub struct BeamNodeBuild {
    pub links: [Option<BuildingRef>; 4],
    pub dests: [Option<TileRef>; 4],
    pub last_change: i32,
}
impl Default for BeamNodeBuild {
    fn default() -> Self {
        Self {
            links: std::array::from_fn(|_| None),
            dests: std::array::from_fn(|_| None),
            last_change: -2,
        }
    }
}
impl BeamNodeBuild {
    pub fn picked_up(&mut self) {
        self.links.fill(None);
        self.dests.fill(None);
    }
}

pub fn could_connect(
    world: &World,
    access: &UnitCombatAccess<'_>,
    receiver: &BuildingRef,
    direction: usize,
    target: &Block,
    target_x: i32,
    target_y: i32,
) -> bool {
    let building = resolve_building(world, access, receiver, None, None);
    let LogisticsBlock::BeamNode(config) = &world.logistics.definitions[&building.block] else {
        unreachable!()
    };
    let offset = -(target.size - 1) / 2;
    let (min_x, min_y) = (target_x + offset, target_y + offset);
    let (max_x, max_y) = (min_x + target.size - 1, min_y + target.size - 1);
    let (dx, dy) = DIRECTIONS[direction];
    let start = world.block(building.block).size / 2;
    let tile = world.resolve_tile(building.tile_ref());
    for j in 1 + start..=config.range + start {
        let Some(other) = world
            .tiles
            .get(tile.x as i32 + j * dx, tile.y as i32 + j * dy)
        else {
            return false;
        };
        let other_build = other
            .build
            .as_ref()
            .map(|r| resolve_building(world, access, r, None, None));
        if other_build.is_some_and(|b| world.block(b.block).insulated)
            || (world.block(other.block).has_power
                && world.block(other.block).connected_power
                && other_build.map_or(crate::game::team::DERELICT, |b| b.team) == building.team)
        {
            return false;
        }
        if other.x as i32 >= min_x
            && other.y as i32 >= min_y
            && other.x as i32 <= max_x
            && other.y as i32 <= max_y
        {
            return true;
        }
    }
    false
}

/// The canonical team quadtree supplies source visit/tie order.
pub fn get_node_links(
    world: &World,
    access: &UnitCombatAccess<'_>,
    tile: &TileRef,
    block: &Block,
    team: TeamId,
    mut others: impl FnMut(BuildingRef),
) {
    if !world.block_indexer.has_building_tree(team) {
        return;
    }
    let tile = world.resolve_tile(tile);
    let (cx, cy) = (tile.worldx() + block.offset, tile.worldy() + block.offset);
    let s = block.size as f32 * TILE_SIZE / 2.0;
    let r = MAX_RANGE as f32 * TILE_SIZE;
    for i in 0..4 {
        let bounds = match i {
            0 => Rect::new(cx - s, cy - s, r, s * 2.0),
            1 => Rect::new(cx - s, cy - s, s * 2.0, r),
            2 => Rect::new(cx + s - r, cy - s, r, s * 2.0),
            _ => Rect::new(cx - s, cy + s - r, s * 2.0, r),
        };
        let mut closest = None;
        let mut score = f32::MAX;
        for reference in world
            .block_indexer
            .intersect_team_buildings(world, team, bounds)
        {
            let b = resolve_building(world, access, &reference, None, None);
            if matches!(
                world.logistics.definitions.get(&b.block),
                Some(LogisticsBlock::BeamNode(_))
            ) && could_connect(
                world,
                access,
                &reference,
                (i + 2) % 4,
                block,
                tile.x as i32,
                tile.y as i32,
            ) {
                let dst = (b.x - cx) * (b.x - cx) + (b.y - cy) * (b.y - cy);
                if dst <= score {
                    score = dst;
                    closest = Some(reference);
                }
            }
        }
        if let Some(reference) = closest {
            others(reference);
        }
    }
}

pub fn update(world: &mut World, access: &mut UnitCombatAccess<'_>, receiver: &BuildingRef) {
    let change = world.tile_changes;
    let LogisticsState::BeamNode(state) =
        state_refs::state_mut(world, access, receiver, None, None).unwrap()
    else {
        unreachable!()
    };
    if state.last_change == change {
        return;
    }
    state.last_change = change;
    update_directions(world, access, receiver, None, None, None);
}

pub fn update_payload(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    build: &mut Building,
    state: &mut BeamNodeBuild,
    detached_unit: Option<&mut Unit>,
) {
    if state.last_change == world.tile_changes {
        return;
    }
    state.last_change = world.tile_changes;
    let receiver = build.object_ref();
    update_directions(
        world,
        access,
        &receiver,
        Some(build),
        Some(state),
        detached_unit,
    );
}

fn state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    receiver: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    detached: Option<&'a BeamNodeBuild>,
) -> &'a BeamNodeBuild {
    if let Some(state) = detached {
        return state;
    }
    let LogisticsState::BeamNode(state) =
        state_refs::state(world, access, receiver, detached_unit, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    receiver: &BuildingRef,
    detached_unit: Option<&'a mut Unit>,
    detached: Option<&'a mut BeamNodeBuild>,
) -> &'a mut BeamNodeBuild {
    if let Some(state) = detached {
        return state;
    }
    let LogisticsState::BeamNode(state) =
        state_refs::state_mut(world, access, receiver, detached_unit, None).unwrap()
    else {
        unreachable!()
    };
    state
}
fn update_directions(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    receiver: &BuildingRef,
    mut detached_building: Option<&mut Building>,
    mut detached_state: Option<&mut BeamNodeBuild>,
    mut detached_unit: Option<&mut Unit>,
) {
    for (i, (dx, dy)) in DIRECTIONS.into_iter().enumerate() {
        let prev = state(
            world,
            access,
            receiver,
            detached_unit.as_deref(),
            detached_state.as_deref(),
        )
        .links[i]
            .clone();
        {
            let s = state_mut(
                world,
                access,
                receiver,
                detached_unit.as_deref_mut(),
                detached_state.as_deref_mut(),
            );
            s.links[i] = None;
            s.dests[i] = None;
        }
        let building = resolve_building(
            world,
            access,
            receiver,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let LogisticsBlock::BeamNode(config) = &world.logistics.definitions[&building.block] else {
            unreachable!()
        };
        let offset = world.block(building.block).size / 2;
        let range = config.range;
        let team = building.team;
        let tile = world.resolve_tile(building.tile_ref());
        let (x, y) = (tile.x as i32, tile.y as i32);
        for j in 1 + offset..=range + offset {
            let tile = world.tiles.get(x + j * dx, y + j * dy);
            let other = tile.and_then(|t| t.build.as_ref());
            if let Some(other) = other {
                let other_build = resolve_building(
                    world,
                    access,
                    other,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let block = world.block(other_build.block);
                if block.insulated {
                    break;
                }
                if block.has_power
                    && block.connected_power
                    && other_build.team == team
                    && world.logistics.definitions.get(&other_build.block).and_then(LogisticsBlock::power_node).is_none()
                {
                    let other = other.clone();
                    let tile = tile.unwrap().object_ref();
                    let s = state_mut(
                        world,
                        access,
                        receiver,
                        detached_unit.as_deref_mut(),
                        detached_state.as_deref_mut(),
                    );
                    s.links[i] = Some(other);
                    s.dests[i] = Some(tile);
                    break;
                }
            }
        }
        let next = state(
            world,
            access,
            receiver,
            detached_unit.as_deref(),
            detached_state.as_deref(),
        )
        .links[i]
            .clone();
        if next != prev {
            if let Some(prev) = prev {
                let previous = resolve_building(
                    world,
                    access,
                    &prev,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let added = previous
                    .update_group
                    .as_ref()
                    .is_some_and(|group| group.contains(previous.id));
                if added {
                    let previous_pos = previous.pos();
                    let pos = resolve_building(
                        world,
                        access,
                        receiver,
                        detached_unit.as_deref(),
                        detached_building.as_deref(),
                    )
                    .pos();
                    let p = resolve_building_mut(
                        world,
                        access,
                        &prev,
                        detached_unit.as_deref_mut(),
                        detached_building.as_deref_mut(),
                    )
                    .power
                    .as_mut()
                    .unwrap();
                    if let Some(index) = p.links.iter().position(|v| *v == pos) {
                        p.links.remove(index);
                    }
                    let p = resolve_building_mut(
                        world,
                        access,
                        receiver,
                        detached_unit.as_deref_mut(),
                        detached_building.as_deref_mut(),
                    )
                    .power
                    .as_mut()
                    .unwrap();
                    if let Some(index) = p.links.iter().position(|v| *v == previous_pos) {
                        p.links.remove(index);
                    }
                    let graph = world.beam_reflow_power_ref(
                        receiver,
                        access,
                        detached_unit.as_deref_mut(),
                        detached_building.as_deref_mut(),
                    );
                    if resolve_building(
                        world,
                        access,
                        &prev,
                        detached_unit.as_deref(),
                        detached_building.as_deref(),
                    )
                    .power
                    .as_ref()
                    .unwrap()
                    .graph
                        != graph
                    {
                        world.beam_reflow_power_ref(
                            &prev,
                            access,
                            detached_unit.as_deref_mut(),
                            detached_building.as_deref_mut(),
                        );
                    }
                }
            }
            if let Some(next) = next {
                let next_pos = resolve_building(
                    world,
                    access,
                    &next,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                )
                .pos();
                let pos = resolve_building(
                    world,
                    access,
                    receiver,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                )
                .pos();
                let p = resolve_building_mut(
                    world,
                    access,
                    receiver,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )
                .power
                .as_mut()
                .unwrap();
                if !p.links.contains(&next_pos) {
                    p.links.push(next_pos);
                }
                let p = resolve_building_mut(
                    world,
                    access,
                    &next,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )
                .power
                .as_mut()
                .unwrap();
                if !p.links.contains(&pos) {
                    p.links.push(pos);
                }
                world.beam_merge_power_ref(
                    receiver,
                    &next,
                    access,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                );
            }
        }
    }
}
