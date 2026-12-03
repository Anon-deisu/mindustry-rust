// Source: core/src/mindustry/ui/dialogs/EffectsDialog.java (BoundsBatch)
use crate::{
    arc::math::Mathf,
    graphics::draw::{DrawList, Primitive},
};
use std::io;

/// The actual batch backend supplies vertices for resource-backed drawing.
/// Atlas trim offsets and font glyph quads are not inferable from RegionSource
/// dimensions, so bounds calculation uses the same geometry as rendering.
pub trait EffectPreviewGeometry {
    fn vertices(&self, primitive: &Primitive) -> io::Result<Vec<[f32; 2]>>;
}

#[derive(Default)]
pub struct BoundsBatch {
    pub max: f32,
}
impl BoundsBatch {
    pub fn reset(&mut self) {
        self.max = 0.0;
    }
    pub fn point(&mut self, point: [f32; 2]) {
        for value in point {
            // The source BoundsBatch explicitly ignores NaN coordinates.
            if !value.is_nan() {
                self.max = self.max.max(value.abs());
            }
        }
    }
    pub fn vertices(&mut self, vertices: impl IntoIterator<Item = [f32; 2]>) {
        for point in vertices {
            self.point(point);
        }
    }
    /// Batch.draw(TextureRegion, ...) receives the already adjusted quad
    /// rectangle from Draw.rect. Preserve its source rotation arithmetic.
    pub fn region(
        &mut self,
        x: f32,
        y: f32,
        origin_x: f32,
        origin_y: f32,
        width: f32,
        height: f32,
        rotation: f32,
    ) {
        self.vertices(region_points(
            x, y, origin_x, origin_y, width, height, rotation,
        ));
    }
}

pub fn region_points(
    x: f32,
    y: f32,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    rotation: f32,
) -> [[f32; 2]; 4] {
    let world_origin_x = x + origin_x;
    let world_origin_y = y + origin_y;
    let fx = -origin_x;
    let fy = -origin_y;
    let fx2 = width - origin_x;
    let fy2 = height - origin_y;
    let cos = Mathf::cos_deg(rotation);
    let sin = Mathf::sin_deg(rotation);
    let x1 = cos * fx - sin * fy + world_origin_x;
    let y1 = sin * fx + cos * fy + world_origin_y;
    let x2 = cos * fx - sin * fy2 + world_origin_x;
    let y2 = sin * fx + cos * fy2 + world_origin_y;
    let x3 = cos * fx2 - sin * fy2 + world_origin_x;
    let y3 = sin * fx2 + cos * fy2 + world_origin_y;
    [
        [x1, y1],
        [x2, y2],
        [x3, y3],
        [x1 + (x3 - x2), y3 - (y2 - y1)],
    ]
}

/// Raw batch vertices are measured before GPU projection/Draw.trans, matching
/// BoundsBatch.draw. Scissor commands do not alter the submitted geometry.
pub fn max_extent(draw: &DrawList, geometry: &dyn EffectPreviewGeometry) -> io::Result<f32> {
    let mut bounds = BoundsBatch::default();
    for command in &draw.commands {
        match &command.primitive {
            Primitive::Quad(points) | Primitive::TexturedQuad { points, .. } => {
                bounds.vertices(*points);
            }
            Primitive::Polygon(points) => {
                // A polygon submits the same triangle fan used by the batch.
                for index in 1..points.len().saturating_sub(1) {
                    bounds.vertices([points[0], points[index], points[index + 1]]);
                }
            }
            Primitive::PushClip(_) | Primitive::PopClip => {}
            primitive => bounds.vertices(geometry.vertices(primitive)?),
        }
    }
    Ok(bounds.max)
}
