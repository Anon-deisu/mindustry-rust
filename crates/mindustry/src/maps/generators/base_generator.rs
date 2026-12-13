// Source: core/src/mindustry/maps/generators/BaseGenerator.java
use crate::{
    ContentId, EntityId, TeamId,
    ai::{
        Astar,
        base_registry::{BasePart, BaseRegistry},
    },
    arc::math::{
        Angles, Mathf, Rand, Vec2,
        geom::{Geometry, Point2},
    },
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, ContentValue},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    game::{GameState, Schematics},
    io::type_io::Object,
    type_::SectorId,
    world::{
        Block, TILE_SIZE,
        meta::{Attribute, BuildVisibility, VisibilityContext},
    },
};
use std::rc::Rc;

/// Non-state services used to validate a schematic placement. GameState is
/// borrowed only for the actual placement, allowing loadouts to register cores.
pub struct GenerationEnvironment<'a> {
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
    pub planet_id: ContentId,
}

/// The Java overload accepts either Mathf.rand or a concrete generator Rand.
/// Borrowing the world stream only for each draw preserves that distinction,
/// including RNG use inside configuration and placed callbacks.
pub enum GenerationRandom<'a> {
    World,
    Local(&'a mut Rand),
}
impl GenerationRandom<'_> {
    pub fn with<T>(&mut self, world: &mut World, action: impl FnOnce(&mut Rand) -> T) -> T {
        match self {
            Self::World => action(&mut world.rng),
            Self::Local(random) => action(random),
        }
    }

    pub fn chance(&mut self, world: &mut World, probability: f64) -> bool {
        self.with(world, |random| random.chance(probability))
    }

    pub fn random_max(&mut self, world: &mut World, maximum: f32) -> f32 {
        self.with(world, |random| random.random_max(maximum))
    }

    pub fn random_int(&mut self, world: &mut World, minimum: i32, maximum: i32) -> i32 {
        self.with(world, |random| random.random_int(minimum, maximum))
    }

    pub fn range_int(&mut self, world: &mut World, amount: i32) -> i32 {
        self.with(world, |random| random.range_int(amount))
    }
}

pub type PointConfigCallback<'a, E> =
    dyn FnMut(&ContentRef, &Object, &mut dyn FnMut(&mut Point2)) -> Result<Object, E> + 'a;
pub type ConfigureCallback<'a, E> = dyn FnMut(
        &mut World,
        EntityId,
        &Object,
        &mut CombatWorld,
        &mut UnitCombatAccess<'_>,
        &mut UnitFrameContext<'_, '_>,
    ) -> Result<(), E>
    + 'a;

pub struct BaseGeneratorCallbacks<'a, E> {
    pub point_config: &'a mut PointConfigCallback<'a, E>,
    pub configure: &'a mut ConfigureCallback<'a, E>,
}

#[derive(Default)]
pub struct BaseGenerator {
    initialized: bool,
    cores: Vec<(i32, i32)>,
}

impl BaseGenerator {
    const RANGE: i32 = 180;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_difficulty_wall(
        world: &World,
        size: i32,
        difficulty: f32,
        environment: &GenerationEnvironment<'_>,
    ) -> ContentRef {
        let mut walls: Vec<_> = world
            .blocks
            .iter()
            .filter(|block| {
                is_wall(block)
                    && block.is_vanilla()
                    && block.size == size
                    && !block.insulated
                    && matches!(block.build_visibility, BuildVisibility::Shown)
                    && block.subclass.as_deref() != Some("Door")
                    && block.is_on_planet(Some(environment.planet_id), environment.sun_id)
            })
            .collect();
        walls.sort_by(|left, right| float_compare(left.build_time, right.build_time));
        get_frac(&walls, difficulty * 0.91)
            .expect("No difficulty wall matches the active planet")
            .reference()
    }

