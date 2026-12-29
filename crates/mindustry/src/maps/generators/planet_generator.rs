// Source: core/src/mindustry/maps/generators/PlanetGenerator.java
use crate::{
    ContentId,
    arc::{
        math::{Rand, Vec3},
        structs::ObjectMap,
        util::noise::Simplex,
    },
    content::{Blocks, Liquids, Weathers},
    core::World,
    ctype::{ContentKey, ContentRef, ContentType},
    game::{GameState, Rules},
    type_::{Planet, Sector, SectorId, SectorRect, Weather, WeatherEntry},
    world::{Tile, TileGen, WorldParams},
};
use std::collections::HashSet;

/// State shared by the concrete procedural planet generators. The terrain passes
/// operate on World directly; no parallel tile world is retained here.
#[derive(Clone, Debug)]
pub struct PlanetGenerator {
    pub base_seed: i32,
    pub seed: i32,
    pub rand: Rand,
}

impl PlanetGenerator {
    pub fn new(base_seed: i32) -> Self {
        Self {
            base_seed,
            seed: 0,
            rand: Rand::new(0),
        }
    }

    pub fn prepare(&mut self, sector: &Sector, params: &WorldParams) {
        self.seed = params.seed_offset.wrapping_add(self.base_seed);
        self.rand.set_seed(
            sector
                .key
                .id
                .wrapping_add(params.seed_offset)
                .wrapping_add(self.base_seed) as i64,
        );
    }

    pub fn generate_tiles(
        &mut self,
        world: &mut World,
        sector: &Sector,
        params: &WorldParams,
        mut generate_tile: impl FnMut(&World, Vec3, &mut TileGen, &mut Rand),
    ) {
        self.prepare(sector, params);
        let (width, height) = (world.width(), world.height());
        let mut rect = sector.rect.clone();
        let mut output = TileGen::new(&world.blocks);
        for y in 0..height {
            for x in 0..width {
                output.reset(&world.blocks);
                let position = rect.project(x as f32 / width as f32, y as f32 / height as f32);
                generate_tile(world, position, &mut output, &mut self.rand);
                world.tiles.set(
                    x,
                    y,
                    Tile::with_blocks(
                        x,
                        y,
                        output.floor.clone(),
                        output.overlay.clone(),
                        output.block.clone(),
                    ),
                );
            }
        }
    }

    pub fn noise(
        rect: &SectorRect,
        x: f32,
        y: f32,
        octaves: f64,
        falloff: f64,
        scale: f64,
        magnitude: f64,
    ) -> f32 {
        let position = rect.clone().project(x, y);
        Simplex::noise3d(
            0,
            octaves,
            falloff,
            1.0 / scale,
            position.x as f64,
            position.y as f64,
            position.z as f64,
        ) * magnitude as f32
    }

    pub fn size_scale(&self) -> f32 {
        3200.0
    }
    pub fn sector_size(&self, sector: &Sector) -> i32 {
        Self::sector_size_with_scale(sector, self.size_scale())
    }
    pub fn sector_size_with_scale(sector: &Sector, scale: f32) -> i32 {
        let result = (sector.rect.radius * scale) as i32;
        if result % 2 == 0 { result } else { result + 1 }
    }

    pub fn allow_landing(planet: &Planet, sector: &Sector, state: &GameState) -> bool {
        planet.allow_launch_to_numbered
            && (sector.has_base(state)
                || sector
                    .near()
                    .iter()
                    .any(|neighbor| planet.sectors[neighbor.id as usize].has_base(state)))
    }
    pub fn get_locked_text(output: &mut String, mut bundle: impl FnMut(&str) -> String) {
        output.push_str("[gray]");
        output.push(crate::ui::fonts::icon_code("lock").unwrap());
        output.push(' ');
        output.push_str(&bundle("locked"));
    }

    pub fn allow_accelerator_landing(planet: &Planet) -> bool {
        planet.allow_launch_to_numbered
    }

