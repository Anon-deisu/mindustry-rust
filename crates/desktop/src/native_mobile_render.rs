// Source: core/src/mindustry/graphics/OverlayRenderer.java
// Source: core/src/mindustry/input/MobileInput.java
//! Mobile plan passes share the live renderer and block-specific drawPlace dispatch.
use std::error::Error;

use crate::{native_placement, renderer::Renderer};
use mindustry::{
    EntityId,
    arc::math::Vec2,
    core::Logic,
    graphics::{
        DrawList, Layer,
        schematic_renderer::{PlanRenderOptions, PlanTexture},
    },
    input::MobileInput,
    ui::fragments::block_config_fragment::BlockConfigFragment,
};

/// Runs after queued builder plans, before camera projection. Keep the returned
/// regions alive until the submitted frame finishes, then remove_logic_pixels.
pub fn draw_bottom(
    logic: &Logic,
    input: &mut MobileInput,
    player_id: EntityId,
    renderer: &mut Renderer,
    options: PlanRenderOptions,
    cursor_world: Vec2,
    draw: &mut DrawList,
) -> Result<Vec<String>, Box<dyn Error>> {
    if logic
        .players
        .player(player_id)
        .dead(&logic.world, &logic.units)
    {
        return Ok(Vec::new());
    }
    let (x, y) = input.handler.tile_position(
        &logic.world,
        cursor_world.x,
        cursor_world.y,
        input.is_breaking(),
    );
    draw.z = Layer::PLANS;
    let textures = input.draw_bottom(logic, player_id, renderer, options, [x, y], draw);
    upload(textures, renderer)
}

/// OverlayRenderer invokes this after configured-building outlines and before
/// unit selection. It does not contain the later selected-plan pass.
pub fn draw_top(
    logic: &Logic,
    input: &MobileInput,
    player_id: EntityId,
    renderer: &Renderer,
    cursor_world: Vec2,
    camera_scale: f32,
    max_schematic_size: i32,
    draw: &mut DrawList,
) {
    if logic
        .players
        .player(player_id)
        .dead(&logic.world, &logic.units)
    {
        return;
    }
    draw.z = Layer::OVERLAY_UI;
    input.draw_top(
        logic,
        player_id,
        renderer,
        cursor_world,
        camera_scale,
        max_schematic_size,
        draw,
    );
}

/// Runs after normal selected-building outlines, preserving MobileInput's
/// drawPlan -> drawPlanConfigTop -> block.drawPlace -> overlap ordering.
pub fn draw_over_select(
    logic: &mut Logic,
    input: &mut MobileInput,
    player_id: EntityId,
    renderer: &mut Renderer,
    options: PlanRenderOptions,
    config: &BlockConfigFragment,
    draw: &mut DrawList,
) -> Result<Vec<String>, Box<dyn Error>> {
    draw.z = Layer::OVERLAY_UI;
    let regions = &*renderer;
    let textures = input.draw_over_select(
        logic,
        player_id,
        regions,
        options,
        &mut |logic, plan, rotation, valid, draw| {
            let (block, x, y) = {
                let plan = plan.borrow();
                (plan.block.as_ref().unwrap().clone(), plan.x, plan.y)
            };
            let layer = draw.z;
            native_placement::draw_place_at(
                logic,
                &block,
                x,
                y,
                rotation,
                valid,
                player_id,
                config,
                regions,
                &options.lod,
                options.laser_opacity,
                draw,
            );
            draw.z = layer;
        },
        draw,
    );
    upload(textures, renderer)
}

fn upload(
    images: Vec<PlanTexture>,
    renderer: &mut Renderer,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut regions = Vec::with_capacity(images.len());
    for image in images {
        renderer.upload_logic_pixels(&image.region, &image.image)?;
        regions.push(image.region);
    }
    Ok(regions)
}