    pub fn generate<E: From<std::io::Error>>(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        environment: &GenerationEnvironment<'_>,
        bases: &mut BaseRegistry,
        cores: &[(i32, i32)],
        spawn: (i32, i32),
        team: TeamId,
        sector: SectorId,
        difficulty: f32,
        darkness: &impl Fn(&World, i32, i32) -> f32,
        callbacks: &mut BaseGeneratorCallbacks<'_, E>,
    ) -> Result<(), E> {
        self.initialized = true;
        self.cores = cores.to_vec();
        // The source skips base construction when no base schematics are loaded.
        if bases.cores.is_empty() {
            return Ok(());
        }
        world.rng.set_seed(sector.id as i64);
        world.rng.next_double();

        let base_chance = Mathf::lerp(0.7, 2.1, difficulty);
        let resource_chance = 0.5 * base_chance as f64;
        let non_resource_chance = 0.002 * base_chance as f64;
        let passes = if (difficulty as f64) < 0.4 {
            1
        } else if (difficulty as f64) < 0.8 {
            3
        } else {
            5
        };
        let wall = Self::get_difficulty_wall(world, 1, difficulty, environment);
        let wall_large = Self::get_difficulty_wall(world, 2, difficulty, environment);

        for &(x, y) in cores {
            world.set_overlay(x, y, Blocks::AIR, access, combat, frame)?;
            let fraction = (difficulty + world.rng.range(0.4)) / 1.4;
            let part = get_frac(&bases.cores, fraction).unwrap();
            Schematics::place_loadout(
                &part.schematic,
                world,
                combat,
                access,
                frame,
                x,
                y,
                team,
                false,
                |world, building, config, combat, access, frame| {
                    (callbacks.configure)(world, building, config, combat, access, frame)
                },
            )?;
            let building = world
                .tiles
                .getn(x, y)
                .build_id()
                .expect("Core loadout did not place its core");
            let capacity = world
                .resolve_block(&world.buildings[&building].block)
                .item_capacity;
            let items = world.items.active_refs().to_vec();
            for item in items {
                world
                    .buildings
                    .get_mut(&building)
                    .unwrap()
                    .items
                    .as_mut()
                    .unwrap()
                    .add(&item, capacity);
            }
        }

        let coordinates = self.pass_coordinates(world);
        for _ in 0..passes {
            for &(x, y) in &coordinates {
                let tile = world.tiles.getn(x, y);
                if !world.resolve_block(&tile.block).always_replace {
                    continue;
                }
                let overlay_drop = world.resolve_block(&tile.overlay).item_drop.clone();
                let drop = tile_drop(world, x, y);
                let liquid = world.floor(&tile.floor).unwrap().liquid_drop.clone();
                if ((overlay_drop.is_some()
                    || (drop.is_some() && world.rng.chance(non_resource_chance)))
                    || (liquid.is_some() && world.rng.chance(non_resource_chance * 2.0)))
                    && world.rng.chance(resource_chance)
                {
                    let resource = match drop {
                        Some(item) => ContentValue::Item(item),
                        None => ContentValue::Liquid(liquid.unwrap()),
                    };
                    let parts = bases.for_resource(resource);
                    if !parts.is_empty() {
                        let fraction = difficulty + world.rng.range(0.17);
                        let part = Rc::clone(get_frac(parts, fraction).unwrap());
                        Self::try_place(
                            world,
                            combat,
                            access,
                            frame,
                            environment,
                            bases,
                            &part,
                            x,
                            y,
                            team,
                            &mut GenerationRandom::World,
                            darkness,
                            callbacks,
                            None,
                        )?;
                    }
                } else if world.rng.chance(non_resource_chance) {
                    let fraction = world.rng.random_max(1.0);
                    let part = Rc::clone(
                        get_frac(&bases.parts, fraction)
                            .expect("No unrestricted base part is loaded"),
                    );
                    Self::try_place(
                        world,
                        combat,
                        access,
                        frame,
                        environment,
                        bases,
                        &part,
                        x,
                        y,
                        team,
                        &mut GenerationRandom::World,
                        darkness,
                        callbacks,
                        None,
                    )?;
                }
            }
        }

        // Small walls protect only the side facing the player spawn, and never
        // block a neighboring payload transport or payload-handling block.
        'small_walls: for &(x, y) in &coordinates {
            if !world
                .resolve_block(&world.tiles.getn(x, y).block)
                .always_replace
            {
                continue;
            }
            for offset in Geometry::D4 {
                if world
                    .tile(x + offset.x, y + offset.y)
                    .is_some_and(|tile| is_payload_block(world.resolve_block(&tile.block)))
                {
                    continue 'small_walls;
                }
            }
            let angle_to = angle_between_tiles(world, spawn, (x, y));
            for offset in Geometry::D8 {
                if Angles::angle_dist(Angles::angle(offset.x as f32, offset.y as f32), angle_to)
                    > 70.0
                {
                    continue;
                }
                if let Some(other) = world.tile(x + offset.x, y + offset.y) {
                    let block = world.resolve_block(&other.block);
                    if tile_team(world, other.x as i32, other.y as i32) == team
                        && !is_wall(block)
                        && block.subclass.as_deref() != Some("ShockMine")
                    {
                        world.set_block_ref(x, y, wall.clone(), team, 0, combat, access, frame)?;
                        break;
                    }
                }
            }
        }
        'large_walls: for &(x, y) in &coordinates {
            let mut count = 0;
            for cx in 0..2 {
                for cy in 0..2 {
                    let Some(tile) = world.tile(x + cx, y + cy) else {
                        continue 'large_walls;
                    };
                    let block = world.resolve_block(&tile.block);
                    if block.size != 1 || (tile.block != wall && !block.always_replace) {
                        continue 'large_walls;
                    }
                    if tile.block == wall {
                        count += 1;
                    }
                }
            }
            if count >= 3 {
                world.set_block_ref(x, y, wall_large.clone(), team, 0, combat, access, frame)?;
            }
        }

        // Paths are computed from the actual Tile Position (world-space draw
        // coordinates), including the source's fixed 80-world-unit core radius.
        for &core in cores {
            let mut astar = Astar::default();
            let path: Vec<_> = astar
                .pathfind(
                    &world.tiles,
                    core,
                    spawn,
                    |_, tile| {
                        let coordinates = (tile.x as i32, tile.y as i32);
                        if tile_team(world, coordinates.0, coordinates.1)
                            == frame.state.rules.borrow().wave_team
                            && !within_tiles(world, coordinates, core, 10.0 * 8.0)
                        {
                            100000.0
                        } else if world
                            .floor(&tile.floor)
                            .unwrap()
                            .has_surface(world.resolve_block(&tile.floor))
                        {
                            1.0
                        } else {
                            10.0
                        }
                    },
                    |tile| !world.resolve_block(&tile.block).is_static(),
                )
                .into_iter()
                .map(|tile| (tile.x as i32, tile.y as i32))
                .collect();
            for (x, y) in path {
                if !within_tiles(world, (x, y), core, 10.0 * 8.0) {
                    if tile_team(world, x, y) == frame.state.rules.borrow().wave_team {
                        world.set_block_ref(
                            x,
                            y,
                            world.block_ref(Blocks::AIR),
                            0,
                            0,
                            combat,
                            access,
                            frame,
                        )?;
                    }
                    for offset in Geometry::D8 {
                        let (nx, ny) = (x + offset.x, y + offset.y);
                        if world.tile(nx, ny).is_some()
                            && tile_team(world, nx, ny) == frame.state.rules.borrow().wave_team
                        {
                            world.set_block_ref(
                                nx,
                                ny,
                                world.block_ref(Blocks::AIR),
                                0,
                                0,
                                combat,
                                access,
                                frame,
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn post_generate(
        &self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if !self.initialized {
            return Ok(());
        }
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index).object_ref();
            let Some(receiver) = world.tile_build_ref(&tile) else {
                continue;
            };
            let building = world.resolve_building_ref(access.world, &receiver, None);
            if building.tile_ref() != &tile || building.team != frame.state.rules.borrow().wave_team {
                continue;
            }
            let block = world.resolve_tile(&tile).block.clone();
            let definition = world.logistics.definitions.get(&block.object_id());
            let is_node = definition.is_some_and(|definition| definition.borrow().power_node().is_some());
            let is_battery = definition.is_some_and(|definition| matches!(
                &*definition.borrow(),
                crate::world::blocks::distribution::runtime::LogisticsBlock::Battery(_)
            ));
            if is_node {
                crate::net::input_calls::building_configure_any(
                    frame,
                    world,
                    access.world,
                    combat,
                    &receiver,
                    &Object::Point2Array(Vec::new().into()),
                )?;
                // Java evaluates tile.build again after synchronous ConfigEvent callbacks.
                let receiver = world.tile_build_ref(&tile).unwrap();
                crate::world::blocks::construction_lifecycle::placed(
                    world, combat, access, frame, &receiver, None,
                )?;
            } else if is_battery {
                world.resolve_building_ref_mut(access.world, &receiver, None)
                    .power.as_mut().unwrap().status = 1.0;
            }
        }
        Ok(())
    }

    fn pass_coordinates(&self, world: &World) -> Vec<(i32, i32)> {
        let core = self.cores[0];
        let mut coordinates = Vec::new();
        Geometry::circle_bounded(
            core.0,
            core.1,
            world.width(),
            world.height(),
            Self::RANGE,
            |x, y| coordinates.push((x, y)),
        );
        coordinates
    }

    pub fn try_place<E: From<std::io::Error>>(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        environment: &GenerationEnvironment<'_>,
        bases: &BaseRegistry,
        part: &BasePart,
        x: i32,
        y: i32,
        team: TeamId,
        random: &mut GenerationRandom<'_>,
        darkness: &impl Fn(&World, i32, i32) -> f32,
        callbacks: &mut BaseGeneratorCallbacks<'_, E>,
        mut position_callback: Option<
            &mut dyn FnMut(
                &mut World,
                &mut GenerationRandom<'_>,
                i32,
                i32,
                &mut UnitCombatAccess<'_>,
                &mut CombatWorld,
                &mut UnitFrameContext<'_, '_>,
            ) -> Result<(), E>,
        >,
    ) -> Result<bool, E> {
        let rotation = random.with(world, |random| random.range_int(2));
        let schematic = part.schematic.borrow();
        let axis = Vec2::new(
            (schematic.width as f32 / 2.0) as i32 as f32,
            (schematic.height as f32 / 2.0) as i32 as f32,
        );
        drop(schematic);
        let result = Schematics::rotate_fallible(
            &part.schematic,
            rotation,
            &world.blocks,
            |block, config, transform| (callbacks.point_config)(block, config, transform),
        )?;
        let mut rotator = Vec2::new(part.center_x as f32, part.center_y as f32);
        rotator.rotate_around(axis, rotation as f32 * 90.0);
        let (cx, cy) = (x - rotator.x as i32, y - rotator.y as i32);
        let result_tiles = result.borrow().tiles.clone();
        let mut tile_index = 0;
        while tile_index < result_tiles.len() {
            let tile = result_tiles.get(tile_index);
            tile_index += 1;
            let (x, y) = (tile.borrow().x as i32 + cx, tile.borrow().y as i32 + cy);
            if Self::is_taken(
                world,
                frame.state,
                access.world,
                &tile.borrow().block,
                x,
                y,
                darkness,
            ) || (tile.borrow().block == world.block_ref(Blocks::OIL_EXTRACTOR)
                && sum_oil(world, world.resolve_block(&tile.borrow().block), x, y) <= 0.001)
            {
                return Ok(false);
            }
        }
        if let Some(callback) = position_callback.as_mut() {
            let mut tile_index = 0;
        while tile_index < result_tiles.len() {
            let tile = result_tiles.get(tile_index);
            tile_index += 1;
                let (x, y) = {
                    let tile = tile.borrow();
                    (tile.x as i32 + cx, tile.y as i32 + cy)
                };
                callback(world, random, x, y, access, combat, frame)?;
            }
        }
        if let Some(ContentValue::Item(item)) = &part.required
        {
            let mut tile_index = 0;
        while tile_index < result_tiles.len() {
            let tile = result_tiles.get(tile_index);
            tile_index += 1;
                let block = world.resolve_block(&tile.borrow().block);
                if is_drill(block) {
                    let size = block.size;
                    let offset = -(size - 1) / 2;
                    for dx in 0..size {
                        for dy in 0..size {
                            let (ex, ey) = (
                                tile.borrow().x as i32 + cx + offset + dx,
                                tile.borrow().y as i32 + cy + offset + dy,
                            );
                            let Some(placed) = world.tile(ex, ey) else {
                                continue;
                            };
                            if world
                                .floor(&placed.floor)
                                .unwrap()
                                .has_surface(world.resolve_block(&placed.floor))
                            {
                                set_resource(world, bases, ex, ey, item, access, combat, frame)?;
                            }
                            let rx = ex + random.with(world, |random| random.range_int(1));
                            let ry = ey + random.with(world, |random| random.range_int(1));
                            let nearby = world.tiles.getc(rx, ry);
                            let (rx, ry, floor) =
                                (nearby.x as i32, nearby.y as i32, nearby.floor.clone());
                            if world
                                .floor(&floor)
                                .unwrap()
                                .has_surface(world.resolve_block(&floor))
                            {
                                set_resource(world, bases, rx, ry, item, access, combat, frame)?;
                            }
                        }
                    }
                }
            }
        }
        let (place_x, place_y) = {
            let schematic = result.borrow();
            (cx + schematic.width / 2, cy + schematic.height / 2)
        };
        Schematics::place(
            &result,
            world,
            combat,
            access,
            frame,
            place_x,
            place_y,
            team,
            false,
            |world, building, config, combat, access, frame| {
                (callbacks.configure)(world, building, config, combat, access, frame)
            },
        )?;
        if let Some(ContentValue::Item(item)) = &part.required
        {
            let mut tile_index = 0;
        while tile_index < result_tiles.len() {
            let tile = result_tiles.get(tile_index);
            tile_index += 1;
                if is_drill(world.resolve_block(&tile.borrow().block)) {
                    let capacity = world.resolve_block(&tile.borrow().block).item_capacity;
                    if let Some(building) = world.build_mut(tile.borrow().x as i32 + cx, tile.borrow().y as i32 + cy)
                    {
                        if building.block == tile.borrow().block {
                            building.items.as_mut().unwrap().add(item, capacity);
                        }
                    }
                }
            }
        }
        Ok(true)
    }

    pub fn is_taken(
        world: &World,
        state: &GameState,
        units: &UnitWorld,
        block: &ContentRef,
        x: i32,
        y: i32,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) -> bool {
        let block = world.resolve_block(block);
        if state.teams.any_enemy_cores_within(
            state.rules.borrow().wave_team,
            x as f32 * TILE_SIZE + block.offset,
            y as f32 * TILE_SIZE + block.offset,
            state.rules.borrow().enemy_core_build_radius + TILE_SIZE,
            &state.rules.borrow(),
            world,
            units,
        ) {
            return true;
        }
        let offset = -(block.size - 1) / 2;
        for dx in -1..block.size + 1 {
            for dy in -1..block.size + 1 {
                let (x, y) = (x + offset + dx, y + offset + dy);
                if world
                    .tile(x, y)
                    .is_none_or(|tile| !world.resolve_block(&tile.block).always_replace)
                    || darkness(world, x, y) > 0.0
                {
                    return true;
                }
            }
        }
        false
    }
}

fn get_frac<T>(values: &[T], fraction: f32) -> Option<&T> {
    if values.is_empty() {
        return None;
    }
    Some(
        &values
            [((fraction * values.len() as f32) as i32).clamp(0, values.len() as i32 - 1) as usize],
    )
}

fn float_compare(left: f32, right: f32) -> std::cmp::Ordering {
    if left < right {
        return std::cmp::Ordering::Less;
    }
    if left > right {
        return std::cmp::Ordering::Greater;
    }
    let bits = |value: f32| {
        if value.is_nan() {
            0x7fc0_0000_i32
        } else {
            value.to_bits() as i32
        }
    };
    bits(left).cmp(&bits(right))
}

fn tile_team(world: &World, x: i32, y: i32) -> TeamId {
    world.build(x, y).map_or(0, |building| building.team)
}
fn tile_drop(world: &World, x: i32, y: i32) -> Option<crate::type_::ItemRef> {
    let tile = world.tiles.getn(x, y);
    if tile.overlay == world.block_ref(Blocks::AIR) {
        world.resolve_block(&tile.floor).item_drop.clone()
    } else {
        world
            .resolve_block(&tile.overlay)
            .item_drop.clone()
            .or_else(|| world.resolve_block(&tile.floor).item_drop.clone())
    }
}
fn tile_position(world: &World, coordinates: (i32, i32)) -> Vec2 {
    let tile = world.tiles.getn(coordinates.0, coordinates.1);
    let block = world.resolve_block(&tile.block);
    Vec2::new(tile.drawx(block), tile.drawy(block))
}
fn angle_between_tiles(world: &World, from: (i32, i32), to: (i32, i32)) -> f32 {
    let (from, to) = (tile_position(world, from), tile_position(world, to));
    Angles::angle_between(from.x, from.y, to.x, to.y)
}
fn within_tiles(world: &World, from: (i32, i32), to: (i32, i32), radius: f32) -> bool {
    let (from, to) = (tile_position(world, from), tile_position(world, to));
    Mathf::within(from.x, from.y, to.x, to.y, radius)
}
fn set_resource(
    world: &mut World,
    bases: &BaseRegistry,
    x: i32,
    y: i32,
    item: &ContentRef,
    access: &mut UnitCombatAccess<'_>,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    if let Some(ore) = bases.ores.get(item) {
        let tile = world.tiles.getn(x, y).object_ref();
        world.set_overlay_on_tile(&tile, ore.clone(), access, combat, frame, None)?;
    } else if let Some(floor) = bases.ore_floors.get(item) {
        let tile = world.tiles.getn(x, y).object_ref();
        world.set_floor_on_tile(&tile, floor.clone(), access, combat, frame, None)?;
    }
    Ok(())
}
fn sum_oil(world: &World, block: &Block, x: i32, y: i32) -> f32 {
    if world.tile(x, y).is_none() {
        return 0.0;
    }
    let mut sum = 0.0;
    for dx in 0..block.size {
        for dy in 0..block.size {
            if let Some(tile) = world.tile(x + dx + block.size_offset, y + dy + block.size_offset) {
                let floor = world.floor(&tile.floor).unwrap();
                if !block.floating && !block.placeable_liquid && floor.is_deep() {
                    continue;
                }
                sum += world
                    .resolve_block(&tile.floor)
                    .attributes
                    .get(Attribute::OIL);
            }
        }
    }
    sum
}
fn is_drill(block: &Block) -> bool {
    matches!(block.subclass.as_deref(), Some("Drill" | "BurstDrill"))
}
fn is_wall(block: &Block) -> bool {
    matches!(
        block.subclass.as_deref(),
        Some("Wall" | "AutoDoor" | "Door" | "ShieldWall" | "Thruster")
    )
}
fn is_payload_block(block: &Block) -> bool {
    matches!(
        block.subclass.as_deref(),
        Some(
            "PayloadConveyor"
                | "PayloadRouter"
                | "PayloadBlock"
                | "BlockProducer"
                | "Constructor"
                | "SingleBlockProducer"
                | "PayloadDeconstructor"
                | "PayloadLoader"
                | "PayloadUnloader"
                | "PayloadMassDriver"
                | "PayloadSource"
                | "PayloadVoid"
                | "UnitBlock"
                | "UnitFactory"
                | "Reconstructor"
                | "UnitAssembler"
                | "UnitAssemblerModule"
        )
    )
}
