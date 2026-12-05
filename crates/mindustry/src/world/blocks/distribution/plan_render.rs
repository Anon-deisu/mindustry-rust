// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
// Source: core/src/mindustry/world/blocks/distribution/DuctRouter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowDuct.java
// Source: core/src/mindustry/world/blocks/distribution/DirectionalUnloader.java
// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/distribution/DirectionBridge.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/storage/Unloader.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/power/LongPowerNode.java
// Source: core/src/mindustry/world/blocks/power/BeamNode.java
// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: core/src/mindustry/world/blocks/sandbox/ItemVoid.java
// Source: core/src/mindustry/world/blocks/power/PowerDiode.java
// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java
// Source: core/src/mindustry/world/blocks/power/NuclearReactor.java
// Source: core/src/mindustry/world/blocks/power/ImpactReactor.java
// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java
// Source: core/src/mindustry/world/blocks/campaign/Accelerator.java
// Source: core/src/mindustry/world/blocks/power/Battery.java
// Source: core/src/mindustry/world/Block.java (drawPlanConfigCenter)
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (uncapped textured line)
//! Logistics block overrides for the region pass and subsequent config-top pass.
//! `false` denotes source inheritance; an override which draws nothing is true.
use super::{
    DirectionBridge, ItemBridge,
    render::sprite,
    runtime::{LogisticsBlock, LogisticsRuntime},
};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::World,
    ctype::ContentType,
    entities::units::BuildPlan,
    graphics::{DrawList, Drawf, Lod, draw::RegionSource},
    io::type_io::Object,
    world::{
        Block, TILE_SIZE,
        blocks::{autotiler, plan_autotiler, power::PowerNode},
        draw::{Drawer, PlanContext},
    },
};

