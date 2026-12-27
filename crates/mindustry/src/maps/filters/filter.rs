// Source: core/src/mindustry/maps/Maps.java
// Source: core/src/mindustry/io/JsonIO.java
// Rust dispatch for the Java GenerateFilter class hierarchy and class tags.
use super::*;
use crate::{
    TeamId,
    content::{Blocks, ContentRegistry},
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, ContentType},
    entities::{CombatWorld, UnitCombatAccess},
    world::BlockStore,
    world::blocks::distribution::runtime::LogisticsBlock,
};
use serde_json::{Map as JsonObject, Value};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub enum FilterKind {
    Noise(NoiseFilter),
    Scatter(ScatterFilter),
    Terrain(TerrainFilter),
    Distort(DistortFilter),
    RiverNoise(RiverNoiseFilter),
    Ore(OreFilter),
    OreMedian(OreMedianFilter),
    Median(MedianFilter),
    Blend(BlendFilter),
    Mirror(MirrorFilter),
    Clear(ClearFilter),
    CoreSpawn(CoreSpawnFilter),
    EnemySpawn(EnemySpawnFilter),
    SpawnPath(SpawnPathFilter),
    Logic(LogicFilter),
    RandomItem(RandomItemFilter),
}

#[derive(Clone, Debug)]
pub struct Filter {
    pub seed: i32,
    pub kind: FilterKind,
}

impl Filter {
    pub const ALL_TYPES: [&'static str; 15] = [
        "noise",
        "scatter",
        "terrain",
        "distort",
        "riverNoise",
        "ore",
        "oreMedian",
        "median",
        "blend",
        "mirror",
        "clear",
        "coreSpawn",
        "enemySpawn",
        "spawnPath",
        "logic",
    ];

    pub fn default_type(class: &str, registry: &ContentRegistry) -> Self {
        Self::new(match class {
            "noise" => FilterKind::Noise(NoiseFilter::new(
                registry.block_reference(Blocks::STONE),
                registry.block_reference(Blocks::STONE_WALL),
                registry.block_reference(Blocks::AIR),
            )),
            "scatter" => {
                FilterKind::Scatter(ScatterFilter::new(registry.block_reference(Blocks::AIR)))
            }
            "terrain" => FilterKind::Terrain(TerrainFilter::new(
                registry.block_reference(Blocks::AIR),
                registry.block_reference(Blocks::STONE_WALL),
            )),
            "distort" => FilterKind::Distort(DistortFilter::default()),
            "riverNoise" => FilterKind::RiverNoise(RiverNoiseFilter::new(
                registry.block_reference(Blocks::WATER),
                registry.block_reference(Blocks::DEEPWATER),
                registry.block_reference(Blocks::SAND_WALL),
                registry.block_reference(Blocks::AIR),
            )),
            "ore" => FilterKind::Ore(OreFilter::new(
                registry.block_reference(Blocks::ORE_COPPER),
                registry.block_reference(Blocks::AIR),
            )),
            "oreMedian" => FilterKind::OreMedian(OreMedianFilter::default()),
            "median" => FilterKind::Median(MedianFilter::default()),
            "blend" => FilterKind::Blend(BlendFilter::new(
                registry.block_reference(Blocks::SAND),
                registry.block_reference(Blocks::SAND_WATER),
                registry.block_reference(Blocks::AIR),
            )),
            "mirror" => FilterKind::Mirror(MirrorFilter::default()),
            "clear" => FilterKind::Clear(ClearFilter::new(
                registry.block_reference(Blocks::STONE),
                registry.block_reference(Blocks::AIR),
            )),
            "coreSpawn" => FilterKind::CoreSpawn(CoreSpawnFilter::default()),
            "enemySpawn" => FilterKind::EnemySpawn(EnemySpawnFilter::default()),
            "spawnPath" => {
                FilterKind::SpawnPath(SpawnPathFilter::new(registry.block_reference(Blocks::AIR)))
            }
            "logic" => FilterKind::Logic(LogicFilter::default()),
            "mindustry.maps.filters.RandomItemFilter" => {
                FilterKind::RandomItem(RandomItemFilter::default())
            }
            _ => unreachable!(),
        })
    }

