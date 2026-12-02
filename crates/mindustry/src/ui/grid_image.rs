// Source: core/src/mindustry/ui/GridImage.java
use super::element::Bounds;
use crate::graphics::draw::DrawList;

pub struct GridImage {
    pub image_width: i32,
    pub image_height: i32,
}

impl GridImage {
    pub fn new(image_width: i32, image_height: i32) -> Self {
        Self {
            image_width,
            image_height,
        }
    }
    pub fn set_image_size(&mut self, width: i32, height: i32) {
        self.image_width = width;
        self.image_height = height;
    }
    pub fn draw(&self, list: &mut DrawList, bounds: Bounds) {
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        let x_space = width / self.image_width as f32;
        let y_space = height / self.image_height as f32;
        let jump_x = (10.0_f32.max(x_space) / x_space) as usize;
        let jump_y = (10.0_f32.max(y_space) / y_space) as usize;
        for column in (0..=self.image_width).step_by(jump_x) {
            list.rect(
                (x + x_space * column as f32 - 1.0) as i32 as f32,
                y - 1.0,
                2.0,
                height + if column == self.image_width { 1.0 } else { 0.0 },
            );
        }
        for row in (0..=self.image_height).step_by(jump_y) {
            list.rect(
                x - 1.0,
                (y + row as f32 * y_space - 1.0) as i32 as f32,
                width,
                2.0,
            );
        }
    }
}
