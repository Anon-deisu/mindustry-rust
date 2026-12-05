// Source: core/src/mindustry/world/blocks/campaign/Accelerator.java
use crate::{
    ContentId, TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf, Rand, Vec2,
            interp::{Interp, Interpolation},
        },
        settings::Settings,
    },
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    entities::UnitWorld,
    game::{GameState, Universe},
    graphics::{
        DrawList, Drawf, Layer, Pal,
        draw::{BlendMode, Primitive, RegionSource, TextureRegion},
    },
    type_::{ItemSeq, ItemStack, Planet, SectorId},
    world::{
        Block, Building, BuildingRef, Definition, TILE_SIZE,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            storage::CoreBlock,
        },
        building_ref::{self, BuildingRefTarget},
        consumers::{ConsumeItems, Consumer, ConsumerContext},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct Accelerator {
    pub launch_block: ContentRef,
    pub power_buffer_requirement: f32,
    pub launch_candidates: Option<Vec<ContentId>>,
    pub lightning_sounds: Vec<String>,
    pub lightning_sound_volume: f32,
    pub charge_sound: String,
    pub launch_sound: String,
    pub construct_sound: String,
    pub launch_duration: f32,
    pub charge_duration: f32,
    pub build_duration: f32,
    pub land_zoom_interp: Interp,
    pub charge_zoom_interp: Interp,
    pub land_zoom_from: f32,
    pub land_zoom_to: f32,
    pub charge_zoom_to: f32,
    pub charge_rings: i32,
    pub ring_rad_base: f32,
    pub ring_rad_spacing: f32,
    pub ring_rad_pow: f32,
    pub ring_stroke: f32,
    pub ring_speedup: f32,
    pub charge_ring_merge: f32,
    pub ring_arrow_rad: f32,
    pub ring_handle_tilt: f32,
    pub ring_handle_len: f32,
    pub ring_color: Color,
    pub launch_lightning: i32,
    pub lightning_color: Color,
    pub lightning_damage: f32,
    pub lightning_offset: f32,
    pub lightning_length_min: i32,
    pub lightning_length_max: i32,
    pub lightning_launch_chance: f64,
    pub capacities: Vec<i32>,
}
impl Accelerator {
    pub fn new(launch_block: ContentRef) -> Self {
        Self {
            launch_block,
            power_buffer_requirement: 0.0,
            launch_candidates: None,
            lightning_sounds: vec![
                "acceleratorLightning1".into(),
                "acceleratorLightning2".into(),
                "shootArc".into(),
            ],
            lightning_sound_volume: 0.85,
            charge_sound: "acceleratorCharge".into(),
            launch_sound: "acceleratorLaunch".into(),
            construct_sound: "acceleratorConstruct".into(),
            launch_duration: 120.0,
            charge_duration: 220.0,
            build_duration: 120.0,
            land_zoom_interp: Interp::POW4_IN,
            charge_zoom_interp: Interp::POW4_IN,
            land_zoom_from: 0.02,
            land_zoom_to: 4.0,
            charge_zoom_to: 5.0,
            charge_rings: 4,
            ring_rad_base: 60.0,
            ring_rad_spacing: 25.0,
            ring_rad_pow: 1.6,
            ring_stroke: 3.0,
            ring_speedup: 1.4,
            charge_ring_merge: 2.0,
            ring_arrow_rad: 3.0,
            ring_handle_tilt: 0.8,
            ring_handle_len: 30.0,
            ring_color: Pal::ACCENT,
            launch_lightning: 20,
            lightning_color: Pal::ACCENT,
            lightning_damage: 40.0,
            lightning_offset: 24.0,
            lightning_length_min: 5,
            lightning_length_max: 25,
            lightning_launch_chance: 0.8,
            capacities: Vec::new(),
        }
    }
}
impl Accelerator {
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.has_items = true;
        block.has_power = true;
        block.item_capacity = 8000;
        block.configurable = true;
        block.emit_light = true;
        block.light_radius = 70.0;
        block.light_color = Pal::ACCENT;
    }
    /// Runs before Block.init: the launched core's real build requirements are
    /// both the consumer and the per-item construction capacity.
    pub fn init(&mut self, block: &mut Block, launch_requirements: &[ItemStack], item_count: usize) {
        block.item_capacity = 0;
        self.capacities = vec![0; item_count];
        for stack in launch_requirements {
            self.capacities[stack.item as usize] = stack.amount;
            block.item_capacity += stack.amount;
        }
        block.consumers.push(Consumer::Items(ConsumeItems::new(
            launch_requirements.to_vec(),
        )));
    }
    pub fn check_content_array_capacity(&mut self, items: usize) {
        self.capacities.resize(items, 0);
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn launch_duration(&self) -> f32 {
        self.launch_duration + self.charge_duration
    }
    pub fn candidates<'a>(&'a self, current_planet: &'a Planet) -> &'a [ContentId] {
        self.launch_candidates
            .as_deref()
            .unwrap_or(&current_planet.launch_candidates)
    }
}

