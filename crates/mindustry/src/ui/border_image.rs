// Source: core/src/mindustry/ui/BorderImage.java
// Source: Arc/arc-core/src/arc/scene/ui/Image.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (rect)
use super::element::{Bounds, WHITE, alpha};
use crate::{
    arc::graphics::Color,
    graphics::{
        Pal,
        draw::{DrawList, Primitive, TextureRegion},
    },
};

pub struct BorderImage<'a> {
    pub thickness: f32,
    /// BorderImage.pad is already in stage pixels.
    pub pad: f32,
    pub border_color: Color,
    pub force_nearest: bool,
    pub alpha_bg: Option<&'a TextureRegion>,
    pub alpha_color: Color,
}

impl Default for BorderImage<'_> {
    fn default() -> Self {
        Self {
            thickness: 4.0,
            pad: 0.0,
            border_color: Pal::GRAY,
            force_nearest: false,
            alpha_bg: None,
            alpha_color: Color::GRAY,
        }
    }
}

impl BorderImage<'_> {
    pub fn new(thickness: f32) -> Self {
        Self {
            thickness,
            ..Self::default()
        }
    }

    pub fn border(mut self, color: Color) -> Self {
        self.border_color = color;
        self
    }

    /// Image.layout truncates the local offsets, not the image size or the
    /// actor's stage coordinates.
    pub fn fitted(cell: Bounds, width: f32, height: f32) -> Bounds {
        let fit = (cell.width / width).min(cell.height / height);
        let w = width * fit;
        let h = height * fit;
        Bounds::new(
            cell.x + ((cell.width - w) / 2.0).trunc(),
            cell.y + ((cell.height - h) / 2.0).trunc(),
            w,
            h,
        )
    }

    /// Map.safeTexture uses sprites/error.png until a preview is loaded.
    /// MapListDialog and EditorMapsDialog stack a plain Image behind BorderImage.
    pub fn draw_map(
        &self,
        list: &mut DrawList,
        preview: Option<&TextureRegion>,
        cell: Bounds,
        scale: f32,
        stacked: bool,
    ) {
        let (name, width, height) = match preview {
            Some(region) => (region.name.as_str(), region.width, region.height),
            None => ("error", 1.0, 1.0),
        };
        let image = Self::fitted(cell, width, height);
        if stacked {
            Self::image(list, name, image, 1.0);
        }
        self.draw_stretched(list, name, image, scale, 1.0);
    }

    pub fn draw_fitted(
        &self,
        list: &mut DrawList,
        region: &TextureRegion,
        cell: Bounds,
        scale: f32,
        parent_alpha: f32,
    ) {
        let image = Self::fitted(cell, region.width, region.height);
        let center = [image.x + image.width / 2.0, image.y + image.height / 2.0];
        let size = [image.width, image.height];
        if let Some(bg) = self.alpha_bg {
            // Crop the checkerboard UVs to the fitted image, preserving the
            // checker scale for wide and tall non-square source textures.
            list.color = alpha(self.alpha_color, parent_alpha);
            list.sprite_slice(
                &bg.name,
                [
                    0.0,
                    0.0,
                    bg.width * image.width / cell.width,
                    bg.height * image.height / cell.height,
                ],
                center,
                size,
                0.0,
            );
        }
        if self.force_nearest {
            list.color = alpha(WHITE, parent_alpha);
            list.push(Primitive::SpriteSlice {
                region: region.name.clone(),
                crop: [0.0, 0.0, region.width, region.height],
                center,
                size,
                rotation: 0.0,
                nearest: true,
            });
        } else {
            Self::image(list, &region.name, image, parent_alpha);
        }
        self.outline(list, image, scale, parent_alpha);
    }

    pub fn draw_stretched(
        &self,
        list: &mut DrawList,
        region: &str,
        bounds: Bounds,
        scale: f32,
        parent_alpha: f32,
    ) {
        Self::image(list, region, bounds, parent_alpha);
        self.outline(list, bounds, scale, parent_alpha);
    }

    fn image(list: &mut DrawList, region: &str, bounds: Bounds, parent_alpha: f32) {
        list.color = alpha(WHITE, parent_alpha);
        list.sprite(
            region,
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
            bounds.width,
            bounds.height,
            0.0,
        );
    }

    pub fn outline(&self, list: &mut DrawList, image: Bounds, scale: f32, parent_alpha: f32) {
        let x = image.x - self.pad;
        let y = image.y - self.pad;
        let width = image.width + 2.0 * self.pad;
        let height = image.height + 2.0 * self.pad;
        let stroke = self.thickness * scale;
        list.color = alpha(self.border_color, parent_alpha);
        // Lines.rect uses four inset Fill.crect calls, not centered lines.
        list.rect(x, y, width, stroke);
        list.rect(x, y + height, width, -stroke);
        list.rect(x + width, y, -stroke, height);
        list.rect(x, y, stroke, height);
        list.reset();
    }
}
