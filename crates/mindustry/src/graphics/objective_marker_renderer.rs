// Source: core/src/mindustry/game/MapObjectives.java (ObjectiveMarker subclasses)
// Source: Arc/arc-core/src/arc/graphics/g2d/{Lines,Fill}.java
use crate::{
    arc::{graphics::Color, math::Mathf},
    core::World,
    entities::{UnitWorld, comp::world_label_comp::{WorldLabel, WorldLabelDrawContext}},
    game::objective_markers::{MarkerKind, ObjectiveMarker, TextureReference},
    graphics::{DrawList, Pal, draw::{FontKind, Primitive, TextureRegion}, light_renderer::LightRequest},
    world::TILE_SIZE,
};
use std::io;
pub use crate::game::MarkerChannel;

pub trait MarkerAtlas {
    fn lookup_named_region(&self, name: &str) -> io::Result<MarkerRegion>;
}
#[derive(Clone, Copy)]
pub enum MarkerReadTextures<'a> { Headless, Client(&'a dyn MarkerAtlas) }


/// The original fetched TextureRegion, including its texture and UV coordinates.
/// The texture key names the original native texture allocation, not its atlas lookup.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerRegion {
    pub region: TextureRegion,
    pub texture: crate::graphics::draw::TextureAllocation,
    pub uv: [f32; 4],
}

/// Runtime services and drawing borrow the same native texture owner. SetMarker
/// invokes lookup synchronously; drawing only performs the source prepareTexture.
pub trait MarkerGraphics {
    /// Both operations use the same native renderer's scoped mutable provider.
    /// An explicit capability projection also works before trait upcasting is stable.
    fn schematic_previews(&mut self) -> &mut dyn crate::graphics::schematic_renderer::SchematicPreviewHost;
    fn lookup_region(&mut self, texture: &TextureReference, content_icon: Option<&TextureRegion>, world: &mut World, units: &mut UnitWorld) -> io::Result<MarkerRegion>;
    fn prepare_texture(&mut self, texture: &TextureReference, world: &mut World, units: &mut UnitWorld) -> io::Result<bool>;
    fn measure(&self, font: FontKind, text: &str, scale: f32) -> [f32; 2];
}

#[derive(Clone, Copy)]
pub struct MarkerDrawContext<'a> {
    pub settings: &'a crate::arc::settings::Settings,
    pub system_language: &'a str,
    pub mobile: bool,
    pub global_time: f32,
    pub ui_scale: f32,
    pub label: WorldLabelDrawContext,
}

