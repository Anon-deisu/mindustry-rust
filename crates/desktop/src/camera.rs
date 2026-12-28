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
    /// Camera.mat/inv retain the snapped projection after Pixelator restores
    /// position. Input must unproject through that same last rendered view.
    pub pixelated_view: Option<Viewport>,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 4.0,
            target_scale: 4.0,
            pixelated_view: None,
        }
    }
}
impl Camera {
    pub fn scale_bounds(
        ui_scale: f32,
        settings: &mindustry::arc::settings::Settings,
        logic_cutscene: bool,
    ) -> [f32; 2] {
        if logic_cutscene {
            [1.5 * ui_scale, (6.0 * ui_scale + 0.5).floor()]
        } else {
            [
                1.5 / settings.get_float_or("minzoomingamemultiplier", 1.0) * ui_scale,
                (6.0 * settings.get_float_or("maxzoomingamemultiplier", 1.0) * ui_scale + 0.5)
                    .floor(),
            ]
        }
    }

    pub fn update(&mut self, delta: f32) {
        self.scale += (self.target_scale - self.scale) * (1.0 - 0.9_f32.powf(delta));
        if (self.scale - self.target_scale).abs() < 0.001 {
            self.scale = self.target_scale;
        }
    }
    pub fn zoom(&mut self, amount: f32) {
        self.target_scale = (self.target_scale * (1.0 + amount / 4.0)).clamp(0.5, 6.0);
    }
    pub fn view(&self, width: u32, height: u32) -> Viewport {
        if let Some(view) = self.pixelated_view {
            Viewport {
                x: self.x,
                y: self.y,
                ..view
            }
        } else {
            self.display_view(width, height)
        }
    }
    /// Renderer.update replaces camera dimensions from the current display
    /// scale before Pixelator truncates them for this frame.
    pub fn display_view(&self, width: u32, height: u32) -> Viewport {
        Viewport {
            x: self.x,
            y: self.y,
            width: width as f32 / self.scale,
            height: height as f32 / self.scale,
        }
    }
    pub fn world_point(&self, point: [f32; 2], width: u32, height: u32) -> [f32; 2] {
        if let Some(view) = self.pixelated_view {
            return [
                view.x + (point[0] / width as f32 - 0.5) * view.width,
                view.y + (point[1] / height as f32 - 0.5) * view.height,
            ];
        }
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
                Primitive::GlyphDrawable { .. }
                | Primitive::Caustics { .. }
                | Primitive::Minimap { .. } => {}
                Primitive::Quad(points) | Primitive::TexturedQuad { points, .. } => {
                    for p in points {
                        point(p);
                    }
                }
                Primitive::RawTextureQuad { vertices, .. } => {
                    for vertex in vertices {
                        point(&mut vertex.position);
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
                | Primitive::TextureSprite { center, size, .. }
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

    /// Apply an explicit camera extent. Pixelator truncates width and height
    /// independently, so a single replacement camera.scale is not equivalent.
    /// Keep glyph/layout coordinates intact and compose the final affine map,
    /// including rotated sprites, shader primitives and scissor rectangles.
    pub fn project_view(&self, list: &mut DrawList, width: u32, height: u32, view: Viewport) {
        self.project(list, width, height);
        let sx = width as f32 / view.width;
        let sy = height as f32 / view.height;
        let correction = mindustry::arc::math::Mat::from_values([
            sx / self.scale,
            0.0,
            0.0,
            0.0,
            sy / self.scale,
            0.0,
            width as f32 * 0.5 * (1.0 - sx / self.scale) + (self.x - view.x) * sx,
            height as f32 * 0.5 * (1.0 - sy / self.scale) + (self.y - view.y) * sy,
            1.0,
        ]);
        for command in &mut list.commands {
            command.transform.mul_left(&correction);
        }
    }
}