impl LogisticsRuntime {
    pub fn draw_plan_region(
        world: &World,
        plan: &BuildPlan,
        plans: &[BuildPlan],
        regions: &impl RegionSource,
        draw: &mut DrawList,
        player_team: Option<TeamId>,
    ) -> bool {
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        let Some(definition) = world.logistics.definition(&block.reference()) else {
            return false;
        };
        let x = plan.draw_x(world);
        let y = plan.draw_y(world);
        let rotation = plan.rotation as f32 * 90.0;
        match &*definition {
            LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_) => {
                if let Some(bits) = plan_autotiler::get_tiling(world, plan, plans) {
                    let region = regions.region(&format!("{}-{}-0", block.name, bits[0]));
                    draw.sprite(
                        &region.name,
                        x,
                        y,
                        region.width * bits[1] as f32 * region.scale,
                        region.height * bits[2] as f32 * region.scale,
                        rotation,
                    );
                }
            }
            LogisticsBlock::Duct(_) => {
                if let Some(bits) = plan_autotiler::get_tiling(world, plan, plans) {
                    draw.scale = [bits[1] as f32, bits[2] as f32];
                    draw.color.a = 0.5;
                    let bottom = bottom_region(&block.name, "duct", bits[0], regions);
                    sprite(regions, draw, &bottom, x, y, rotation);
                    draw.color = Color::WHITE;
                    sprite(
                        regions,
                        draw,
                        &format!("{}-top-{}", block.name, bits[0]),
                        x,
                        y,
                        rotation,
                    );
                    draw.scale = [1.0, 1.0];
                }
            }
            LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
                if let Some(bits) = plan_autotiler::get_tiling(world, plan, plans) {
                    let alpha = draw.color.a;
                    draw.scale = [bits[1] as f32, bits[2] as f32];
                    draw.color = config.bottom_color;
                    draw.color.a = alpha * config.bottom_color.a;
                    let bottom = bottom_region(&block.name, "conduit", bits[0], regions);
                    sprite(regions, draw, &bottom, x, y, rotation);
                    draw.color = Color::new(1.0, 1.0, 1.0, alpha);
                    sprite(
                        regions,
                        draw,
                        &format!("{}-top-{}", block.name, bits[0]),
                        x,
                        y,
                        rotation,
                    );
                    draw.scale = [1.0, 1.0];
                }
            }
            LogisticsBlock::StackConveyor(config) => {
                if let Some(bits) = plan_autotiler::get_tiling(world, plan, plans) {
                    config.draw_plan_region(block, x, y, plan.rotation, bits, regions, draw);
                }
            }
            LogisticsBlock::DuctRouter(_)
            | LogisticsBlock::StackRouter(_)
            | LogisticsBlock::OverflowDuct(_) => {
                sprite(regions, draw, &block.name, x, y, 0.0);
                sprite(
                    regions,
                    draw,
                    &format!("{}-top", block.name),
                    x,
                    y,
                    rotation,
                );
            }
            LogisticsBlock::DirectionalUnloader(_) => {
                sprite(regions, draw, &block.name, x, y, 0.0);
                sprite(
                    regions,
                    draw,
                    &format!("{}-top", block.name),
                    x,
                    y,
                    rotation,
                );
                Self::draw_plan_config(world, plan, regions, draw);
            }
            LogisticsBlock::DuctBridge(_) | LogisticsBlock::DirectionLiquidBridge(_) => {
                sprite(regions, draw, &block.name, x, y, 0.0);
                sprite(
                    regions,
                    draw,
                    &format!("{}-dir", block.name),
                    x,
                    y,
                    rotation,
                );
            }
            LogisticsBlock::PowerDiode(_) => {
                let icon = block.full_icon.as_ref().unwrap();
                draw.sprite(
                    &icon.name,
                    x,
                    y,
                    icon.width * icon.scale,
                    icon.height * icon.scale,
                    0.0,
                );
                sprite(
                    regions,
                    draw,
                    &format!("{}-arrow", block.name),
                    x,
                    y,
                    if block.rotate { rotation } else { 0.0 },
                );
            }
            LogisticsBlock::Battery(config) => draw_plan_drawer(
                world,
                plan,
                config.drawer.as_ref().unwrap(),
                &[],
                regions,
                draw,
                player_team,
            ),
            LogisticsBlock::SolarGenerator(config) => draw_plan_drawer(
                world,
                plan,
                &config.generator.drawer,
                &[],
                regions,
                draw,
                player_team,
            ),
            LogisticsBlock::ThermalGenerator(config) => draw_plan_drawer(
                world,
                plan,
                &config.generator.drawer,
                config.output_liquid.as_slice(),
                regions,
                draw,
                player_team,
            ),
            LogisticsBlock::ConsumeGenerator(config) => draw_plan_drawer(
                world,
                plan,
                &config.generator.drawer,
                config.output_liquid.as_slice(),
                regions,
                draw,
                player_team,
            ),
            LogisticsBlock::HeaterGenerator(config) => draw_plan_drawer(
                world,
                plan,
                &config.consumer.generator.drawer,
                config.consumer.output_liquid.as_slice(),
                regions,
                draw,
                player_team,
            ),
            // Both reactors inherit PowerGenerator.drawPlanRegion. Their
            // runtime draw overrides do not replace the generator plan drawer.
            LogisticsBlock::NuclearReactor(config) => draw_plan_drawer(
                world,
                plan,
                &config.generator.drawer,
                &[],
                regions,
                draw,
                player_team,
            ),
            LogisticsBlock::ImpactReactor(config) => draw_plan_drawer(
                world,
                plan,
                &config.generator.drawer,
                &[],
                regions,
                draw,
                player_team,
            ),
            LogisticsBlock::VariableReactor(config) => draw_plan_drawer(
                world,
                plan,
                &config.generator.drawer,
                &[],
                regions,
                draw,
                player_team,
            ),
            // These classes inherit Block.drawDefaultPlanRegion (including
            // its generated fullIcon and world-context team region).
            LogisticsBlock::LaunchPad(_)
            | LogisticsBlock::MassDriver(_)
            | LogisticsBlock::LandingPad(_)
            | LogisticsBlock::Accelerator(_)
            | LogisticsBlock::ItemBridge(_)
            | LogisticsBlock::BufferedItemBridge(_)
            | LogisticsBlock::LiquidBridge(_)
            | LogisticsBlock::Router(_)
            | LogisticsBlock::Junction(_)
            | LogisticsBlock::OverflowGate(_)
            | LogisticsBlock::Sorter(_)
            | LogisticsBlock::ItemSource(_)
            | LogisticsBlock::ItemVoid(_)
            | LogisticsBlock::LiquidSource(_)
            | LogisticsBlock::LiquidVoid(_)
            | LogisticsBlock::LiquidRouter(_)
            | LogisticsBlock::LiquidBlock
            | LogisticsBlock::LiquidJunction
            | LogisticsBlock::Storage(_)
            | LogisticsBlock::Core(_)
            | LogisticsBlock::PowerNode(_)
            | LogisticsBlock::LongPowerNode(_)
            | LogisticsBlock::PowerSource(_)
            | LogisticsBlock::PowerVoid(_)
            | LogisticsBlock::BeamNode(_)
            | LogisticsBlock::DuctJunction(_)
            | LogisticsBlock::Unloader(_) => return false,
        }
        true
    }

    /// Called by Block.drawDefaultPlanRegion after its inherited region/team
    /// pass, or by DirectionalUnloader's overridden region method above.
    pub fn draw_plan_config(
        world: &World,
        plan: &BuildPlan,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let (region, cross) = match world.logistics.definition(plan.block.as_ref().unwrap()).as_deref() {
            Some(LogisticsBlock::Sorter(_) | LogisticsBlock::ItemSource(_) | LogisticsBlock::LiquidSource(_)) => ("center", true),
            Some(LogisticsBlock::Unloader(_)) => ("unloader-center", false),
            Some(LogisticsBlock::DirectionalUnloader(_)) => ("duct-unloader-center", false),
            Some(
                LogisticsBlock::StackConveyor(_)
                | LogisticsBlock::LaunchPad(_)
                | LogisticsBlock::MassDriver(_)
                | LogisticsBlock::LandingPad(_)
                | LogisticsBlock::Accelerator(_)
                | LogisticsBlock::NuclearReactor(_)
                | LogisticsBlock::ImpactReactor(_)
                | LogisticsBlock::VariableReactor(_)
                | LogisticsBlock::DuctBridge(_)
                | LogisticsBlock::DirectionLiquidBridge(_)
                | LogisticsBlock::ItemBridge(_)
                | LogisticsBlock::BufferedItemBridge(_)
                | LogisticsBlock::LiquidBridge(_)
                | LogisticsBlock::Conveyor(_)
                | LogisticsBlock::ArmoredConveyor(_)
                | LogisticsBlock::Router(_)
                | LogisticsBlock::Junction(_)
                | LogisticsBlock::OverflowGate(_)
                | LogisticsBlock::Conduit(_)
                | LogisticsBlock::ArmoredConduit(_)
                | LogisticsBlock::LiquidRouter(_)
                | LogisticsBlock::LiquidVoid(_)
                | LogisticsBlock::ItemVoid(_)
                | LogisticsBlock::LiquidBlock
                | LogisticsBlock::LiquidJunction
                | LogisticsBlock::Storage(_)
                | LogisticsBlock::Core(_)
                | LogisticsBlock::PowerNode(_)
                | LogisticsBlock::LongPowerNode(_)
                | LogisticsBlock::PowerSource(_)
                | LogisticsBlock::PowerVoid(_)
                | LogisticsBlock::BeamNode(_)
                | LogisticsBlock::PowerDiode(_)
                | LogisticsBlock::Battery(_)
                | LogisticsBlock::SolarGenerator(_)
                | LogisticsBlock::ThermalGenerator(_)
                | LogisticsBlock::ConsumeGenerator(_)
                | LogisticsBlock::HeaterGenerator(_)
                | LogisticsBlock::Duct(_)
                | LogisticsBlock::DuctJunction(_)
                | LogisticsBlock::DuctRouter(_)
                | LogisticsBlock::StackRouter(_)
                | LogisticsBlock::OverflowDuct(_),
            )
            | None => return false,
        };
        draw_plan_config_center(world, plan, region, cross, regions, draw);
        true
    }

    pub fn draw_plan_config_top(
        world: &World,
        plan: &BuildPlan,
        plans: &[BuildPlan],
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        bridge_opacity: f32,
        laser_opacity: f32,
    ) -> bool {
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        match world.logistics.definition(&block.reference()).as_deref() {
            Some(LogisticsBlock::ItemBridge(config)) => {
                item_bridge_top(
                    world,
                    block,
                    config,
                    plan,
                    plans,
                    regions,
                    draw,
                    bridge_opacity,
                );
            }
            Some(LogisticsBlock::BufferedItemBridge(config)) => {
                item_bridge_top(
                    world,
                    block,
                    &config.bridge,
                    plan,
                    plans,
                    regions,
                    draw,
                    bridge_opacity,
                );
            }
            Some(LogisticsBlock::LiquidBridge(config)) => {
                item_bridge_top(
                    world,
                    block,
                    &config.bridge,
                    plan,
                    plans,
                    regions,
                    draw,
                    bridge_opacity,
                );
            }
            Some(LogisticsBlock::DuctBridge(config)) => {
                direction_bridge_top(
                    world,
                    block,
                    &config.bridge,
                    plan,
                    plans,
                    regions,
                    draw,
                    lod,
                    bridge_opacity,
                );
            }
            Some(LogisticsBlock::DirectionLiquidBridge(config)) => {
                direction_bridge_top(
                    world,
                    block,
                    &config.bridge,
                    plan,
                    plans,
                    regions,
                    draw,
                    lod,
                    bridge_opacity,
                );
            }
            Some(definition @ (LogisticsBlock::PowerNode(_)
                | LogisticsBlock::PowerSource(_) | LogisticsBlock::LongPowerNode(_))) => {
                power_node_top(
                    world,
                    block,
                    definition.power_node().unwrap(),
                    plan,
                    plans,
                    regions,
                    draw,
                    lod,
                    laser_opacity,
                );
            }
            Some(
                LogisticsBlock::StackConveyor(_)
                | LogisticsBlock::LaunchPad(_)
                | LogisticsBlock::MassDriver(_)
                | LogisticsBlock::LandingPad(_)
                | LogisticsBlock::Accelerator(_)
                | LogisticsBlock::NuclearReactor(_)
                | LogisticsBlock::ImpactReactor(_)
                | LogisticsBlock::VariableReactor(_)
                | LogisticsBlock::Conveyor(_)
                | LogisticsBlock::ArmoredConveyor(_)
                | LogisticsBlock::Router(_)
                | LogisticsBlock::Junction(_)
                | LogisticsBlock::OverflowGate(_)
                | LogisticsBlock::Sorter(_)
                | LogisticsBlock::ItemSource(_)
                | LogisticsBlock::ItemVoid(_)
                | LogisticsBlock::LiquidSource(_)
                | LogisticsBlock::LiquidVoid(_)
                | LogisticsBlock::Conduit(_)
                | LogisticsBlock::ArmoredConduit(_)
                | LogisticsBlock::LiquidRouter(_)
                | LogisticsBlock::LiquidBlock
                | LogisticsBlock::LiquidJunction
                | LogisticsBlock::Storage(_)
                | LogisticsBlock::Core(_)
                | LogisticsBlock::PowerVoid(_)
                | LogisticsBlock::BeamNode(_)
                | LogisticsBlock::PowerDiode(_)
                | LogisticsBlock::Battery(_)
                | LogisticsBlock::SolarGenerator(_)
                | LogisticsBlock::ThermalGenerator(_)
                | LogisticsBlock::ConsumeGenerator(_)
                | LogisticsBlock::HeaterGenerator(_)
                | LogisticsBlock::Duct(_)
                | LogisticsBlock::DuctJunction(_)
                | LogisticsBlock::DuctRouter(_)
                | LogisticsBlock::StackRouter(_)
                | LogisticsBlock::OverflowDuct(_)
                | LogisticsBlock::Unloader(_)
                | LogisticsBlock::DirectionalUnloader(_),
            )
            | None => return false,
        }
        true
    }
}

