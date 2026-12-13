// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
use super::{
    payload_render::PayloadDrawPhase,
    render::sprite,
    runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState},
};
use crate::{
    arc::{graphics::Color, math::Mathf},
    core::World,
    graphics::{DrawList, Layer, Lod, draw::RegionSource},
    world::{Building, TILE_SIZE},
};
impl LogisticsRuntime {
    /// ItemBridgeBuild.drawConfigure uses the same tile-level rule as playerPlaced.
    pub(crate) fn draw_bridge_configure(
        world: &World,
        units: &crate::entities::UnitWorld,
        build: &Building,
        draw: &mut DrawList,
    ) -> bool {
        use crate::{
            arc::math::geom::Geometry,
            graphics::{Drawf, Pal},
            world::blocks::construction_lifecycle::{bridge_definition, bridge_link_valid, bridge_state},
        };
        let Some(config) = bridge_definition(world, &build.block) else { return false };
        let state = bridge_state(world, &build.reference).unwrap();
        let tile = world.resolve_tile(build.tile_ref());
        let size = world.resolve_block(&tile.block).size as f32;
        Drawf::select(draw, build.x, build.y, size * TILE_SIZE / 2.0 + 2.0, Pal::ACCENT);
        for distance in 1..=config.range {
            for dir in Geometry::D4 {
                let x = tile.x as i32 + dir.x * distance;
                let y = tile.y as i32 + dir.y * distance;
                let Some(other) = world.tile(x, y) else { continue };
                if bridge_link_valid(
                    world, units, &build.block, build.tile_ref(), &other.object_ref(), None, true,
                ) {
                    let linked = other.pos() == state.link;
                    let block = world.resolve_block(&other.block);
                    let pulse = if linked { 0.0 } else { Mathf::absin(world.time, 4.0, 1.0) };
                    Drawf::select(
                        draw, other.drawx(block), other.drawy(block),
                        block.size as f32 * TILE_SIZE / 2.0 + 2.0 + pulse,
                        if linked { Pal::PLACE } else { Pal::BREAK_INVALID },
                    );
                }
            }
        }
        true
    }

    /// ItemBridgeBuild.drawSelect draws both the outgoing and incoming links.
    pub fn draw_bridge_selection(
        world: &World,
        units: &crate::entities::UnitWorld,
        build: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        use crate::{
            arc::math::{Angles, Vec2},
            entities::effect::lines::line,
            graphics::{Pal, drawf::line_poly},
            world::blocks::construction_lifecycle::{bridge_link_valid, bridge_state},
        };
        if let (Some(config), Some(state)) = (
            super::DirectionBridge::definition(world, build.tile),
            super::DirectionBridge::state(world, build.tile),
        ) {
            draw_direction_bridge_selection(world, units, build, config.range, state, draw);
            return true;
        }
        let Some(state) = bridge_state(world, &build.reference) else { return false };
        let tile = world.resolve_tile(build.tile_ref());
        let block = world.resolve_block(&tile.block);
        let (tx, ty) = (tile.drawx(block), tile.drawy(block));
        let arrow = format!("{}-arrow", world.resolve_block(&build.block).name);
        let mut draw_input = |pos, check_double| {
            let Some(other) = world.tile_at(pos) else { return };
            if !bridge_link_valid(
                world, units, &build.block, build.tile_ref(), &other.object_ref(), None, check_double,
            ) {
                return;
            }
            let linked = other.pos() == state.link;
            let target = world.resolve_block(&other.block);
            let (ox, oy) = (other.drawx(target), other.drawy(target));
            let mut offset = Vec2::ZERO;
            offset.trns(Angles::angle_between(tx, ty, ox, oy), 2.0);
            let (x1, y1) = (tx + offset.x, ty + offset.y);
            let (x2, y2) = (ox - offset.x, oy - offset.y);
            let phase = (world.time * 2.0) % 100.0;
            let alpha = ((if linked { 100.0 } else { 0.0 }) - phase).abs() / 100.0;
            let direction = if linked {
                tile.absolute_relative_to(other.x as i32, other.y as i32, block.size)
            } else {
                other.absolute_relative_to(tile.x as i32, tile.y as i32, target.size)
            };
            draw.color = Pal::GRAY;
            draw.stroke = 2.5;
            line_poly(draw, ox, oy, 4, 2.0, 0.0);
            line(draw, x1, y1, x2, y2, true);
            let color = if linked { Pal::PLACE } else { Pal::ACCENT };
            draw.color = color;
            draw.stroke = 1.0;
            line(draw, x1, y1, x2, y2, true);
            line_poly(draw, ox, oy, 4, 2.0, 0.0);
            draw.mix = color;
            draw.color = Color::WHITE;
            sprite(
                regions, draw, &arrow, Mathf::lerp(ox, tx, alpha), Mathf::lerp(oy, ty, alpha),
                direction as f32 * 90.0,
            );
            draw.mix = Color::CLEAR;
        };
        draw_input(state.link, true);
        for &incoming in &state.incoming {
            draw_input(incoming, false);
        }
        draw.reset();
        true
    }