#[derive(Clone, Debug, Default)]
pub struct AcceleratorBuild {
    pub heat: f32,
    pub status_lerp: f32,
    pub progress: f32,
    pub time: f32,
    pub launch_heat: f32,
    pub launching: bool,
    pub launch_time: f32,
    pub cloud_seed: f32,
}

pub trait AcceleratorLaunchContext {
    /// Renderer.showLaunch must bind this exact BuildingRef as its animator and
    /// call begin_launch on the supplied canonical subclass state.
    fn show_launch(
        &mut self,
        world: &mut World,
        source: BuildingRef,
        state: &mut AcceleratorBuild,
        definition: &Definition<LogisticsBlock>,
    );
    /// Time.runTask uses the application timer, not the game Time.run queue.
    fn schedule_transition(&mut self, delay: f32, task: AcceleratorTransition);
}

pub trait AcceleratorTransitionContext {
    fn unlock_on_land(&mut self, planet: ContentId, settings: &mut Settings);
    fn play_sector(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        universe: &mut Universe,
        settings: &mut Settings,
        registry: &ContentRegistry,
        sector: SectorId,
    ) -> io::Result<()>;
}

#[derive(Clone, Debug)]
pub struct AcceleratorTransition {
    pub source: BuildingRef,
    pub destination: SectorId,
    pub resources: ItemSeq,
}
impl AcceleratorTransition {
    pub fn run(
        self,
        world: &mut World,
        units: &mut UnitWorld,
        universe: &mut Universe,
        settings: &mut Settings,
        registry: &ContentRegistry,
        context: &mut impl AcceleratorTransitionContext,
    ) -> io::Result<()> {
        let block_id =
            building_ref::with_building_ref(world, units, &self.source, |target, world, _| {
                let (block, state) = match target {
                    BuildingRefTarget::Live(id) => {
                        let reference = world.buildings[&id].reference.clone();
                        let LogisticsState::Accelerator(state) =
                            world.logistics.states.get_ref_mut(&reference).unwrap()
                        else {
                            unreachable!()
                        };
                        (world.buildings[&id].block.clone(), state)
                    }
                    BuildingRefTarget::Payload(payload) => {
                        let LogisticsState::Accelerator(state) =
                            payload.logistics.as_deref_mut().unwrap()
                        else {
                            unreachable!()
                        };
                        (payload.build.block.clone(), state)
                    }
                };
                state.launching = false;
                block
            });
        context.unlock_on_land(self.destination.planet, settings);
        universe.clear_loadout_info(settings, world.item_count);
        universe.update_launch_resources(self.resources, settings, registry)?;
        let config = super::accelerator_runtime::borrow_definition(
            &world.logistics.definitions[&block_id.object_id()],
        );
        let core = world.resolve_block(&config.launch_block);
        universe.update_loadout_core(core.reference(), core.size, &core.name, settings);
        drop(config);
        context.play_sector(world, units, universe, settings, registry, self.destination)
    }
}

pub trait AcceleratorAnimationContext {
    fn random(&mut self) -> &mut Rand;
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, color: Color);
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32);
    fn random_sound(&mut self, names: &[String], x: f32, y: f32, pitch: f32, volume: f32);
    fn shake(&mut self, x: f32, y: f32, amount: f32, duration: f32);
    fn lightning(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        team: TeamId,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        angle: f32,
        length: i32,
    ) -> io::Result<()>;
    fn launch_overlay(&mut self, total_duration: f32, margin: f32, remove_delay: f32);
    fn schedule_charge(&mut self, delay: f32, task: AcceleratorCharge);
    fn schedule_dust(&mut self, delay: f32, task: AcceleratorDust);
}

#[derive(Clone, Debug)]
pub struct AcceleratorCharge {
    pub source: BuildingRef,
}
#[derive(Clone, Debug)]
pub struct AcceleratorDust {
    pub source: BuildingRef,
    pub ring: i32,
}

/// Values borrowed from the active Renderer for this one draw call, not a
/// second animation clock or camera owner.
#[derive(Clone, Copy, Debug)]
pub struct AcceleratorLaunchFrame {
    pub land_time: f32,
    pub land_time_in: f32,
    pub display_scale: f32,
    pub ui_scale: f32,
    pub launching: bool,
    pub camera: [f32; 4],
    pub cloud_color: Color,
    pub time: f32,
}

/// These are the launched CoreBlock's resolved source regions. Identity of the
/// selected team region decides whether team tinting is applied.
pub struct AcceleratorCoreRegions<'a> {
    pub region: &'a TextureRegion,
    pub team_region: &'a TextureRegion,
    pub team_base_region: &'a TextureRegion,
    pub thruster1: &'a TextureRegion,
    pub thruster2: &'a TextureRegion,
}

