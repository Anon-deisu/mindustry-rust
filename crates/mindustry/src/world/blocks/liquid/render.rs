// Source: core/src/mindustry/world/blocks/liquid/LiquidBlock.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawItemSelection)
use super::{
    Conduit, ConduitBuild,
    conduit::{ROTATE_OFFSETS, ROTATE_PAD},
    tiled_frames,
};
use crate::world::blocks::distribution::{
    render::sprite,
    runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState},
};
use crate::{
    arc::graphics::Color,
    core::World,
    graphics::{
        DrawList, Layer,
        draw::{RegionSource, TextureRegion},
    },
    world::{Building, TILE_SIZE},
};

impl LogisticsRuntime {
    pub(crate) fn draw_liquid(
        world: &World,
        build: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(config) = world.logistics.definitions.get(&build.block.object_id()) else {
            return false;
        };
        let config = config.borrow();
        let state = world.logistics.states.get_ref(&build.reference).unwrap();
        draw.z = Layer::BLOCK;
        Self::draw_liquid_state(
            world,
            build,
            &config,
            state,
            regions,
            draw,
            crate::world::blocks::distribution::payload_render::PayloadDrawPhase::Complete,
        )
    }
    pub(crate) fn draw_liquid_state(
        world: &World,
        build: &Building,
        config: &LogisticsBlock,
        state: &LogisticsState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        phase: crate::world::blocks::distribution::payload_render::PayloadDrawPhase,
    ) -> bool {
        let block = world.resolve_block(&build.block);
        match (config, state) {
            (LogisticsBlock::LiquidBlock, LogisticsState::LiquidBlock) => {
                if !phase.dynamic() {
                    return true;
                }
                let rotation = if block.rotate {
                    build.rotation as f32 * 90.0
                } else {
                    0.0
                };
                sprite(
                    regions,
                    draw,
                    &format!("{}-bottom", block.name),
                    build.x,
                    build.y,
                    rotation,
                );
                let liquids = build.liquids.as_ref().unwrap();
                if liquids.current_amount() > 0.001 {
                    crate::graphics::Drawf::liquid(
                        draw,
                        &regions.region(&format!("{}-liquid", block.name)),
                        build.x,
                        build.y,
                        liquids.current_amount() / block.liquid_capacity,
                        world.liquids[liquids.current() as usize].color,
                        0.0,
                    );
                }
                sprite(
                    regions,
                    draw,
                    &format!("{}-top", block.name),
                    build.x,
                    build.y,
                    rotation,
                );
                true
            }
            (LogisticsBlock::LiquidSource(_), LogisticsState::LiquidSource(state)) => {
                if !phase.dynamic() {
                    return true;
                }
                // LiquidSourceBuild.draw invokes Building.draw before its
                // source-bottom, fluid/cross and final foreground region.
                crate::graphics::BlockRenderer::draw_building_default(build, block, regions, draw);
                sprite(regions, draw, "source-bottom", build.x, build.y, 0.0);
                if let Some(source) = state.source {
                    let liquid = &world.liquids[source as usize];
                    let region = fluid(world, source, regions);
                    draw.color = liquid.color;
                    draw.color.a = 1.0;
                    for tile in tiled_frames(block.size, build.x, build.y, [0.0; 4], TILE_SIZE) {
                        let width = region.width - tile.crop_right;
                        let height = region.height - tile.crop_top;
                        draw.sprite_slice(
                            &region.name,
                            [0.0, tile.crop_top, width, height],
                            [tile.x, tile.y],
                            [width * region.scale, height * region.scale],
                            0.0,
                        );
                    }
                    draw.color = Color::WHITE;
                } else {
                    sprite(regions, draw, "cross", build.x, build.y, 0.0);
                }
                sprite(regions, draw, &block.name, build.x, build.y, 0.0);
                true
            }
            (
                LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config),
                LogisticsState::Conduit(state),
            ) => {
                for under in [true, false] {
                    if (under && !phase.cached()) || (!under && !phase.dynamic()) {
                        continue;
                    }
                    if under {
                        draw.color = config.bottom_color;
                    }
                    draw.z = Layer::BLOCK_UNDER;
                    for i in 0..4 {
                        if state.blending & (1 << i) != 0 {
                            let dir = build.rotation - i;
                            let [dx, dy] = crate::world::blocks::autotiler::direction(dir);
                            conduit_at(
                                world,
                                build,
                                config,
                                state,
                                regions,
                                draw,
                                build.x + dx as f32 * TILE_SIZE * 0.75,
                                build.y + dy as f32 * TILE_SIZE * 0.75,
                                0,
                                if i == 0 { build.rotation } else { dir },
                                Some(i != 0),
                                under,
                            );
                        }
                    }
                    draw.z = Layer::BLOCK;
                    draw.scale = [state.x_scale as f32, state.y_scale as f32];
                    conduit_at(
                        world,
                        build,
                        config,
                        state,
                        regions,
                        draw,
                        build.x,
                        build.y,
                        state.blend_bits,
                        build.rotation,
                        None,
                        under,
                    );
                    draw.reset();
                    if under {
                        let cap = format!("{}-cap", block.name);
                        if regions.has_region(&cap) {
                            if state.capped {
                                sprite(
                                    regions,
                                    draw,
                                    &cap,
                                    build.x,
                                    build.y,
                                    build.rotation as f32 * 90.0,
                                );
                            }
                            if state.back_capped {
                                sprite(
                                    regions,
                                    draw,
                                    &cap,
                                    build.x,
                                    build.y,
                                    build.rotation as f32 * 90.0 + 180.0,
                                );
                            }
                        }
                    }
                }
                true
            }
            (LogisticsBlock::LiquidRouter(config), LogisticsState::LiquidRouter) => {
                sprite(
                    regions,
                    draw,
                    &format!("{}-bottom", block.name),
                    build.x,
                    build.y,
                    0.0,
                );
                let module = build.liquids.as_ref().unwrap();
                if module.current_amount() > 0.001 {
                    let liquid = &world.liquids[module.current() as usize];
                    let region = fluid(world, module.current(), regions);
                    draw.color = liquid.color;
                    draw.color.a = module.current_amount() / block.liquid_capacity;
                    for tile in tiled_frames(
                        block.size,
                        build.x,
                        build.y,
                        [config.liquid_padding; 4],
                        TILE_SIZE,
                    ) {
                        let width = region.width - tile.crop_right;
                        let height = region.height - tile.crop_top;
                        draw.sprite_slice(
                            &region.name,
                            [0.0, tile.crop_top, width, height],
                            [tile.x, tile.y],
                            [width * region.scale, height * region.scale],
                            0.0,
                        );
                    }
                    draw.color = Color::WHITE;
                }
                sprite(regions, draw, &block.name, build.x, build.y, 0.0);
                true
            }
            _ => false,
        }
    }
}
impl crate::world::blocks::sandbox::LiquidSourceBuild {
    /// BuildingComp.drawItemSelection; the common selected-building overlay
    /// dispatch is responsible for invoking the inherited drawSelect first.
    pub fn draw_item_selection(&self, world: &World, building: &Building, draw: &mut DrawList) {
        if let Some(source) = self.source {
            let icon = world.liquids[source as usize]
                .unlockable
                .full_icon
                .as_ref()
                .unwrap();
            let half = world.resolve_block(&building.block).size as f32 * TILE_SIZE / 2.0;
            let x = building.x - half;
            let y = building.y + half;
            let height = 24.0 / 4.0;
            let width = height * icon.width / icon.height;
            draw.mix = Color::DARK_GRAY;
            draw.sprite(&icon.name, x, y - 1.0, width, height, 0.0);
            draw.reset();
            draw.sprite(&icon.name, x, y, width, height, 0.0);
        }
    }
}