    pub fn draw_item_bridge(
        world: &World,
        build: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        bridge_opacity: f32,
    ) -> bool {
        let Some(config) = world.logistics.definition(&build.block) else {
            return false;
        };
        draw.z = Layer::BLOCK;
        Self::draw_bridge_state(
            world,
            build,
            &config,
            world.logistics.states.get_ref(&build.object_ref()).unwrap(),
            regions,
            draw,
            lod,
            bridge_opacity,
            PayloadDrawPhase::Complete,
        )
    }
    pub(crate) fn draw_bridge_state(
        world: &World,
        build: &Building,
        definition: &LogisticsBlock,
        state: &LogisticsState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        bridge_opacity: f32,
        phase: PayloadDrawPhase,
    ) -> bool {
        let (config, state) = match (definition, state) {
            (LogisticsBlock::ItemBridge(config), LogisticsState::ItemBridge(state)) => {
                (config, state)
            }
            (
                LogisticsBlock::BufferedItemBridge(config),
                LogisticsState::BufferedItemBridge(state),
            ) => (&config.bridge, &state.bridge),
            (LogisticsBlock::LiquidBridge(config), LogisticsState::LiquidBridge(state)) => {
                (&config.bridge, state)
            }
            (LogisticsBlock::DuctBridge(config), LogisticsState::DuctBridge(_)) => {
                return draw_direction_bridge(
                    world,
                    build,
                    &config.bridge,
                    None,
                    None,
                    regions,
                    draw,
                    lod,
                    bridge_opacity,
                    phase,
                );
            }
            (
                LogisticsBlock::DirectionBridge(config),
                LogisticsState::DirectionBridge(state),
            ) => {
                return draw_direction_bridge(
                    world,
                    build,
                    config,
                    None,
                    Some(state),
                    regions,
                    draw,
                    lod,
                    bridge_opacity,
                    phase,
                );
            }
            (
                LogisticsBlock::DirectionLiquidBridge(config),
                LogisticsState::DirectionLiquidBridge(_),
            ) => {
                return draw_direction_bridge(
                    world,
                    build,
                    &config.bridge,
                    Some(config),
                    None,
                    regions,
                    draw,
                    lod,
                    bridge_opacity,
                    phase,
                );
            }
            _ => return false,
        };
        let block = world.resolve_block(&build.block);
        // ItemBridgeBuild calls super.draw() at the current building/payload depth.
        sprite(regions, draw, &block.name, build.x, build.y, 0.0);
        draw.z = Layer::POWER;
        if !config.link_valid(world, build.tile, state.link, true)
            || bridge_opacity.abs() <= 0.000001
        {
            return true;
        }
        let other = world.build_at(state.link).unwrap();
        let direction = world.tile_at(build.tile).unwrap().absolute_relative_to(
            other.tile_x(),
            other.tile_y(),
            block.size,
        ) as i32;
        if config.pulse {
            draw.color = Color::WHITE;
            draw.color
                .lerp(Color::BLACK, Mathf::absin(world.time, 6.0, 0.07));
        }
        let warmup = if block.has_power { state.warmup } else { 1.0 };
        draw.color.a = if config.fade_in {
            warmup.max(0.25)
        } else {
            1.0
        } * bridge_opacity;
        sprite(
            regions,
            draw,
            &format!("{}-end", block.name),
            build.x,
            build.y,
            direction as f32 * 90.0 + 90.0,
        );
        sprite(
            regions,
            draw,
            &format!("{}-end", block.name),
            other.x,
            other.y,
            direction as f32 * 90.0 + 270.0,
        );
        let dx = other.x - build.x;
        let dy = other.y - build.y;
        let distance = (dx * dx + dy * dy).sqrt();
        let angle = Mathf::angle(dx, dy);
        draw.sprite(
            format!("{}-bridge", block.name),
            (build.x + other.x) / 2.0,
            (build.y + other.y) / 2.0,
            distance - TILE_SIZE,
            config.bridge_width,
            angle,
        );
        let distance = (other.tile_x() - build.tile_x())
            .abs()
            .max((other.tile_y() - build.tile_y()).abs())
            - 1;
        draw.color = Color::WHITE;
        if lod.l1 {
            let arrows = (distance as f32 * TILE_SIZE / config.arrow_spacing) as i32;
            let [dx, dy] = crate::world::blocks::autotiler::direction(direction);
            for arrow in 0..arrows {
                draw.color.a = Mathf::absin(
                    arrow as f32 - state.time / config.arrow_time_scale,
                    config.arrow_period,
                    1.0,
                ) * warmup
                    * bridge_opacity
                    * lod.alpha1;
                let offset =
                    TILE_SIZE / 2.0 + arrow as f32 * config.arrow_spacing + config.arrow_offset;
                sprite(
                    regions,
                    draw,
                    &format!("{}-arrow", block.name),
                    build.x + dx as f32 * offset,
                    build.y + dy as f32 * offset,
                    direction as f32 * 90.0,
                );
            }
        }
        draw.reset();
        true
    }
}

