// Source: core/src/mindustry/core/Renderer.java
// Source: Arc/arc-core/src/arc/graphics/Camera.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Batch.java
// Source: core/src/mindustry/ui/Fonts.java (getGlyph local integer positioning)
use mindustry::graphics::{
    Viewport,
    draw::{DrawList, Primitive},
};

pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub target_scale: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 4.0,
            target_scale: 4.0,
        }
    }
}
impl Camera {
    pub fn update(&mut self, delta: f32) {
        self.scale += (self.target_scale - self.scale) * (1.0 - 0.9_f32.powf(delta));
        if (self.scale - self.target_scale).abs() < 0.001 {
            self.scale = self.target_scale;
        }
    }
    pub fn zoom(&mut self, amount: f32) {
        self.target_scale = (self.target_scale * (1.0 + amount / 10.0)).clamp(0.5, 6.0);
    }
    pub fn view(&self, width: u32, height: u32) -> Viewport {
        Viewport {
            x: self.x,
            y: self.y,
            width: width as f32 / self.scale,
            height: height as f32 / self.scale,
        }
    }
    pub fn world_point(&self, point: [f32; 2], width: u32, height: u32) -> [f32; 2] {
        [
            self.x + (point[0] - width as f32 * 0.5) / self.scale,
            self.y + (point[1] - height as f32 * 0.5) / self.scale,
        ]
    }
    pub fn project(&self, list: &mut DrawList, width: u32, height: u32) {
        let camera = mindustry::arc::math::Mat::from_values([
            self.scale,
            0.0,
            0.0,
            0.0,
            self.scale,
            0.0,
            width as f32 * 0.5 - self.x * self.scale,
            height as f32 * 0.5 - self.y * self.scale,
            1.0,
        ]);
        let mut inverse_camera = camera;
        inverse_camera.inv();
        let point = |p: &mut [f32; 2]| {
            p[0] = (p[0] - self.x) * self.scale + width as f32 * 0.5;
            p[1] = (p[1] - self.y) * self.scale + height as f32 * 0.5;
        };
        for command in &mut list.commands {
            if matches!(&command.primitive, Primitive::GlyphDrawable { .. }) {
                // Fonts.getGlyph truncates the bitmap's centered local position
                // before projection. Its native vertices therefore need C * M.
                command.transform.mul_left(&camera);
            } else {
                // Vertices are projected here, so the shader needs C * M * C^-1.
                command.transform.mul_left(&camera).mul(&inverse_camera);
            }
            match &mut command.primitive {
                // Native glyph drawing owns the local integer placement.
                Primitive::GlyphDrawable { .. } => {}
                Primitive::Quad(points) | Primitive::TexturedQuad { points, .. } => {
                    for p in points {
                        point(p);
                    }
                }
                Primitive::Polygon(points) => {
                    for p in points {
                        point(p);
                    }
                }
                Primitive::Polyline { points, stroke, .. } => {
                    for p in points {
                        point(p);
                    }
                    *stroke *= self.scale;
                }
                Primitive::Sprite {
                    center,
                    size,
                    origin,
                    ..
                } => {
                    point(center);
                    for v in size {
                        *v *= self.scale;
                    }
                    for v in origin {
                        *v *= self.scale;
                    }
                }
                Primitive::SpriteSlice { center, size, .. }
                | Primitive::BlockBuild { center, size, .. }
                | Primitive::UnitBuild { center, size, .. }
                | Primitive::UnitArmor { center, size, .. } => {
                    point(center);
                    for v in size {
                        *v *= self.scale;
                    }
                }
                Primitive::NinePatch { rect, scale, .. } => {
                    let mut p = [rect[0], rect[1]];
                    point(&mut p);
                    rect[0] = p[0];
                    rect[1] = p[1];
                    rect[2] *= self.scale;
                    rect[3] *= self.scale;
                    *scale *= self.scale;
                }
                Primitive::Text {
                    position, scale, ..
                } => {
                    point(position);
                    *scale *= self.scale;
                }
                Primitive::TextWrapped {
                    position,
                    width,
                    scale,
                    ..
                } => {
                    point(position);
                    *width *= self.scale;
                    *scale *= self.scale;
                }
                Primitive::PushClip(rect) => {
                    let mut p = [rect[0], rect[1]];
                    point(&mut p);
                    rect[0] = p[0];
                    rect[1] = p[1];
                    rect[2] *= self.scale;
                    rect[3] *= self.scale;
                }
                Primitive::PopClip => {}
            }
        }
    }
}
