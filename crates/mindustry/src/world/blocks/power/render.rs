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
    graphics::{DrawList, Drawf, Layer, Lod, draw::RegionSource},
    world::{
        Building,
        draw::{DrawContext, Drawer},
    },
};

impl LogisticsRuntime {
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
                if laser_opacity.abs() <= 0.000001 || building.team == 0 {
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
                LogisticsRuntime::draw_distribution(world, building, regions, draw)
                    || LogisticsRuntime::draw_liquid(world, building, regions, draw)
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
