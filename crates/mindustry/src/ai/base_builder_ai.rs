// Source: core/src/mindustry/ai/BaseBuilderAI.java
use super::{BasePart, BaseRegistry, BlockIndexer, PathCost, WaveSpawnEvent, WorldPathAdapter};
use crate::{
    ContentId, TeamId, TilePosition,
    arc::{
        math::{Mathf, Vec2, geom::Point2},
        util::Interval,
    },
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, ContentValue},
    entities::{UnitWorld, unit_creation::UnitCreateContext},
    game::{BlockPlan, BlockPlanRef, Schematics},
    io::type_io::Object,
    world::{
        Building, BuildingRef, TILE_SIZE,
        build::{Build, BuildEnvironment},
        building_ref::{self, BuildingRefTarget},
        edges,
        meta::{BlockFlag, BlockStatus, VisibilityContext},
    },
};
use std::{collections::HashSet, rc::Rc};

pub struct BaseBuilderAI {
    pub team: TeamId,
    timer: Interval,
    pub path: HashSet<TilePosition>,
    calc_path: HashSet<TilePosition>,
    calc_tile: Option<TilePosition>,
    calculating: bool,
    started_calculating: bool,
    found_path: bool,
    calc_count: i32,
    pub total_calcs: i32,
}
impl BaseBuilderAI {
    pub fn new(team: TeamId) -> Self {
        Self {
            team,
            timer: Interval::new(4),
            path: HashSet::new(),
            calc_path: HashSet::new(),
            calc_tile: None,
            calculating: false,
            started_calculating: false,
            found_path: false,
            calc_count: 0,
            total_calcs: 0,
        }
    }

