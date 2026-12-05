// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java
use crate::{
    ContentId, TilePosition,
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf, Rand,
            interp::{Interp, Interpolation},
        },
        structs::object_map::ObjectMap,
    },
    content::{Liquids, Planets},
    core::World,
    ctype::ContentRef,
    entities::UnitWorld,
    game::{GameState, SectorInfo},
    graphics::{
        DrawList, Drawf, Layer, Pal,
        draw::{Primitive, RegionSource},
    },
    type_::{Item, Planet, Sector},
    world::{
        Block, Building, BuildingRef, TILE_SIZE,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            liquid::tiled_frames,
        },
        building_ref::{self, BuildingRefTarget},
        consumers::{Consumer, LandingPadLiquid},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct LandingPad {
    pub arrival_duration: f32,
    pub cooldown_time: f32,
    pub consume_liquid_amount: f32,
    pub consume_liquid: ContentId,
    pub land_effect: String,
    pub cooling_effect: String,
    pub cooling_effect_chance: f32,
    pub liquid_pad: f32,
    pub bottom_color: Color,
    pub land_sound_volume: f32,
    pub land_sound: String,
}
impl Default for LandingPad {
    fn default() -> Self {
        Self {
            arrival_duration: 150.0,
            cooldown_time: 150.0,
            consume_liquid_amount: 100.0,
            consume_liquid: Liquids::WATER,
            land_effect: "podLandShockwave".into(),
            cooling_effect: "none".into(),
            cooling_effect_chance: 0.2,
            liquid_pad: 2.0,
            bottom_color: Pal::DARKER_METAL,
            land_sound_volume: 0.75,
            land_sound: "padLand".into(),
        }
    }
}
impl LandingPad {
    pub fn apply(&self, block: &mut Block) {
        block.has_items = true;
        block.has_liquids = true;
        block.solid = true;
        block.update = true;
        block.configurable = true;
        block.accepts_items = false;
        block.can_overdrive = false;
        block.emit_light = true;
        block.light_radius = 90.0;
    }
    pub fn init(&self, block: &mut Block) {
        block
            .consumers
            .push(Consumer::LandingPadLiquid(LandingPadLiquid::new(
                self.consume_liquid,
                self.consume_liquid_amount,
            )));
    }
    /// Applied only to the current consumer-evaluation block view. The
    /// anonymous consumer captures outer consumeLiquid for efficiency, while
    /// its inherited liquid/amount continue to drive stats and consumption.
    pub fn prepare_consumption(&self, block: &mut Block) {
        for consumer in &mut block.consumers {
            if let Consumer::LandingPadLiquid(consumer) = consumer {
                consumer.efficiency_liquid = self.consume_liquid;
            }
        }
    }
    pub fn outputs_items(&self) -> bool {
        true
    }
    /// Loc.server RPC body. Network transport is supplied by LandingPadContext;
    /// stale/null tiles retain the source's explicit rejection check.
    pub fn landed(
        world: &mut World,
        position: TilePosition,
        state: &GameState,
        planets: &mut [Planet],
        context: &mut impl LandingPadContext,
    ) {
        let Some(building) = world.build_at(position) else {
            return;
        };
        let Some(definition) =
            world.logistics.definitions.get(&building.block.object_id())
        else {
            return;
        };
        let definition = definition.borrow();
        let LogisticsBlock::LandingPad(config) = &*definition else {
            return;
        };
        let land_sound = config.land_sound.clone();
        let land_sound_volume = config.land_sound_volume;
        drop(definition);
        let id = building.id;
        let position = building.tile;
        let LogisticsState::LandingPad(pad) = world.logistics.states.get_mut(&position).unwrap()
        else {
            unreachable!()
        };
        pad.handle_landing(
            &land_sound,
            land_sound_volume,
            &world.buildings[&id],
            state,
            planets,
            context,
        );
    }
}

