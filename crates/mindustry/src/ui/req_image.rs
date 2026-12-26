// Source: core/src/mindustry/ui/ReqImage.java
use super::element::{Bounds, WHITE, rgba};
use crate::graphics::draw::DrawList;

#[derive(Clone, Debug)]
pub struct ReqImage {
    pub region: String,
    pub source_size: [f32; 2],
    pub valid: bool,
    pub visible: bool,
    /// The inner Element's last `visible(Boolp)` result. Invisible requirement
    /// actors do not act, so selecting a different MultiReq child does not
    /// retroactively run that child's visibility callback.
    invalid_visible: bool,
}

impl ReqImage {
    pub fn new(region: impl Into<String>, source_size: [f32; 2], valid: bool) -> Self {
        Self {
            region: region.into(),
            source_size,
            valid,
            visible: true,
            invalid_visible: true,
        }
    }
    pub fn valid(&self) -> bool {
        self.valid
    }

    pub fn act(&mut self) {
        if self.visible {
            self.invalid_visible = !self.valid;
        }
    }

    pub fn draw(&self, list: &mut DrawList, bounds: Bounds, scale: f32) {
        if !self.visible {
            return;
        }
        self.draw_image(list, bounds, false);
        self.draw_invalid(list, bounds, scale);
    }

    /// The Element-taking constructor also accepts Image's original stretch
    /// mode, while the TextureRegion constructor explicitly uses Scaling.fit.
    pub fn draw_image(&self, list: &mut DrawList, bounds: Bounds, stretch: bool) {
        if !self.visible {
            return;
        }
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        let fit = (width / self.source_size[0]).min(height / self.source_size[1]);
        let image_width = if stretch {
            width
        } else {
            self.source_size[0] * fit
        };
        let image_height = if stretch {
            height
        } else {
            self.source_size[1] * fit
        };
        let image_x = ((width - image_width) / 2.0) as i32 as f32;
        let image_y = ((height - image_height) / 2.0) as i32 as f32;
        list.color = WHITE;
        list.sprite(
            &self.region,
            x + image_x + image_width / 2.0,
            y + image_y + image_height / 2.0,
            image_width,
            image_height,
            0.0,
        );
    }

    /// Called after all original Stack children (including stack amounts).
    pub fn draw_invalid(&self, list: &mut DrawList, bounds: Bounds, scale: f32) {
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        if self.visible && self.invalid_visible {
            list.stroke = 2.0 * scale;
            list.color = rgba(0xa73e3eff);
            list.line([x, y - 2.0 + height], [x + width, y - 2.0]);
            list.color = rgba(0xe55454ff);
            list.line([x, y + height], [x + width, y]);
            list.reset();
        }
    }
}
