// Source: core/src/mindustry/game/MapObjectives.java
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    content::ContentRegistry,
    ctype::ContentValue,
    graphics::{
        draw::{DrawList, FontKind, Primitive, RawVertex, TextureBinding},
        Pal,
    },
    logic::LMarkerControl,
    world::{BlockStore, TILE_SIZE},
    TilePosition,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

macro_rules! marker_fields {
    ($name:ident { $($(#[$meta:meta])* $field:ident: $ty:ty = $value:expr),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $name { $($(#[$meta])* pub $field: $ty,)* }
        impl Default for $name { fn default() -> Self { Self { $($field: $value,)* } } }
    }
}
marker_fields!(MarkerCommon {
    world: i32 = 1,
    minimap: i32 = -1,
    light: i32 = -1,
    autoscale: bool = false,
    draw_layer: f32 = 120.0,
});
marker_fields!(ShapeTextMarker {
    pos: Vec2 = Vec2::default(), text: String = "frog".into(), font_size: f32 = 1.0, text_height: f32 = 7.0,
    flags: i8 = 3, text_align: i32 = 1, line_align: i32 = 1, radius: f32 = 6.0, rotation: f32 = 0.0,
    sides: i32 = 4, color: Color = Color::rgba8888(0xffd37fff), #[serde(skip)] fetched_text: Option<String> = None,
});
marker_fields!(PointMarker {
    pos: Vec2 = Vec2::default(),
    radius: f32 = 5.0,
    stroke: f32 = 11.0,
    color: Color = Color::rgba8888(0xf25555ff),
});
marker_fields!(ShapeMarker {
    pos: Vec2 = Vec2::default(),
    radius: f32 = 8.0,
    rotation: f32 = 0.0,
    stroke: f32 = 1.0,
    start_angle: f32 = 0.0,
    end_angle: f32 = 360.0,
    fill: bool = false,
    outline: bool = true,
    sides: i32 = 4,
    color: Color = Color::rgba8888(0xffd37fff),
});
marker_fields!(TextMarker {
    pos: Vec2 = Vec2::default(), text: String = "uwu".into(), font_size: f32 = 1.0,
    flags: i8 = 3, text_align: i32 = 1, line_align: i32 = 1, #[serde(skip)] fetched_text: Option<String> = None,
});
marker_fields!(LineMarker {
    pos: Vec2 = Vec2::default(),
    end_pos: Vec2 = Vec2::default(),
    stroke: f32 = 1.0,
    outline: bool = true,
    color1: Color = Color::rgba8888(0xffd37fff),
    color2: Color = Color::rgba8888(0xffd37fff),
});
marker_fields!(TextureMarker {
    pos: Vec2 = Vec2::default(),
    rotation: f32 = 0.0,
    width: f32 = 0.0,
    height: f32 = 0.0,
    #[serde(skip)]
    texture: TextureHolder = TextureHolder::default(),
    color: Color = Color::WHITE,
});
marker_fields!(QuadMarker {
    #[serde(skip)] texture: TextureHolder = TextureHolder::default(), vertices: Vec<f32> = quad_vertices(), map_region: bool = true,
});
marker_fields!(LightMarker {
    pos: Vec2 = Vec2::default(),
    radius: f32 = 5.0,
    color: Color = Color::rgba8888(0xffd37fff),
});

fn quad_vertices() -> Vec<f32> {
    let mut vertices = vec![0.0; 24];
    for index in 0..4 {
        vertices[index * 6 + 2] = Color::WHITE.to_float_bits();
    }
    vertices
}

#[derive(Clone, Debug)]
pub enum TextureReference {
    String(String),
    Content(ContentValue),
    Building(TilePosition),
    None,
}
#[derive(Clone, Debug)]
pub struct TextureHolder {
    pub value: TextureReference,
}
impl Default for TextureHolder {
    fn default() -> Self {
        Self {
            value: TextureReference::String("white".into()),
        }
    }
}
impl TextureHolder {
    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<Value, String> {
        Ok(match &self.value {
            TextureReference::String(value) => serde_json::json!({"string": value}),
            TextureReference::Content(content) => {
                let name = match content {
                    ContentValue::Block(reference) => blocks.resolve(reference).name.as_str(),
                    ContentValue::Other(key) => registry
                        .name(key.content_type, key.id)
                        .ok_or("Unknown marker texture content")?,
                };
                serde_json::json!({"content": name})
            }
            TextureReference::Building(position) => serde_json::json!({"building": position}),
            TextureReference::None => serde_json::json!({}),
        })
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        let object = value.as_object().ok_or("TextureHolder must be an object")?;
        Ok(Self {
            value: if let Some(value) = object.get("string") {
                TextureReference::String(
                    serde_json::from_value(value.clone()).map_err(|e| e.to_string())?,
                )
            } else if let Some(value) = object.get("content") {
                match registry.by_name_value(
                    value
                        .as_str()
                        .ok_or("TextureHolder.content must be a name")?,
                ) {
                    Some(key) => TextureReference::Content(key),
                    None => TextureReference::None,
                }
            } else if let Some(value) = object.get("building") {
                TextureReference::Building(
                    serde_json::from_value(value.clone()).map_err(|e| e.to_string())?,
                )
            } else {
                TextureReference::String("white".into())
            },
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "class")]
pub enum MarkerKind {
    #[serde(alias = "shapeText")]
    ShapeText(ShapeTextMarker),
    #[serde(alias = "point", alias = "Minimap", alias = "minimap")]
    Point(PointMarker),
    #[serde(alias = "shape")]
    Shape(ShapeMarker),
    #[serde(alias = "text")]
    Text(TextMarker),
    #[serde(alias = "line")]
    Line(LineMarker),
    #[serde(alias = "texture")]
    Texture(TextureMarker),
    #[serde(alias = "quad")]
    Quad(QuadMarker),
    #[serde(alias = "light")]
    Light(LightMarker),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ObjectiveMarker {
    #[serde(flatten)]
    pub common: MarkerCommon,
    #[serde(flatten)]
    pub kind: MarkerKind,
}

#[derive(Serialize)]
pub(crate) struct SerializedMarker<'a> {
    #[serde(flatten)]
    marker: &'a ObjectiveMarker,
    #[serde(skip_serializing_if = "Option::is_none")]
    texture: Option<Value>,
}

impl ObjectiveMarker {
    pub fn new(kind: MarkerKind) -> Self {
        Self {
            common: MarkerCommon::default(),
            kind,
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self.kind {
            MarkerKind::ShapeText(_) => "ShapeText",
            MarkerKind::Point(_) => "Point",
            MarkerKind::Shape(_) => "Shape",
            MarkerKind::Text(_) => "Text",
            MarkerKind::Line(_) => "Line",
            MarkerKind::Texture(_) => "Texture",
            MarkerKind::Quad(_) => "Quad",
            MarkerKind::Light(_) => "Light",
        }
    }
    pub fn position_mut(&mut self) -> Option<&mut Vec2> {
        match &mut self.kind {
            MarkerKind::ShapeText(value) => Some(&mut value.pos),
            MarkerKind::Point(value) => Some(&mut value.pos),
            MarkerKind::Shape(value) => Some(&mut value.pos),
            MarkerKind::Text(value) => Some(&mut value.pos),
            MarkerKind::Line(value) => Some(&mut value.pos),
            MarkerKind::Texture(value) => Some(&mut value.pos),
            MarkerKind::Light(value) => Some(&mut value.pos),
            MarkerKind::Quad(_) => None,
        }
    }
    pub fn texture_mut(&mut self) -> Option<&mut TextureHolder> {
        match &mut self.kind {
            MarkerKind::Texture(value) => Some(&mut value.texture),
            MarkerKind::Quad(value) => Some(&mut value.texture),
            _ => None,
        }
    }
    pub fn texture(&self) -> Option<&TextureReference> {
        match &self.kind {
            MarkerKind::Texture(value) => Some(&value.texture.value),
            MarkerKind::Quad(value) => Some(&value.texture.value),
            _ => None,
        }
    }
    pub fn set_text(&mut self, text: String, fetch: bool, fetch_text: impl FnOnce(&str) -> String) {
        match &mut self.kind {
            MarkerKind::ShapeText(value) => {
                value.fetched_text = Some(if fetch {
                    fetch_text(&text)
                } else {
                    text.clone()
                });
                value.text = text;
            }
            MarkerKind::Text(value) => {
                value.fetched_text = Some(if fetch {
                    fetch_text(&text)
                } else {
                    text.clone()
                });
                value.text = text;
            }
            _ => {}
        }
    }
    /// Submit the part of the marker that can be represented by the shared
    /// world draw list. Texture markers are limited to named atlas regions;
    /// Quad markers and dynamic texture holders need a renderer-owned texture
    /// resolver and are intentionally left for that backend.
    pub fn draw_world(&self, draw: &mut DrawList, scale_factor: f32, global_time: f32) {
        self.draw_world_with_resolver(
            draw,
            scale_factor,
            global_time,
            &mut |texture| match texture {
                TextureReference::String(name) => TextureBinding::Atlas(name.clone()),
                TextureReference::Content(content) => {
                    TextureBinding::Missing(format!("content {:?}", content.key()))
                }
                TextureReference::Building(position) => {
                    TextureBinding::Missing(format!("building {position:?}"))
                }
                TextureReference::None => TextureBinding::Missing("null texture".into()),
            },
        );
    }

    /// Draw a marker after the caller has supplied the live texture owner.
    /// This is the common path for world, light and minimap passes: content
    /// icons and building framebuffers are resolved by the renderer, while
    /// this type only translates marker geometry into DrawList primitives.
    pub fn draw_world_with_resolver(
        &self,
        draw: &mut DrawList,
        scale_factor: f32,
        global_time: f32,
        resolve_texture: &mut impl FnMut(&TextureReference) -> TextureBinding,
    ) {
        draw.z = self.common.draw_layer;
        match &self.kind {
            MarkerKind::ShapeText(value) => {
                marker_polyline(
                    draw,
                    marker_points(
                        value.pos.x,
                        value.pos.y,
                        value.sides,
                        (value.radius + 1.0) * scale_factor,
                        value.rotation,
                    ),
                    3.0 * scale_factor,
                    Pal::GRAY,
                );
                marker_polyline(
                    draw,
                    marker_points(
                        value.pos.x,
                        value.pos.y,
                        value.sides,
                        (value.radius + 1.0) * scale_factor,
                        value.rotation,
                    ),
                    scale_factor,
                    value.color,
                );
                if value.font_size != 0.0 {
                    let text = value.fetched_text.as_deref().unwrap_or(&value.text);
                    draw.color = Color::WHITE;
                    draw.text(
                        text,
                        [
                            value.pos.x,
                            value.pos.y + (value.radius + value.text_height) * scale_factor,
                        ],
                        0.25 * value.font_size * scale_factor,
                        0.0,
                        value.text_align | value.line_align,
                        marker_font(value.flags),
                    );
                }
            }
            MarkerKind::Point(value) => {
                let fin = 1.0 - (1.0 - (global_time / 100.0).rem_euclid(1.0)).powi(2);
                marker_polyline(
                    draw,
                    marker_points(
                        value.pos.x,
                        value.pos.y,
                        11 + (value.radius * TILE_SIZE * scale_factor * fin * 0.4) as i32,
                        value.radius * TILE_SIZE * scale_factor * fin,
                        0.0,
                    ),
                    (1.0 - fin) * value.stroke + 0.1,
                    value.color,
                );
            }
            MarkerKind::Shape(value) => {
                let sides = value.sides.max(3).min(200);
                if value.fill {
                    let (start, span) = if value.start_angle < value.end_angle {
                        (value.start_angle, value.end_angle - value.start_angle)
                    } else {
                        (value.end_angle, value.start_angle - value.end_angle)
                    };
                    let mut points = Vec::with_capacity((sides + 2) as usize);
                    points.push([value.pos.x, value.pos.y]);
                    for i in 0..=sides {
                        let angle = value.rotation + start + span * i as f32 / sides as f32;
                        points.push([
                            value.pos.x
                                + crate::arc::math::Mathf::cos_deg(angle)
                                    * value.radius
                                    * scale_factor,
                            value.pos.y
                                + crate::arc::math::Mathf::sin_deg(angle)
                                    * value.radius
                                    * scale_factor,
                        ]);
                    }
                    draw.color = value.color;
                    draw.push(Primitive::Polygon(points));
                } else if value.outline {
                    marker_arc(
                        draw,
                        value,
                        (value.stroke + 2.0) * scale_factor,
                        Pal::GRAY,
                        scale_factor,
                        value.radius + 1.0,
                    );
                    marker_arc(
                        draw,
                        value,
                        value.stroke * scale_factor,
                        value.color,
                        scale_factor,
                        value.radius + 1.0,
                    );
                } else {
                    marker_arc(
                        draw,
                        value,
                        value.stroke * scale_factor,
                        value.color,
                        scale_factor,
                        value.radius + 1.0,
                    );
                }
            }
            MarkerKind::Text(value) => {
                if value.font_size != 0.0 {
                    let text = value.fetched_text.as_deref().unwrap_or(&value.text);
                    draw.color = Color::WHITE;
                    draw.text(
                        text,
                        [value.pos.x, value.pos.y],
                        0.25 * value.font_size * scale_factor,
                        0.0,
                        value.text_align | value.line_align,
                        marker_font(value.flags),
                    );
                }
            }
            MarkerKind::Line(value) => {
                if value.outline {
                    draw.stroke = (value.stroke + 2.0) * scale_factor;
                    draw.color = Pal::GRAY;
                    draw.line(
                        [value.pos.x, value.pos.y],
                        [value.end_pos.x, value.end_pos.y],
                    );
                }
                draw.stroke = value.stroke * scale_factor;
                draw.color = value.color1;
                draw.line(
                    [value.pos.x, value.pos.y],
                    [value.end_pos.x, value.end_pos.y],
                );
            }
            MarkerKind::Texture(value) => {
                let width = if value.width == 0.0 {
                    16.0
                } else {
                    value.width
                };
                let height = if value.height == 0.0 {
                    16.0
                } else {
                    value.height
                };
                draw.color = value.color;
                draw_texture(
                    draw,
                    resolve_texture(&value.texture.value),
                    value.pos.x,
                    value.pos.y,
                    width * scale_factor,
                    height * scale_factor,
                    value.rotation,
                );
            }
            MarkerKind::Quad(value) => {
                let mut vertices = [RawVertex {
                    position: [0.0; 2],
                    color: Color::WHITE,
                    uv: [0.0; 2],
                    mix: Color::CLEAR,
                }; 4];
                for (index, vertex) in vertices.iter_mut().enumerate() {
                    let offset = index * 6;
                    vertex.position = [
                        value.vertices[offset] * scale_factor,
                        value.vertices[offset + 1] * scale_factor,
                    ];
                    vertex.color = packed_color(value.vertices[offset + 2]);
                    vertex.uv = [value.vertices[offset + 3], value.vertices[offset + 4]];
                    vertex.mix = packed_color(value.vertices[offset + 5]);
                }
                draw.raw_texture_quad(
                    resolve_texture(&value.texture.value),
                    vertices,
                    value.map_region,
                );
            }
            // LightMarker overrides drawLight in the source and has no world
            // geometry of its own.
            MarkerKind::Light(_) => {}
        }
        draw.reset();
    }
    /// Submit this marker to the light request stream. Point, line and light
    /// markers have native light requests; the remaining static marker kinds
    /// use their world geometry as the light pass, matching the source's
    /// ObjectiveMarker.drawLight default.
    pub fn draw_light(&self, draw: &mut DrawList, scale_factor: f32, global_time: f32) {
        self.draw_light_with_resolver(
            draw,
            scale_factor,
            global_time,
            &mut |texture| match texture {
                TextureReference::String(name) => TextureBinding::Atlas(name.clone()),
                TextureReference::Content(content) => {
                    TextureBinding::Missing(format!("content {:?}", content.key()))
                }
                TextureReference::Building(position) => {
                    TextureBinding::Missing(format!("building {position:?}"))
                }
                TextureReference::None => TextureBinding::Missing("null texture".into()),
            },
        );
    }
    pub fn draw_light_with_resolver(
        &self,
        draw: &mut DrawList,
        scale_factor: f32,
        global_time: f32,
        resolve_texture: &mut impl FnMut(&TextureReference) -> TextureBinding,
    ) {
        match &self.kind {
            MarkerKind::Point(value) => {
                draw.lights
                    .push(crate::graphics::light_renderer::LightRequest::Circle {
                        x: value.pos.x,
                        y: value.pos.y,
                        radius: value.radius * TILE_SIZE * scale_factor,
                        color: value.color,
                        opacity: value.color.a,
                        underwater: false,
                    })
            }
            MarkerKind::Line(value) => {
                draw.lights
                    .push(crate::graphics::light_renderer::LightRequest::Line {
                        x: value.pos.x,
                        y: value.pos.y,
                        x2: value.end_pos.x,
                        y2: value.end_pos.y,
                        stroke: value.stroke,
                        color: value.color1,
                        opacity: value.color1.a,
                        underwater: false,
                    })
            }
            MarkerKind::Light(value) => {
                draw.lights
                    .push(crate::graphics::light_renderer::LightRequest::Circle {
                        x: value.pos.x,
                        y: value.pos.y,
                        radius: value.radius * TILE_SIZE * scale_factor,
                        color: value.color,
                        opacity: value.color.a,
                        underwater: false,
                    })
            }
            MarkerKind::ShapeText(_) | MarkerKind::Shape(_) | MarkerKind::Text(_) => {
                self.draw_world_with_resolver(draw, scale_factor, global_time, resolve_texture)
            }
            MarkerKind::Texture(value) => {
                draw.z = self.common.draw_layer;
                let width = if value.width == 0.0 {
                    16.0
                } else {
                    value.width
                };
                let height = if value.height == 0.0 {
                    16.0
                } else {
                    value.height
                };
                draw.color = value.color;
                draw_texture(
                    draw,
                    resolve_texture(&value.texture.value),
                    value.pos.x,
                    value.pos.y,
                    width * scale_factor,
                    height * scale_factor,
                    value.rotation,
                );
            }
            MarkerKind::Quad(value) => {
                let mut vertices = [RawVertex {
                    position: [0.0; 2],
                    color: Color::WHITE,
                    uv: [0.0; 2],
                    mix: Color::CLEAR,
                }; 4];
                for (index, vertex) in vertices.iter_mut().enumerate() {
                    let offset = index * 6;
                    vertex.position = [
                        value.vertices[offset] * scale_factor,
                        value.vertices[offset + 1] * scale_factor,
                    ];
                    vertex.color = packed_color(value.vertices[offset + 2]);
                    vertex.uv = [value.vertices[offset + 3], value.vertices[offset + 4]];
                    vertex.mix = packed_color(value.vertices[offset + 5]);
                }
                draw.raw_texture_quad(
                    resolve_texture(&value.texture.value),
                    vertices,
                    value.map_region,
                );
            }
        }
    }
    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<Value, String> {
        serde_json::to_value(self.serialized(registry, blocks)?).map_err(|error| error.to_string())
    }
    pub(crate) fn serialized(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<SerializedMarker<'_>, String> {
        let texture = match &self.kind {
            MarkerKind::Texture(value) => Some(&value.texture),
            MarkerKind::Quad(value) => Some(&value.texture),
            _ => None,
        };
        Ok(SerializedMarker {
            marker: self,
            texture: texture
                .map(|texture| texture.to_json(registry, blocks))
                .transpose()?,
        })
    }
    pub fn from_ubjson(
        mut value: crate::io::ubjson::UbjsonValue,
        registry: &ContentRegistry,
    ) -> Result<Self, String> {
        use crate::io::ubjson::{self, UbjsonValue};
        let UbjsonValue::Object(fields) = &mut value else {
            return Err("ObjectiveMarker must be an object".into());
        };
        for (name, value) in fields.iter_mut() {
            if matches!(name.as_str(), "world" | "minimap" | "light") {
                // ObjectiveMarker.updateField preserves longValue indices and
                // converts every other Arc JsonValue through asBoolean().
                let visible = match value {
                    UbjsonValue::Integer(_) => continue,
                    UbjsonValue::Bool(value) => *value,
                    UbjsonValue::Float(value) => *value != 0.0,
                    UbjsonValue::String(value) => value.eq_ignore_ascii_case("true"),
                    _ => return Err(format!("Cannot convert {name} to boolean")),
                };
                *value = UbjsonValue::Integer(if visible { 1 } else { -1 });
            }
        }
        let texture = fields
            .iter()
            .find(|(name, _)| name == "texture")
            .map(|(_, value)| value.clone());
        let texture_name = fields
            .iter()
            .find(|(name, _)| name == "textureName")
            .map(|(_, value)| value.clone());
        let mut marker: Self = ubjson::deserialize(value).map_err(|error| error.to_string())?;
        if let Some(holder) = marker.texture_mut() {
            if let Some(texture) = texture {
                *holder = TextureHolder::from_json(
                    &texture.into_json().map_err(|error| error.to_string())?,
                    registry,
                )?;
            }
            if let Some(texture_name) = texture_name {
                let UbjsonValue::String(name) = texture_name else {
                    return Err("textureName must be a string".into());
                };
                holder.value = TextureReference::String(name);
            }
        }
        Ok(marker)
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        Self::from_ubjson(
            crate::io::ubjson::UbjsonValue::from_json(value.clone()),
            registry,
        )
    }
    /// Visibility commands are applied by MapMarkers so its indexed lists stay synchronized.
    pub fn control(&mut self, control: LMarkerControl, p1: f64, p2: f64, p3: f64) {
        use LMarkerControl::*;
        if !p1.is_nan() {
            match control {
                Autoscale => self.common.autoscale = enabled(p1),
                DrawLayer => self.common.draw_layer = p1 as f32,
                _ => {}
            }
        }
        if control == Pos {
            if let Some(pos) = self.position_mut() {
                if !p1.is_nan() {
                    pos.x = p1 as f32 * 8.0;
                }
                if !p2.is_nan() {
                    pos.y = p2 as f32 * 8.0;
                }
            }
        }
        match &mut self.kind {
            MarkerKind::ShapeText(value) => {
                if !p1.is_nan() {
                    match control {
                        FontSize => value.font_size = p1 as f32,
                        TextHeight => value.text_height = p1 as f32,
                        TextAlign => value.text_align = p1 as i32,
                        LineAlign => value.line_align = p1 as i32,
                        Outline => bitmask(&mut value.flags, 2, enabled(p1)),
                        LabelFlags => bitmask(&mut value.flags, 1, enabled(p1)),
                        Radius => value.radius = p1 as f32,
                        Rotation => value.rotation = p1 as f32,
                        Color => value.color = crate::arc::graphics::Color::from_double(p1),
                        Shape => value.sides = p1 as i32,
                        _ => {}
                    }
                }
                if !p2.is_nan() && control == LabelFlags {
                    bitmask(&mut value.flags, 2, enabled(p2));
                }
            }
            MarkerKind::Point(value) => {
                if !p1.is_nan() {
                    match control {
                        Radius => value.radius = p1 as f32,
                        Stroke => value.stroke = p1 as f32,
                        Color => value.color = crate::arc::graphics::Color::from_double(p1),
                        _ => {}
                    }
                }
            }
            MarkerKind::Shape(value) => {
                if !p1.is_nan() {
                    match control {
                        Radius => value.radius = p1 as f32,
                        Stroke => value.stroke = p1 as f32,
                        Outline => value.outline = enabled(p1),
                        Rotation => value.rotation = p1 as f32,
                        Color => value.color = crate::arc::graphics::Color::from_double(p1),
                        Shape => value.sides = p1 as i32,
                        Arc => value.start_angle = p1 as f32,
                        _ => {}
                    }
                }
                if !p2.is_nan() {
                    match control {
                        Shape => value.fill = enabled(p2),
                        Arc => value.end_angle = p2 as f32,
                        _ => {}
                    }
                }
                if !p3.is_nan() && control == Shape {
                    value.outline = enabled(p3);
                }
            }
            MarkerKind::Text(value) => {
                if !p1.is_nan() {
                    match control {
                        FontSize => value.font_size = p1 as f32,
                        TextAlign => value.text_align = p1 as i32,
                        LineAlign => value.line_align = p1 as i32,
                        Outline => bitmask(&mut value.flags, 2, enabled(p1)),
                        LabelFlags => bitmask(&mut value.flags, 1, enabled(p1)),
                        _ => {}
                    }
                }
                if !p2.is_nan() && control == LabelFlags {
                    bitmask(&mut value.flags, 2, enabled(p2));
                }
            }
            MarkerKind::Line(value) => {
                if !p1.is_nan() {
                    match control {
                        EndPos => value.end_pos.x = p1 as f32 * 8.0,
                        Stroke => value.stroke = p1 as f32,
                        Color => {
                            value.color1 = crate::arc::graphics::Color::from_double(p1);
                            value.color2 = value.color1;
                        }
                        Outline => value.outline = enabled(p1),
                        _ => {}
                    }
                }
                if !p2.is_nan() && control == EndPos {
                    value.end_pos.y = p2 as f32 * 8.0;
                }
                if !p1.is_nan() {
                    let position = match p1 as i32 {
                        0 => Some(&mut value.pos),
                        1 => Some(&mut value.end_pos),
                        _ => None,
                    };
                    if let Some(position) = position {
                        if control == Posi {
                            if !p2.is_nan() {
                                position.x = p2 as f32 * 8.0;
                            }
                            if !p3.is_nan() {
                                position.y = p3 as f32 * 8.0;
                            }
                        }
                    }
                    if control == Colori && !p2.is_nan() {
                        match p1 as i32 {
                            0 => value.color1 = crate::arc::graphics::Color::from_double(p2),
                            1 => value.color2 = crate::arc::graphics::Color::from_double(p2),
                            _ => {}
                        }
                    }
                }
            }
            MarkerKind::Texture(value) => {
                if !p1.is_nan() {
                    match control {
                        Rotation => value.rotation = p1 as f32,
                        TextureSize => value.width = p1 as f32 * 8.0,
                        Color => value.color = crate::arc::graphics::Color::from_double(p1),
                        _ => {}
                    }
                }
                if !p2.is_nan() && control == TextureSize {
                    value.height = p2 as f32 * 8.0;
                }
            }
            MarkerKind::Quad(value) => {
                if !p1.is_nan() {
                    match control {
                        Color => {
                            let color =
                                crate::arc::graphics::Color::from_double(p1).to_float_bits();
                            for i in 0..4 {
                                value.vertices[i * 6 + 2] = color;
                            }
                        }
                        Pos => value.vertices[0] = p1 as f32 * 8.0,
                        Posi => {
                            let i = p1 as i32;
                            if (0..4).contains(&i) {
                                if !p2.is_nan() {
                                    value.vertices[i as usize * 6] = p2 as f32 * 8.0;
                                }
                                if !p3.is_nan() {
                                    value.vertices[i as usize * 6 + 1] = p3 as f32 * 8.0;
                                }
                            }
                        }
                        Uvi => {
                            let i = p1 as i32;
                            if (0..4).contains(&i) {
                                let offset = i as usize * 6;
                                // Keep the controlled UV in its logical region
                                // space. RawTextureQuad maps it into the atlas
                                // region at submission, like QuadMarker.setUv.
                                if !p2.is_nan() {
                                    value.vertices[offset + 3] = Mathf::clamp(p2 as f32);
                                }
                                if !p3.is_nan() {
                                    value.vertices[offset + 4] = Mathf::clamp(p3 as f32);
                                }
                            }
                        }
                        Colori if !p2.is_nan() => {
                            let i = p1 as i32;
                            if (0..4).contains(&i) {
                                value.vertices[i as usize * 6 + 2] =
                                    crate::arc::graphics::Color::from_double(p2).to_float_bits();
                            }
                        }
                        _ => {}
                    }
                }
                // The source uses p1 here, including when p2 is the only defined argument.
                if !p2.is_nan() && control == Pos {
                    value.vertices[1] = p1 as f32 * 8.0;
                }
            }
            MarkerKind::Light(value) => {
                if !p1.is_nan() {
                    match control {
                        Radius => value.radius = p1 as f32,
                        Color => value.color = crate::arc::graphics::Color::from_double(p1),
                        _ => {}
                    }
                }
            }
        }
    }
}

fn marker_font(flags: i8) -> FontKind {
    if flags & 2 != 0 {
        FontKind::Outline
    } else {
        FontKind::Default
    }
}

fn packed_color(value: f32) -> Color {
    let mut color = Color::CLEAR;
    color.set_abgr8888(value);
    color
}

fn draw_texture(
    draw: &mut DrawList,
    binding: TextureBinding,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    rotation: f32,
) {
    match binding {
        TextureBinding::Atlas(name) => draw.sprite(name, x, y, width, height, rotation),
        TextureBinding::Standalone(path) => {
            let half_w = width * 0.5;
            let half_h = height * 0.5;
            let mut points = [
                [x - half_w, y - half_h],
                [x + half_w, y - half_h],
                [x + half_w, y + half_h],
                [x - half_w, y + half_h],
            ];
            let (sin, cos) = rotation.to_radians().sin_cos();
            for point in &mut points {
                let dx = point[0] - x;
                let dy = point[1] - y;
                *point = [x + dx * cos - dy * sin, y + dx * sin + dy * cos];
            }
            draw.raw_texture_quad(
                TextureBinding::Standalone(path),
                [
                    RawVertex {
                        position: points[0],
                        color: draw.color,
                        uv: [0.0, 0.0],
                        mix: draw.mix,
                    },
                    RawVertex {
                        position: points[1],
                        color: draw.color,
                        uv: [1.0, 0.0],
                        mix: draw.mix,
                    },
                    RawVertex {
                        position: points[2],
                        color: draw.color,
                        uv: [1.0, 1.0],
                        mix: draw.mix,
                    },
                    RawVertex {
                        position: points[3],
                        color: draw.color,
                        uv: [0.0, 1.0],
                        mix: draw.mix,
                    },
                ],
                false,
            );
        }
        TextureBinding::Missing(reason) => draw.raw_texture_quad(
            TextureBinding::Missing(reason),
            [
                RawVertex {
                    position: [x - width * 0.5, y - height * 0.5],
                    color: draw.color,
                    uv: [0.0, 0.0],
                    mix: draw.mix,
                },
                RawVertex {
                    position: [x + width * 0.5, y - height * 0.5],
                    color: draw.color,
                    uv: [1.0, 0.0],
                    mix: draw.mix,
                },
                RawVertex {
                    position: [x + width * 0.5, y + height * 0.5],
                    color: draw.color,
                    uv: [1.0, 1.0],
                    mix: draw.mix,
                },
                RawVertex {
                    position: [x - width * 0.5, y + height * 0.5],
                    color: draw.color,
                    uv: [0.0, 1.0],
                    mix: draw.mix,
                },
            ],
            false,
        ),
    }
}

fn marker_points(x: f32, y: f32, sides: i32, radius: f32, rotation: f32) -> Vec<[f32; 2]> {
    let sides = sides.clamp(3, 300);
    (0..sides)
        .map(|index| {
            let angle = rotation + 360.0 * index as f32 / sides as f32;
            [
                x + crate::arc::math::Mathf::cos_deg(angle) * radius,
                y + crate::arc::math::Mathf::sin_deg(angle) * radius,
            ]
        })
        .collect()
}

fn marker_polyline(draw: &mut DrawList, points: Vec<[f32; 2]>, stroke: f32, color: Color) {
    draw.stroke = stroke;
    draw.color = color;
    draw.push(Primitive::Polyline {
        points,
        stroke,
        closed: true,
    });
}

fn marker_arc(
    draw: &mut DrawList,
    marker: &ShapeMarker,
    stroke: f32,
    color: Color,
    scale_factor: f32,
    radius: f32,
) {
    let sides = marker.sides.max(3).min(200);
    let (start, span) = if marker.start_angle < marker.end_angle {
        (marker.start_angle, marker.end_angle - marker.start_angle)
    } else {
        (marker.end_angle, marker.start_angle - marker.end_angle)
    };
    let count = sides.max(1);
    let points = (0..=count)
        .map(|index| {
            let angle = marker.rotation + start + span * index as f32 / count as f32;
            [
                marker.pos.x + crate::arc::math::Mathf::cos_deg(angle) * radius * scale_factor,
                marker.pos.y + crate::arc::math::Mathf::sin_deg(angle) * radius * scale_factor,
            ]
        })
        .collect::<Vec<_>>();
    draw.stroke = stroke;
    draw.color = color;
    draw.push(Primitive::Polyline {
        points,
        stroke,
        closed: span.abs() >= 359.999,
    });
}

pub(crate) fn enabled(value: f64) -> bool {
    (value as f32).abs() > 0.000001
}
fn bitmask(flags: &mut i8, mask: i8, value: bool) {
    if value {
        *flags |= mask;
    } else {
        *flags &= !mask;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_uvi_updates_draw_submission_uvs() {
        let mut marker = ObjectiveMarker::new(MarkerKind::Quad(QuadMarker::default()));
        marker.control(LMarkerControl::Uvi, 2.0, 0.35, 0.8);
        marker.control(LMarkerControl::Uvi, 0.0, f64::NAN, 1.25);

        let mut draw = DrawList::new();
        marker.draw_world_with_resolver(&mut draw, 1.0, 0.0, &mut |_| {
            TextureBinding::Atlas("white".into())
        });
        let Primitive::RawTextureQuad {
            vertices,
            map_region,
            ..
        } = &draw.commands[0].primitive
        else {
            panic!("Quad marker must submit a textured quad");
        };
        assert!(*map_region);
        assert_eq!(vertices[2].uv, [0.35, 0.8]);
        assert_eq!(vertices[0].uv, [0.0, 1.0]);
    }
}
