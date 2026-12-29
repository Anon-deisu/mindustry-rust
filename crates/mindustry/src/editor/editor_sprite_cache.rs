// Source: core/src/mindustry/editor/EditorSpriteCache.java
// Source: Arc/arc-core/src/arc/util/Pack.java (packUv)
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::draw::{DrawList, TextureRegion},
};

struct Sprite {
    region: String,
    positions: [u32; 4],
    color: Color,
}

/// The scene batch owns the texture pages and quad indices. Keep the editor
/// mesh's packed world coordinates here, resolving UVs from the current atlas
/// page when the batch draws each quad.
pub(super) struct EditorSpriteCache {
    pad: f32,
    width: f32,
    height: f32,
    sprites: Vec<Sprite>,
}

impl EditorSpriteCache {
    pub fn new(pad: f32, width: f32, height: f32) -> Self {
        Self {
            pad,
            width,
            height,
            sprites: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }

    fn pack(&self, x: f32, y: f32) -> u32 {
        let x = (Mathf::clamp((x + self.pad) / self.width) * 65535.0) as u32;
        let y = (Mathf::clamp((y + self.pad) / self.height) * 65535.0) as u32;
        x | (y << 16)
    }

    fn unpack(&self, position: u32) -> [f32; 2] {
        [
            (position & 0xffff) as f32 / 65535.0 * self.width - self.pad,
            (position >> 16) as f32 / 65535.0 * self.height - self.pad,
        ]
    }

    pub fn draw(
        &mut self,
        region: &TextureRegion,
        lower_left: [f32; 2],
        origin: [f32; 2],
        rotation: f32,
        color: Color,
    ) {
        let [ox, oy] = origin;
        let [x, y] = [lower_left[0] + ox, lower_left[1] + oy];
        let (left, bottom) = (-ox, -oy);
        let (right, top) = (
            region.width * region.scale - ox,
            region.height * region.scale - oy,
        );
        let (bl, tl, tr, br) = if rotation != 0.0 {
            let cos = Mathf::cos_deg(rotation);
            let sin = Mathf::sin_deg(rotation);
            let rotate = |x: f32, y: f32| [cos * x - sin * y, sin * x + cos * y];
            let bl = rotate(left, bottom);
            let tl = rotate(left, top);
            let tr = rotate(right, top);
            let br = [bl[0] + (tr[0] - tl[0]), tr[1] - (tl[1] - bl[1])];
            (bl, tl, tr, br)
        } else {
            ([left, bottom], [left, top], [right, top], [right, bottom])
        };
        // TexturedQuad's winding is BL, BR, TR, TL (Arc's mesh uses BL, TL, TR, BR).
        let positions = [bl, br, tr, tl].map(|[px, py]| self.pack(px + x, py + y));
        self.sprites.push(Sprite {
            region: region.name.clone(),
            positions,
            color,
        });
    }

    pub fn render(&self, list: &mut DrawList) {
        for sprite in &self.sprites {
            list.textured_quad(
                &sprite.region,
                sprite.positions.map(|position| self.unpack(position)),
                [sprite.color; 4],
            );
        }
    }
}
