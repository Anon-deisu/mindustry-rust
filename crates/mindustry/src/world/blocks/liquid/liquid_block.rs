// Source: core/src/mindustry/world/blocks/liquid/LiquidBlock.java
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::draw::{DrawList, RegionSource},
    type_::Liquid,
    world::{Building, TILE_SIZE},
};

pub(crate) fn draw_tiled_frames(
    size: i32,
    building: &Building,
    padding: [f32; 4],
    liquid: &Liquid,
    alpha: f32,
    time: f32,
    regions: &(impl RegionSource + ?Sized),
    draw: &mut DrawList,
) {
    if alpha < 1.0 / 255.0 {
        return;
    }
    let region = regions.region(&format!(
        "fluid-{}-{}",
        if liquid.gas { "gas" } else { "liquid" },
        liquid.animation_frame(time)
    ));
    for tile in tiled_frames(size, building.x, building.y, padding, TILE_SIZE) {
        let width = region.width - tile.crop_right;
        let height = region.height - tile.crop_top;
        draw.color = liquid.color;
        draw.color.a = Mathf::clamp(alpha);
        // Arc retains fractional UVs but rounds the displayed region size
        // to pixels before Draw.rect applies the current sprite scale.
        draw.sprite_slice(
            &region.name,
            [0.0, tile.crop_top, width, height],
            [tile.x, tile.y],
            [
                width.round() * region.scale * draw.scale[0],
                height.round() * region.scale * draw.scale[1],
            ],
            0.0,
        );
        draw.color = Color::WHITE;
    }
}

/// Cropped fluid tile emitted by LiquidBlock.drawTiledFrames. The renderer
/// applies crop_right/crop_top in texture pixels to the selected fluid frame.
#[derive(Debug, Clone, Copy)]
pub struct LiquidTileDraw {
    pub x: f32,
    pub y: f32,
    pub crop_right: f32,
    pub crop_top: f32,
}

pub fn tiled_frames(
    size: i32,
    x: f32,
    y: f32,
    padding: [f32; 4],
    tile_size: f32,
) -> Vec<LiquidTileDraw> {
    let [pad_left, pad_right, pad_top, pad_bottom] = padding;
    let left_bounds = size as f32 / 2.0 * tile_size - pad_right;
    let bottom_bounds = size as f32 / 2.0 * tile_size - pad_top;
    let mut result = Vec::new();
    for sx in 0..size {
        for sy in 0..size {
            let rel_x = sx as f32 - (size - 1) as f32 / 2.0;
            let rel_y = sy as f32 - (size - 1) as f32 / 2.0;
            let right_border = rel_x * tile_size + pad_left;
            let top_border = rel_y * tile_size + pad_bottom;
            let squish_x = right_border + tile_size / 2.0 - left_bounds;
            let squish_y = top_border + tile_size / 2.0 - bottom_bounds;
            if squish_x >= 8.0 || squish_y >= 8.0 {
                continue;
            }
            let crop_x = squish_x.max(0.0);
            let crop_y = squish_y.max(0.0);
            result.push(LiquidTileDraw {
                x: x + right_border - crop_x / 2.0,
                y: y + top_border - crop_y / 2.0,
                crop_right: crop_x * 4.0,
                crop_top: crop_y * 4.0,
            });
        }
    }
    result
}
