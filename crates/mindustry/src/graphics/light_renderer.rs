// Source: core/src/mindustry/graphics/LightRenderer.java
use super::draw::{DrawList, RegionSource, TextureRegion};

#[derive(Clone, Debug)]
pub enum LightRequest {
    Circle {
        x: f32,
        y: f32,
        radius: f32,
        color: Color,
        opacity: f32,
        underwater: bool,
    },
    Line {
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        stroke: f32,
        color: Color,
        opacity: f32,
        underwater: bool,
    },
    Sprite {
        x: f32,
        y: f32,
        region: TextureRegion,
        rotation: f32,
        color: Color,
        opacity: f32,
        scale: [f32; 2],
        underwater: bool,
    },
}
use crate::arc::{graphics::Color, math::Mathf};

#[derive(Clone, Copy, Debug)]
pub struct Lighting {
    pub lighting: bool,
    pub ambient_light: Color,
    pub draw_light: bool,
    pub enable_light: bool,
    pub screen_width: u32,
    pub screen_height: u32,
}
impl Lighting {
    pub fn enabled(&self) -> bool {
        self.lighting && self.ambient_light.a > 0.0001 && self.draw_light
    }
}

#[derive(Clone, Copy, Debug)]
struct CircleLight {
    x: f32,
    y: f32,
    color: Color,
    radius: f32,
}

#[derive(Default)]
pub struct LightRenderer {
    lights: DrawList,
    circles: Vec<CircleLight>,
    circle_index: usize,
}

/// This pass needs additive RGB with maximum alpha, followed by the original
/// light shader. A normal sprite pass is not an equivalent implementation.
pub trait LightBackend {
    fn begin_light_buffer(&mut self, width: u32, height: u32);
    fn set_light_blend_max_alpha(&mut self);
    fn draw_lights(&mut self, draw: &DrawList);
    fn end_light_buffer(&mut self);
    fn restore_blend_add_alpha(&mut self);
    fn blit_light_buffer(&mut self, ambient: Color);
}

