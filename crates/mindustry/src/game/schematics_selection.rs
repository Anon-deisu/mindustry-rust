// Source: core/src/mindustry/game/Schematics.java (create/toPlans)
use super::{Schematic, Schematics, Stile};
use crate::{
    TeamId,
    core::World,
    entities::units::build_plan::{BuildPlan, BuildPlanRef},
    input::placement::Placement,
    io::type_io::Object,
    world::{Block, BlockStore, Building, build::BuildEnvironment, meta::BlockFlag},
};
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

impl Schematics {
    pub fn create(
        world: &World,
        environment: &BuildEnvironment<'_>,
        viewer: Option<TeamId>,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        max_schematic_size: i32,
    ) -> Result<Schematic, String> {
        let area = Placement::normalize_area(x, y, x2, y2, 0, false, max_schematic_size);
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (area.x2, area.y2, area.x, area.y);
        let mut found = false;
        for x in area.x..=area.x2 {
            for y in area.y..=area.y2 {
                let Some(building) = world.build(x, y) else {
                    continue;
                };
                if !building.was_visible
                    || !environment.fog.building_is_discovered(
                        building,
                        viewer,
                        world,
                        &environment.state.rules,
                        environment.state.is_campaign(),
                    )
                {
                    continue;
                }
                let block = real_block(world, building);
                if !visible(block, environment) {
                    continue;
                }
                let top = block.size / 2;
                let bottom = if block.size % 2 == 1 {
                    -block.size / 2
                } else {
                    -(block.size - 1) / 2
                };
                min_x = min_x.min(building.tile_x() + bottom);
                min_y = min_y.min(building.tile_y() + bottom);
                max_x = max_x.max(building.tile_x() + top);
                max_y = max_y.max(building.tile_y() + top);
                found = true;
            }
        }
        if !found {
            return Ok(Schematic::new(Vec::new(), HashMap::new(), 1, 1));
        }
        let mut tiles = Vec::new();
        let mut counted = HashSet::new();
        for x in area.x..=area.x2 {
            for y in area.y..=area.y2 {
                let Some(building) = world.build(x, y) else {
                    continue;
                };
                if !building.was_visible
                    || !environment.fog.building_is_discovered(
                        building,
                        viewer,
                        world,
                        &environment.state.rules,
                        environment.state.is_campaign(),
                    )
                {
                    continue;
                }
                let block = real_block(world, building);
                if counted.contains(&building.tile) || !visible(block, environment) {
                    continue;
                }
                let config = match world.construction.states.get(&building.id) {
                    Some(construct) => construct
                        .last_config
                        .as_deref()
                        .cloned()
                        .unwrap_or(Object::Null),
                    None => world.building_configuration(building.id)?,
                };
                tiles.push(Stile::new(
                    block.reference(),
                    building.tile_x() - min_x,
                    building.tile_y() - min_y,
                    config,
                    building.rotation as i8,
                ));
                counted.insert(building.tile);
            }
        }
        Ok(Schematic::new(
            tiles,
            HashMap::new(),
            max_x - min_x + 1,
            max_y - min_y + 1,
        ))
    }

    pub fn to_plans(
        schematic: &Schematic,
        blocks: &BlockStore,
        environment: &BuildEnvironment<'_>,
        network_client: bool,
        x: i32,
        y: i32,
        check_hidden: bool,
    ) -> Vec<BuildPlanRef> {
        let mut plans: Vec<BuildPlan> = schematic
            .tiles
            .iter()
            .filter(|tile| {
                let block = blocks.resolve(&tile.block);
                (!check_hidden || visible(block, environment))
                    && block.unlocked_now_rules(
                        environment.state.is_campaign(),
                        network_client,
                        &environment.state.rules.researched,
                    )
            })
            .map(|tile| {
                BuildPlan::configured(
                    tile.x as i32 + x - schematic.width / 2,
                    tile.y as i32 + y - schematic.height / 2,
                    tile.rotation as i32,
                    blocks.resolve(&tile.block),
                    if matches!(tile.config, Object::Null) {
                        None
                    } else {
                        Some(Rc::new(tile.config.clone()))
                    },
                )
            })
            .collect();
        plans.sort_by_key(|plan| {
            blocks.resolve(plan.block.as_ref().unwrap())
                .schematic_priority
                .wrapping_neg()
        });
        plans.into_iter().map(BuildPlanRef::from).collect()
    }
}
fn visible(block: &Block, environment: &BuildEnvironment<'_>) -> bool {
    block.is_visible(
        &environment.state.rules,
        Some(environment.visibility),
        environment.advanced_launch_pad_unlocked,
    ) || block.flags.contains(&BlockFlag::Core)
}
fn real_block<'a>(world: &'a World, building: &Building) -> &'a Block {
    let block = world
        .construction
        .states
        .get(&building.id)
        .map_or(&building.block, |construct| &construct.current);
    world.resolve_block(block)
}