#[derive(Clone, Copy, Debug)]
pub struct AcceleratorCloud {
    pub texture_path: &'static str,
    pub uv: [f32; 4],
    pub scroll: [f32; 2],
    pub center: [f32; 2],
    pub size: [f32; 2],
}

impl AcceleratorCharge {
    pub fn run(
        self,
        world: &mut World,
        units: &mut UnitWorld,
        context: &mut impl AcceleratorAnimationContext,
    ) -> io::Result<()> {
        let building = world.resolve_building_ref(units, &self.source, None);
        let config = super::accelerator_runtime::borrow_definition(
            &world.logistics.definitions[&building.block.object_id()],
        );
        let (x, y, team) = (building.x, building.y, building.team);
        let launch_size = world.resolve_block(&config.launch_block).size;
        drop(config);
        context.effect(
            "coreLaunchConstruct",
            x,
            y,
            launch_size as f32,
            Color::WHITE,
        );
        context.effect("launchAccelerator", x, y, 0.0, Color::WHITE);
        context.shake(x, y, 10.0, 14.0);
        let launch_sound = super::accelerator_runtime::definition(world, units, &self.source)
            .launch_sound.clone();
        context.sound(&launch_sound, x, y, 1.0, 1.0);
        let mut index = 0;
        while index < super::accelerator_runtime::definition(world, units, &self.source).launch_lightning {
            create_lightning(&self.source, world, units, team, x, y, context)?;
            index += 1;
        }
        for ring in 0..13 {
            context.schedule_dust(
                ring as f32 * 2.0,
                AcceleratorDust {
                    source: self.source.clone(),
                    ring,
                },
            );
        }
        Ok(())
    }
}
impl AcceleratorDust {
    pub fn run(
        self,
        world: &World,
        units: &UnitWorld,
        context: &mut impl AcceleratorAnimationContext,
    ) {
        let building = world.resolve_building_ref(units, &self.source, None);
        let radius = world.resolve_block(&building.block).size as f32 / 2.0 + 1.0 + 12.0 * self.ring as f32;
        let rays = Mathf::ceil(radius * Mathf::PI * 2.0 / 6.0);
        for ray in 0..rays {
            if Mathf::chance(context.random(), (0.7 - self.ring as f32 * 0.02) as f64) {
                let angle = ray as f32 * 360.0 / rays as f32;
                let x = building.x + Angles::trnsx(angle, radius);
                let y = building.y + Angles::trnsy(angle, radius);
                if let Some(tile) = world.tile(World::to_tile(x), World::to_tile(y)) {
                    let rotation = angle + context.random().range(30.0);
                    let scale = 1.7 + context.random().range(0.15);
                    let mut color = world.resolve_block(&tile.floor).map_color;
                    color.mul(scale);
                    context.effect(
                        "coreLandDust",
                        tile.x as f32 * TILE_SIZE,
                        tile.y as f32 * TILE_SIZE,
                        rotation,
                        color,
                    );
                }
            }
        }
    }
}

