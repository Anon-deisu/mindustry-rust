// Source: core/src/mindustry/ui/WarningBar.java
use super::element::{Bounds, alpha, rgba};
use crate::{arc::graphics::Color, graphics::draw::DrawList};

pub struct WarningBar {
    pub bar_width: f32,
    pub spacing: f32,
    pub skew: f32,
    pub color: Color,
}

impl Default for WarningBar {
    fn default() -> Self {
        Self {
            bar_width: 40.0,
            spacing: 80.0,
            skew: 40.0,
            color: rgba(0xffd37fff),
        }
    }
}

impl WarningBar {
    pub fn draw(&self, list: &mut DrawList, bounds: Bounds, parent_alpha: f32, scale: f32) {
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        list.color = alpha(self.color, parent_alpha);
        let amount = (width / self.spacing) as i32 + 2;
        for index in 0..amount {
            let rx = x + (index - 1) as f32 * self.spacing;
            list.quad([
                [rx, y],
                [rx + self.skew, y + height],
                [rx + self.skew + self.bar_width, y + height],
                [rx + self.bar_width, y],
            ]);
        }
        list.stroke = 3.0 * scale;
        list.line([x, y], [x + width, y]);
        list.line([x, y + height], [x + width, y + height]);
        list.reset();
    }
}