fn bottom_region(name: &str, base: &str, bits: i32, regions: &impl RegionSource) -> String {
    let requested = format!("{name}-bottom-{bits}");
    if regions.has_region(&requested) {
        requested
    } else {
        // The source @Load annotation specifies this atlas fallback.
        format!("{base}-bottom-{bits}")
    }
}

fn draw_plan_drawer(
    world: &World,
    plan: &BuildPlan,
    drawer: &Drawer,
    output_liquids: &[crate::type_::LiquidStack],
    regions: &impl RegionSource,
    draw: &mut DrawList,
    player_team: Option<TeamId>,
) {
    drawer.draw_plan(
        &PlanContext {
            world,
            block: world.resolve_block(plan.block.as_ref().unwrap()),
            x: plan.draw_x(world),
            y: plan.draw_y(world),
            rotation: plan.rotation,
            plan_team: if plan.world_context {
                player_team
            } else {
                None
            },
            output_liquids,
            liquid_output_directions: &[],
        },
        regions,
        draw,
    );
}

fn draw_plan_config_center(
    world: &World,
    plan: &BuildPlan,
    region: &str,
    cross: bool,
    regions: &impl RegionSource,
    draw: &mut DrawList,
) {
    let color = match plan.config.as_deref() {
        None | Some(Object::Null) => {
            if cross {
                sprite(
                    regions,
                    draw,
                    "cross",
                    plan.draw_x(world),
                    plan.draw_y(world),
                    0.0,
                );
            }
            return;
        }
        Some(Object::Content(ContentType::Item, item)) => world.items[*item as usize].color,
        Some(Object::Content(ContentType::Liquid, liquid)) => world.liquids[*liquid as usize].color,
        _ => return,
    };
    let alpha = draw.color.a;
    draw.color = color;
    draw.color.a = alpha;
    sprite(
        regions,
        draw,
        region,
        plan.draw_x(world),
        plan.draw_y(world),
        0.0,
    );
    draw.color = Color::WHITE;
}