/// One source-static queue across all LandingPad block definitions. This is
/// stored once by LogisticsRuntime and reset by the actual ResetEvent.
#[derive(Debug)]
pub struct LandingPadQueue {
    pub waiting: ObjectMap<ContentRef, Vec<BuildingRef>>,
    pub last_update_id: i64,
}
impl Default for LandingPadQueue {
    fn default() -> Self {
        Self {
            waiting: ObjectMap::new(),
            last_update_id: -1,
        }
    }
}
impl LandingPadQueue {
    pub fn reset(&mut self) {
        self.waiting.clear();
        self.last_update_id = -1;
    }
    pub fn enqueue(&mut self, item: &Item, building: &Building) {
        self.waiting
            .get_or_insert_with(item.reference(), Vec::new)
            .push(building.reference.clone());
    }
    /// Must run before the current pad's state is borrowed for updateTile, so
    /// synchronous landing RPCs mutate the canonical receiver state first.
    pub fn update_timers(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        state: &GameState,
        planets: &mut [Planet],
        item_capacity: i32,
        delta: f32,
        context: &mut impl LandingPadContext,
    ) -> io::Result<()> {
        if !state.is_campaign() || self.last_update_id == state.update_id {
            return Ok(());
        }
        self.last_update_id = state.update_id;
        let sector = state.rules.sector.unwrap();
        let imports =
            SectorInfo::get_sector_import_rates(sector, planets, state, world.item_count).to_vec();
        let info = &mut planets[sector.planet as usize].sectors[sector.id as usize].info;
        for item in &world.items {
            let imported_per_frame = imports[item.id as usize] / 60.0;
            if imported_per_frame > 0.0 {
                let frames_between_arrival = item_capacity as f32 / imported_per_frame;
                *info.import_cooldown_timers.entry(item.id).or_insert(0.0) +=
                    1.0 / frames_between_arrival * delta;
            } else {
                info.import_cooldown_timers.insert(item.id, 0.0);
            }
        }
        let keys: Vec<_> = self.waiting.keys().cloned().collect();
        for item in keys {
            let pads = self.waiting.get_mut(&item).unwrap();
            let mut index = 0;
            while index < pads.len() {
                if state_for_ref(world, units, &pads[index]).config != Some(item.id()) {
                    pads.swap_remove(index);
                } else {
                    index += 1;
                }
            }
            if !pads.is_empty() {
                // Seq.sort(Floatf) compares priorities after the Java int->float conversion.
                pads.sort_by(|a, b| {
                    (state_for_ref(world, units, a).priority as f32)
                        .total_cmp(&(state_for_ref(world, units, b).priority as f32))
                });
                let first = pads.first().unwrap().clone();
                let head = pads.last().unwrap().clone();
                let position = world.resolve_building_ref(units, &first, None).tile;
                context.landing_pad_landed(world, units, state, planets, position, None)?;
                let first_priority = state_for_ref(world, units, &first).priority;
                let head_priority = state_for_ref(world, units, &head).priority;
                with_pad_state(world, units, &first, |pad| pad.priority = head_priority);
                with_pad_state(world, units, &head, |pad| pad.priority = first_priority);
                pads.clear();
            }
        }
        Ok(())
    }
}

pub trait LandingPadContext {
    fn headless(&self) -> bool;
    fn network_client(&self) -> bool;
    fn random(&mut self) -> &mut Rand;
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32);
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, color: Color);
    fn shake(&mut self, x: f32, y: f32, amount: f32, duration: f32);
    fn unlock_item(&mut self, item: &Item);
    /// Generated Call.landingPadLanded: server transport and immediate local
    /// call. local_state is the currently executing pad state when leased by
    /// the runtime, and must be used rather than dispatching to an older copy.
    fn landing_pad_landed(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        state: &GameState,
        planets: &mut [Planet],
        position: TilePosition,
        local_state: Option<&mut LandingPadBuild>,
    ) -> io::Result<()>;
}

