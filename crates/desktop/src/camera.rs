// Source: core/src/mindustry/core/Renderer.java
// Source: Arc/arc-core/src/arc/graphics/Camera.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Batch.java
// Source: core/src/mindustry/ui/Fonts.java (getGlyph local integer positioning)
use mindustry::{
    arc::math::Vec2,
    graphics::{
        Viewport,
        draw::{DrawList, Primitive},
        pixelator::Pixelator,
    },
};

pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub target_scale: f32,
    /// Camera.mat/inv retain the world projection after Pixelator and shake
    /// restore position. Input unprojects through that same last drawn view.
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

    /// A logic cutscene affects the displayed zoom, not the player's saved target.
    pub fn update(&mut self, delta: f32, bounds: [f32; 2], cutscene_zoom: Option<f32>) {
        let base = cutscene_zoom.map_or(self.target_scale, |zoom| 1.5 + (6.0 - 1.5) * zoom);
        let dest = base.clamp(bounds[0], bounds[1]);
        self.scale += (dest - self.scale) * (1.0 - 0.9_f32.powf(delta));
        if (self.scale - dest).abs() < 0.001 {
            self.scale = dest;
        }
    }

    /// Renderer.scaleCamera applies the active gameplay/cutscene limits after
    /// multiplying targetscale. Callers provide the same frame's scale bounds
    /// used by Renderer.minScale()/maxScale().
    pub fn zoom_with_bounds(&mut self, amount: f32, bounds: [f32; 2]) {
        self.target_scale = (self.target_scale * (1.0 + amount / 4.0)).clamp(bounds[0], bounds[1]);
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
    /// Renderer.update adds world-unit shake after zoomLaunch, before Pixelator
    /// saves and snaps the position. All world passes use this same projection.
    pub fn begin_world_frame(
        &mut self,
        offset: Vec2,
        screen: [u32; 2],
        pixelate_bounds: Option<[f32; 2]>,
        cutscene: bool,
        land_scale: f32,
    ) -> (Viewport, Option<Pixelator>) {
        self.x += offset.x;
        self.y += offset.y;
        let mut view = self.display_view(screen[0], screen[1]);
        let pixelator = pixelate_bounds.map(|bounds| {
            let frame = Pixelator::draw_pixelate(
                view,
                self.target_scale,
                bounds,
                screen,
                cutscene,
                land_scale,
            );
            view = frame.view;
            self.x = view.x;
            self.y = view.y;
            self.target_scale = frame.target_scale;
            frame
        });
        self.pixelated_view =
            (pixelator.is_some() || offset.x != 0.0 || offset.y != 0.0).then_some(view);
        (view, pixelator)
    }
    pub fn end_world_frame(&mut self, pixelator: Option<&Pixelator>, offset: Vec2) {
        if let Some(frame) = pixelator {
            self.x = frame.previous_position[0];
            self.y = frame.previous_position[1];
            self.target_scale = frame.previous_scale;
        }
        self.x -= offset.x;
        self.y -= offset.y;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shake_moves_the_current_projection_before_pixelation_then_restores_for_ui() {
        let mut camera = Camera {
            x: 10.5,
            y: 20.25,
            target_scale: 4.5,
            ..Camera::default()
        };
        let screen = [802, 604];
        let center = [401.0, 302.0];
        let offset = Vec2::new(2.75, -1.5);
        let (view, pixelator) = camera.begin_world_frame(offset, screen, None, false, 1.0);
        assert_eq!([view.x, view.y], [13.25, 18.75]);
        let mut list = DrawList::new();
        list.rect(10.5, 20.25, 1.0, 1.0);
        camera.project(&mut list, 802, 604);
        camera.end_world_frame(pixelator.as_ref(), offset);
        let Primitive::Quad(points) = &list.commands[0].primitive else {
            unreachable!()
        };
        assert_eq!(points[0], [390.0, 308.0]);
        assert_eq!([camera.x, camera.y], [10.5, 20.25]);
        assert_eq!(camera.world_point(center, 802, 604), [13.25, 18.75]);

        let (view, pixelator) =
            camera.begin_world_frame(offset, screen, Some([1.5, 6.0]), true, 4.0);
        assert_eq!([view.x, view.y], [13.0, 18.5]);
        assert_eq!(
            pixelator.as_ref().unwrap().previous_position,
            [13.25, 18.75]
        );
        camera.end_world_frame(pixelator.as_ref(), offset);
        assert_eq!(
            [camera.x, camera.y, camera.target_scale],
            [10.5, 20.25, 4.5]
        );
        assert_eq!(camera.world_point(center, 802, 604), [13.0, 18.5]);
        let (view, _) = camera.begin_world_frame(Vec2::ZERO, screen, None, false, 1.0);
        assert_eq!([view.x, view.y], [10.5, 20.25]);
        assert_eq!(camera.world_point(center, 802, 604), [10.5, 20.25]);
    }

    #[test]
    fn zoom_clamps_target_to_active_renderer_bounds() {
        let mut camera = Camera::default();
        camera.zoom_with_bounds(4.0, [0.75, 7.5]);
        assert_eq!(camera.target_scale, 7.5);
        camera.zoom_with_bounds(-8.0, [0.75, 7.5]);
        assert_eq!(camera.target_scale, 0.75);
    }

    #[test]
    fn display_zoom_respects_changed_bounds_and_restores_target_after_cutscene() {
        let mut camera = Camera::default();
        camera.update(120.0, [3.0, 12.0], Some(0.5));
        assert_eq!(camera.scale, 3.75);
        assert_eq!(camera.target_scale, 4.0);
        camera.update(120.0, [1.5, 3.0], None);
        assert_eq!(camera.scale, 3.0);
        assert_eq!(camera.target_scale, 4.0);
        camera.update(120.0, [1.5, 6.0], None);
        assert_eq!(camera.scale, 4.0);
    }
}