fn item_bridge_top(
    world: &World,
    block: &Block,
    config: &ItemBridge,
    plan: &BuildPlan,
    plans: &[BuildPlan],
    regions: &impl RegionSource,
    draw: &mut DrawList,
    opacity: f32,
) {
    let Some(Object::Point2(point)) = plan.config.as_deref() else {
        return;
    };
    if !(point.x.wrapping_abs() <= config.range
        && point.y.wrapping_abs() <= config.range
        && (point.x == 0 || point.y == 0))
    {
        return;
    }
    let other = plans.iter().find(|other| {
        other.block == plan.block
            && !std::ptr::eq(*other, plan)
            && plan.x.wrapping_add(point.x) == other.x
            && plan.y.wrapping_add(point.y) == other.y
    });
    let Some(other) = other else {
        return;
    };
    if opacity.abs() <= 0.000001 {
        return;
    }
    draw.color.a = opacity;
    draw.stroke = config.bridge_width;
    let x = plan.draw_x(world);
    let y = plan.draw_y(world);
    let other_x = other.draw_x(world);
    let other_y = other.draw_y(world);
    let mut offset = Vec2::new(other_x - x, other_y - y);
    offset.set_length(TILE_SIZE / 2.0);
    textured_line(
        draw,
        &regions.region(&format!("{}-bridge", block.name)).name,
        x + offset.x,
        y + offset.y,
        other_x - offset.x,
        other_y - offset.y,
    );
    sprite(
        regions,
        draw,
        &format!("{}-arrow", block.name),
        (x + other_x) / 2.0,
        (y + other_y) / 2.0,
        Angles::angle_between(x, y, other_x, other_y),
    );
    draw.reset();
}