#[derive(Clone, Debug)]
pub struct LandingPadBuild {
    pub config: Option<ContentId>,
    pub priority: i32,
    pub cooldown: f32,
    pub land_particle_timer: f32,
    pub arriving_timer: f32,
    pub arriving: Option<ContentId>,
    pub liquid_removed: f32,
}
impl LandingPadBuild {
    pub const VERSION: u8 = 1;
    pub fn new(random: &mut Rand) -> Self {
        Self {
            config: None,
            priority: random.next_int(),
            cooldown: 0.0,
            land_particle_timer: 0.0,
            arriving_timer: 0.0,
            arriving: None,
            liquid_removed: 0.0,
        }
    }
    pub fn accessible(building: &Building, state: &GameState) -> bool {
        state.rules.editor
            || state.rules.allow_edit_world_processors
            || state.is_campaign()
            || state.rules.infinite_resources
            || (building.team != state.rules.default_team
                && !state.rules.pvp
                && building.team != crate::game::team::DERELICT)
    }
    pub fn is_fake(building: &Building, state: &GameState) -> bool {
        building.team != state.rules.default_team || !state.is_campaign()
    }
    pub fn configure(
        &mut self,
        building: &Building,
        item: &Item,
        state: &GameState,
        network_client: bool,
    ) -> bool {
        if !Self::accessible(building, state)
            || !item.is_on_planet(Some(state.get_planet()), Planets::SUN)
            || !item.unlocked_now_rules(
                state.is_campaign(),
                network_client,
                &state.rules.researched,
            )
        {
            return false;
        }
        self.config = Some(item.id);
        true
    }
    pub fn clear_config(&mut self, building: &Building, state: &GameState) -> bool {
        if !Self::accessible(building, state) {
            return false;
        }
        self.config = None;
        true
    }
    pub fn can_redirect_exports(&self, sector: &Sector, state: &GameState) -> bool {
        self.config.is_some_and(|item| {
            sector.has_base(state)
                && Some(sector.key) != state.rules.sector
                && sector.info.has_export(item)
                && sector.info.destination != state.rules.sector
        })
    }
    pub fn accept_item(&self) -> bool {
        false
    }
    pub fn uses_arrow_cursor(building: &Building, state: &GameState) -> bool {
        !Self::accessible(building, state)
    }
    pub fn should_show_configure(building: &Building, state: &GameState) -> bool {
        Self::accessible(building, state)
    }
    pub fn configure_tap_deselect(
        building: &Building,
        other: &Building,
        state: &GameState,
    ) -> bool {
        building.reference == other.reference || !Self::accessible(building, state)
    }
    pub fn handle_landing(
        &mut self,
        land_sound: &str,
        land_sound_volume: f32,
        building: &Building,
        state: &GameState,
        planets: &mut [Planet],
        context: &mut impl LandingPadContext,
    ) {
        let Some(item) = self.config else {
            return;
        };
        self.cooldown = 1.0;
        self.arriving = Some(item);
        self.arriving_timer = 0.0;
        self.liquid_removed = 0.0;
        context.sound(
            land_sound,
            building.x,
            building.y,
            1.0,
            land_sound_volume,
        );
        if state.is_campaign() && !Self::is_fake(building, state) {
            let sector = state.rules.sector.unwrap();
            planets[sector.planet as usize].sectors[sector.id as usize]
                .info
                .import_cooldown_timers
                .insert(item, 0.0);
        }
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.config.unwrap_or(-1).to_be_bytes())?;
        output.write_all(&self.priority.to_be_bytes())?;
        output.write_all(&self.cooldown.to_be_bytes())?;
        output.write_all(&self.arriving.unwrap_or(-1).to_be_bytes())?;
        output.write_all(&self.arriving_timer.to_be_bytes())?;
        output.write_all(&self.liquid_removed.to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        let mut id = [0; 2];
        input.read_exact(&mut id)?;
        let item = i16::from_be_bytes(id);
        self.config = (item != -1).then_some(item);
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        self.priority = i32::from_be_bytes(bytes);
        input.read_exact(&mut bytes)?;
        self.cooldown = f32::from_be_bytes(bytes);
        if revision >= 1 {
            input.read_exact(&mut id)?;
            let item = i16::from_be_bytes(id);
            self.arriving = (item != -1).then_some(item);
            input.read_exact(&mut bytes)?;
            self.arriving_timer = f32::from_be_bytes(bytes);
            input.read_exact(&mut bytes)?;
            self.liquid_removed = f32::from_be_bytes(bytes);
        }
        Ok(())
    }
    pub fn draw(
        &self,
        config: &LandingPad,
        world: &World,
        building: &Building,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        let block = world.resolve_block(&building.block);
        let liquid = &world.liquids[config.consume_liquid as usize];
        let half = block.size as f32 * TILE_SIZE / 2.0 - config.liquid_pad;
        draw.color = config.bottom_color;
        draw.rect(building.x - half, building.y - half, half * 2.0, half * 2.0);
        draw.reset();
        let fluid = regions.region(&format!(
            "fluid-{}-{}",
            if liquid.gas { "gas" } else { "liquid" },
            liquid.animation_frame(world.time)
        ));
        draw.color = liquid.color;
        draw.color.a = building
            .liquids
            .as_ref()
            .unwrap()
            .get(config.consume_liquid)
            / block.liquid_capacity;
        for tile in tiled_frames(
            block.size,
            building.x,
            building.y,
            [config.liquid_pad; 4],
            TILE_SIZE,
        ) {
            let width = fluid.width - tile.crop_right;
            let height = fluid.height - tile.crop_top;
            draw.sprite_slice(
                &fluid.name,
                [0.0, tile.crop_top, width, height],
                [tile.x, tile.y],
                [width * fluid.scale, height * fluid.scale],
                0.0,
            );
        }
        draw.reset();
        let region = regions.region(&block.name);
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            0.0,
        );
        let pod_name = format!("{}-pod", block.name);
        let pod = regions.region(if regions.has_region(&pod_name) {
            &pod_name
        } else {
            "advanced-launch-pad-pod"
        });
        if self.arriving.is_some() {
            let fin = Mathf::clamp(self.arriving_timer);
            let fout = 1.0 - fin;
            let alpha = Interp::POW5_OUT.apply(fin);
            let mut scale = (1.0 - alpha) * 1.3 + 1.0;
            let x = building.x;
            let y = building.y
                + Interp::POW4_IN.apply(fout)
                    * (100.0 + Mathf::random_seed_range(building.id.wrapping_add(2) as i64, 30.0));
            let rotation = fout * (90.0 + Mathf::random_seed_range(building.id as i64, 50.0));
            draw.z = Layer::EFFECT + 0.001;
            let radius = 0.15 + Interp::POW5_OUT.apply(Mathf::slope(fin));
            radial_light(draw, x, y, 25.0 * (radius + scale - 1.0), alpha);
            draw.color = Pal::ENGINE;
            draw.color.a = alpha;
            for i in 0..4 {
                Drawf::tri(
                    draw,
                    x,
                    y,
                    6.0,
                    40.0 * (radius + scale - 1.0),
                    i as f32 * 90.0 + rotation,
                );
            }
            draw.color = Color::WHITE;
            draw.z = Layer::WEATHER - 1.0;
            scale *= pod.scale;
            let width = pod.width * scale;
            let height = pod.height * scale;
            draw.color.a = alpha;
            Drawf::shadow(draw, x, y, block.size as f32 * TILE_SIZE, fin);
            draw.sprite(&pod.name, x, y, width, height, rotation);
            let offset = Interp::POW3_IN.apply(fout) * 250.0;
            draw.z = Layer::FLYING_UNIT + 1.0;
            draw.color = Color::BLACK;
            draw.color.a = 0.22 * alpha;
            draw.sprite(
                &pod.name,
                x + Angles::trnsx(225.0, offset),
                y + Angles::trnsy(225.0, offset),
                width,
                height,
                rotation,
            );
        } else if self.cooldown > 0.0 {
            Drawf::shadow(
                draw,
                building.x,
                building.y,
                block.size as f32 * TILE_SIZE,
                self.cooldown,
            );
            draw.color.a = self.cooldown;
            draw.mix = Pal::ACCENT;
            draw.mix.a = 1.0 - self.cooldown;
            draw.sprite(
                &pod.name,
                building.x,
                building.y,
                pod.width * pod.scale,
                pod.height * pod.scale,
                0.0,
            );
        }
        draw.reset();
    }
    pub fn draw_light(&self, block: &Block, building: &Building, draw: &mut DrawList) {
        Drawf::light_circle(
            draw,
            building.x,
            building.y,
            block.light_radius,
            Pal::ACCENT,
            Mathf::clamp(Mathf::max(self.cooldown, self.arriving_timer * 1.5)),
        );
    }
}

