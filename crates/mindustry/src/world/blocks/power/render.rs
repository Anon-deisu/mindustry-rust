// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/power/Battery.java
// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java
use super::PowerNode;
use crate::world::blocks::distribution::runtime::{
    LogisticsBlock, LogisticsRuntime, LogisticsState,
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    core::World,
    graphics::{
        DrawList, Drawf, Layer, Lod,
        draw::RegionSource,
        light_renderer::{LightRenderer, Lighting},
    },
    world::{
        Building,
        draw::{DrawContext, Drawer},
    },
};

impl LogisticsRuntime {
    /// Reactor draw mutates the original visual fields only when it is drawn.
    /// The main block pass invokes this before the immutable subclass dispatch.
    pub fn draw_reactor(
        world: &mut World,
        id: crate::EntityId,
        delta: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
    ) -> bool {
        let building = &world.buildings[&id];
        if !matches!(
            world.logistics.definitions.get(&building.block),
            Some(LogisticsBlock::NuclearReactor(_) | LogisticsBlock::ImpactReactor(_))
        ) {
            return false;
        }
        let tile = building.tile;
        let mut state = world.logistics.states.remove(&tile).unwrap();
        draw.z = Layer::BLOCK;
        let handled = Self::draw_reactor_state(
            world,
            &world.buildings[&id],
            &mut state,
            delta,
            regions,
            draw,
            random,
            lod,
        );
        world.logistics.states.insert(tile, state);
        handled
    }
    pub(crate) fn draw_reactor_state(
        world: &World,
        building: &Building,
        state: &mut LogisticsState,
        delta: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
    ) -> bool {
        let definition = &world.logistics.definitions[&building.block];
        let (drawer, context) = match (definition, &*state) {
            (LogisticsBlock::NuclearReactor(config), LogisticsState::NuclearReactor(state)) => (
                &config.generator.drawer,
                reactor_draw_context(
                    world,
                    building,
                    *lod,
                    state.generator.warmup(building.enabled),
                    world.time,
                    state.heat(),
                    state.heat_frac(config),
                ),
            ),
            (LogisticsBlock::ImpactReactor(config), LogisticsState::ImpactReactor(state)) => (
                &config.generator.drawer,
                reactor_draw_context(
                    world,
                    building,
                    *lod,
                    state.warmup(),
                    state.total_progress(),
                    0.0,
                    0.0,
                ),
            ),
            _ => return false,
        };
        draw.z = Layer::BLOCK;
        drawer.draw(&context, regions, draw, random);

        if let LogisticsBlock::NuclearReactor(config) =
            &world.logistics.definitions[&building.block]
        {
            let LogisticsState::NuclearReactor(state) = state else {
                unreachable!();
            };
            state.draw_overlay(
                config,
                building,
                &world.blocks[building.block as usize],
                &world.liquids,
                regions,
                draw,
                delta,
            );
        }
        true
    }