    pub fn update<E: From<std::io::Error>>(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        visibility: &VisibilityContext,
        advanced_launch_pad_unlocked: bool,
        sun_id: ContentId,
        bases: &mut BaseRegistry,
        now_ms: u64,
        _effects: &mut Vec<WaveSpawnEvent>,
        mut point_config: impl FnMut(
            &ContentRef,
            &Object,
            &mut dyn FnMut(&mut Point2),
        ) -> Result<Object, E>,
    ) -> Result<(), E> {
        let state = &*frame.state;
        let data = state.teams.get(self.team).unwrap();
        if let Some(core) = data.cores.first() {
            building_ref::with_building_ref(world, units, core, |target, world, _units| {
                let (building, logistics) = match target {
                    BuildingRefTarget::Live(id) => {
                        let building = world.buildings.get_mut(&id).unwrap();
                        let logistics = &world.logistics.states[&building.tile];
                        (building, logistics)
                    }
                    BuildingRefTarget::Payload(payload) => {
                        (&mut payload.build, payload.logistics.as_deref().unwrap())
                    }
                };
                let crate::world::blocks::distribution::runtime::LogisticsState::Core(core) =
                    logistics
                else {
                    unreachable!()
                };
                for item in world.items.active_refs() {
                    let amount = core.maximum_accepted(state.rules.borrow().core_incinerates);
                    building
                        .items
                        .as_mut()
                        .unwrap()
                        .set(item, amount);
                }
            });
        }
        if state.rules.borrow().teams.get(self.team).ai_core_spawn
            && self.timer.get(1, 360.0, world.time)
            && data.has_core()
        {
            let unit_type = core_unit_type(world, units, &data.cores[0]);
            if !state.is_editor() && data.count_type(unit_type.id()) < data.cores.len() as i32 * 2 {
                spawn_core_unit(world, units, frame, self.team, &unit_type)?;
            }
        }
        let state = &*frame.state;
        let data = state.teams.get(self.team).unwrap();
        let spawner = &*frame.spawner;
        let paths = &mut *frame.paths;
        let environment = BuildEnvironment {
            state,
            fog: frame.fog,
            visibility,
            advanced_launch_pad_unlocked,
            sun_id,
        };
        if !self.calculating
            && (self.timer.get(2, 3.0 * 60.0 * 60.0, world.time) || !self.started_calculating)
            && data.has_core()
        {
            self.calculating = true;
            self.started_calculating = true;
            self.calc_path.clear();
        }
        if self.calculating && self.calc_count >= world.width() * world.height() {
            self.calculating = false;
            self.calc_count = 0;
            self.calc_path.clear();
            self.total_calcs += 1;
        }
        if self.calculating {
            if self.calc_tile.is_none() {
                self.calc_tile = spawner
                    .get_first_spawn(
                        world,
                        state,
                        |core| super::wave_spawner::core_command_position(world, units, core),
                        units,
                    )
                    .map(|tile| tile.pos());
                if self.calc_tile.is_none() {
                    self.calculating = false;
                }
            } else {
                let spawn_positions: Vec<_> = spawner
                    .get_spawns()
                    .iter()
                    .map(|reference| world.resolve_tile(reference).array(world.width()) as i32)
                    .collect();
                let adapter = WorldPathAdapter {
                    world,
                    rules: &state.rules,
                    status_damage: &|reference| units.status_effects.resolve(reference).damage,
                    building_solid: &Building::check_solid,
                };
                let field = paths.ensure_core_field(
                    &adapter,
                    state,
                    &spawn_positions,
                    self.team,
                    PathCost::Ground,
                    now_ms,
                    |building| {
                        super::types::building_status(world, units, building, state)
                            == BlockStatus::NoInput
                    },
                );
                if field.has_complete_weights() {
                    let weights = &field.complete_weights;
                    for _ in 0..50 {
                        let tile = world.tile_at(self.calc_tile.unwrap()).unwrap();
                        let (cx, cy) = (tile.x as i32, tile.y as i32);
                        let mut minimum = i32::MAX;
                        let mut found = false;
                        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                            if let Some(other) = world.tile(cx + dx, cy + dy) {
                                let weight = weights[other.array(world.width())];
                                if weight < minimum && weight != -1 {
                                    minimum = weight;
                                    self.calc_tile = Some(other.pos());
                                    found = true;
                                }
                            }
                        }
                        if !found {
                            self.calc_count = i32::MAX;
                            break;
                        }
                        let tile = world.tile_at(self.calc_tile.unwrap()).unwrap();
                        self.calc_path.insert(tile.pos());
                        for (dx, dy) in [
                            (1, 0),
                            (1, 1),
                            (0, 1),
                            (-1, 1),
                            (-1, 0),
                            (-1, -1),
                            (0, -1),
                            (1, -1),
                        ] {
                            self.calc_path
                                .insert(Point2::pack(tile.x as i32 + dx, tile.y as i32 + dy));
                        }
                        if tile.build_id().is_some_and(|id| {
                            let building = &world.buildings[&id];
                            building.team != self.team
                                && world.resolve_block(&building.block).flags.contains(&BlockFlag::Core)
                        }) {
                            self.calculating = false;
                            self.calc_count = 0;
                            self.path.clear();
                            self.path.extend(self.calc_path.drain());
                            self.calc_tile = None;
                            self.total_calcs += 1;
                            self.found_path = true;
                            break;
                        }
                        self.calc_count += 1;
                    }
                }
            }
        }
        let interval = Mathf::lerp(12.0, 2.0, state.rules.borrow().teams.get(self.team).build_ai_tier);
        if (self.found_path || !self.calculating)
            && data.plans.borrow().is_empty()
            && self.timer.get(0, interval, world.time)
        {
            for _ in 0..6 {
                let position = if !data.cores.is_empty() {
                    let index = world.rng.random_int_max(data.cores.len() as i32 - 1) as usize;
                    let core = world.resolve_building_ref(units, &data.cores[index], None);
                    Some(Vec2::new(core.x, core.y))
                } else if self.team == state.rules.borrow().wave_team && !spawner.get_spawns().is_empty() {
                    let index = world
                        .rng
                        .random_int_max(spawner.get_spawns().len() as i32 - 1)
                        as usize;
                    let tile = world.resolve_tile(&spawner.get_spawns()[index]);
                    Some(Vec2::new(tile.worldx(), tile.worldy()))
                } else {
                    None
                };
                let Some(position) = position else {
                    return Ok(());
                };
                let length = world.rng.random_int_max(150) as f32;
                let mut offset = Vec2::ZERO;
                offset.rnd(&mut world.rng, length);
                let tile = world.tiles.getc(
                    (World::to_tile(position.x) as f32 + offset.x) as i32,
                    (World::to_tile(position.y) as f32 + offset.y) as i32,
                );
                let (x, y, wx, wy) = (tile.x as i32, tile.y as i32, tile.worldx(), tile.worldy());
                if spawner.get_spawns().iter().any(|reference| {
                    let other = world.resolve_tile(reference);
                    Mathf::dst2(other.worldx(), other.worldy(), wx, wy) < (TILE_SIZE * 40.0).powi(2)
                }) {
                    continue;
                }
                let resources = BlockIndexer::drop(world, tile).map(|item| ContentValue::Item(item));
                let parts = if let Some(resource) =
                    resources.filter(|resource| !bases.for_resource(resource.clone()).is_empty())
                {
                    Some(bases.for_resource(resource))
                } else if world.rng.chance(0.01) {
                    Some(&mut bases.parts)
                } else {
                    None
                };
                if let Some(parts) = parts {
                    let part = Rc::clone(
                        &parts[world.rng.random_int_max(parts.len() as i32 - 1) as usize],
                    );
                    if self.try_place(&part, x, y, world, units, &environment, &mut point_config)? {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn try_place<E>(
        &self,
        part: &BasePart,
        x: i32,
        y: i32,
        world: &mut World,
        units: &UnitWorld,
        environment: &BuildEnvironment<'_>,
        point_config: impl FnMut(&ContentRef, &Object, &mut dyn FnMut(&mut Point2)) -> Result<Object, E>,
    ) -> Result<bool, E> {
        let rotation = world.rng.range_int(2);
        let source = part.schematic.borrow();
        let axis = Vec2::new(
            (source.width as f32 / 2.0) as i32 as f32,
            (source.height as f32 / 2.0) as i32 as f32,
        );
        drop(source);
        let result =
            Schematics::rotate_fallible(&part.schematic, rotation, &world.blocks, point_config)?;
        let mut center = Vec2::new(part.center_x as f32, part.center_y as f32);
        center.rotate_around(axis, rotation as f32 * 90.0);
        let (cx, cy) = (x - center.x as i32, y - center.y as i32);
        let result = result.borrow();
        let context = environment.context(world, units);
        for tile in result.tiles.borrow().iter() {
            let tile = tile.borrow();
            let (rx, ry) = (tile.x as i32 + cx, tile.y as i32 + cy);
            if !Build::valid_place(
                &context,
                &tile.block,
                self.team,
                rx,
                ry,
                tile.rotation as i32,
                true,
                true,
            ) {
                return Ok(false);
            }
            let block = world.resolve_block(&tile.block);
            if is_payload_block(block.subclass.as_deref()) {
                for point in edges::get_edges(block.size) {
                    // The source intentionally checks schematic-local tile coordinates.
                    if world
                        .build(tile.x as i32 + point.x, tile.y as i32 + point.y)
                        .is_some()
                    {
                        return Ok(false);
                    }
                }
            }
            if block.solid && world.tile(rx, ry).is_some() {
                for dx in 0..block.size {
                    for dy in 0..block.size {
                        if world
                            .tile(rx + dx + block.size_offset, ry + dy + block.size_offset)
                            .is_some_and(|tile| self.path.contains(&tile.pos()))
                        {
                            return Ok(false);
                        }
                    }
                }
            }
        }
        let (mut correct, mut incorrect, mut any_drills) = (0, 0, false);
        if let Some(ContentValue::Item(required)) = &part.required
        {
            for tile in result.tiles.borrow().iter() {
            let tile = tile.borrow();
                let block = world.resolve_block(&tile.block);
                if matches!(block.subclass.as_deref(), Some("Drill" | "BurstDrill")) {
                    any_drills = true;
                    for dx in 0..block.size {
                        for dy in 0..block.size {
                            let resource = world.tiles.getn(
                                tile.x as i32 + cx + dx + block.size_offset,
                                tile.y as i32 + cy + dy + block.size_offset,
                            );
                            match BlockIndexer::drop(world, resource) {
                                Some(item) if &item == required => correct += 1,
                                Some(_) => incorrect += 1,
                                None => {}
                            }
                        }
                    }
                }
            }
        }
        if any_drills && (incorrect != 0 || correct == 0) {
            return Ok(false);
        }
        let data = environment.state.teams.get(self.team).unwrap();
        for tile in result.tiles.borrow().iter() {
            let tile = tile.borrow();
            data.plans
                .borrow_mut()
                .push_back(BlockPlanRef::new(BlockPlan::new(
                    cx + tile.x as i32,
                    cy + tile.y as i32,
                    tile.rotation as i16,
                    tile.block.clone(),
                    tile.config.clone(),
                )));
        }
        Ok(true)
    }
}

pub(crate) fn core_unit_type(world: &World, units: &UnitWorld, core: &BuildingRef) -> ContentRef {
    let building = world.resolve_building_ref(units, core, None);
    let definition = world.logistics.definitions[&building.block.object_id()].borrow();
    let crate::world::blocks::distribution::runtime::LogisticsBlock::Core(config) =
        &*definition
    else {
        unreachable!()
    };
    config.unit_type.clone()
}
pub(crate) fn spawn_core_unit(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    team: TeamId,
    unit_type: &ContentRef,
) -> std::io::Result<()> {
    let mut detached = units.create_detached_ref(unit_type, team, &frame.state.rules.borrow(), world)?;
    let cores = &frame.state.teams.get(team).unwrap().cores;
    let index = world.rng.random_int_max(cores.len() as i32 - 1) as usize;
    let core = world.resolve_building_ref(units, &cores[index], None);
    detached.unit.x = core.x;
    detached.unit.y = core.y;
    let reference = detached.unit.unit_ref();
    units.add_detached(detached, &mut UnitCreateContext { world, frame })?;
    let unit = units.resolve_ref(world, &reference, None);
    let (x, y) = (unit.x, unit.y);
    frame.emit_plain_effect(&world.timers, "spawn", x, y, 0.0, crate::arc::graphics::Color::WHITE);
    Ok(())
}
fn is_payload_block(class: Option<&str>) -> bool {
    matches!(
        class,
        Some(
            "PayloadBlock"
                | "PayloadConveyor"
                | "PayloadRouter"
                | "PayloadVoid"
                | "PayloadSource"
                | "PayloadLoader"
                | "PayloadUnloader"
                | "PayloadMassDriver"
                | "PayloadDeconstructor"
                | "BlockProducer"
                | "Constructor"
                | "SingleBlockProducer"
                | "UnitBlock"
                | "UnitFactory"
                | "Reconstructor"
                | "UnitAssembler"
                | "UnitAssemblerModule"
        )
    )
}
