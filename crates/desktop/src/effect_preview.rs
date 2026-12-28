// Source: core/src/mindustry/ui/dialogs/EffectsDialog.java (BoundsBatch)
use super::{Region, Renderer, glyph_rect, rect, rotate};
use crate::font::font_size;
use mindustry::{
    arc::graphics::Color,
    graphics::draw::{FontKind, Primitive, align},
    ui::dialogs::effect_bounds::{EffectPreviewGeometry, region_points},
};
use std::io;
impl Renderer {
    fn preview_region(&self, name: &str) -> &Region {
        self.regions
            .get(name)
            .unwrap_or_else(|| &self.error_region.as_ref().unwrap().1)
    }
    fn preview_text_vertices(
        &self,
        chars: &[(char, Color)],
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        alignment: i32,
        kind: FontKind,
        integer_positions: bool,
        rotation_alignment: Option<i32>,
    ) -> io::Result<Vec<[f32; 2]>> {
        let size = font_size(kind) * scale;
        let line_height = self.fonts.line_advance(kind, size);
        let gs = self.fonts.glyph_scale(kind, size);
        let lines: Vec<_> = chars.split(|(c, _)| *c == '\n').collect();
        let height = self.fonts.layout_height(kind, size, lines.len());
        let pivot = if let Some(a) = rotation_alignment {
            let f = if a & align::BOTTOM != 0 {
                1.0
            } else if a & align::TOP != 0 {
                0.0
            } else {
                0.5
            };
            [position[0], position[1] - height * f]
        } else {
            position
        };
        let top = if alignment & align::TOP != 0 {
            position[1]
        } else if alignment & align::BOTTOM != 0 {
            position[1] + height
        } else {
            position[1] + height * 0.5
        };
        let mut out = Vec::new();
        for (line_number, line) in lines.iter().enumerate() {
            let width = self.fonts.line_width(line, kind, size);
            let mut x = if alignment & align::LEFT != 0 {
                position[0]
            } else if alignment & align::RIGHT != 0 {
                position[0] - width
            } else {
                position[0] - width * 0.5
            };
            if let Some((c, _)) = line.first() {
                x += self.fonts.first_offset(kind, *c, size);
            }
            let baseline =
                top - line_number as f32 * line_height - self.fonts.cap_height(kind, size);
            for (index, (c, _)) in line.iter().enumerate() {
                if index > 0 {
                    x += self.fonts.kern(kind, line[index - 1].0, *c, size);
                }
                if let Some(g) = self.fonts.content_glyph(kind, *c) {
                    let mut p = glyph_rect(
                        x + g.x_offset as f32 * gs,
                        baseline + self.fonts.ascent(kind, size) + g.y_offset as f32 * gs,
                        g.width as f32 * gs,
                        g.height as f32 * gs,
                        integer_positions,
                    );
                    rotate(&mut p, pivot, rotation);
                    out.extend(p);
                    x += g.x_advance as f32 * gs;
                } else {
                    let g = self
                        .fonts
                        .rasterize(kind, *c)
                        .map_err(|e| io::Error::other(e.to_string()))?;
                    if g.width != 0 && g.height != 0 {
                        let mut p = glyph_rect(
                            x + g.offset[0] * gs,
                            baseline - g.offset[1] * gs - g.height as f32 * gs,
                            g.width as f32 * gs,
                            g.height as f32 * gs,
                            integer_positions,
                        );
                        rotate(&mut p, pivot, rotation);
                        out.extend(p);
                    }
                    x += g.advance * gs;
                }
            }
        }
        Ok(out)
    }
}
impl EffectPreviewGeometry for Renderer {
    fn vertices(&self, primitive: &Primitive) -> io::Result<Vec<[f32; 2]>> {
        let mut out = Vec::new();
        match primitive {
            Primitive::TextureSprite {
                center,
                size,
                rotation,
                ..
            } => {
                let mut points = rect(
                    center[0] - size[0] / 2.0,
                    center[1] - size[1] / 2.0,
                    size[0],
                    size[1],
                );
                rotate(&mut points, *center, *rotation);
                out.extend(points);
            }
            // Draw.blit goes directly to the full-screen mesh, not BoundsBatch.
            Primitive::Caustics { .. } | Primitive::Minimap { .. } => {}
            Primitive::RawTextureQuad { vertices, .. } => {
                out.extend(vertices.iter().map(|vertex| vertex.position));
            }
            Primitive::Sprite {
                region,
                center,
                size,
                origin,
                rotation,
            } => {
                let r = self.preview_region(region);
                let sx = size[0] / r.original[0];
                let sy = size[1] / r.original[1];
                out.extend(region_points(
                    center[0] - size[0] * 0.5 + r.offset[0] * sx,
                    center[1] - size[1] * 0.5 + r.offset[1] * sy,
                    origin[0] - r.offset[0] * sx,
                    origin[1] - r.offset[1] * sy,
                    r.width * sx,
                    r.height * sy,
                    *rotation,
                ));
            }
            Primitive::BlockBuild {
                region,
                center,
                size,
                rotation,
                ..
            }
            | Primitive::UnitBuild {
                region,
                center,
                size,
                rotation,
                ..
            }
            | Primitive::UnitArmor {
                region,
                center,
                size,
                rotation,
                ..
            } => {
                let r = self.preview_region(region);
                let sx = size[0] / r.original[0];
                let sy = size[1] / r.original[1];
                out.extend(region_points(
                    center[0] - size[0] * 0.5 + r.offset[0] * sx,
                    center[1] - size[1] * 0.5 + r.offset[1] * sy,
                    size[0] * 0.5 - r.offset[0] * sx,
                    size[1] * 0.5 - r.offset[1] * sy,
                    r.width * sx,
                    r.height * sy,
                    *rotation,
                ));
            }
            Primitive::SpriteSlice {
                center,
                size,
                rotation,
                ..
            } => out.extend(region_points(
                center[0] - size[0] * 0.5,
                center[1] - size[1] * 0.5,
                size[0] * 0.5,
                size[1] * 0.5,
                size[0],
                size[1],
                *rotation,
            )),
            Primitive::Polyline {
                points,
                stroke,
                closed,
            } => {
                let count = if *closed {
                    points.len()
                } else {
                    points.len().saturating_sub(1)
                };
                for i in 0..count {
                    let a = points[i];
                    let b = points[(i + 1) % points.len()];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let len = dx.hypot(dy);
                    if len == 0.0 {
                        continue;
                    }
                    let o = [-dy / len * stroke * 0.5, dx / len * stroke * 0.5];
                    out.extend([
                        [a[0] + o[0], a[1] + o[1]],
                        [a[0] - o[0], a[1] - o[1]],
                        [b[0] - o[0], b[1] - o[1]],
                        [b[0] + o[0], b[1] + o[1]],
                    ]);
                }
            }
            Primitive::NinePatch {
                region,
                rect: b,
                scale,
            } => {
                let r = self.preview_region(region);
                if let Some([l, rr, t, bb]) = r.splits {
                    let xs = [
                        b[0],
                        b[0] + l * scale,
                        b[0] + b[2] - rr * scale,
                        b[0] + b[2],
                    ];
                    let ys = [
                        b[1],
                        b[1] + bb * scale,
                        b[1] + b[3] - t * scale,
                        b[1] + b[3],
                    ];
                    for y in 0..3 {
                        for x in 0..3 {
                            out.extend(rect(xs[x], ys[y], xs[x + 1] - xs[x], ys[y + 1] - ys[y]));
                        }
                    }
                } else {
                    out.extend(rect(b[0], b[1], b[2], b[3]));
                }
            }
            Primitive::Text {
                text,
                position,
                scale,
                rotation,
                align,
                font,
                integer_positions,
                markup,
                rotation_alignment,
            } => {
                return self.preview_text_vertices(
                    &self.fonts.characters(text, *font, Color::WHITE, *markup),
                    *position,
                    *scale,
                    *rotation,
                    *align,
                    *font,
                    *integer_positions,
                    *rotation_alignment,
                );
            }
            Primitive::TextWrapped {
                text,
                position,
                width,
                scale,
                align,
                font,
                integer_positions,
                markup,
            } => {
                return self.preview_text_vertices(
                    &self.fonts.wrap_text(
                        text,
                        *font,
                        font_size(*font) * scale,
                        *width,
                        Color::WHITE,
                        *markup,
                    ),
                    *position,
                    *scale,
                    0.0,
                    *align,
                    *font,
                    *integer_positions,
                    None,
                );
            }
            Primitive::GlyphDrawable {
                character,
                font,
                bounds: b,
                fit,
            } => {
                let (w, h) = if let Some(g) = self.fonts.content_glyph(*font, *character) {
                    if *fit {
                        let region = self.preview_region(&g.region.name);
                        (region.width, region.height)
                    } else {
                        (g.width as f32, g.height as f32)
                    }
                } else {
                    let g = self
                        .fonts
                        .rasterize(*font, *character)
                        .map_err(|e| io::Error::other(e.to_string()))?;
                    if g.width == 0 || g.height == 0 {
                        return Ok(out);
                    }
                    (g.width as f32, g.height as f32)
                };
                let min_size = if *fit {
                    [w * self.fonts.ui_scale(), h * self.fonts.ui_scale()]
                } else {
                    [w, h]
                };
                let [x, y, w, h] =
                    mindustry::graphics::draw::glyph_drawable_rect(*b, min_size, *fit);
                out.extend(rect(x, y, w, h));
            }
            Primitive::Quad(p) | Primitive::TexturedQuad { points: p, .. } => out.extend(p),
            Primitive::Polygon(p) => {
                for i in 1..p.len().saturating_sub(1) {
                    out.extend([p[0], p[i], p[i + 1]]);
                }
            }
            Primitive::PushClip(_) | Primitive::PopClip => {}
        }
        Ok(out)
    }
}