    pub fn is_post_type(class: &str) -> bool {
        matches!(
            class,
            "coreSpawn"
                | "enemySpawn"
                | "spawnPath"
                | "logic"
                | "mindustry.maps.filters.RandomItemFilter"
        )
    }

    pub fn new(kind: FilterKind) -> Self {
        Self { seed: 0, kind }
    }
    pub fn is_post(&self) -> bool {
        matches!(
            self.kind,
            FilterKind::CoreSpawn(_)
                | FilterKind::EnemySpawn(_)
                | FilterKind::SpawnPath(_)
                | FilterKind::Logic(_)
                | FilterKind::RandomItem(_)
        )
    }
    pub fn randomize(&mut self, random: &mut crate::arc::math::Rand) {
        self.seed = random.random_int_max(999_999_999);
    }

    pub fn class_tag(&self) -> &'static str {
        match self.kind {
            FilterKind::Noise(_) => "noise",
            FilterKind::Scatter(_) => "scatter",
            FilterKind::Terrain(_) => "terrain",
            FilterKind::Distort(_) => "distort",
            FilterKind::RiverNoise(_) => "riverNoise",
            FilterKind::Ore(_) => "ore",
            FilterKind::OreMedian(_) => "oreMedian",
            FilterKind::Median(_) => "median",
            FilterKind::Blend(_) => "blend",
            FilterKind::Mirror(_) => "mirror",
            FilterKind::Clear(_) => "clear",
            FilterKind::CoreSpawn(_) => "coreSpawn",
            FilterKind::EnemySpawn(_) => "enemySpawn",
            FilterKind::SpawnPath(_) => "spawnPath",
            FilterKind::Logic(_) => "logic",
            FilterKind::RandomItem(_) => "mindustry.maps.filters.RandomItemFilter",
        }
    }

    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        block_store: &BlockStore,
    ) -> Result<Value, String> {
        let mut object = JsonObject::new();
        object.insert("class".into(), self.class_tag().into());
        if self.seed != 0 {
            object.insert("seed".into(), self.seed.into());
        }
        // Arc Json.writeFields compares each field with a no-argument
        // prototype. Keep the same omission behavior for map genfilters.
        let prototype = Self::default_type(self.class_tag(), registry);
        macro_rules! floats { ($filter:ident, $default:ident, $($field:ident => $key:literal),* $(,)?) => { $(if $filter.$field.to_bits() != $default.$field.to_bits() { object.insert($key.into(), float_value($filter.$field)); })* }; }
        macro_rules! blocks { ($filter:ident, $default:ident, $($field:ident => $key:literal),* $(,)?) => { $(if $filter.$field != $default.$field { object.insert($key.into(), block_store.resolve(&$filter.$field).name.as_str().into()); })* }; }
        match (&self.kind, &prototype.kind) {
            (FilterKind::Noise(filter), FilterKind::Noise(default)) => {
                floats!(filter, default, scale=>"scl", threshold=>"threshold", octaves=>"octaves", falloff=>"falloff", tilt=>"tilt");
                blocks!(filter, default, floor=>"floor", block=>"block", target=>"target");
            }
            (FilterKind::Scatter(filter), FilterKind::Scatter(default)) => {
                floats!(filter, default, chance=>"chance");
                blocks!(filter, default, floor_onto=>"flooronto", floor=>"floor", block=>"block");
            }
            (FilterKind::Terrain(filter), FilterKind::Terrain(default)) => {
                floats!(filter, default, scale=>"scl", threshold=>"threshold", octaves=>"octaves", falloff=>"falloff", magnitude=>"magnitude", circle_scale=>"circleScl", tilt=>"tilt");
                blocks!(filter, default, floor=>"floor", block=>"block");
            }
            (FilterKind::Distort(filter), FilterKind::Distort(default)) => {
                floats!(filter, default, scale=>"scl", magnitude=>"mag");
            }
            (FilterKind::RiverNoise(filter), FilterKind::RiverNoise(default)) => {
                floats!(filter, default, scale=>"scl", threshold=>"threshold", threshold2=>"threshold2", octaves=>"octaves", falloff=>"falloff");
                blocks!(filter, default, floor=>"floor", floor2=>"floor2", block=>"block", target=>"target");
            }
            (FilterKind::Ore(filter), FilterKind::Ore(default)) => {
                floats!(filter, default, scale=>"scl", threshold=>"threshold", octaves=>"octaves", falloff=>"falloff", tilt=>"tilt");
                blocks!(filter, default, ore=>"ore", target=>"target");
            }
            (FilterKind::OreMedian(filter), FilterKind::OreMedian(default)) => {
                floats!(filter, default, radius=>"radius", percentile=>"percentile");
            }
            (FilterKind::Median(filter), FilterKind::Median(default)) => {
                floats!(filter, default, radius=>"radius", percentile=>"percentile");
            }
            (FilterKind::Blend(filter), FilterKind::Blend(default)) => {
                floats!(filter, default, radius=>"radius");
                blocks!(filter, default, block=>"block", floor=>"floor", ignore=>"ignore");
            }
            (FilterKind::Mirror(filter), FilterKind::Mirror(default)) => {
                floats!(filter, default, axis_x=>"axisX", axis_y=>"axisY");
                if filter.angle != default.angle { object.insert("angle".into(), filter.angle.into()); }
                if filter.rotate != default.rotate { object.insert("rotate".into(), filter.rotate.into()); }
            }
            (FilterKind::Clear(filter), FilterKind::Clear(default)) => {
                blocks!(filter, default, target=>"target", replace=>"replace", ignore=>"ignore");
            }
            (FilterKind::CoreSpawn(filter), FilterKind::CoreSpawn(default)) => {
                if filter.amount != default.amount { object.insert("amount".into(), filter.amount.into()); }
            }
            (FilterKind::EnemySpawn(filter), FilterKind::EnemySpawn(default)) => {
                if filter.amount != default.amount { object.insert("amount".into(), filter.amount.into()); }
            }
            (FilterKind::SpawnPath(filter), FilterKind::SpawnPath(default)) => {
                if filter.radius != default.radius { object.insert("radius".into(), filter.radius.into()); }
                blocks!(filter, default, block=>"block");
            }
            (FilterKind::Logic(filter), FilterKind::Logic(default)) => {
                if filter.code != default.code {
                    object.insert("code".into(), filter.code.as_ref().map_or(Value::Null, |code| code.clone().into()));
                }
                if filter.looping != default.looping { object.insert("loop".into(), filter.looping.into()); }
            }
            (FilterKind::RandomItem(filter), FilterKind::RandomItem(default)) => {
                floats!(filter, default, chance=>"chance");
                if filter.drops != default.drops {
                    object.insert("drops".into(), Value::Array(filter.drops.iter().map(|stack| stack.to_json(registry)).collect::<Result<_, _>>()?));
                }
            }
            _ => unreachable!("filter prototype kind mismatch"),
        }
        Ok(Value::Object(object))
    }

    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        let object = value
            .as_object()
            .ok_or("Generation filter must be an object")?;
        let class = object
            .get("class")
            .and_then(Value::as_str)
            .ok_or("Generation filter requires a class tag")?;
        let fully_qualified = class.starts_with("mindustry.maps.filters.");
        let normalized;
        let class = if let Some(class) = class.strip_prefix("mindustry.maps.filters.") {
            let class = class.strip_suffix("Filter").ok_or("Invalid filter class")?;
            let first = class.chars().next().ok_or("Invalid filter class")?;
            normalized = format!(
                "{}{}",
                first.to_ascii_lowercase(),
                &class[first.len_utf8()..]
            );
            normalized.as_str()
        } else {
            class
        };
        macro_rules! floats { ($filter:ident, $($field:ident => $key:literal),* $(,)?) => { $(if let Some(value) = object.get($key) { $filter.$field = float(value, $key)?; })* }; }
        macro_rules! blocks { ($filter:ident, $($field:ident => $key:literal),* $(,)?) => { $(if let Some(value) = object.get($key) { $filter.$field = block(value, registry)?; })* }; }
        let kind = match class {
            "noise" => {
                let mut filter = NoiseFilter::new(
                    registry.block_reference(Blocks::STONE),
                    registry.block_reference(Blocks::STONE_WALL),
                    registry.block_reference(Blocks::AIR),
                );
                floats!(filter, scale=>"scl", threshold=>"threshold", octaves=>"octaves", falloff=>"falloff", tilt=>"tilt");
                blocks!(filter, floor=>"floor", block=>"block", target=>"target");
                FilterKind::Noise(filter)
            }
            "scatter" => {
                let mut filter = ScatterFilter::new(registry.block_reference(Blocks::AIR));
                floats!(filter, chance=>"chance");
                blocks!(filter, floor_onto=>"flooronto", floor=>"floor", block=>"block");
                FilterKind::Scatter(filter)
            }
            "terrain" => {
                let mut filter = TerrainFilter::new(
                    registry.block_reference(Blocks::AIR),
                    registry.block_reference(Blocks::STONE_WALL),
                );
                floats!(filter, scale=>"scl", threshold=>"threshold", octaves=>"octaves", falloff=>"falloff", magnitude=>"magnitude", circle_scale=>"circleScl", tilt=>"tilt");
                blocks!(filter, floor=>"floor", block=>"block");
                FilterKind::Terrain(filter)
            }
            "distort" => {
                let mut filter = DistortFilter::default();
                floats!(filter, scale=>"scl", magnitude=>"mag");
                FilterKind::Distort(filter)
            }
            "riverNoise" => {
                let mut filter = RiverNoiseFilter::new(
                    registry.block_reference(Blocks::WATER),
                    registry.block_reference(Blocks::DEEPWATER),
                    registry.block_reference(Blocks::SAND_WALL),
                    registry.block_reference(Blocks::AIR),
                );
                floats!(filter, scale=>"scl", threshold=>"threshold", threshold2=>"threshold2", octaves=>"octaves", falloff=>"falloff");
                blocks!(filter, floor=>"floor", floor2=>"floor2", block=>"block", target=>"target");
                FilterKind::RiverNoise(filter)
            }
            "ore" => {
                let mut filter = OreFilter::new(
                    registry.block_reference(Blocks::ORE_COPPER),
                    registry.block_reference(Blocks::AIR),
                );
                floats!(filter, scale=>"scl", threshold=>"threshold", octaves=>"octaves", falloff=>"falloff", tilt=>"tilt");
                blocks!(filter, ore=>"ore", target=>"target");
                FilterKind::Ore(filter)
            }
            "oreMedian" => {
                let mut filter = OreMedianFilter::default();
                floats!(filter, radius=>"radius", percentile=>"percentile");
                FilterKind::OreMedian(filter)
            }
            "median" => {
                let mut filter = MedianFilter::default();
                floats!(filter, radius=>"radius", percentile=>"percentile");
                FilterKind::Median(filter)
            }
            "blend" => {
                let mut filter = BlendFilter::new(
                    registry.block_reference(Blocks::SAND),
                    registry.block_reference(Blocks::SAND_WATER),
                    registry.block_reference(Blocks::AIR),
                );
                floats!(filter, radius=>"radius");
                blocks!(filter, block=>"block", floor=>"floor", ignore=>"ignore");
                FilterKind::Blend(filter)
            }
            "mirror" => {
                let mut filter = MirrorFilter::default();
                floats!(filter, axis_x=>"axisX", axis_y=>"axisY");
                if let Some(value) = object.get("angle") {
                    filter.angle = integer(value, "angle")?;
                }
                if let Some(value) = object.get("rotate") {
                    filter.rotate = boolean(value, "rotate")?;
                }
                FilterKind::Mirror(filter)
            }
            "clear" => {
                let mut filter = ClearFilter::new(
                    registry.block_reference(Blocks::STONE),
                    registry.block_reference(Blocks::AIR),
                );
                blocks!(filter, target=>"target", replace=>"replace", ignore=>"ignore");
                FilterKind::Clear(filter)
            }
            "coreSpawn" => {
                let mut filter = CoreSpawnFilter::default();
                if let Some(value) = object.get("amount") {
                    filter.amount = integer(value, "amount")?;
                }
                FilterKind::CoreSpawn(filter)
            }
            "enemySpawn" => {
                let mut filter = EnemySpawnFilter::default();
                if let Some(value) = object.get("amount") {
                    filter.amount = integer(value, "amount")?;
                }
                FilterKind::EnemySpawn(filter)
            }
            "spawnPath" => {
                let mut filter = SpawnPathFilter::new(registry.block_reference(Blocks::AIR));
                if let Some(value) = object.get("radius") {
                    filter.radius = integer(value, "radius")?;
                }
                blocks!(filter, block=>"block");
                FilterKind::SpawnPath(filter)
            }
            "logic" => {
                let mut filter = LogicFilter::default();
                if let Some(value) = object.get("code") {
                    filter.code = if value.is_null() {
                        None
                    } else {
                        Some(
                            value
                                .as_str()
                                .ok_or("Logic filter code must be a string")?
                                .to_owned(),
                        )
                    };
                }
                if let Some(value) = object.get("loop") {
                    filter.looping = boolean(value, "loop")?;
                }
                FilterKind::Logic(filter)
            }
            "randomItem" if fully_qualified => {
                let mut filter = RandomItemFilter::default();
                floats!(filter, chance=>"chance");
                if let Some(value) = object.get("drops") {
                    filter.drops = value
                        .as_array()
                        .ok_or("Random item drops must be an array")?
                        .iter()
                        .map(|value| crate::type_::ItemStack::from_json(value, registry))
                        .collect::<Result<_, _>>()?;
                }
                FilterKind::RandomItem(filter)
            }
            _ => return Err(format!("Unknown generation filter class: {class}")),
        };
        let seed = match object.get("seed") {
            Some(value) => integer(value, "seed")?,
            None => 0,
        };
        Ok(Self { seed, kind })
    }

    /// Editor generation always reads a complete tile buffer, including packed data.
    /// Post filters belong to world generation and are not offered in applied mode.
    pub fn apply_editor(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let content = FilterContentView {
            blocks: &world.blocks,
            environment: &world.environment,
            air: world.block_ref(Blocks::AIR),
            spawn: world.block_ref(Blocks::SPAWN),
        };
        let mut output = Vec::with_capacity(world.tiles.array.len());
        for tile in &world.tiles {
            let mut input = GenerateInput::from_tile(tile, world.width(), world.height());
            self.apply_tile(&mut input, &world.tiles, &content);
            output.push(input);
        }
        for (index, input) in output.into_iter().enumerate() {
            let (x, y, old_block_synthetic) = {
                let tile = world.tiles.geti(index);
                (
                    tile.x as i32,
                    tile.y as i32,
                    world.resolve_block(&tile.block).synthetic(),
                )
            };
            // GenerateFilter.apply updates the floor and validated overlay first,
            // then the block, and finally packed tile data. setBlock can recreate
            // a building and clear fields, so keep this order identical in the
            // editor path as well.
            let new_block_synthetic = world.resolve_block(&input.block).synthetic();
            let apply_floor = world.resolve_block(&input.floor).is_floor();
            let overlay = if apply_floor {
                let has_surface = world
                    .floor(&input.floor)
                    .unwrap()
                    .has_surface(world.resolve_block(&input.floor));
                let needs_surface = world.floor(&input.overlay).unwrap().needs_surface;
                let is_ore = matches!(
                    world.blocks.class(&input.overlay),
                    crate::world::BlockClass::OreBlock
                );
                if !has_surface && needs_surface && is_ore {
                    world.block_ref(Blocks::AIR)
                } else {
                    input.overlay.clone()
                }
            } else {
                input.overlay.clone()
            };
            if apply_floor {
                world.set_floor_ref_with_context(x, y, input.floor.clone(), access, frame);
                world.set_overlay_ref_with_context(x, y, overlay, access, frame);
            }
            if !old_block_synthetic && !new_block_synthetic {
                world.set_block_ref(
                    x,
                    y,
                    input.block,
                    crate::game::team::DERELICT,
                    0,
                    combat,
                    access,
                    frame,
                )?;
            }
            world
                .tiles
                .geti_mut(index)
                .set_packed_data(input.packed_data);
        }
        Ok(())
    }

    pub fn apply_tile(
        &mut self,
        input: &mut GenerateInput,
        tiles: &crate::world::Tiles,
        content: &impl FilterContent,
    ) {
        match &mut self.kind {
            FilterKind::Noise(filter) => {
                filter.seed = self.seed;
                filter.apply_tile(input, tiles, content);
            }
            FilterKind::Scatter(filter) => {
                filter.seed = self.seed;
                filter.apply_tile(input, tiles, content);
            }
            FilterKind::Terrain(filter) => {
                filter.seed = self.seed;
                filter.apply_tile(input, tiles, content);
            }
            FilterKind::Distort(filter) => {
                filter.seed = self.seed;
                filter.apply_tile(input, tiles, content);
            }
            FilterKind::RiverNoise(filter) => {
                filter.seed = self.seed;
                filter.apply_tile(input, tiles, content);
            }
            FilterKind::Ore(filter) => {
                filter.seed = self.seed;
                filter.apply_tile(input, tiles, content);
            }
            FilterKind::OreMedian(filter) => filter.apply_tile(input, tiles, content),
            FilterKind::Median(filter) => filter.apply_tile(input, tiles, content),
            FilterKind::Blend(filter) => filter.apply_tile(input, tiles, content),
            FilterKind::Mirror(filter) => filter.apply_tile(input, tiles, content),
            FilterKind::Clear(filter) => filter.apply_tile(input, tiles, content),
            FilterKind::CoreSpawn(_)
            | FilterKind::EnemySpawn(_)
            | FilterKind::SpawnPath(_)
            | FilterKind::Logic(_)
            | FilterKind::RandomItem(_) => {}
        }
    }

    pub fn apply(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,

        default_team: TeamId,
        wave_team: TeamId,
        run_logic: &mut impl FnMut(
            &LogicFilter,
            &mut World,
            &mut CombatWorld,
            &mut UnitCombatAccess<'_>,
            &mut UnitFrameContext<'_, '_>,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        // The original predicates are concrete CoreBlock/StorageBlock type
        // checks, not mutable Block.flags. Retired definitions remain the same
        // concrete objects while a Tile still refers to them.
        let mut core_ids = HashSet::new();
        let mut storage_ids = HashSet::new();
        for definition in world.logistics.definitions.values() {
            match &*definition.borrow() {
                LogisticsBlock::Core(_) => {
                    core_ids.insert(definition.content_ref().clone());
                    storage_ids.insert(definition.content_ref().clone());
                }
                LogisticsBlock::Storage(_) => {
                    storage_ids.insert(definition.content_ref().clone());
                }
                _ => {}
            }
        }
        let content = FilterContentView {
            blocks: &world.blocks,
            environment: &world.environment,
            air: world.block_ref(Blocks::AIR),
            spawn: world.block_ref(Blocks::SPAWN),
        };
        match &mut self.kind {
            FilterKind::Noise(filter) => {
                filter.seed = self.seed;
                filter.apply(&mut world.tiles, &content);
            }
            FilterKind::Scatter(filter) => {
                filter.seed = self.seed;
                filter.apply(&mut world.tiles, &content);
            }
            FilterKind::Terrain(filter) => {
                filter.seed = self.seed;
                filter.apply(&mut world.tiles, &content);
            }
            FilterKind::Distort(filter) => {
                filter.seed = self.seed;
                filter.apply(&mut world.tiles, &content);
            }
            FilterKind::RiverNoise(filter) => {
                filter.seed = self.seed;
                filter.apply(&mut world.tiles, &content);
            }
            FilterKind::Ore(filter) => {
                filter.seed = self.seed;
                filter.apply(&mut world.tiles, &content);
            }
            FilterKind::OreMedian(filter) => filter.apply(&mut world.tiles, &content),
            FilterKind::Median(filter) => filter.apply(&mut world.tiles, &content),
            FilterKind::Blend(filter) => filter.apply(&mut world.tiles, &content),
            FilterKind::Mirror(filter) => filter.apply(&mut world.tiles, &content),
            FilterKind::Clear(filter) => filter.apply(&mut world.tiles, &content),
            FilterKind::CoreSpawn(filter) => filter
                .apply(world, combat, access, frame, default_team, |id| {
                    core_ids.contains(id)
                })
                .map_err(|error| error.to_string())?,
            FilterKind::EnemySpawn(filter) => {
                let spawn = world.block_ref(Blocks::SPAWN);
                filter.apply(world, &spawn, access, frame);
            }
            FilterKind::SpawnPath(filter) => {
                let spawn = world.block_ref(Blocks::SPAWN);
                filter
                    .apply(world, combat, access, frame, &spawn, wave_team, |id| {
                        core_ids.contains(id)
                    })
                    .map_err(|error| error.to_string())?;
            }
            FilterKind::RandomItem(filter) => filter.apply(
                world,
                &mut *access.world,
                |id| storage_ids.contains(id) || core_ids.contains(id),
                |id| core_ids.contains(id),
            ),
            FilterKind::Logic(filter) => {
                if filter.code.as_deref().is_some_and(|code| !code.is_empty()) {
                    run_logic(filter, world, combat, access, frame)?;
                }
            }
        }
        Ok(())
    }
}

