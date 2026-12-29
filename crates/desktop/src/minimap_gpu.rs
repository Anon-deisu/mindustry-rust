// Source: core/src/mindustry/graphics/MinimapRenderer.java
// Source: core/src/mindustry/io/SavePreviewLoader.java
// Source: Arc/arc-core/src/arc/graphics/Pixmaps.java (drawPixel)
//! Native texture adapter; the minimap's sole CPU image remains in MinimapRenderer.
use super::{Renderer, rect};
use crate::gl_profiler as glow;
use mindustry::{
    arc::{graphics::Color, math::Mat},
    graphics::{
        draw::{DrawList, FontKind, RegionSource, TextureRegion},
        minimap_renderer::{
            MinimapDrawContext, MinimapFrame, MinimapRegion, MinimapWorld, TEXTURE_NAME,
        },
        unit_icons::RgbaImage,
    },
};
use std::{error::Error, path::Path};

pub(super) struct MinimapSubmission {
    pub region: MinimapRegion,
    pub bounds: [f32; 4],
    pub frame: MinimapFrame,
}

impl Renderer {
    pub fn clear_minimap_submissions(&mut self) {
        self.minimap_submissions.clear();
    }

    pub fn submit_minimap(
        &mut self,
        region: MinimapRegion,
        bounds: [f32; 4],
        frame: MinimapFrame,
        draw: &mut DrawList,
    ) {
        let index = self.minimap_submissions.len();
        self.minimap_submissions
            .push(std::rc::Rc::new(MinimapSubmission {
                region,
                bounds,
                frame,
            }));
        draw.push(mindustry::graphics::draw::Primitive::Minimap { submission: index });
    }

    pub(super) fn draw_prepared_minimap(
        &mut self,
        index: usize,
        transform: &Mat,
        color: Color,
    ) -> Result<(), Box<dyn Error>> {
        let submission = std::rc::Rc::clone(&self.minimap_submissions[index]);
        self.draw_minimap_texture(submission.region, submission.bounds, transform, color)?;
        let mut viewport = [0i32; 4];
        unsafe {
            self.gl
                .get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
        }
        self.draw_minimap_entities(
            &submission.frame,
            [viewport[2].max(0) as u32, viewport[3].max(0) as u32],
            Some(transform),
        )
    }

    pub fn minimap_pixmap(&self) -> Option<&RgbaImage> {
        self.minimap.get_pixmap()
    }
    pub fn minimap_texture(&self) -> Option<TextureRegion> {
        self.regions.get(TEXTURE_NAME).map(|region| {
            TextureRegion::with_identity(TEXTURE_NAME, region.width, region.height, region.identity)
        })
    }

    pub fn prepare_minimap_entities(
        &mut self,
        context: &MinimapDrawContext<'_>,
        mut draw_marker: impl FnMut(
            &mindustry::game::objective_markers::ObjectiveMarker,
            i32,
            &mut DrawList,
            &super::MarkerAssets<'_>,
        ),
    ) -> MinimapFrame {
        let regions = super::RuntimeRegionView {
            content_icons: self.fonts.content_icons(),
            scales: &self.mod_region_scales,
            regions: &self.regions,
            error_region: &self.error_region,
        };
        let fonts = &self.fonts;
        let marker_assets = super::MarkerAssets {
            regions: &regions,
            fonts,
            textures: &self.textures,
        };
        let minimap = &mut self.minimap;
        minimap.draw_entities(
            context,
            |text, scale, _target_width| {
                // GlyphLayout.setText(..., Align.left, false): target width does
                // not wrap or truncate text; actual glyph runs determine the size.
                let size = crate::font::font_size(FontKind::Outline) * scale;
                let characters = fonts.characters(text, FontKind::Outline, Color::WHITE, true);
                let lines: Vec<_> = characters.split(|(ch, _)| *ch == '\n').collect();
                let width = lines
                    .iter()
                    .map(|line| fonts.line_width(line, FontKind::Outline, size))
                    .fold(0.0_f32, f32::max);
                [
                    width,
                    fonts.layout_height(FontKind::Outline, size, lines.len()),
                ]
            },
            |marker, layer, draw| draw_marker(marker, layer, draw, &marker_assets),
        )
    }

    pub fn minimap_world_loaded(
        &mut self,
        context: &MinimapWorld<'_>,
    ) -> Result<(), Box<dyn Error>> {
        self.minimap.world_loaded(context);
        self.flush_minimap_texture()
    }