/// Lines.line(region, ..., false), retaining its uncapped endpoints and UVs.
fn textured_line(draw: &mut DrawList, region: &str, x: f32, y: f32, x2: f32, y2: f32) {
    let half_stroke = draw.stroke / 2.0;
    let length = Mathf::sqrt((x2 - x) * (x2 - x) + (y2 - y) * (y2 - y));
    let dx = (x2 - x) / length * half_stroke;
    let dy = (y2 - y) / length * half_stroke;
    // DrawList's UV order is bottom-left, bottom-right, top-right, top-left;
    // Arc Fill.quad's first point is the top-left.
    draw.textured_quad(
        region,
        [
            [x + dy, y - dx],
            [x2 + dy, y2 - dx],
            [x2 - dy, y2 + dx],
            [x - dy, y + dx],
        ],
        [draw.color; 4],
    );
}

fn direction_bridge_top(
    world: &World,
    block: &Block,
    config: &DirectionBridge,
    plan: &BuildPlan,
    plans: &[BuildPlan],
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lod: &Lod,
    opacity: f32,
) {
    let [dx, dy] = autotiler::direction(plan.rotation);
    let mut other_distance = config.range;
    let mut other_plan = None;
    for other in plans {
        if other.block == plan.block
            && !std::ptr::eq(other, plan)
            && (other.x - plan.x).clamp(-1, 1) == dx
            && (other.y - plan.y).clamp(-1, 1) == dy
        {
            let distance = (other.x - plan.x)
                .wrapping_abs()
                .max((other.y - plan.y).wrapping_abs());
            if distance <= other_distance {
                other_plan = Some(other);
                other_distance = distance;
            }
        }
    }
    let Some(other) = other_plan else {
        return;
    };
    let x = plan.draw_x(world);
    let y = plan.draw_y(world);
    let other_x = other.draw_x(world);
    let other_y = other.draw_y(world);
    draw.color.a = opacity;
    let angle = Angles::angle_between(x, y, other_x, other_y);
    let center_x = (x + other_x) / 2.0;
    let center_y = (y + other_y) / 2.0;
    let length = (x - other_x).abs().max((y - other_y).abs()) - block.size as f32 * TILE_SIZE;
    let bridge = regions.region(&format!("{}-bridge", block.name));
    draw.sprite(
        &bridge.name,
        center_x,
        center_y,
        length,
        bridge.height * bridge.scale,
        angle,
    );
    // drawPlanConfigTop supplies null liquidColor, including liquid bridges.
    let bottom_name = format!("{}-bridge-bottom", block.name);
    if regions.has_region(&bottom_name) {
        let bottom = regions.region(&bottom_name);
        draw.color = Color::new(0.4, 0.4, 0.4, 0.4 * opacity);
        draw.sprite(
            &bottom.name,
            center_x,
            center_y,
            length,
            bottom.height * bottom.scale,
            angle,
        );
        draw.reset();
    }
    draw.color.a = opacity;
    if lod.l1 {
        draw.color.a = lod.alpha1;
        let mut distance = 6.0;
        while distance <= length + block.size as f32 * TILE_SIZE - 5.0 {
            sprite(
                regions,
                draw,
                &format!("{}-arrow", block.name),
                x + dx as f32 * distance,
                y + dy as f32 * distance,
                angle,
            );
            distance += 5.0;
        }
    }
    draw.reset();
}

