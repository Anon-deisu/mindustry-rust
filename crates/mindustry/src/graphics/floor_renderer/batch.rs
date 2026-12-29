// Source: core/src/mindustry/graphics/FloorRenderer.java (FloorRenderBatch)
// Source: Arc/arc-core/src/arc/util/Pack.java (packUv)
use super::{DrawList, Mathf, Primitive, RegionSource, TILE_SIZE, World};
use crate::{
    arc::graphics::Color,
    graphics::draw::{RawVertex, TextureBinding},
};

const PACK_PAD: f32 = TILE_SIZE * 8.0;

/// Arc truncates both halves of Pack.packUv and GL reads them as normalized
/// unsigned shorts. Decode those same values before desktop camera projection.
fn normalized(value: f32) -> f32 {
    (Mathf::clamp(value) * 65535.0) as u16 as f32 / 65535.0
}

fn packed_color(color: Color) -> Color {
    let [r, g, b, a] = color.to_float_bits().to_bits().to_le_bytes();
    Color {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: f32::from(a) / 255.0 * (255.0 / 254.0),
    }
}

fn sprite(
    center: [f32; 2],
    size: [f32; 2],
    origin: [f32; 2],
    angle: f32,
    grow: f32,
) -> [[f32; 2]; 4] {
    let [width, height] = size;
    let x = center[0] - width / 2.0 - grow;
    let y = center[1] - height / 2.0 - grow;
    let w = width + grow * 2.0;
    let h = height + grow * 2.0;
    if Mathf::zero(angle) {
        return [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    }
    let ox = origin[0] + grow;
    let oy = origin[1] + grow;
    let cos = Mathf::cos_deg(angle);
    let sin = Mathf::sin_deg(angle);
    let rotate = |fx: f32, fy: f32| {
        [
            cos * fx - sin * fy + (x + ox),
            sin * fx + cos * fy + (y + oy),
        ]
    };
    let bl = rotate(-ox, -oy);
    let tl = rotate(-ox, h - oy);
    let tr = rotate(w - ox, h - oy);
    let br = [bl[0] + (tr[0] - tl[0]), tr[1] - (tl[1] - bl[1])];
    [bl, br, tr, tl]
}

pub(super) fn pack(world: &World, regions: &impl RegionSource, draw: &mut DrawList, walls: bool) {
    let width = world.unit_width() + PACK_PAD * 2.0;
    let height = world.unit_height() + PACK_PAD * 2.0;
    let grow = if walls { 0.04 } else { 0.0 };
    for command in &mut draw.commands {
        let (name, points, colors, crop) = match &command.primitive {
            Primitive::Sprite {
                region,
                center,
                size,
                origin,
                rotation,
            } => (
                region,
                sprite(*center, *size, *origin, *rotation, grow),
                [command.color; 4],
                None,
            ),
            Primitive::SpriteSlice {
                region,
                crop,
                center,
                size,
                rotation,
                ..
            } => (
                region,
                sprite(
                    *center,
                    *size,
                    [size[0] / 2.0, size[1] / 2.0],
                    *rotation,
                    grow,
                ),
                [command.color; 4],
                Some(*crop),
            ),
            // Draw.vert supplies all four positions, including the exact
            // boundaries of smooth ColoredFloor tiles; no sprite growth.
            Primitive::TexturedQuad {
                region,
                points,
                colors,
            } => (region, *points, *colors, None),
            _ => unreachable!("FloorRenderBatch accepts regions and four non-mix vertices"),
        };
        let (region, [u, v, u2, v2]) = regions.floor_region(name);
        let [u, v, u2, v2] = if let Some([x, y, w, h]) = crop.filter(|_| region.name == *name) {
            let dx = (u2 - u) / region.width;
            let dy = (v2 - v) / region.height;
            [u + x * dx, v + y * dy, u + (x + w) * dx, v + (y + h) * dy]
        } else {
            [u, v, u2, v2]
        };
        let uv = [[u, v2], [u2, v2], [u2, v], [u, v]];
        let vertices = std::array::from_fn(|i| RawVertex {
            position: [
                normalized((points[i][0] + PACK_PAD) / width) * width - PACK_PAD,
                normalized((points[i][1] + PACK_PAD) / height) * height - PACK_PAD,
            ],
            color: packed_color(colors[i]),
            uv: uv[i].map(normalized),
            mix: Color::CLEAR,
        });
        command.primitive = Primitive::RawTextureQuad {
            binding: TextureBinding::Atlas(region.name),
            vertices,
            map_region: false,
        };
    }
}