fn float_value(value: f32) -> Value {
    if value.is_finite() {
        Value::from(value)
    } else if value.is_nan() {
        "NaN".into()
    } else if value.is_sign_positive() {
        "Infinity".into()
    } else {
        "-Infinity".into()
    }
}

fn float(value: &Value, field: &str) -> Result<f32, String> {
    match value {
        Value::Number(number) => Ok(number.as_f64().unwrap() as f32),
        Value::String(value) => {
            let value = value
                .strip_suffix("f,")
                .or_else(|| value.strip_suffix('f'))
                .unwrap_or(value);
            value
                .parse()
                .map_err(|_| format!("Invalid filter number: {field}"))
        }
        _ => Err(format!("Filter {field} must be a number")),
    }
}
fn integer(value: &Value, field: &str) -> Result<i32, String> {
    match value {
        Value::Number(number) => Ok(number.as_f64().unwrap() as i32),
        Value::String(value) => value
            .parse()
            .map_err(|_| format!("Invalid filter integer: {field}")),
        _ => Err(format!("Filter {field} must be an integer")),
    }
}
fn boolean(value: &Value, field: &str) -> Result<bool, String> {
    match value {
        Value::Bool(value) => Ok(*value),
        Value::String(value) => Ok(value.eq_ignore_ascii_case("true")),
        _ => Err(format!("Filter {field} must be a boolean")),
    }
}
fn block(value: &Value, registry: &ContentRegistry) -> Result<ContentRef, String> {
    let name = value
        .as_str()
        .ok_or("Filter block must be a content name")?;
    let id = registry
        .id(ContentType::Block, name)
        .or_else(|| {
            registry.id(
                ContentType::Block,
                crate::io::save_file_reader::map_fallback(name),
            )
        })
        .unwrap_or(Blocks::AIR);
    Ok(registry.block_reference(id))
}