    /// The canonical item inventory accessor is supplied by campaign runtime,
    /// including the currently played sector's shared core inventory.
    pub fn find_launch_candidate(
        planet: &Planet,
        destination: &Sector,
        selected: Option<SectorId>,
        state: &GameState,
        network_client: bool,
        required_loadout: Option<&crate::type_::ItemSeq>,
        mut items: impl FnMut(&Sector) -> crate::type_::ItemSeq,
    ) -> Option<SectorId> {
        let selected = selected
            .filter(|key| key.planet == planet.id)
            .map(|key| &planet.sectors[key.id as usize]);
        let valid =
            |sector: &Sector| sector.has_base(state) && !sector.is_attacked(state, network_client);
        if let Some(required) = required_loadout {
            if let Some(selected) = selected {
                if selected.has_base(state)
                    && items(selected).has_seq(required)
                    && !selected.is_attacked(state, network_client)
                {
                    return Some(selected.key);
                }
            }
            let mut closest = None;
            let mut distance = f32::MAX;
            for sector in &planet.sectors {
                if !valid(sector) || !items(sector).has_seq(required) {
                    continue;
                }
                let current = sector.tile.v.dst(destination.tile.v);
                if current < distance {
                    distance = current;
                    closest = Some(sector.key);
                }
            }
            closest
        } else {
            let launch = selected.filter(|sector| valid(sector));
            if launch.is_some_and(|sector| destination.near().contains(&sector.key)) {
                return launch.map(|sector| sector.key);
            }
            if launch.is_none() || destination.preset.is_none() {
                let neighbor = destination
                    .near()
                    .iter()
                    .copied()
                    .find(|key| valid(&planet.sectors[key.id as usize]));
                if neighbor.is_none() && destination.preset.is_some() {
                    if let Some(launch) = launch {
                        return Some(launch.key);
                    }
                    let mut closest = None;
                    let mut distance = f32::MAX;
                    for sector in &planet.sectors {
                        if !valid(sector) {
                            continue;
                        }
                        let current = sector.tile.v.dst2(destination.tile.v);
                        if current < distance {
                            distance = current;
                            closest = Some(sector.key);
                        }
                    }
                    closest
                } else {
                    neighbor
                }
            } else {
                launch.map(|sector| sector.key)
            }
        }
    }

    pub fn add_weather(
        world: &World,
        rules: &mut Rules,
        weathers: &[Weather],
        random: &mut Rand,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) {
        rules.weather.clear();
        for id in Self::weather_types(world, darkness) {
            rules.weather.push(WeatherEntry::for_duration(
                id,
                weathers[id as usize].duration,
                random,
            ));
        }
    }

    pub fn weather_types(
        world: &World,
        darkness: &impl Fn(&World, i32, i32) -> f32,
    ) -> Vec<ContentId> {
        let mut counts = ObjectMap::<ContentRef, i32>::new();
        let mut content = HashSet::<ContentKey>::new();
        for tile in &world.tiles {
            if darkness(world, tile.x as i32, tile.y as i32) >= 3.0 {
                continue;
            }
            let floor = world.floor(&tile.floor).unwrap();
            if let Some(item) = world.resolve_block(&tile.floor).item_drop {
                content.insert(ContentKey {
                    content_type: ContentType::Item,
                    id: item,
                });
            }
            if let Some(item) = world.resolve_block(&tile.overlay).item_drop {
                content.insert(ContentKey {
                    content_type: ContentType::Item,
                    id: item,
                });
            }
            if let Some(liquid) = floor.liquid_drop {
                content.insert(ContentKey {
                    content_type: ContentType::Liquid,
                    id: liquid,
                });
            }
            if !world.resolve_block(&tile.block).is_static() {
                for block in [
                    Some(tile.floor.clone()),
                    (tile.overlay != world.block_ref(Blocks::AIR)).then(|| tile.overlay.clone()),
                ]
                .into_iter()
                .flatten()
                {
                    *counts.get_or_insert_with(block, || 0) += 1;
                }
            }
        }
        // ObjectIntMap.entries walks the backing slots. Java's stable sort
        // retains this order, not tile order, when floor counts tie.
        let Some((dominant, _)) = counts
            .iter()
            .map(|(block, count)| (block, *count.unwrap()))
            .filter(|(_, count)| *count >= 30)
            .min_by_key(|(_, count)| -*count)
        else {
            return Vec::new();
        };
        let name = &world.resolve_block(dominant).name;
        let snow = name.contains("ice") || name.contains("snow");
        let rain = !snow
            && content.contains(&ContentKey {
                content_type: ContentType::Liquid,
                id: Liquids::WATER,
            })
            && !name.contains("sand");
        let desert = !snow && !rain && dominant == &world.block_ref(Blocks::SAND);
        let spores = name.contains("spore") || name.contains("moss") || name.contains("tainted");
        let mut result = Vec::new();
        let mut add = |id: ContentId| {
            result.push(id);
        };
        if snow {
            add(Weathers::SNOW);
        }
        if rain {
            add(Weathers::RAIN);
            add(Weathers::FOG);
        }
        if desert {
            add(Weathers::SANDSTORM);
        }
        if spores {
            add(Weathers::SPORESTORM);
        }
        result
    }
}