fn radial_light(draw: &mut DrawList, x: f32, y: f32, radius: f32, alpha: f32) {
    let mut center = Pal::ENGINE;
    center.a = alpha;
    let mut edge = Pal::ENGINE;
    edge.a = 0.0;
    draw.color = Color::WHITE;
    for i in (0..10).step_by(2) {
        let a = i as f32 * 36.0;
        let b = (i + 1) as f32 * 36.0;
        let c = (i + 2) as f32 * 36.0;
        draw.push(Primitive::TexturedQuad {
            region: "white".into(),
            points: [
                [x, y],
                [x + Angles::trnsx(a, radius), y + Angles::trnsy(a, radius)],
                [x + Angles::trnsx(b, radius), y + Angles::trnsy(b, radius)],
                [x + Angles::trnsx(c, radius), y + Angles::trnsy(c, radius)],
            ],
            colors: [center, edge, edge, edge],
        });
    }
}

pub(super) fn state_for_ref<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> &'a LandingPadBuild {
    let state = if let Some(state) = world.logistics.states.get_ref(reference) {
        state
    } else {
        building_ref::find_carried(world, units, reference)
            .unwrap()
            .logistics
            .as_deref()
            .unwrap()
    };
    let LogisticsState::LandingPad(state) = state else {
        unreachable!()
    };
    state
}
pub(super) fn with_pad_state(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    action: impl FnOnce(&mut LandingPadBuild),
) {
    building_ref::with_building_ref(world, units, reference, |target, world, _| {
        let state = match target {
            BuildingRefTarget::Live(id) => {
                let reference = world.buildings[&id].reference.clone();
                world.logistics.states.get_ref_mut(&reference).unwrap()
            }
            BuildingRefTarget::Payload(payload) => payload.logistics.as_deref_mut().unwrap(),
        };
        let LogisticsState::LandingPad(state) = state else {
            unreachable!()
        };
        action(state);
    });
}