fn power_node_top(
    world: &World,
    block: &Block,
    config: &PowerNode,
    plan: &BuildPlan,
    plans: &[BuildPlan],
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lod: &Lod,
    opacity: f32,
) {
    let Some(Object::Point2Array(points)) = plan.config.as_deref() else {
        return;
    };
    draw.color = config.laser_color1;
    draw.color
        .lerp(config.laser_color2, Mathf::absin(world.time, 3.0, 0.1));
    draw.color.a = opacity * if config.use_lod { lod.alpha2 } else { 1.0 };
    let (laser, end) = crate::world::blocks::power::render::power_node_regions(
        &world.logistics.definitions[&block.reference().object_id()].borrow(), block, regions,
    );
    for point in points {
        let target_x = plan.x.wrapping_add(point.x);
        let target_y = plan.y.wrapping_add(point.y);
        let other = plans.iter().find(|other| {
            let Some(other_block) = other.block.as_ref().map(|reference| world.resolve_block(reference)) else {
                return false;
            };
            target_x >= other.x - (other_block.size - 1) / 2
                && target_y >= other.y - (other_block.size - 1) / 2
                && target_x <= other.x + other_block.size / 2
                && target_y <= other.y + other_block.size / 2
                && !std::ptr::eq(*other, plan)
                && other_block.has_power
        });
        let Some(other) = other else {
            continue;
        };
        let [[x, y], [x2, y2]] = PowerNode::laser_endpoints_at(
            plan.draw_x(world),
            plan.draw_y(world),
            other.draw_x(world),
            other.draw_y(world),
            block.size,
            world.resolve_block(other.block.as_ref().unwrap()).size,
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
            false,
            config.use_lod,
        );
    }
    draw.color = Color::WHITE;
}