/// DirectionBridgeBuild.drawSelect calls drawPlace(..., line=false), then
/// outlines each occupied incoming bridge from its own output end.
fn draw_direction_bridge_selection(
    world: &World,
    units: &crate::entities::UnitWorld,
    build: &Building,
    range: i32,
    state: &super::DirectionBridgeBuild,
    draw: &mut DrawList,
) {
    use crate::{
        graphics::{Drawf, Pal},
        world::blocks::autotiler::direction,
    };

    let x = build.tile_x() as f32 * TILE_SIZE;
    let y = build.tile_y() as f32 * TILE_SIZE;
    let [dx, dy] = direction(build.rotation);
    let output = (1..=range).find_map(|distance| {
        world
            .build(build.tile_x() + dx * distance, build.tile_y() + dy * distance)
            .filter(|other| other.block == build.block && other.team == build.team)
            .map(|other| (distance, other.tile))
    });
    if let Some((distance, tile)) = output {
        Drawf::dash_line_auto(
            draw,
            Pal::PLACING,
            x + dx as f32 * (TILE_SIZE / 2.0 + 2.0),
            y + dy as f32 * (TILE_SIZE / 2.0 + 2.0),
            x + dx as f32 * distance as f32 * TILE_SIZE,
            y + dy as f32 * distance as f32 * TILE_SIZE,
        );
        let found = world.build_at(tile).unwrap();
        Drawf::square(
            draw,
            found.x,
            found.y,
            2.0,
            45.0,
            Pal::ACCENT,
            Pal::GRAY,
            1.0,
        );
    }

    for dir in 0..4 {
        if dir == build.rotation {
            continue;
        }
        let [dx, dy] = direction(dir);
        let Some(incoming) = state.occupied[((dir + 2) % 4) as usize].as_ref() else {
            continue;
        };
        let found = world.resolve_building_ref(units, incoming, None);
        let length = (found.tile_x() - build.tile_x())
            .abs()
            .max((found.tile_y() - build.tile_y()).abs());
        Drawf::dash_line_auto(
            draw,
            Pal::PLACE,
            found.x - dx as f32 * (TILE_SIZE / 2.0 + 2.0),
            found.y - dy as f32 * (TILE_SIZE / 2.0 + 2.0),
            found.x - dx as f32 * length as f32 * TILE_SIZE,
            found.y - dy as f32 * length as f32 * TILE_SIZE,
        );
        Drawf::square(
            draw,
            found.x,
            found.y,
            2.0,
            45.0,
            Pal::PLACE,
            Pal::GRAY,
            1.0,
        );
    }
    draw.reset();
}