impl ObjectiveMarker {
    /// JsonValue.asString preserves null; the original virtual setter executes at read time.
    pub fn set_texture_string(&mut self, name: Option<String>, textures: MarkerReadTextures<'_>) -> io::Result<()> {
        let Some(texture) = self.texture_mut() else { return Ok(()); };
        texture.borrow_mut().value = name.clone().map_or(TextureReference::None, TextureReference::String);
        if let MarkerReadTextures::Client(atlas) = textures {
            let region = atlas.lookup_named_region(name.as_deref().unwrap_or("error"))?;
            match &mut self.kind {
                MarkerKind::Texture(marker) => marker.fetched_region = Some(region),
                MarkerKind::Quad(marker) => {
                    if let Some(previous) = marker.fetched_region.take() {
                        for i in 0..4 {
                            let u = unmap(marker.vertices[i*6+3], previous.uv[0], previous.uv[2]);
                            let v = 1.0 - unmap(marker.vertices[i*6+4], previous.uv[1], previous.uv[3]);
                            map_uv(&mut marker.vertices,i,u as f64,v as f64,&region);
                        }
                    } else if marker.map_region {
                        marker.map_region=false;
                        for i in 0..4 {
                            let u=marker.vertices[i*6+3];let v=marker.vertices[i*6+4];
                            map_uv(&mut marker.vertices,i,u as f64,v as f64,&region);
                        }
                    }
                    marker.fetched_region=Some(region);
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub fn set_texture(
        &mut self, value: TextureReference, content_icon: Option<&TextureRegion>, world: &mut World, units: &mut UnitWorld,
        graphics: Option<&mut dyn MarkerGraphics>,
    ) -> io::Result<()> {
        match &mut self.kind {
            MarkerKind::Texture(marker) => {
                marker.texture.borrow_mut().value = value;
                if let Some(graphics) = graphics {
                    let texture = marker.texture.borrow().value.clone();
                    marker.fetched_region = Some(graphics.lookup_region(&texture, content_icon, world, units)?);
                }
            }
            MarkerKind::Quad(marker) => {
                marker.texture.borrow_mut().value = value;
                if let Some(graphics) = graphics {
                    let previous = marker.fetched_region.take();
                    let texture = marker.texture.borrow().value.clone();
                    let region = graphics.lookup_region(&texture, content_icon, world, units)?;
                    if let Some(previous) = previous {
                        for i in 0..4 {
                            let u = unmap(marker.vertices[i * 6 + 3], previous.uv[0], previous.uv[2]);
                            let v = 1.0 - unmap(marker.vertices[i * 6 + 4], previous.uv[1], previous.uv[3]);
                            map_uv(&mut marker.vertices, i, u as f64, v as f64, &region);
                        }
                    } else if marker.map_region {
                        marker.map_region = false;
                        for i in 0..4 {
                            let u = marker.vertices[i * 6 + 3];
                            let v = marker.vertices[i * 6 + 4];
                            map_uv(&mut marker.vertices, i, u as f64, v as f64, &region);
                        }
                    }
                    marker.fetched_region = Some(region);
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn set_uv(
        &mut self, index: i32, u: f64, v: f64, world: &mut World, units: &mut UnitWorld,
        graphics: Option<&mut dyn MarkerGraphics>,
    ) -> io::Result<()> {
        let Some(graphics) = graphics else { return Ok(()); };
        if !(0..4).contains(&index) { return Ok(()); }
        if let MarkerKind::Quad(marker) = &mut self.kind {
            if marker.fetched_region.is_none() {
                // Java passes the TextureHolder itself here, not its value.
                // It is not one of lookupRegion's supported texture receivers.
                marker.texture.borrow_mut().value = TextureReference::SelfHolder;
                let texture = marker.texture.borrow().value.clone();
                let region = graphics.lookup_region(&texture, None, world, units)?;
                if marker.map_region {
                    marker.map_region = false;
                    for i in 0..4 {
                        let ru = marker.vertices[i * 6 + 3];
                        let rv = marker.vertices[i * 6 + 4];
                        map_uv(&mut marker.vertices, i, ru as f64, rv as f64, &region);
                    }
                }
                marker.fetched_region = Some(region);
            }
            map_uv(&mut marker.vertices, index as usize, u, v, marker.fetched_region.as_ref().unwrap());
        }
        Ok(())
    }

    pub fn draw_marker(
        &mut self, scale: f32, context: MarkerDrawContext<'_>, graphics: &mut dyn MarkerGraphics,
        world: &mut World, units: &mut UnitWorld, draw: &mut DrawList,
        fetch_text: &mut dyn FnMut(&str) -> String,
        content_icon: &mut dyn FnMut(&crate::ctype::ContentValue, &World, &UnitWorld) -> Option<TextureRegion>,
    ) -> io::Result<()> {
        let texture = match &self.kind {
            MarkerKind::Texture(marker) if marker.fetched_region.is_none() => {
                let texture = marker.texture.borrow().value.clone();
                Some(texture)
            },
            MarkerKind::Quad(marker) if marker.fetched_region.is_none() => {
                let texture = marker.texture.borrow().value.clone();
                Some(texture)
            },
            _ => None,
        };
        if let Some(texture) = texture {
            let icon = texture.unlockable_content().and_then(|value| content_icon(value, world, units));
            self.set_texture(texture, icon.as_ref(), world, units, Some(&mut *graphics))?;
        }
        let replace = match &self.kind {
            MarkerKind::Texture(marker) => {
                let texture = marker.texture.borrow().value.clone();
                !graphics.prepare_texture(&texture, world, units)?
            },
            MarkerKind::Quad(marker) => {
                let texture = marker.texture.borrow().value.clone();
                !graphics.prepare_texture(&texture, world, units)?
            },
            _ => false,
        };
        if replace { self.set_texture(TextureReference::String("error".into()), None, world, units, Some(&mut *graphics))?; }
        let layer = self.common.draw_layer;
        match &mut self.kind {
            MarkerKind::ShapeText(marker) => {
                draw.z = layer;
                draw.stroke = 3.0 * scale; draw.color = Pal::GRAY;
                poly(draw, marker.pos.x, marker.pos.y, marker.sides.min(300), (marker.radius + 1.0) * scale, marker.rotation, marker.rotation + 360.0);
                draw.stroke = scale; draw.color = marker.color;
                poly(draw, marker.pos.x, marker.pos.y, marker.sides.min(300), (marker.radius + 1.0) * scale, marker.rotation, marker.rotation + 360.0);
                draw.reset();
                let text = marker.fetched_text.get_or_insert_with(|| {
                    marker.text.as_deref().map_or_else(String::new, &mut *fetch_text)
                });
                if !Mathf::equal(marker.font_size, 0.0) {
                    WorldLabel::draw_at(Some(text), marker.pos.x, marker.pos.y + marker.radius * scale + marker.text_height * scale,
                        layer, marker.flags as i32, marker.font_size * scale, marker.text_align, marker.line_align,
                        context.label, draw, &mut |font, text, size| graphics.measure(font, text, size));
                }
            }
            MarkerKind::Point(marker) => {
                let fin = 1.0 - (1.0 - (context.global_time / 100.0) % 1.0).powi(2);
                let radius = marker.radius * TILE_SIZE * scale * fin;
                draw.z = layer; draw.stroke = context.ui_scale * ((1.0 - fin) * marker.stroke + 0.1); draw.color = marker.color;
                poly(draw, marker.pos.x, marker.pos.y, 11 + (radius * 0.4) as i32, radius, 0.0, 360.0);
            }
            MarkerKind::Shape(marker) => {
                draw.z = layer;
                let sides = marker.sides.min(200);
                if marker.fill {
                    draw.color = marker.color;
                    let (start, end) = if marker.start_angle < marker.end_angle { (marker.start_angle, marker.end_angle) } else { (marker.end_angle, marker.start_angle) };
                    fill_arc(draw, marker.pos.x, marker.pos.y, marker.radius * scale, (end - start) / 360.0, marker.rotation + start, sides);
                } else {
                    if marker.outline {
                        draw.stroke = (marker.stroke + 2.0) * scale; draw.color = Pal::GRAY;
                        poly(draw, marker.pos.x, marker.pos.y, sides, (marker.radius + 1.0) * scale, marker.rotation + marker.start_angle, marker.rotation + marker.end_angle);
                    }
                    draw.stroke = marker.stroke * scale; draw.color = marker.color;
                    poly(draw, marker.pos.x, marker.pos.y, sides, (marker.radius + 1.0) * scale, marker.rotation + marker.start_angle, marker.rotation + marker.end_angle);
                }
            }
            MarkerKind::Text(marker) => {
                if !Mathf::equal(marker.font_size, 0.0) {
                    let text = marker.fetched_text.get_or_insert_with(|| {
                        marker.text.as_deref().map_or_else(String::new, &mut *fetch_text)
                    });
                    WorldLabel::draw_at(Some(text), marker.pos.x, marker.pos.y, layer, marker.flags as i32,
                        marker.font_size * scale, marker.text_align, marker.line_align, context.label, draw,
                        &mut |font, text, size| graphics.measure(font, text, size));
                }
            }
            MarkerKind::Line(marker) => {
                draw.z = layer;
                if marker.outline {
                    draw.stroke = (marker.stroke + 2.0) * scale; draw.color = Pal::GRAY;
                    crate::entities::effect::lines::line(draw, marker.pos.x, marker.pos.y, marker.end_pos.x, marker.end_pos.y, true);
                }
                draw.stroke = marker.stroke * scale; draw.color = Color::WHITE;
                gradient_line(draw, marker.pos.x, marker.pos.y, marker.end_pos.x, marker.end_pos.y, marker.color1, marker.color2);
            }
            MarkerKind::Texture(marker) => {
                let region = marker.fetched_region.as_ref().unwrap();
                let width = if Mathf::equal(marker.width, 0.0) { region.region.width * region.region.scale * draw.scale[0] } else { marker.width };
                let height = if Mathf::equal(marker.height, 0.0) { region.region.height * region.region.scale * draw.scale[1] } else { marker.height };
                draw.z = layer; draw.color = marker.color;
                texture_rect(draw, region, marker.pos.x, marker.pos.y, width * scale, height * scale, marker.rotation);
            }
            MarkerKind::Quad(marker) => {
                draw.z = layer;
                draw.push(Primitive::RawTextureVertices { texture: marker.fetched_region.as_ref().unwrap().texture.clone(), vertices: marker.vertices.clone() });
            }
            MarkerKind::Light(_) => {}
        }
        Ok(())
    }

    pub fn draw_marker_light(
        &mut self, scale: f32, context: MarkerDrawContext<'_>, graphics: &mut dyn MarkerGraphics,
        world: &mut World, units: &mut UnitWorld, draw: &mut DrawList,
        fetch_text: &mut dyn FnMut(&str) -> String,
        content_icon: &mut dyn FnMut(&crate::ctype::ContentValue, &World, &UnitWorld) -> Option<TextureRegion>,
    ) -> io::Result<()> {
        match &self.kind {
            MarkerKind::Point(marker) => draw.lights.push(LightRequest::Circle { x: marker.pos.x, y: marker.pos.y,
                radius: marker.radius * TILE_SIZE * scale, color: marker.color, opacity: marker.color.a }),
            MarkerKind::Light(marker) => draw.lights.push(LightRequest::Circle { x: marker.pos.x, y: marker.pos.y,
                radius: marker.radius * TILE_SIZE * scale, color: marker.color, opacity: marker.color.a }),
            MarkerKind::Line(marker) => draw.lights.push(LightRequest::Line { x: marker.pos.x, y: marker.pos.y,
                x2: marker.end_pos.x, y2: marker.end_pos.y, stroke: marker.stroke, color: marker.color1, opacity: marker.color1.a }),
            _ => self.draw_marker(scale, context, graphics, world, units, draw, fetch_text, content_icon)?,
        }
        Ok(())
    }
}

fn unmap(value: f32, from: f32, to: f32) -> f32 {
    if Mathf::equal(from, to) { value } else { (value - from) / (to - from) }
}
fn map_uv(vertices: &mut [f32], index: usize, u: f64, v: f64, region: &MarkerRegion) {
    if !u.is_nan() {
        let u = if region.texture.wrap()[0] { u as f32 } else { (u as f32).clamp(0.0, 1.0) };
        vertices[index * 6 + 3] = region.uv[0] + (region.uv[2] - region.uv[0]) * u;
    }
    if !v.is_nan() {
        let v = if region.texture.wrap()[1] { v as f32 } else { (v as f32).clamp(0.0, 1.0) };
        vertices[index * 6 + 4] = region.uv[1] + (region.uv[3] - region.uv[1]) * (1.0 - v);
    }
}
fn poly(draw: &mut DrawList, x: f32, y: f32, sides: i32, radius: f32, start: f32, end: f32) {
    let space = (end - start) / sides as f32;
    let half = draw.stroke / 2.0 / Mathf::cos_deg(space / 2.0);
    let (r1, r2) = (radius - half, radius + half);
    for i in 0..sides {
        let a = space * i as f32 + start;
        let (c, s, c2, s2) = (Mathf::cos_deg(a), Mathf::sin_deg(a), Mathf::cos_deg(a + space), Mathf::sin_deg(a + space));
        draw.quad([[x+r1*c,y+r1*s],[x+r1*c2,y+r1*s2],[x+r2*c2,y+r2*s2],[x+r2*c,y+r2*s]]);
    }
}
fn fill_arc(draw: &mut DrawList, x: f32, y: f32, radius: f32, fraction: f32, rotation: f32, sides: i32) {
    let max = (sides as f32 * fraction).ceil() as i32;
    let mut points = vec![[x, y]];
    for i in 0..=max {
        let a = i as f32 / max as f32 * fraction * 360.0 + rotation;
        points.push([x + Mathf::cos_deg(a) * radius, y + Mathf::sin_deg(a) * radius]);
    }
    points.push([x, y]);
    draw.push(Primitive::Polygon(points));
}
fn gradient_line(draw: &mut DrawList, x: f32, y: f32, x2: f32, y2: f32, color1: Color, color2: Color) {
    let half = draw.stroke / 2.0;
    let len = Mathf::len(x2-x, y2-y);
    let dx = (x2-x)/len*half; let dy = (y2-y)/len*half;
    draw.textured_quad("white", [[x-dx-dy,y-dy+dx],[x-dx+dy,y-dy-dx],[x2+dx+dy,y2+dy-dx],[x2+dx-dy,y2+dy+dx]], [color1,color1,color2,color2]);
}
fn texture_rect(draw: &mut DrawList, region: &MarkerRegion, x: f32, y: f32, width: f32, height: f32, rotation: f32) {
    let (c,s) = (Mathf::cos_deg(rotation),Mathf::sin_deg(rotation));
    let (w,h) = (width/2.0,height/2.0);
    let uv = [[region.uv[0],region.uv[3]],[region.uv[2],region.uv[3]],[region.uv[2],region.uv[1]],[region.uv[0],region.uv[1]]];
    let mut vertices=Vec::with_capacity(24);
    for (i,[px,py]) in [[-w,-h],[w,-h],[w,h],[-w,h]].into_iter().enumerate() {
        vertices.extend_from_slice(&[x+px*c-py*s,y+px*s+py*c,draw.color.to_float_bits(),uv[i][0],uv[i][1],draw.mix.to_float_bits()]);
    }
    draw.push(Primitive::RawTextureVertices { texture:region.texture.clone(),vertices });
}
