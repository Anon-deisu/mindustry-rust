// Source: core/src/mindustry/ui/ReqImage.java
use super::element::{Bounds, WHITE, rgba};
use crate::graphics::draw::DrawList;

#[derive(Clone, Debug)]
pub struct ReqImage {
    pub region: String,
    pub source_size: [f32; 2],
    pub valid: bool,
    pub visible: bool,
}

impl ReqImage {
    pub fn new(region: impl Into<String>, source_size: [f32; 2], valid: bool) -> Self {
        Self {
            region: region.into(),
            source_size,
            valid,
            visible: true,
        }
    }
    pub fn valid(&self) -> bool {
        self.valid
    }

    pub fn draw(&self, list: &mut DrawList, bounds: Bounds, scale: f32) {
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
        list.color = WHITE;
        list.sprite(
            &self.region,
            x + width / 2.0,
            y + height / 2.0,
            self.source_size[0] * fit,
            self.source_size[1] * fit,
            0.0,
        );
        if !self.valid {
            list.stroke = 2.0 * scale;
            list.color = rgba(0xa73e3eff);
            list.line([x, y - 2.0 + height], [x + width, y - 2.0]);
            list.color = rgba(0xe55454ff);
            list.line([x, y + height], [x + width, y]);
            list.reset();
        }
    }
}