    /// The light pass is separate because Nuclear smoothLight advances in
    /// drawLight, while Impact inherits the generator's base and drawer lights.
    pub fn draw_reactor_light(
        world: &mut World,
        id: crate::EntityId,
        delta: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        lod: &Lod,
    ) -> bool {
        let building = &world.buildings[&id];
        match world.logistics.definitions.get(&building.block) {
            Some(LogisticsBlock::NuclearReactor(config)) => {
                let LogisticsState::NuclearReactor(state) =
                    world.logistics.states.get_mut(&building.tile).unwrap()
                else {
                    unreachable!();
                };
                state.draw_light(config, building, world.time, delta, draw);
                true
            }
            Some(LogisticsBlock::ImpactReactor(_)) => {
                // PowerGenerator.drawLight calls BuildingComp.drawLight first.
                let building = world.buildings.get_mut(&id).unwrap();
                let block = &world.blocks[building.block as usize];
                if block.has_liquids && block.draw_liquid_light {
                    let module = building.liquids.as_ref().unwrap();
                    let liquid = &world.liquids
                        [block.light_liquid.unwrap_or_else(|| module.current()) as usize];
                    if liquid.light_color.a > 0.001 {
                        building.visual_liquid = Mathf::lerp_delta(
                            building.visual_liquid,
                            if module.get(liquid.id) >= 0.01 {
                                1.0
                            } else {
                                0.0
                            },
                            0.06,
                            delta,
                        );
                        if building.visual_liquid > 0.01 {
                            lights.add(
                                lighting,
                                building.x,
                                building.y,
                                block.size as f32 * 30.0,
                                liquid.light_color,
                                liquid.light_color.a * building.visual_liquid,
                            );
                        }
                    }
                }
                let building = &world.buildings[&id];
                let LogisticsBlock::ImpactReactor(config) =
                    &world.logistics.definitions[&building.block]
                else {
                    unreachable!();
                };
                let LogisticsState::ImpactReactor(state) = &world.logistics.states[&building.tile]
                else {
                    unreachable!();
                };
                let context = reactor_draw_context(
                    world,
                    building,
                    *lod,
                    state.warmup(),
                    state.total_progress(),
                    0.0,
                    0.0,
                );
                config
                    .generator
                    .drawer
                    .draw_light(&context, regions, lights, lighting);
                true
            }
            _ => false,
        }
    }
    pub fn draw(
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
        laser_opacity: f32,
    ) -> bool {
        let Some(definition) = world.logistics.definitions.get(&building.block) else {
            return false;
        };
        let state = &world.logistics.states[&building.tile];
        draw.z = Layer::BLOCK;
        Self::draw_power_state(
            world,
            building,
            definition,
            state,
            regions,
            draw,
            random,
            lod,
            laser_opacity,
            crate::world::blocks::distribution::payload_render::PayloadDrawPhase::Complete,
            false,
        )
    }
    pub(crate) fn draw_power_state(
        world: &World,
        building: &Building,
        definition: &LogisticsBlock,
        state: &LogisticsState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
        laser_opacity: f32,
        phase: crate::world::blocks::distribution::payload_render::PayloadDrawPhase,
        carried: bool,
    ) -> bool {
        let block = world.block(building.block);
        match (definition, state) {
            (LogisticsBlock::PowerDiode(_), LogisticsState::PowerDiode) => {
                for (name, rotation) in [
                    (block.name.clone(), 0.0),
                    (
                        format!("{}-arrow", block.name),
                        if block.rotate {
                            building.rotation as f32 * 90.0
                        } else {
                            0.0
                        },
                    ),
                ] {
                    let region = regions.region(&name);
                    draw.sprite(
                        &region.name,
                        building.x,
                        building.y,
                        region.width * region.scale,
                        region.height * region.scale,
                        rotation,
                    );
                }
                true
            }
            (LogisticsBlock::PowerNode(config), LogisticsState::PowerNode) => {
                if phase.cached() {
                    draw.z = Layer::BLOCK;
                    let region = regions.region(&block.name);
                    draw.sprite(
                        &region.name,
                        building.x,
                        building.y,
                        region.width * region.scale,
                        region.height * region.scale,
                        0.0,
                    );
                }
                if !phase.dynamic()
                    || carried
                    || laser_opacity.abs() <= 0.000001
                    || building.team == 0
                {
                    return true;
                }
                draw.z = config.power_layer;
                let power = building.power.as_ref().unwrap();
                let satisfaction = world.logistics.graphs[&power.graph].satisfaction();
                draw.color = config.laser_color1;
                draw.color.lerp(
                    config.laser_color2,
                    (1.0 - satisfaction) * 0.86 + Mathf::absin(world.time, 3.0, 0.1),
                );
                draw.color.a = laser_opacity * if config.use_lod { lod.alpha2 } else { 1.0 };
                let laser_name = format!("{}-laser", block.name);
                let laser = regions.region(if regions.has_region(&laser_name) {
                    &laser_name
                } else {
                    "laser"
                });
                let end_name = format!("{}-laser-end", block.name);
                let end = regions.region(if regions.has_region(&end_name) {
                    &end_name
                } else {
                    "laser-end"
                });
                for &link in &power.links {
                    if !config.link_valid(world, building.tile, link, true) {
                        continue;
                    }
                    let other = world.build_at(link).unwrap();
                    if PowerNode::definition(world, link).is_some() && other.id >= building.id {
                        continue;
                    }
                    let [[x, y], [x2, y2]] = PowerNode::laser_endpoints(
                        building,
                        other,
                        block.size,
                        world.block(other.block).size,
                    );
                    Drawf::laser_full(
                        draw,
                        &laser,
                        &end,
                        &end,
                        x,
                        y,
                        x2,
                        y2,
                        config.laser_scale,
                        lod,
                        true,
                        config.use_lod,
                    );
                }
                draw.reset();
                true
            }
            (LogisticsBlock::Battery(config), LogisticsState::Battery) => {
                draw_generator(
                    world,
                    building,
                    regions,
                    draw,
                    random,
                    lod,
                    config.drawer.as_ref().unwrap(),
                    building.power.as_ref().unwrap().status,
                    world.time,
                    &[],
                );
                true
            }
            (LogisticsBlock::SolarGenerator(config), LogisticsState::SolarGenerator(state)) => {
                draw_generator(
                    world,
                    building,
                    regions,
                    draw,
                    random,
                    lod,
                    &config.generator.drawer,
                    state.warmup(building.enabled),
                    world.time,
                    &[],
                );
                true
            }
            (LogisticsBlock::ThermalGenerator(config), LogisticsState::ThermalGenerator(state)) => {
                draw_generator(
                    world,
                    building,
                    regions,
                    draw,
                    random,
                    lod,
                    &config.generator.drawer,
                    state.generator.warmup(building.enabled),
                    if building.enabled && state.sum > 0.0 {
                        world.time
                    } else {
                        0.0
                    },
                    config.output_liquid.as_slice(),
                );
                Drawf::light_circle(
                    draw,
                    building.x,
                    building.y,
                    (40.0 + Mathf::absin(world.time, 10.0, 5.0))
                        * state.generator.production_efficiency.min(2.0)
                        * block.size as f32,
                    Color::SCARLET,
                    0.4,
                );
                true
            }
            (LogisticsBlock::ConsumeGenerator(config), LogisticsState::ConsumeGenerator(state)) => {
                draw_generator(
                    world,
                    building,
                    regions,
                    draw,
                    random,
                    lod,
                    &config.generator.drawer,
                    state.warmup,
                    state.total_time,
                    config.output_liquid.as_slice(),
                );
                Drawf::light_circle(
                    draw,
                    building.x,
                    building.y,
                    (60.0 + Mathf::absin(world.time, 10.0, 5.0)) * block.size as f32,
                    Color::ORANGE,
                    0.5 * state.warmup,
                );
                true
            }
            _ => {
                LogisticsRuntime::draw_distribution_state(
                    world, building, definition, state, regions, draw, phase,
                ) || LogisticsRuntime::draw_liquid_state(
                    world, building, definition, state, regions, draw, phase,
                )
            }
        }
    }
}