impl AcceleratorBuild {
    pub const VERSION: u8 = 1;
    pub fn update(&mut self, config: &Accelerator, building: &Building, delta: f32) {
        self.heat = Mathf::lerp_delta(
            self.heat,
            if self.launching {
                1.0
            } else {
                building.efficiency
            },
            0.05,
            delta,
        );
        self.status_lerp = Mathf::lerp_delta(
            self.status_lerp,
            building.power.as_ref().unwrap().status,
            0.05,
            delta,
        );
        if !self.launching {
            self.time += delta * building.efficiency;
        } else {
            self.time = Mathf::slerp_delta(self.time, 0.0, 0.4, delta);
        }
        self.launch_heat = Mathf::lerp_delta(
            self.launch_heat,
            if self.launching { 1.0 } else { 0.0 },
            0.1,
            delta,
        );
        if building.efficiency >= 0.0 {
            self.progress = Mathf::min(
                self.progress + delta * building.efficiency / config.build_duration,
                1.0,
            );
        }
    }
    pub fn is_core_built(&self) -> bool {
        self.progress >= 1.0
    }
    pub fn progress(&self) -> f32 {
        self.progress
    }
    pub fn needs_battery_power(
        &self,
        config: &Accelerator,
        world: &World,
        building: &Building,
    ) -> bool {
        world.logistics.graphs[&building.power.as_ref().unwrap().graph].battery_stored(world)
            < config.power_buffer_requirement
            && !self.launching
    }
    pub fn can_launch(
        &self,
        config: &Accelerator,
        world: &World,
        position: TilePosition,
        state: &GameState,
        network_client: bool,
    ) -> bool {
        let Some(building) = world.build_at(position) else {
            return false;
        };
        !building.dead
            && world
                .tile_at(building.tile)
                .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference))
            && !network_client
            && state.is_campaign()
            && building.efficiency > 0.0
            && world.logistics.graphs[&building.power.as_ref().unwrap().graph].battery_stored(world)
                >= config.power_buffer_requirement - 0.00001
            && self.progress >= 1.0
            && !self.launching
    }
    pub fn maximum_accepted(
        &self,
        config: &Accelerator,
        launch_block: &Block,
        item: ContentId,
    ) -> i32 {
        config.capacities[item as usize]
            + if self.is_core_built() {
                launch_block.item_capacity
            } else {
                0
            }
    }
    pub fn accept_item(
        &self,
        config: &Accelerator,
        launch_block: &Block,
        building: &Building,
        item: ContentId,
    ) -> bool {
        building.items.as_ref().unwrap().get(item)
            < self.maximum_accepted(config, launch_block, item)
    }
    /// Selection callback: rechecks the source guard, consumes the core build
    /// costs, retains remaining cargo and drains the real connected batteries.
    pub fn launch_to(
        &mut self,
        definition: &Definition<LogisticsBlock>,
        world: &mut World,
        source: BuildingRef,
        state: &GameState,
        network_client: bool,
        destination: SectorId,
        context: &mut impl AcceleratorLaunchContext,
    ) -> bool {
        let Some(building) = world
            .buildings
            .get(&source.current_id())
            .filter(|building| building.reference == source)
        else {
            return false;
        };
        let position = building.tile;
        let can_launch = {
            let config = super::accelerator_runtime::borrow_definition(definition);
            self.can_launch(&config, world, position, state, network_client)
        };
        if !can_launch {
            return false;
        }
        let id = world.build_at(position).unwrap().id;
        let block_id = world.buildings[&id].block.clone();
        let building = world.buildings.get_mut(&id).unwrap();
        building.consume(
            world.blocks.resolve(&block_id),
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        let mut resources = ItemSeq::new(world.item_count);
        resources.add_module(building.items.as_ref().unwrap());
        building.items.as_mut().unwrap().clear();
        let graph_id = building.power.as_ref().unwrap().graph;
        let mut graph = world.logistics.graphs.remove(&graph_id).unwrap();
        let requirement = super::accelerator_runtime::borrow_definition(definition)
            .power_buffer_requirement;
        graph.use_batteries(world, requirement);
        world.logistics.graphs.insert(graph_id, graph);
        self.progress = 0.0;
        context.show_launch(world, source.clone(), self, definition);
        let delay = super::accelerator_runtime::borrow_definition(definition)
            .launch_duration() - 6.0;
        context.schedule_transition(
            delay,
            AcceleratorTransition {
                source,
                destination,
                resources,
            },
        );
        true
    }
    pub fn begin_launch(
        &mut self,
        definition: &Definition<LogisticsBlock>,
        building: &Building,
        launch_block: &Block,
        launching: bool,
        context: &mut impl AcceleratorAnimationContext,
    ) {
        if !launching {
            return;
        }
        self.launching = true;
        context.effect(
            "coreLaunchConstruct",
            building.x,
            building.y,
            launch_block.size as f32,
            Color::WHITE,
        );
        self.cloud_seed = context.random().random_max(1.0);
        let launch_duration = super::accelerator_runtime::borrow_definition(definition)
            .launch_duration();
        context.launch_overlay(launch_duration, 30.0, 6.0);
        let charge_sound = super::accelerator_runtime::borrow_definition(definition)
            .charge_sound.clone();
        context.sound(&charge_sound, building.x, building.y, 1.0, 1.0);
        let construct_sound = super::accelerator_runtime::borrow_definition(definition)
            .construct_sound.clone();
        context.sound(&construct_sound, building.x, building.y, 1.0, 1.0);
        let charge_duration = super::accelerator_runtime::borrow_definition(definition)
            .charge_duration;
        context.schedule_charge(
            charge_duration,
            AcceleratorCharge {
                source: building.reference.clone(),
            },
        );
    }
    pub fn end_launch(&mut self) {
        self.launching = false;
        self.launch_time = 0.0;
    }
    pub fn land_music(&self) -> Option<&str> {
        None
    }
    pub fn update_launch(
        &mut self,
        definition: &Definition<LogisticsBlock>,
        world: &mut World,
        units: &mut UnitWorld,
        source: &BuildingRef,
        land_time_in: f32,
        delta: f32,
        context: &mut impl AcceleratorAnimationContext,
    ) -> io::Result<()> {
        let building = world.resolve_building_ref(units, source, None);
        let (x, y, team) = (building.x, building.y, building.team);
        let (remaining, launch_duration, chance) = {
            let config = super::accelerator_runtime::borrow_definition(definition);
            let remaining = land_time_in * config.launch_duration();
            self.launch_time = config.launch_duration() - remaining;
            let charge_fin = 1.0 - Mathf::clamp(
                (1.0 - land_time_in) / (config.charge_duration / config.launch_duration()),
            );
            (
                remaining,
                config.launch_duration,
                config.lightning_launch_chance * Interp::POW3_IN.apply(1.0 - charge_fin) as f64,
            )
        };
        if remaining > launch_duration
            && Mathf::chance_delta(
                context.random(),
                chance,
                delta,
            )
        {
            let angle = context.random().random_max(360.0);
            let pitch = 1.0 + context.random().range(0.1);
            let (sounds, volume) = {
                let config = super::accelerator_runtime::borrow_definition(definition);
                (config.lightning_sounds.clone(), config.lightning_sound_volume)
            };
            context.random_sound(
                &sounds,
                x,
                y,
                pitch,
                volume,
            );
            let (color, damage, offset, length_min, length_max) = {
                let config = super::accelerator_runtime::borrow_definition(definition);
                (config.lightning_color, config.lightning_damage, config.lightning_offset,
                    config.lightning_length_min, config.lightning_length_max)
            };
            let length = context
                .random()
                .random_int(length_min, length_max);
            context.lightning(
                world,
                units,
                team,
                color,
                damage,
                x + Angles::trnsx(angle, offset),
                y + Angles::trnsy(angle, offset),
                angle,
                length,
            )?;
        }
        Ok(())
    }
    pub fn zoom_launch(
        &self,
        config: &Accelerator,
        building: &Building,
        land_time: f32,
        land_time_in: f32,
        ui_scale: f32,
        random: &mut Rand,
    ) -> (Vec2, f32) {
        let raw_time = config.launch_duration() - land_time;
        let shake = if raw_time < config.charge_duration {
            Interp::POW10_IN.apply(Mathf::clamp(raw_time / config.charge_duration))
        } else {
            0.0
        };
        let mut offset = Vec2::ZERO;
        offset.set_to_random_direction(random).scl(shake * 2.0);
        let position = Vec2::new(building.x + offset.x, building.y + offset.y);
        let zoom = if raw_time < config.charge_duration {
            config.charge_zoom_interp.apply_range(
                ui_scale * config.land_zoom_to,
                ui_scale * config.charge_zoom_to,
                raw_time / config.charge_duration,
            )
        } else {
            let fraction = config.charge_duration / config.launch_duration();
            let fin = 1.0 - Mathf::clamp((1.0 - land_time_in) - fraction) / (1.0 - fraction);
            config.land_zoom_interp.apply_range(
                ui_scale * config.land_zoom_from,
                ui_scale * config.land_zoom_to,
                fin,
            )
        };
        (position, zoom)
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.progress.to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        if revision >= 1 {
            let mut bytes = [0; 4];
            input.read_exact(&mut bytes)?;
            self.progress = f32::from_be_bytes(bytes);
        }
        Ok(())
    }
    pub fn draw(
        &self,
        config: &Accelerator,
        block: &Block,
        building: &Building,
        launch_block: &Block,
        launch_icon: &TextureRegion,
        generated_icons: &[TextureRegion],
        team_color: Color,
        time: f32,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        sprite(regions, draw, &block.name, building.x, building.y, 0.0);
        let arrow_name = format!("{}-launch-arrow", block.name);
        let arrow = regions.region(if regions.has_region(&arrow_name) {
            &arrow_name
        } else {
            "launch-arrow"
        });
        for layer in 0..4 {
            let length = 7.0 + layer as f32 * 5.0;
            draw.color = Pal::DARK_METAL;
            draw.color.lerp(team_color, self.status_lerp);
            draw.color.lerp(
                Pal::DARK_METAL,
                Mathf::absin(time + layer as f32 * 50.0, 10.0, 1.0),
            );
            for i in 0..4 {
                let rotation = i as f32 * 90.0 + 45.0;
                region_sprite(
                    draw,
                    &arrow,
                    building.x + Angles::trnsx(rotation, length),
                    building.y + Angles::trnsy(rotation, length),
                    rotation + 180.0,
                );
            }
        }
        if self.launching {
            draw.reset();
            draw.blend = BlendMode::Additive;
            radial_light(
                draw,
                building.x,
                building.y,
                15,
                launch_block.size as f32 * TILE_SIZE,
                Pal::ACCENT,
                self.launch_time / config.charge_duration,
            );
            draw.blend = BlendMode::Normal;
            region_sprite(draw, launch_icon, building.x, building.y, 0.0);
            draw.z = Layer::BULLET;
            draw.mix = Pal::ACCENT;
            draw.mix.a = Mathf::clamp(self.launch_time / config.charge_duration);
            draw.color = Color::WHITE;
            draw.color.a = Interp::POW2_IN.apply(Mathf::clamp(
                self.launch_time / config.charge_duration * 0.7,
            ));
            region_sprite(draw, launch_icon, building.x, building.y, 0.0);
            draw.reset();
        } else {
            Drawf::shadow(
                draw,
                building.x,
                building.y,
                launch_block.size as f32 * TILE_SIZE * 2.0,
                self.progress,
            );
            draw.z = Layer::BLOCK_BUILDING;
            draw.color = Pal::ACCENT;
            draw.color.a = self.heat;
            for region in generated_icons {
                draw.push(Primitive::BlockBuild {
                    region: region.name.clone(),
                    center: [building.x, building.y],
                    size: [region.width * region.scale, region.height * region.scale],
                    rotation: 0.0,
                    progress: self.progress,
                    time: self.time,
                    alpha: self.heat,
                });
            }
            draw.reset();
        }
        if self.heat < 0.0001 {
            return;
        }
        let radius =
            block.size as f32 * TILE_SIZE / 2.0 * 0.74 * Mathf::lerp(1.0, 1.3, self.launch_heat);
        draw.z = Layer::BULLET - 0.0001;
        draw.stroke = 1.75 * self.heat;
        draw.color = Pal::ACCENT;
        square(
            draw,
            building.x,
            building.y,
            radius * 1.22,
            Mathf::lerp(45.0, 0.0, self.launch_heat),
        );
        draw.stroke = 3.0 * self.heat;
        square(
            draw,
            building.x,
            building.y,
            radius * Mathf::lerp(1.0, 1.3, self.launch_heat),
            45.0 + self.time / 2.0,
        );
        square(
            draw,
            building.x,
            building.y,
            radius * Mathf::lerp(1.0, 1.8, self.launch_heat),
            Mathf::lerp(45.0, 0.0, self.launch_heat) - self.time / 2.0,
        );
        draw.color = team_color;
        draw.color.a = Mathf::clamp(self.heat * 3.0);
        for i in 0..4 {
            let rotation = i as f32 * 90.0 + 45.0 + (-self.time / 3.0) % 360.0;
            let length = 26.0 * self.heat * Mathf::lerp(1.0, 1.5, self.launch_heat);
            region_sprite(
                draw,
                &arrow,
                building.x + Angles::trnsx(rotation, length),
                building.y + Angles::trnsy(rotation, length),
                rotation + 180.0,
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
            block.light_color,
            self.launch_heat,
        );
    }
    pub fn draw_launch_global_z(
        &self,
        config: &Accelerator,
        building: &Building,
        land_time_in: f32,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        let charge_fraction = config.charge_duration / config.launch_duration();
        let charge_fin = 1.0 - Mathf::clamp((1.0 - land_time_in) / charge_fraction);
        let fin =
            1.0 - Mathf::clamp((1.0 - land_time_in) - charge_fraction) / (1.0 - charge_fraction);
        let charge_fout = Mathf::clamp(1.0 - charge_fin - (1.0 - fin) * 2.0);
        let spacing = 1.0 / (config.charge_rings as f32 + config.charge_ring_merge);
        for ring in 0..config.charge_rings {
            let cfin = Mathf::clamp(
                (charge_fout * config.ring_speedup - spacing * ring as f32)
                    / (spacing * (1.0 + config.charge_ring_merge)),
            );
            if cfin > 0.0 {
                self.draw_ring(
                    config,
                    building,
                    config.ring_rad_base
                        + config.ring_rad_spacing * Mathf::pow(ring as f32, config.ring_rad_pow),
                    cfin,
                    regions,
                    draw,
                );
            }
        }
    }
    pub fn draw_launch(
        &self,
        config: &Accelerator,
        building: &Building,
        launch_block: &Block,
        core: &CoreBlock,
        core_regions: &AcceleratorCoreRegions<'_>,
        team_color: Color,
        frame: AcceleratorLaunchFrame,
        draw: &mut DrawList,
        random: &mut Rand,
    ) -> Option<AcceleratorCloud> {
        let fraction = config.charge_duration / config.launch_duration();
        let fin = 1.0 - Mathf::clamp((1.0 - frame.land_time_in) - fraction) / (1.0 - fraction);
        let raw_time = config.launch_duration() - frame.land_time;
        let fout = 1.0 - fin;
        let scale = frame.ui_scale * 4.0 / frame.display_scale;
        let pfin = Interp::POW3_OUT.apply(fin);
        let pf = Interp::POW2_IN.apply(fout);
        draw.color = Pal::LIGHT_TRAIL;
        Angles::rand_len_particles(1, pfin, 100, 800.0 * scale * pfin, |x, y, ffin, _| {
            draw.stroke = scale * ffin * pf * 3.0;
            let angle = Mathf::angle(x, y);
            let length = (ffin * 20.0 + 1.0) * scale;
            draw.line(
                [building.x + x, building.y + y],
                [
                    building.x + x + Angles::trnsx(angle, length),
                    building.y + y + Angles::trnsy(angle, length),
                ],
            );
        });
        draw.color = Color::WHITE;
        if raw_time >= config.charge_duration {
            self.draw_landing(
                config,
                building,
                launch_block,
                core,
                core_regions,
                team_color,
                frame,
                fin,
                draw,
                random,
            );
        }
        draw.color = Color::WHITE;
        draw.mix = Color::WHITE;
        draw.mix.a = Interp::POW5_IN.apply(fout);
        if frame.launching {
            let f = Mathf::clamp(1.0 - fout * 12.0);
            if f > 0.001 {
                draw.mix = Pal::ACCENT;
                draw.mix.a = f;
            }
        }
        if frame.cloud_color.a > 0.0001 {
            let scaling = CoreBlock::CLOUD_SCALING;
            let camera_scale = Mathf::max(
                1.0 + Mathf::clamp(fin + CoreBlock::C_FIN_OFFSET) * CoreBlock::C_FIN_SCL,
                0.0,
            ) * frame.display_scale;
            let [x, y, width, height] = frame.camera;
            let uv = [
                (x - width / 2.0 * camera_scale) / scaling,
                (y - height / 2.0 * camera_scale) / scaling,
                (x + width / 2.0 * camera_scale) / scaling,
                (y + height / 2.0 * camera_scale) / scaling,
            ];
            draw.color.a = Mathf::sample(
                &CoreBlock::CLOUD_ALPHAS,
                fin + CoreBlock::C_ALPHA_FIN_OFFSET,
            ) * CoreBlock::CLOUD_ALPHA;
            draw.mix = frame.cloud_color;
            return Some(AcceleratorCloud {
                texture_path: "sprites/clouds.png",
                uv,
                scroll: [10.0 * self.cloud_seed; 2],
                center: [x, y],
                size: [width, height],
            });
        }
        None
    }
    fn draw_landing(
        &self,
        config: &Accelerator,
        building: &Building,
        launch_block: &Block,
        core: &CoreBlock,
        regions: &AcceleratorCoreRegions<'_>,
        team_color: Color,
        frame: AcceleratorLaunchFrame,
        fin: f32,
        draw: &mut DrawList,
        random: &mut Rand,
    ) {
        let raw_time = config.launch_duration() - frame.land_time;
        let fout = 1.0 - fin;
        let scale = if raw_time < config.charge_duration {
            1.0
        } else {
            frame.ui_scale * 4.0 / frame.display_scale
        };
        let shadow_size = regions.region.width
            * regions.region.scale
            * scale
            * 3.6
            * Interp::POW2_OUT.apply(fout);
        let rotation = Interp::POW2_IN.apply(fout) * 135.0;
        // Source consumes both random calls even though shake is currently zero.
        let x = building.x + random.range(0.0);
        let y = building.y + random.range(0.0);
        let mut thruster_frame = if fin >= 0.25 { 1.0 } else { fin / 0.25 };
        let mut thruster_size = Mathf::sample(&CoreBlock::THRUSTER_SIZES, fin);
        if frame.launching {
            thruster_frame = Interp::POW2_OUT.apply(Mathf::clamp(fout * 13.0));
            thruster_size = Interp::POW2_OUT.apply(Mathf::clamp(fout * 9.0));
        }
        draw.color = Pal::LIGHT_TRAIL;
        draw.sprite("circle-shadow", x, y, shadow_size, shadow_size, 0.0);
        draw.scale = [scale; 2];
        let strength = (1.0 + (launch_block.size - 3) as f32 / 2.5)
            * scale
            * thruster_size
            * (0.95 + Mathf::absin(frame.time, 2.0, 0.1));
        let offset = (launch_block.size - 3) as f32 * 3.0 * scale;
        for i in 0..4 {
            let angle = i as f32 * 90.0 + rotation;
            let mut vector = Vec2::new(Angles::trnsx(angle, 1.0), Angles::trnsy(angle, 1.0));
            vector.set_length(
                (launch_block.size as f32 * TILE_SIZE / 2.0 + 1.0) * scale
                    + strength * 2.0
                    + offset,
            );
            draw.color = team_color;
            absolute_sprite(
                draw,
                "circle",
                x + vector.x,
                y + vector.y,
                12.0 * strength,
                12.0 * strength,
                0.0,
            );
            vector.set_length(
                (launch_block.size as f32 * TILE_SIZE / 2.0 + 1.0) * scale
                    + strength * 0.5
                    + offset,
            );
            draw.color = Color::WHITE;
            absolute_sprite(
                draw,
                "circle",
                x + vector.x,
                y + vector.y,
                7.0 * strength,
                7.0 * strength,
                0.0,
            );
        }
        self.draw_landing_thrusters(core, regions, x, y, rotation, thruster_frame, draw);
        Drawf::spin_sprite(draw, regions.region, x, y, rotation);
        draw.color.a = Interp::POW4_IN.apply(thruster_frame);
        self.draw_landing_thrusters(core, regions, x, y, rotation, thruster_frame, draw);
        draw.color.a = 1.0;
        if regions.team_region.identity == regions.team_base_region.identity {
            draw.color = team_color;
        }
        Drawf::spin_sprite(draw, regions.team_region, x, y, rotation);
        draw.reset();
    }
    fn draw_landing_thrusters(
        &self,
        core: &CoreBlock,
        regions: &AcceleratorCoreRegions<'_>,
        x: f32,
        y: f32,
        rotation: f32,
        frame: f32,
        draw: &mut DrawList,
    ) {
        let length = core.thruster_length * (frame - 1.0) - 0.25;
        let alpha = draw.color.a;
        for pass in 0..2 {
            for i in 0..4 {
                let region = if i >= 2 {
                    regions.thruster2
                } else {
                    regions.thruster1
                };
                let mut angle = i as f32 * 90.0 + rotation % 90.0;
                let mut vector = Vec2::new(
                    Angles::trnsx(angle, length * draw.scale[0]),
                    Angles::trnsy(angle, length * draw.scale[0]),
                );
                if pass == 1 {
                    vector.rotate(-90.0);
                    draw.color.a = (rotation % 90.0) / 90.0 * alpha;
                    angle -= 90.0;
                } else {
                    draw.color.a = alpha;
                }
                region_sprite(draw, region, x + vector.x, y + vector.y, angle);
            }
        }
        draw.color.a = 1.0;
    }
    fn draw_ring(
        &self,
        config: &Accelerator,
        building: &Building,
        radius: f32,
        fin: f32,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        draw.z = Layer::EFFECT;
        let power = Interp::POW4_IN.apply(1.0 - fin);
        let rotation = power * 90.0;
        let radius = radius + 20.0 * power;
        draw.stroke = config.ring_stroke * fin;
        draw.color = Pal::COMMAND;
        draw.color.lerp(config.ring_color, fin);
        for i in 0..4 {
            let angle = i as f32 * 90.0 + 45.0 + rotation;
            let points = [
                (
                    angle - config.ring_handle_len,
                    radius * config.ring_handle_tilt,
                ),
                (angle, radius),
                (
                    angle + config.ring_handle_len,
                    radius * config.ring_handle_tilt,
                ),
            ]
            .map(|(angle, length)| {
                [
                    building.x + Angles::trnsx(angle, length),
                    building.y + Angles::trnsy(angle, length),
                ]
            });
            draw.push(Primitive::Polyline {
                points: points.to_vec(),
                stroke: draw.stroke,
                closed: false,
            });
        }
        draw.scale = [fin; 2];
        for i in 0..4 {
            let angle = i as f32 * 90.0 + rotation;
            sprite(
                regions,
                draw,
                "select-arrow-small",
                building.x + Angles::trnsx(angle, radius),
                building.y + Angles::trnsy(angle, radius),
                angle + 225.0,
            );
        }
        draw.scale = [1.0; 2];
    }
}

fn create_lightning(
    source: &BuildingRef,
    world: &mut World,
    units: &mut UnitWorld,
    team: TeamId,
    x: f32,
    y: f32,
    context: &mut impl AcceleratorAnimationContext,
) -> io::Result<()> {
    let angle = context.random().random_max(360.0);
    let config = super::accelerator_runtime::definition(world, units, source);
    let (color, damage, offset, length_min, length_max) = (
        config.lightning_color,
        config.lightning_damage,
        config.lightning_offset,
        config.lightning_length_min,
        config.lightning_length_max,
    );
    drop(config);
    let length = context.random().random_int(length_min, length_max);
    context.lightning(
        world,
        units,
        team,
        color,
        damage,
        x + Angles::trnsx(angle, offset),
        y + Angles::trnsy(angle, offset),
        angle,
        length,
    )
}

fn sprite(
    regions: &(impl RegionSource + ?Sized),
    draw: &mut DrawList,
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
) {
    region_sprite(draw, &regions.region(name), x, y, rotation);
}
fn region_sprite(draw: &mut DrawList, region: &TextureRegion, x: f32, y: f32, rotation: f32) {
    draw.sprite(
        &region.name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}
/// Draw.rect's explicit-size overload does not multiply Draw.xscl/yscl.
fn absolute_sprite(
    draw: &mut DrawList,
    name: &str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    rotation: f32,
) {
    draw.push(Primitive::Sprite {
        region: name.into(),
        center: [x, y],
        size: [width, height],
        origin: [width / 2.0, height / 2.0],
        rotation,
    });
}
fn square(draw: &mut DrawList, x: f32, y: f32, radius: f32, rotation: f32) {
    let points = (0..4)
        .map(|i| {
            let angle = rotation + i as f32 * 90.0 - 45.0;
            [
                x + Angles::trnsx(angle, radius),
                y + Angles::trnsy(angle, radius),
            ]
        })
        .collect();
    draw.push(Primitive::Polyline {
        points,
        stroke: draw.stroke,
        closed: true,
    });
}
fn radial_light(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    sides: i32,
    radius: f32,
    color: Color,
    alpha: f32,
) {
    let mut center = color;
    center.a = alpha;
    let mut edge = color;
    edge.a = 0.0;
    draw.color = Color::WHITE;
    let sides = Mathf::ceil(sides as f32 / 2.0) * 2;
    for i in (0..sides).step_by(2) {
        let a = i as f32 * 360.0 / sides as f32;
        let b = (i + 1) as f32 * 360.0 / sides as f32;
        let c = (i + 2) as f32 * 360.0 / sides as f32;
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
