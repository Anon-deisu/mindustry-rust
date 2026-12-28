// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/power/LongPowerNode.java
// Source: core/src/mindustry/world/blocks/power/Battery.java
// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java
use super::{HeaterGenerator, HeaterGeneratorBuild, PowerNode};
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
        DrawList, Drawf, Layer, Lod, TextureRegion,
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
        paused: bool,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
    ) -> bool {
        let building = &world.buildings[&id];
        if !world
            .logistics
            .definitions
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    LogisticsBlock::NuclearReactor(_)
                        | LogisticsBlock::ImpactReactor(_)
                        | LogisticsBlock::VariableReactor(_)
                )
            })
        {
            return false;
        }
        let tile = building.tile;
        let reference = building.object_ref();
        let mut state = world.logistics.states.remove_ref(&reference).unwrap();
        draw.z = Layer::BLOCK;
        let handled = Self::draw_reactor_state(
            world,
            &world.buildings[&id],
            &mut state,
            delta,
            paused,
            regions,
            draw,
            random,
            lod,
        );
        world.logistics.states.insert_for(&reference, tile, state);
        handled
    }
    pub(crate) fn draw_reactor_state(
        world: &World,
        building: &Building,
        state: &mut LogisticsState,
        delta: f32,
        paused: bool,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
    ) -> bool {
        let definition = world.logistics.definitions[&building.block.object_id()].borrow();
        let (drawer, context) = match (&*definition, &*state) {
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
            (LogisticsBlock::VariableReactor(config), LogisticsState::VariableReactor(state)) => {
                let mut context = reactor_draw_context(
                    world,
                    building,
                    *lod,
                    state.warmup,
                    state.total_progress,
                    state.heat,
                    state.heat / config.max_heat,
                );
                context.side_heat = state.side_heat;
                context.heat_requirement = config.max_heat;
                (&config.generator.drawer, context)
            }
            _ => return false,
        };
        draw.z = Layer::BLOCK;
        drawer.draw(&context, regions, draw, random);

        if let LogisticsBlock::NuclearReactor(config) = &*definition {
            let LogisticsState::NuclearReactor(state) = &mut *state else {
                unreachable!();
            };
            state.draw_overlay(
                config,
                building,
                world.blocks.resolve(&building.block),
                &world.liquids,
                regions,
                draw,
                delta,
            );
        }
        if let (LogisticsBlock::VariableReactor(config), LogisticsState::VariableReactor(state)) =
            (&*definition, state)
        {
            if state.instability > config.flash_threshold {
                if !paused {
                    state.flash += (1.0
                        + ((state.instability - config.flash_threshold)
                            / (1.0 - config.flash_threshold))
                            * config.flash_speed)
                        * delta;
                }
                draw.z = Layer::BLOCK_ADDITIVE;
                draw.blend = crate::graphics::draw::BlendMode::Additive;
                draw.color = config.flash_color1;
                draw.color
                    .lerp(config.flash_color2, Mathf::absin(state.flash, 8.0, 1.0));
                draw.color.a = config.flash_alpha
                    * Mathf::clamp(
                        (state.instability - config.flash_threshold)
                            / (1.0 - config.flash_threshold)
                            * 4.0,
                    );
                let lights = regions.region(&config.lights_region);
                draw.sprite(
                    &lights.name,
                    building.x,
                    building.y,
                    lights.width * lights.scale,
                    lights.height * lights.scale,
                    0.0,
                );
                draw.blend = crate::graphics::draw::BlendMode::Normal;
            }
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
        let definition = world
            .logistics
            .definitions
            .get(&building.block.object_id())
            .map(|definition| definition.borrow());
        match definition.as_deref() {
            Some(LogisticsBlock::ThermalGenerator(_)) => {
                let LogisticsState::ThermalGenerator(state) =
                    world.logistics.states.get_ref(&building.reference).unwrap()
                else {
                    unreachable!();
                };
                let block = world.resolve_block(&building.block);
                draw_thermal_generator_light(
                    draw,
                    building.x,
                    building.y,
                    world.time,
                    state.generator.production_efficiency,
                    block.size,
                );
                true
            }
            Some(LogisticsBlock::NuclearReactor(config)) => {
                let LogisticsState::NuclearReactor(state) = world
                    .logistics
                    .states
                    .get_ref_mut(&building.reference)
                    .unwrap()
                else {
                    unreachable!();
                };
                state.draw_light(config, building, world.time, delta, draw);
                true
            }
            Some(LogisticsBlock::HeaterGenerator(config)) => {
                let LogisticsState::HeaterGenerator(state) =
                    world.logistics.states.get_ref(&building.reference).unwrap()
                else {
                    unreachable!();
                };
                let context = heater_draw_context(world, building, config, state, *lod);
                config
                    .consumer
                    .generator
                    .drawer
                    .draw_light(&context, regions, lights, lighting);
                Drawf::light_circle(
                    draw,
                    building.x,
                    building.y,
                    (60.0 + Mathf::absin(world.time, 10.0, 5.0))
                        * world.resolve_block(&building.block).size as f32,
                    Color::ORANGE,
                    0.5 * state.consumer.warmup,
                );
                true
            }
            Some(
                LogisticsBlock::PowerGenerator(_)
                | LogisticsBlock::SolarGenerator(_)
                | LogisticsBlock::ImpactReactor(_)
                | LogisticsBlock::VariableReactor(_),
            ) => {
                // PowerGenerator.drawLight calls BuildingComp.drawLight first.
                let building = world.buildings.get_mut(&id).unwrap();
                let block = world.blocks.resolve(&building.block);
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
                let (drawer, context) = match (
                    definition.as_deref().unwrap(),
                    world.logistics.states.get_ref(&building.reference).unwrap(),
                ) {
                    (
                        LogisticsBlock::PowerGenerator(config),
                        LogisticsState::PowerGenerator(state),
                    )
                    | (
                        LogisticsBlock::SolarGenerator(super::SolarGenerator { generator: config }),
                        LogisticsState::SolarGenerator(state),
                    ) => (
                        &config.drawer,
                        reactor_draw_context(
                            world,
                            building,
                            *lod,
                            state.warmup(building.enabled),
                            world.time,
                            0.0,
                            0.0,
                        ),
                    ),
                    (
                        LogisticsBlock::ImpactReactor(config),
                        LogisticsState::ImpactReactor(state),
                    ) => (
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
                    (
                        LogisticsBlock::VariableReactor(config),
                        LogisticsState::VariableReactor(state),
                    ) => {
                        let mut context = reactor_draw_context(
                            world,
                            building,
                            *lod,
                            state.warmup,
                            state.total_progress,
                            state.heat,
                            state.heat / config.max_heat,
                        );
                        context.side_heat = state.side_heat;
                        context.heat_requirement = config.max_heat;
                        (&config.generator.drawer, context)
                    }
                    _ => unreachable!(),
                };
                drawer.draw_light(&context, regions, lights, lighting);
                true
            }
            _ => false,
        }
    }
    pub fn draw(
        world: &World,
        units: &crate::entities::UnitWorld,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
        laser_opacity: f32,
    ) -> bool {
        let Some(definition) = world.logistics.definitions.get(&building.block.object_id()) else {
            return false;
        };
        let definition = definition.borrow();
        let state = world.logistics.states.get_ref(&building.reference).unwrap();
        draw.z = Layer::BLOCK;
        Self::draw_power_state(
            world,
            units,
            building,
            &definition,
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
        units: &crate::entities::UnitWorld,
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
        let block = world.resolve_block(&building.block);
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
            (LogisticsBlock::BeamNode(config), LogisticsState::BeamNode(state)) => {
                if phase.cached() || (!block.draw_cached && phase.dynamic()) {
                    crate::graphics::BlockRenderer::draw_building_default(
                        building, block, regions, draw,
                    );
                }
                if !phase.dynamic()
                    || Mathf::zero(laser_opacity)
                    || building.team == crate::game::team::DERELICT
                {
                    return true;
                }
                draw.z = Layer::POWER;
                let graph = world.power_graph(building.power.as_ref().unwrap().graph);
                draw.color = config.laser_color1;
                draw.color.lerp(
                    config.laser_color2,
                    (1.0 - graph.satisfaction()) * 0.86 + Mathf::absin(world.time, 3.0, 0.1),
                );
                draw.color.a = laser_opacity;
                let width = config.laser_width
                    + Mathf::absin(world.time, config.pulse_scl, config.pulse_mag);
                let beam_name = format!("{}-beam", block.name);
                let beam_end_name = format!("{}-beam-end", block.name);
                let beam = regions.region(if regions.has_region(&beam_name) {
                    &beam_name
                } else {
                    &config.laser
                });
                let beam_end = regions.region(if regions.has_region(&beam_end_name) {
                    &beam_end_name
                } else {
                    &config.laser_end
                });
                let own_tile = world.resolve_tile(building.tile_ref());
                for i in 0..4 {
                    let Some(destination) = state.dests[i].as_ref() else {
                        continue;
                    };
                    let other = world.resolve_building_ref(
                        units,
                        state.links[i].as_ref().unwrap(),
                        Some(building),
                    );
                    if !other.was_visible {
                        continue;
                    }
                    let other_definition = world
                        .logistics
                        .definitions
                        .get(&other.block.object_id())
                        .map(|definition| definition.borrow());
                    if let Some(LogisticsBlock::BeamNode(other_config)) =
                        other_definition.as_deref()
                    {
                        if !((other.tile_x() != building.tile_x()
                            && other.tile_y() != building.tile_y())
                            || (other.id > building.id && config.range >= other_config.range)
                            || config.range > other_config.range)
                        {
                            continue;
                        }
                    }
                    let dest = world.resolve_tile(destination);
                    let distance = (i32::from(dest.x) - i32::from(own_tile.x))
                        .abs()
                        .max((i32::from(dest.y) - i32::from(own_tile.y)).abs());
                    if distance > 1 + block.size / 2 {
                        let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][i];
                        let half = crate::world::TILE_SIZE / 2.0;
                        Drawf::laser_edge(
                            draw,
                            &beam,
                            &beam_end,
                            building.x + half * block.size as f32 * dx as f32,
                            building.y + half * block.size as f32 * dy as f32,
                            dest.worldx() - half * dx as f32,
                            dest.worldy() - half * dy as f32,
                            width,
                            lod,
                        );
                    }
                }
                draw.reset();
                true
            }
            (definition, LogisticsState::PowerNode | LogisticsState::LongPowerNode(_))
                if definition.power_node().is_some() =>
            {
                let config = definition.power_node().unwrap();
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
                if phase.dynamic()
                    && !carried
                    && laser_opacity.abs() > 0.000001
                    && building.team != 0
                {
                    draw.z = config.power_layer;
                    let power = building.power.as_ref().unwrap();
                    let satisfaction = world.logistics.graphs[&power.graph].satisfaction();
                    draw.color = config.laser_color1;
                    draw.color.lerp(
                        config.laser_color2,
                        (1.0 - satisfaction) * 0.86 + Mathf::absin(world.time, 3.0, 0.1),
                    );
                    draw.color.a = laser_opacity * if config.use_lod { lod.alpha2 } else { 1.0 };
                    let (laser, end) = power_node_regions(definition, block, regions);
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
                            world.resolve_block(&other.block).size,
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
                }
                if let (
                    LogisticsBlock::LongPowerNode(config),
                    LogisticsState::LongPowerNode(state),
                ) = (definition, state)
                {
                    if phase.dynamic() && state.warmup > 0.001 {
                        let mut color = config.glow_color;
                        color.mul_a(state.warmup).mul_a(
                            1.0 - config.glow_mag
                                + Mathf::absin(world.time, config.glow_scl, config.glow_mag),
                        );
                        let glow = regions.region(&format!("{}-glow", block.name));
                        Drawf::additive(
                            draw,
                            &glow,
                            color,
                            1.0,
                            building.x,
                            building.y,
                            0.0,
                            Layer::BLOCK_ADDITIVE,
                        );
                    }
                }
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
            (LogisticsBlock::PowerGenerator(config), LogisticsState::PowerGenerator(state))
            | (
                LogisticsBlock::SolarGenerator(super::SolarGenerator { generator: config }),
                LogisticsState::SolarGenerator(state),
            ) => {
                draw_generator(
                    world,
                    building,
                    regions,
                    draw,
                    random,
                    lod,
                    &config.drawer,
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
            (LogisticsBlock::HeaterGenerator(config), LogisticsState::HeaterGenerator(state)) => {
                let context = heater_draw_context(world, building, config, state, *lod);
                draw.z = Layer::BLOCK;
                config
                    .consumer
                    .generator
                    .drawer
                    .draw(&context, regions, draw, random);
                if carried {
                    Drawf::light_circle(
                        draw,
                        building.x,
                        building.y,
                        (60.0 + Mathf::absin(world.time, 10.0, 5.0)) * block.size as f32,
                        Color::ORANGE,
                        0.5 * state.consumer.warmup,
                    );
                }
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

fn draw_thermal_generator_light(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    time: f32,
    production_efficiency: f32,
    size: i32,
) {
    Drawf::light_circle(
        draw,
        x,
        y,
        (40.0 + Mathf::absin(time, 10.0, 5.0)) * production_efficiency.min(2.0) * size as f32,
        Color::SCARLET,
        0.4,
    );
}

#[cfg(test)]
mod tests {
    use super::draw_thermal_generator_light;
    use crate::{
        arc::graphics::Color,
        graphics::{DrawList, light_renderer::LightRequest},
    };

    #[test]
    fn thermal_generator_light_matches_source_radius_and_tint() {
        let mut draw = DrawList::new();
        draw_thermal_generator_light(&mut draw, 12.0, 20.0, 0.0, 3.0, 2);
        assert!(matches!(
            draw.lights.as_slice(),
            [LightRequest::Circle {
                x: 12.0,
                y: 20.0,
                radius: 170.0,
                color,
                opacity: 0.4,
                underwater: false,
            }] if *color == Color::SCARLET
        ));
    }
}

impl PowerNode {
    pub fn draw_place(
        &self,
        world: &World,
        access: &crate::entities::UnitCombatAccess<'_>,
        block: &crate::world::Block,
        team: crate::TeamId,
        x: i32,
        y: i32,
        laser_opacity: f32,
        regions: &impl RegionSource,
        lod: &Lod,
        draw: &mut DrawList,
    ) {
        let Some(tile) = world.tile(x, y) else {
            return;
        };
        if !self.autolink {
            return;
        }
        let (source_x, source_y) = (
            x as f32 * crate::world::TILE_SIZE + block.offset,
            y as f32 * crate::world::TILE_SIZE + block.offset,
        );
        draw.stroke = 1.0;
        draw.color = crate::graphics::Pal::PLACING;
        // The source overload without a color draws Pal.accent and resets.
        Drawf::circles(
            draw,
            source_x,
            source_y,
            self.laser_range * crate::world::TILE_SIZE,
            crate::graphics::Pal::ACCENT,
        );

        let block_ref = block.reference();
        let laser = {
            let definition = world.logistics.definitions[&block_ref.object_id()].borrow();
            power_node_regions(&definition, block, regions)
        };
        super::placement_callbacks::preview_links(
            world,
            access,
            &tile.object_ref(),
            &block_ref,
            team,
            |reference| {
                let other = crate::world::blocks::defense::block_unit_world::resolve_building(
                    world, access, reference, None, None,
                );
                self.draw_place_link(
                    [source_x, source_y],
                    block.size,
                    other,
                    world.resolve_block(&other.block).size,
                    laser_opacity,
                    &laser,
                    lod,
                    draw,
                );
            },
        );
        draw.reset();
    }

    pub(super) fn draw_place_link(
        &self,
        [x, y]: [f32; 2],
        size: i32,
        other: &Building,
        other_size: i32,
        opacity: f32,
        (laser, end): &(TextureRegion, TextureRegion),
        lod: &Lod,
        draw: &mut DrawList,
    ) {
        draw.color = self.laser_color1;
        draw.color.a = opacity * 0.5;
        let [[x1, y1], [x2, y2]] =
            Self::laser_endpoints_at(x, y, other.x, other.y, size, other_size);
        Drawf::laser_full(
            draw,
            laser,
            end,
            end,
            x1,
            y1,
            x2,
            y2,
            self.laser_scale,
            lod,
            true,
            self.use_lod,
        );
        let color = crate::graphics::Pal::PLACE;
        let mut background = crate::graphics::Pal::GRAY;
        background.a = color.a;
        Drawf::square(
            draw,
            other.x,
            other.y,
            other_size as f32 * crate::world::TILE_SIZE / 2.0 + 2.0,
            45.0,
            color,
            background,
            1.0,
        );
    }

    pub fn draw_select(&self, building: &Building, draw: &mut DrawList) {
        if self.draw_range {
            Drawf::circles(
                draw,
                building.x,
                building.y,
                self.laser_range * crate::world::TILE_SIZE,
                crate::graphics::Pal::ACCENT,
            );
            draw.reset();
        }
    }

    pub fn draw_configure(&self, world: &World, building: &Building, draw: &mut DrawList) {
        let tile = world.resolve_tile(building.tile_ref());
        Drawf::circles(
            draw,
            building.x,
            building.y,
            world.resolve_block(&tile.block).size as f32 * crate::world::TILE_SIZE / 2.0
                + 1.0
                + Mathf::absin(world.time, 4.0, 1.0),
            crate::graphics::Pal::ACCENT,
        );

        let power = building.power.as_ref().unwrap();
        if self.draw_range {
            Drawf::circles(
                draw,
                building.x,
                building.y,
                self.laser_range * crate::world::TILE_SIZE,
                crate::graphics::Pal::ACCENT,
            );
            let mut x = (tile.x as f32 - self.laser_range - 2.0) as i32;
            while x as f32 <= tile.x as f32 + self.laser_range + 2.0 {
                let mut y = (tile.y as f32 - self.laser_range - 2.0) as i32;
                while y as f32 <= tile.y as f32 + self.laser_range + 2.0 {
                    if let Some(other) = world.build(x, y) {
                        if other.reference != building.reference
                            && self.link_valid_buildings(world, building, other, false)
                            && power.links.contains(&other.pos())
                        {
                            draw_link_square(world, other, draw);
                        }
                    }
                    y += 1;
                }
                x += 1;
            }
            draw.reset();
        } else {
            for &position in &power.links {
                if let Some(other) = world.build_at(position) {
                    if self.link_valid_buildings(world, building, other, false) {
                        draw_link_square(world, other, draw);
                    }
                }
            }
        }
    }
}

fn draw_link_square(world: &World, building: &Building, draw: &mut DrawList) {
    let color = crate::graphics::Pal::PLACE;
    let mut background = crate::graphics::Pal::GRAY;
    background.a = color.a;
    Drawf::square(
        draw,
        building.x,
        building.y,
        world.resolve_block(&building.block).size as f32 * crate::world::TILE_SIZE / 2.0 + 1.0,
        45.0,
        color,
        background,
        1.0,
    );
}

pub(crate) fn power_node_regions(
    definition: &LogisticsBlock,
    block: &crate::world::Block,
    regions: &impl RegionSource,
) -> (
    crate::graphics::draw::TextureRegion,
    crate::graphics::draw::TextureRegion,
) {
    let (suffix, default_laser, default_end) = match definition {
        LogisticsBlock::LongPowerNode(_) => ("beam", "power-beam", "power-beam-end"),
        _ => ("laser", "laser", "laser-end"),
    };
    let laser_name = format!("{}-{suffix}", block.name);
    let end_name = format!("{}-{suffix}-end", block.name);
    let laser = regions.region(if regions.has_region(&laser_name) {
        &laser_name
    } else {
        default_laser
    });
    let end = regions.region(if regions.has_region(&end_name) {
        &end_name
    } else {
        default_end
    });
    (laser, end)
}

fn heater_draw_context<'a>(
    world: &'a World,
    building: &'a Building,
    config: &'a HeaterGenerator,
    state: &HeaterGeneratorBuild,
    lod: Lod,
) -> DrawContext<'a> {
    let mut context = reactor_draw_context(
        world,
        building,
        lod,
        state.consumer.warmup,
        state.consumer.total_time,
        state.heat,
        state.heat_frac(config),
    );
    context.output_liquids = config.consumer.output_liquid.as_slice();
    context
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
        block: world.resolve_block(&building.block),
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
        block: world.resolve_block(&building.block),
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
