// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
use super::{item_bridge::ItemBridge, render::sprite, runtime::LogisticsRuntime};
use crate::{
    arc::{graphics::Color, math::Mathf},
    core::World,
    graphics::{DrawList, Layer, Lod, draw::RegionSource},
    world::{Building, TILE_SIZE},
};
impl LogisticsRuntime {
    pub fn draw_item_bridge(
        world: &World,
        build: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
        bridge_opacity: f32,
    ) -> bool {
        let Some(config) = ItemBridge::definition(world, build.tile) else {
            return draw_direction_bridge(world, build, regions, draw, lod, bridge_opacity);
        };
        let state = ItemBridge::state(world, build.tile).unwrap();
        let block = world.block(build.block);
        draw.z = Layer::BLOCK;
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

fn draw_direction_bridge(
    world: &World,
    build: &Building,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    lod: &Lod,
    opacity: f32,
) -> bool {
    use super::{direction_bridge::DirectionBridge, runtime::LogisticsBlock};
    let Some(config) = DirectionBridge::definition(world, build.tile) else {
        return false;
    };
    let block = world.block(build.block);
    let liquid_config = if let Some(LogisticsBlock::DirectionLiquidBridge(config)) =
        world.logistics.definitions.get(&build.block)
    {
        Some(config)
    } else {
        None
    };
    draw.z = Layer::BLOCK;
    if let Some(config) = liquid_config {
        sprite(
            regions,
            draw,
            &format!("{}-bottom", block.name),
            build.x,
            build.y,
            0.0,
        );
        let fluids = build.liquids.as_ref().unwrap();
        if fluids.current_amount() > 0.001 {
            let liquid = &world.liquids[fluids.current() as usize];
            let region = regions.region(&format!(
                "fluid-{}-{}",
                if liquid.gas { "gas" } else { "liquid" },
                liquid.animation_frame(world.time)
            ));
            draw.color = liquid.color;
            draw.color.a = fluids.current_amount() / block.liquid_capacity;
            for tile in crate::world::blocks::liquid::tiled_frames(
                block.size,
                build.x,
                build.y,
                [config.liquid_padding; 4],
                TILE_SIZE,
            ) {
                let w = region.width - tile.crop_right;
                let h = region.height - tile.crop_top;
                draw.sprite_slice(
                    &region.name,
                    [0.0, tile.crop_top, w, h],
                    [tile.x, tile.y],
                    [w * region.scale, h * region.scale],
                    0.0,
                );
            }
            draw.color = Color::WHITE;
        }
    }
    sprite(regions, draw, &block.name, build.x, build.y, 0.0);
    sprite(
        regions,
        draw,
        &format!("{}-dir", block.name),
        build.x,
        build.y,
        build.rotation as f32 * 90.0,
    );
    if let Some(link) = config.find_link(world, build.tile) {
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
            let liquid = &world.liquids[fluids.current() as usize];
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
    true
}