fn draw_direction_bridge(
    world: &World,
    build: &Building,
    config: &super::direction_bridge::DirectionBridge,
    liquid_config: Option<&super::direction_liquid_bridge::DirectionLiquidBridge>,
    occupied: Option<&super::DirectionBridgeBuild>,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lod: &Lod,
    opacity: f32,
    phase: PayloadDrawPhase,
) -> bool {
    let block = world.resolve_block(&build.block);
    if let Some(config) = liquid_config {
        if phase.cached() {
            sprite(
                regions,
                draw,
                &format!("{}-bottom", block.name),
                build.x,
                build.y,
                0.0,
            );
        }
        if !phase.dynamic() {
            return true;
        }
        let fluids = build.liquids.as_ref().unwrap();
        if fluids.current_amount() > 0.001 {
            crate::world::blocks::liquid::render::draw_tiled_frames(
                world, build, config.liquid_padding, fluids.current(),
                fluids.current_amount() / block.liquid_capacity, regions, draw,
            );
        }
    }
    if liquid_config.is_some() || phase.cached() {
        sprite(regions, draw, &block.name, build.x, build.y, 0.0);
        sprite(
            regions,
            draw,
            &format!("{}-dir", block.name),
            build.x,
            build.y,
            build.rotation as f32 * 90.0,
        );
    }
    if !phase.dynamic() {
        return true;
    }
    let [dx, dy] = crate::world::blocks::autotiler::direction(build.rotation);
    let link = (1..=config.range).find_map(|distance| {
        world
            .build(
                build.tile_x() + dx * distance,
                build.tile_y() + dy * distance,
            )
            .filter(|other| other.block == build.block && other.team == build.team)
            .map(|other| other.tile)
    });
    if let Some(link) = link {
        let other = world.build_at(link).unwrap();
        draw.z = Layer::POWER - 1.0;
        draw.color.a = opacity;
        let angle = Mathf::angle(other.x - build.x, other.y - build.y);
        let x = (build.x + other.x) / 2.0;
        let y = (build.y + other.y) / 2.0;
        let len = (other.x - build.x).abs().max((other.y - build.y).abs())
            - block.size as f32 * TILE_SIZE;
        let region = regions.region(&format!("{}-bridge", block.name));
        draw.sprite(&region.name, x, y, len, region.height * region.scale, angle);
        if liquid_config.is_some() {
            let fluids = build.liquids.as_ref().unwrap();
            let liquid = world.liquids.resolve(fluids.current());
            draw.color = liquid.color;
            draw.color.a =
                fluids.current_amount() / block.liquid_capacity * liquid.color.a * opacity;
            let region = regions.region(&format!("{}-bridge-liquid", block.name));
            draw.sprite(&region.name, x, y, len, region.height * region.scale, angle);
            draw.color = Color::WHITE;
            draw.color.a = opacity;
        }
        let bottom = format!("{}-bridge-bottom", block.name);
        if regions.has_region(&bottom) {
            let region = regions.region(&bottom);
            draw.color = Color::new(0.4, 0.4, 0.4, 0.4 * opacity);
            draw.sprite(&region.name, x, y, len, region.height * region.scale, angle);
            draw.reset();
        }
        draw.color.a = opacity;
        if lod.l1 {
            draw.color.a = lod.alpha1;
            let [dx, dy] = crate::world::blocks::autotiler::direction(build.rotation);
            let mut distance = 6.0;
            while distance <= len + block.size as f32 * TILE_SIZE - 5.0 {
                sprite(
                    regions,
                    draw,
                    &format!("{}-arrow", block.name),
                    build.x + dx as f32 * distance,
                    build.y + dy as f32 * distance,
                    angle,
                );
                distance += 5.0;
            }
        }
        draw.reset();
    }
    if let Some(state) = occupied {
            use crate::graphics::{Drawf, Pal};
            use crate::world::blocks::autotiler::direction;

            let mut place = Pal::PLACE;
            place.a *= opacity;
            let mut gray = Pal::GRAY;
            gray.a *= opacity;
            for dir in 0..4 {
                if dir == build.rotation {
                    continue;
                }
                let [dx, dy] = direction(dir);
                let Some(incoming) = state.occupied[((dir + 2) % 4) as usize].as_ref() else {
                    continue;
                };
                let Some(found) = world
                    .buildings
                    .values()
                    .find(|candidate| candidate.reference == *incoming)
                    .or_else(|| world.building_owned_state(incoming).map(|state| &state.build))
                else {
                    continue;
                };
                let length = (found.tile_x() - build.tile_x())
                    .abs()
                    .max((found.tile_y() - build.tile_y()).abs());
                Drawf::dash_line_auto(
                    draw,
                    place,
                    found.x - dx as f32 * (TILE_SIZE / 2.0 + 2.0),
                    found.y - dy as f32 * (TILE_SIZE / 2.0 + 2.0),
                    found.x - dx as f32 * length as f32 * TILE_SIZE,
                    found.y - dy as f32 * length as f32 * TILE_SIZE,
                );
                Drawf::square(draw, found.x, found.y, 2.0, 45.0, place, gray, 1.0);
            }
            draw.reset();
    }
    true
}