fn draw_generator(
    world: &World,
    building: &Building,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    random: &mut Rand,
    lod: &Lod,
    drawer: &Drawer,
    warmup: f32,
    total_progress: f32,
    output_liquids: &[crate::type_::LiquidStack],
) {
    let context = DrawContext {
        world,
        building,
        block: world.block(building.block),
        warmup,
        total_progress,
        progress: 0.0,
        heat: 0.0,
        heat_fraction: 0.0,
        heat_requirement: 0.0,
        lod: *lod,
        side_heat: [0.0; 4],
        liquid_drop: None,
        output_liquids,
        liquid_output_directions: &[],
    };
    draw.z = Layer::BLOCK;
    drawer.draw(&context, regions, draw, random);
}

fn reactor_draw_context<'a>(
    world: &'a World,
    building: &'a Building,
    lod: Lod,
    warmup: f32,
    total_progress: f32,
    heat: f32,
    heat_fraction: f32,
) -> DrawContext<'a> {
    DrawContext {
        world,
        building,
        block: world.block(building.block),
        warmup,
        total_progress,
        progress: 0.0,
        heat,
        heat_fraction,
        heat_requirement: 0.0,
        lod,
        side_heat: [0.0; 4],
        liquid_drop: None,
        output_liquids: &[],
        liquid_output_directions: &[],
    }
}