fn fluid(world: &World, id: i16, regions: &impl RegionSource) -> TextureRegion {
    let liquid = &world.liquids[id as usize];
    regions.region(&format!(
        "fluid-{}-{}",
        if liquid.gas { "gas" } else { "liquid" },
        liquid.animation_frame(world.time)
    ))
}
fn conduit_at(
    world: &World,
    build: &Building,
    config: &Conduit,
    state: &ConduitBuild,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    x: f32,
    y: f32,
    bits: i32,
    rotation: i32,
    slice: Option<bool>,
    under: bool,
) {
    let block = world.resolve_block(&build.block);
    let angle = rotation as f32 * 90.0;
    if under {
        let name = format!("{}-bottom-{}", block.name, bits);
        let region = regions.region(if regions.has_region(&name) {
            &name
        } else {
            return conduit_bottom_fallback(regions, draw, bits, x, y, angle, slice);
        });
        draw_region(
            draw,
            &region,
            [0.0, 0.0, region.width, region.height],
            x,
            y,
            angle,
            slice,
        );
    } else {
        let current = build.liquids.as_ref().unwrap().current();
        let liquid = &world.liquids[current as usize];
        let region = fluid(world, current, regions);
        let wrapped = (rotation + if state.y_scale == -1 { 3 } else { 0 }).rem_euclid(4) as usize;
        let mut crop = [0.0, 0.0, region.width, region.height];
        let mut offset = [0.0, 0.0];
        if bits == 1 && config.pad_corners {
            offset = ROTATE_OFFSETS[wrapped];
            match wrapped {
                0 => {
                    crop[0] += ROTATE_PAD;
                    crop[2] -= ROTATE_PAD;
                    crop[3] -= ROTATE_PAD;
                }
                1 => {
                    crop[2] -= ROTATE_PAD;
                    crop[3] -= ROTATE_PAD;
                }
                2 => {
                    crop[2] -= ROTATE_PAD;
                    crop[1] += ROTATE_PAD;
                    crop[3] -= ROTATE_PAD;
                }
                _ => {
                    crop[0] += ROTATE_PAD;
                    crop[1] += ROTATE_PAD;
                    crop[2] -= ROTATE_PAD;
                    crop[3] -= ROTATE_PAD;
                }
            }
        }
        if state.smooth_liquid >= 1.0 / 255.0 {
            let scale = draw.scale;
            draw.scale = [1.0, 1.0];
            draw.color = liquid.color;
            draw.color.a = state.smooth_liquid;
            draw_region(
                draw,
                &region,
                crop,
                x + offset[0],
                y + offset[1],
                0.0,
                slice,
            );
            draw.color = Color::WHITE;
            draw.scale = scale;
        }
        let top = regions.region(&format!("{}-top-{}", block.name, bits));
        draw_region(
            draw,
            &top,
            [0.0, 0.0, top.width, top.height],
            x,
            y,
            angle,
            slice,
        );
    }
}
fn conduit_bottom_fallback(
    regions: &impl RegionSource,
    draw: &mut DrawList,
    bits: i32,
    x: f32,
    y: f32,
    angle: f32,
    slice: Option<bool>,
) {
    let region = regions.region(&format!("conduit-bottom-{bits}"));
    draw_region(
        draw,
        &region,
        [0.0, 0.0, region.width, region.height],
        x,
        y,
        angle,
        slice,
    );
}
fn draw_region(
    draw: &mut DrawList,
    region: &TextureRegion,
    mut crop: [f32; 4],
    x: f32,
    y: f32,
    angle: f32,
    slice: Option<bool>,
) {
    if let Some(bottom) = slice {
        let width = crop[2];
        crop[2] = (width / 2.0).floor();
        if bottom {
            // Autotiler.botHalf sets the right UV first, then moves the left
            // UV past it. TextureRegion keeps the reversed UVs and a positive width.
            crop[0] += width;
            crop[2] -= width;
        }
    }
    draw.sprite_slice(
        &region.name,
        crop,
        [x, y],
        [
            crop[2].abs() * region.scale * draw.scale[0],
            crop[3] * region.scale * draw.scale[1],
        ],
        angle,
    );
}