    pub fn update_minimap(
        &mut self,
        context: &MinimapWorld<'_>,
        delta: f32,
        is_game: bool,
    ) -> Result<(), Box<dyn Error>> {
        self.minimap.update(context, delta, is_game);
        self.flush_minimap_texture()
    }

    pub fn flush_minimap_texture(&mut self) -> Result<(), Box<dyn Error>> {
        let updates = self.minimap.take_texture_updates();
        if updates.replace {
            let image = self.minimap.get_pixmap().unwrap().clone();
            // Texture(Pixmap) starts nearest; settings must not change its filter.
            self.register_filtered_rgba(
                TEXTURE_NAME,
                image.width,
                image.height,
                &image.pixels,
                Some(false),
            )?;
        } else if updates.full {
            let image = self.minimap.get_pixmap().unwrap();
            let region = &self.regions[TEXTURE_NAME];
            let texture = self.textures[&region.image];
            unsafe {
                self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    image.width as i32,
                    image.height as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&image.pixels)),
                );
            }
        } else if !updates.pixels.is_empty() {
            let region = &self.regions[TEXTURE_NAME];
            let texture = self.textures[&region.image];
            unsafe {
                self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
                for pixel in updates.pixels {
                    self.gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        pixel.x as i32,
                        pixel.y as i32,
                        1,
                        1,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(&pixel.rgba)),
                    );
                }
            }
        }
        Ok(())
    }

    /// Called within the current UI batch: it does not clear the screen, change
    /// framebuffer ownership or discard the parent's scissor rectangle.
    pub fn draw_minimap_texture(
        &mut self,
        region: MinimapRegion,
        bounds: [f32; 4],
        transform: &Mat,
        color: Color,
    ) -> Result<(), Box<dyn Error>> {
        let texture = self.textures[&self.regions[TEXTURE_NAME].image];
        self.set_transform(Some(transform));
        self.mix_packed = Color::CLEAR.to_float_bits();
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
        }
        self.quad(
            rect(bounds[0], bounds[1], bounds[2], bounds[3]),
            region.uv,
            texture,
            color,
        );
        Ok(())
    }

    /// Preserves source draw order: icons and player labels, dynamic/static fog,
    /// then spawns, camera rectangle, indicators and objective/map markers.
    pub fn draw_minimap_entities(
        &mut self,
        frame: &MinimapFrame,
        size: [u32; 2],
        outer: Option<&Mat>,
    ) -> Result<(), Box<dyn Error>> {
        for command in &frame.entities.commands {
            self.command_with_transform(command, outer)?;
        }
        if let Some(fog) = &frame.fog {
            self.fog.composite_minimap(&self.gl, fog, size, outer);
            unsafe {
                self.gl.use_program(Some(self.program));
                self.gl.bind_vertex_array(Some(self.vao));
            }
        }
        for command in &frame.overlays.commands {
            self.command_with_transform(command, outer)?;
        }
        self.set_transform(outer);
        Ok(())
    }

    pub fn save_preview_loaded(&self, asset_path: &Path) -> bool {
        self.save_previews.contains_key(asset_path)
    }
    pub fn save_preview_region(&self, asset_path: &Path) -> Option<&TextureRegion> {
        self.save_previews.get(asset_path)
    }

    pub fn unload_save_preview(&mut self, asset_path: &Path) {
        let region = self.save_previews.remove(asset_path).unwrap();
        let metadata = self.regions.remove(&region.name).unwrap();
        let texture = self.textures.remove(&metadata.image).unwrap();
        unsafe {
            self.gl.delete_texture(texture.id);
        }
    }

    pub fn load_save_preview(&mut self, asset_path: &Path) -> Result<(), Box<dyn Error>> {
        // SavePreviewLoader resolves save_slot_N.png.spreview to save_slot_N.png.
        let path = asset_path.with_extension("");
        let image = match image::open(&path) {
            Ok(image) => image.into_rgba8(),
            Err(error) => {
                // The original loader deletes a corrupt preview, then reports
                // its actual decode error; no region is published on failure.
                if path.exists() {
                    std::fs::remove_file(&path)?;
                }
                return Err(error.into());
            }
        };
        let name = format!("save-preview:{}", asset_path.display());
        self.register_filtered_rgba(
            &name,
            image.width(),
            image.height(),
            image.as_raw(),
            Some(false),
        )?;
        let region = RegionSource::region(self, &name);
        self.save_previews.insert(asset_path.into(), region);
        Ok(())
    }
}