impl LightRenderer {
    pub fn set_underwater(request: &mut LightRequest, value: bool) {
        match request {
            LightRequest::Circle { underwater, .. }
            | LightRequest::Line { underwater, .. }
            | LightRequest::Sprite { underwater, .. } => *underwater = value,
        }
    }
    pub fn enqueue(&mut self, settings: &Lighting, request: &LightRequest) {
        match request {
            LightRequest::Circle {
                x,
                y,
                radius,
                color,
                opacity,
                ..
            } => self.add(settings, *x, *y, *radius, *color, *opacity),
            LightRequest::Line {
                x,
                y,
                x2,
                y2,
                stroke,
                color,
                opacity,
                ..
            } => self.line(settings, *x, *y, *x2, *y2, *stroke, *color, *opacity),
            LightRequest::Sprite {
                x,
                y,
                region,
                rotation,
                color,
                opacity,
                scale,
                ..
            } => self.add_region(
                settings, *x, *y, region, *rotation, *color, *opacity, *scale,
            ),
        }
    }
    pub const SCALING: u32 = 4;
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(
        &mut self,
        settings: &Lighting,
        x: f32,
        y: f32,
        radius: f32,
        color: Color,
        opacity: f32,
    ) {
        if !settings.enabled() || radius <= 0.0 {
            return;
        }
        let circle = CircleLight {
            x,
            y,
            color: Color {
                a: opacity,
                ..color
            },
            radius,
        };
        if self.circles.len() <= self.circle_index {
            self.circles.push(circle);
        } else {
            self.circles[self.circle_index] = circle;
        }
        self.circle_index += 1;
    }
    pub fn add_commands(&mut self, settings: &Lighting, commands: DrawList) {
        if settings.enabled() {
            self.lights.commands.extend(commands.commands);
        }
    }
    pub fn add_region(
        &mut self,
        settings: &Lighting,
        x: f32,
        y: f32,
        region: &TextureRegion,
        rotation: f32,
        color: Color,
        opacity: f32,
        scale: [f32; 2],
    ) {
        if !settings.enabled() {
            return;
        }
        // Unlike circle lights (Color.toFloatBits), this overload calls
        // Draw.color(packed) and then Draw.alpha, which clamps opacity.
        self.lights.color.set_abgr8888(color.to_float_bits());
        self.lights.alpha(opacity);
        self.lights.scale = scale;
        self.lights.sprite(
            &region.name,
            x,
            y,
            region.width * region.scale,
            region.height * region.scale,
            rotation,
        );
        self.lights.scale = [1.0, 1.0];
    }
    pub fn line(
        &mut self,
        settings: &Lighting,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        stroke: f32,
        tint: Color,
        alpha: f32,
    ) {
        if !settings.enabled() {
            return;
        }
        let rotation = Mathf::angle_exact(x2 - x, y2 - y);
        let radians = rotation * Mathf::DEG_RAD;
        let dx = (radians as f64).cos() as f32 * stroke;
        let dy = (radians as f64).sin() as f32 * stroke;
        let perpendicular = (rotation + 90.0) * Mathf::DEG_RAD;
        let px = (perpendicular as f64).cos() as f32 * stroke;
        let py = (perpendicular as f64).sin() as f32 * stroke;
        let a = [x - px, y - py];
        let b = [x + px, y + py];
        let c = [x2 + px, y2 + py];
        let d = [x2 - px, y2 - py];
        let colors = [Color { a: Mathf::clamp(alpha), ..tint }; 4];
        // Explicit vertices retain the original orientation even for a zero-
        // length line; sprite length/rotation reconstruction would lose it.
        self.lights
            .textured_quad("circle-mid", [a, d, c, b], colors);
        self.lights.textured_quad(
            "circle-end",
            [d, [d[0] + dx, d[1] + dy], [c[0] + dx, c[1] + dy], c],
            colors,
        );
        self.lights.textured_quad(
            "circle-end",
            [b, [b[0] - dx, b[1] - dy], [a[0] - dx, a[1] - dy], a],
            colors,
        );
    }
    pub fn draw(
        &mut self,
        settings: &Lighting,
        regions: &impl RegionSource,
        backend: &mut impl LightBackend,
    ) {
        if !settings.enable_light {
            self.clear();
            return;
        }
        let circle = regions.region("circle-shadow");
        for light in self.circles.iter().take(self.circle_index) {
            self.lights.color = light.color;
            self.lights.sprite(
                &circle.name,
                light.x,
                light.y,
                light.radius * 2.0,
                light.radius * 2.0,
                0.0,
            );
        }
        self.lights.reset();
        backend.begin_light_buffer(
            (settings.screen_width / Self::SCALING).max(2),
            (settings.screen_height / Self::SCALING).max(2),
        );
        backend.set_light_blend_max_alpha();
        backend.draw_lights(&self.lights);
        backend.end_light_buffer();
        backend.restore_blend_add_alpha();
        backend.blit_light_buffer(settings.ambient_light);
        self.clear();
    }
    /// Collect the original insertion order without borrowing the GPU backend
    /// as an atlas source. All coordinates remain in world units.
    pub fn take_frame(&mut self, settings: &Lighting) -> Option<DrawList> {
        if !settings.enable_light {
            self.clear();
            return None;
        }
        for light in self.circles.iter().take(self.circle_index) {
            self.lights.color = light.color;
            self.lights.sprite(
                "circle-shadow",
                light.x,
                light.y,
                light.radius * 2.0,
                light.radius * 2.0,
                0.0,
            );
        }
        self.lights.reset();
        self.circle_index = 0;
        Some(std::mem::take(&mut self.lights))
    }
    pub fn clear(&mut self) {
        self.lights.commands.clear();
        self.circle_index = 0;
    }
    pub fn pending_count(&self) -> usize {
        self.lights.commands.len() + self.circle_index
    }
}
