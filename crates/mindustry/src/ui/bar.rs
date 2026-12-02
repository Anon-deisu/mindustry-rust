// Source: core/src/mindustry/ui/Bar.java
use super::element::{Bounds, WHITE, alpha, lerp_color};
use crate::arc::graphics::Color;
use crate::graphics::draw::{DrawList, FontKind, align};

/// Fraction/name providers are sampled by the scene owner before `draw`.
pub struct Bar {
    pub name: String,
    pub color: Color,
    pub value: f32,
    pub last_value: f32,
    pub blink: f32,
    pub outline_radius: f32,
    pub blink_color: Color,
    pub outline_color: Color,
}

impl Bar {
    pub fn new(name: impl Into<String>, color: Color, fraction: f32) -> Self {
        Self {
            name: name.into(),
            color,
            value: fraction,
            last_value: fraction,
            blink: 0.0,
            outline_radius: 0.0,
            blink_color: color,
            outline_color: WHITE,
        }
    }

    pub fn dynamic(name: impl Into<String>, color: Color, fraction: f32) -> Self {
        Self::new(name, color, fraction.clamp(0.0, 1.0))
    }

    pub fn reset(&mut self, value: f32) {
        self.value = value;
        self.last_value = value;
        self.blink = value;
    }

    pub fn set(&mut self, name: impl Into<String>, fraction: f32, color: Color) {
        self.name = name.into();
        self.last_value = fraction;
        self.color = color;
        self.blink_color = color;
    }

    pub fn snap(&mut self, fraction: f32) {
        self.last_value = fraction;
        self.value = fraction;
    }

    pub fn outline(&mut self, color: Color, stroke: f32, scale: f32) -> &mut Self {
        self.outline_color = color;
        self.outline_radius = stroke * scale;
        self
    }

    pub fn flash(&mut self) {
        self.blink = 1.0;
    }
    pub fn blink_color(&mut self, color: Color) -> &mut Self {
        self.blink_color = color;
        self
    }

    /// `delta` is Arc Time.delta (ticks), not seconds; `top_width` is the atlas bar-top width.
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bounds: Bounds,
        fraction: f32,
        delta: f32,
        parent_alpha: f32,
        scale: f32,
        top_width: f32,
    ) {
        let mut computed = fraction.clamp(0.0, 1.0);
        if self.last_value > computed {
            self.blink = 1.0;
            self.last_value = computed;
        }
        // These NaN/infinity rules are part of upstream Bar.draw, not an added fallback.
        for value in [&mut self.last_value, &mut self.value, &mut computed] {
            if value.is_nan() {
                *value = 0.0;
            }
            if value.is_infinite() {
                *value = 1.0;
            }
        }
        self.blink += (0.0 - self.blink) * (0.2 * delta).clamp(0.0, 1.0);
        self.value += (computed - self.value) * (0.15 * delta).clamp(0.0, 1.0);
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        if self.outline_radius > 0.0 {
            let radius = self.outline_radius;
            list.color = self.outline_color;
            list.nine_patch(
                "bar",
                [
                    x - radius,
                    y - radius,
                    width + radius * 2.0,
                    height + radius * 2.0,
                ],
                scale,
            );
        }
        list.color = Color {
            r: 0.1,
            g: 0.1,
            b: 0.1,
            a: parent_alpha,
        };
        list.nine_patch("bar", bounds.rect(), scale);
        list.color = alpha(
            lerp_color(self.color, self.blink_color, self.blink),
            parent_alpha,
        );
        let filled_width = width * self.value;
        if filled_width > top_width {
            list.nine_patch("bar-top", [x, y, filled_width, height], scale);
        } else if filled_width > 0.0 && height > 0.0 {
            list.push_clip([x, y, filled_width, height]);
            list.nine_patch("bar-top", [x, y, top_width, height], scale);
            list.pop_clip();
        }
        list.color = alpha(WHITE, parent_alpha);
        list.text(
            &self.name,
            [x + width / 2.0, y + height / 2.0 + 1.0],
            scale,
            0.0,
            align::CENTER,
            FontKind::Outline,
        );
        list.reset();
    }
}
