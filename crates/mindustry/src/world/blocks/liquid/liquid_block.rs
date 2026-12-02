// Source: core/src/mindustry/world/blocks/liquid/LiquidBlock.java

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
