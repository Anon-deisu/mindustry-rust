// Source: core/src/mindustry/game/MapObjectives.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java
use super::json_fields::{JsonField, is_unlockable};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    content::ContentRegistry,
    core::World,
    ctype::ContentValue,
    entities::comp::world_label_comp::{WorldLabel, WorldLabelDrawContext},
    graphics::{
        draw::{DrawList, FontKind, Primitive, RawVertex, TextureBinding},
        Pal,
    },
    io::{
        json_value::{as_int, as_string, field, float_json},
        ubjson::UbjsonValue,
    },
    logic::LMarkerControl,
    world::{BlockStore, BuildingRef, TILE_SIZE},
    TilePosition,
};
use serde::{Deserialize, Serialize, Serializer, ser::SerializeMap};
use serde_json::Value;

// Json.writeFields visits inherited fields first, comparing each field with
// a fresh prototype. Rust-only cached values are transient in both formats.
macro_rules! marker_fields {
    ($name:ident { $($(#[serde($attr:ident)])? $field:ident $([$key:literal])?: $ty:ty = $value:expr),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name {
            $($(#[serde($attr)])? $(#[serde(rename = $key)])? pub $field: $ty,)*
        }
        impl Default for $name {
            fn default() -> Self { Self { $($field: $value,)* } }
        }
        impl $name {
            fn write_fields<M: SerializeMap>(&self, map: &mut M, writer: &SerializedMarker<'_>) -> Result<(), M::Error> {
                let defaults = Self::default();
                $(marker_fields!(@write $($attr)?; map, writer, self, defaults, $field $(, $key)?);)*
                Ok(())
            }
        }
    };
    (@write skip; $map:ident, $writer:ident, $this:ident, $defaults:ident, texture) => {
        $map.serialize_entry("texture", &$writer.texture)?;
    };
    (@write skip; $map:ident, $writer:ident, $this:ident, $defaults:ident, $field:ident) => {};
    (@write ; $map:ident, $writer:ident, $this:ident, $defaults:ident, $field:ident $(, $key:literal)?) => {
        $this.$field.write_marker_field(
            &$defaults.$field, marker_fields!(@key $field $(, $key)?), $map, $writer.binary,
        )?;
    };
    (@key $field:ident, $key:literal) => { $key };
    (@key $field:ident) => { stringify!($field) };
}
marker_fields!(MarkerCommon {
    world: i32 = 1,
    minimap: i32 = -1,
    light: i32 = -1,
    autoscale: bool = false,
    draw_layer["drawLayer"]: f32 = 120.0,
});
marker_fields!(ShapeTextMarker {
    pos: Vec2 = Vec2::default(),
    text: String = "frog".into(),
    font_size["fontSize"]: f32 = 1.0,
    text_height["textHeight"]: f32 = 7.0,
    flags: i8 = 3,
    text_align["textAlign"]: i32 = 1,
    line_align["lineAlign"]: i32 = 1,
    radius: f32 = 6.0,
    rotation: f32 = 0.0,
    sides: i32 = 4,
    color: Color = Color::rgba8888(0xffd37fff),
    #[serde(skip)] fetched_text: Option<String> = None,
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
    start_angle["startAngle"]: f32 = 0.0,
    end_angle["endAngle"]: f32 = 360.0,
    fill: bool = false,
    outline: bool = true,
    sides: i32 = 4,
    color: Color = Color::rgba8888(0xffd37fff),
});
marker_fields!(TextMarker {
    pos: Vec2 = Vec2::default(),
    text: String = "uwu".into(),
    font_size["fontSize"]: f32 = 1.0,
    flags: i8 = 3,
    text_align["textAlign"]: i32 = 1,
    line_align["lineAlign"]: i32 = 1,
    #[serde(skip)] fetched_text: Option<String> = None,
});
marker_fields!(LineMarker {
    pos: Vec2 = Vec2::default(),
    end_pos["endPos"]: Vec2 = Vec2::default(),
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
    #[serde(skip)] texture: TextureHolder = TextureHolder::default(),
    color: Color = Color::WHITE,
});
marker_fields!(QuadMarker {
    #[serde(skip)] texture: TextureHolder = TextureHolder::default(),
    vertices: Vec<f32> = quad_vertices(),
    map_region["mapRegion"]: bool = true,
    #[serde(skip)] fetched_region: Option<QuadRegion> = None,
    #[serde(skip)] pending_uv: u8 = 0,
});

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadRegion {
    pub uv: [f32; 4],
    pub repeat: [bool; 2],
}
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
    Building(BuildingRef),
    /// Read before the enclosing map or clipboard has supplied its World.
    PendingBuilding(TilePosition),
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
#[derive(Serialize)]
#[serde(untagged)]
enum SerializedTexture<'a> {
    String { string: &'a str },
    Content { content: &'a str },
    Building { building: TilePosition },
    Empty {},
}

impl TextureHolder {
    fn serialized<'a>(
        &'a self,
        registry: &'a ContentRegistry,
        blocks: &'a BlockStore,
    ) -> Result<SerializedTexture<'a>, String> {
        Ok(match &self.value {
            TextureReference::String(string) => SerializedTexture::String { string },
            TextureReference::Content(content) if is_unlockable(content) => {
                let content = match content {
                    ContentValue::Block(reference) => blocks.resolve(reference).name.as_str(),
                    ContentValue::Other(key) => registry
                        .name(key.content_type, key.id)
                        .ok_or("Unknown marker texture content")?,
                };
                SerializedTexture::Content { content }
            }
            TextureReference::Building(reference) => SerializedTexture::Building {
                building: reference.pos(),
            },
            TextureReference::PendingBuilding(position) => SerializedTexture::Building {
                building: *position,
            },
            TextureReference::None | TextureReference::Content(_) => SerializedTexture::Empty {},
        })
    }
    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<Value, String> {
        serde_json::to_value(self.serialized(registry, blocks)?).map_err(|error| error.to_string())
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        let object = value.as_object().ok_or("TextureHolder must be an object")?;
        Ok(Self {
            value: if let Some(value) = field(object, "string") {
                as_string(value, "TextureHolder.string")?
                    .map(|text| TextureReference::String(text.into_owned()))
                    .unwrap_or(TextureReference::None)
            } else if let Some(value) = field(object, "content") {
                as_string(value, "TextureHolder.content")?
                    .as_deref()
                    .and_then(|name| registry.by_name_value(name))
                    .map_or(TextureReference::None, TextureReference::Content)
            } else if let Some(value) = field(object, "building") {
                TextureReference::PendingBuilding(as_int(value, "TextureHolder.building")?)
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

/// The same glyph metrics and live textures are used for all three channels.
pub struct MarkerDrawContext<'a> {
    pub global_time: f32,
    pub labels: WorldLabelDrawContext,
    pub measure: &'a dyn Fn(FontKind, &str, f32) -> [f32; 2],
    pub resolve_texture: &'a dyn Fn(&TextureReference) -> (TextureBinding, [f32; 2]),
}

pub(crate) struct SerializedMarker<'a> {
    marker: &'a ObjectiveMarker,
    texture: Option<SerializedTexture<'a>>,
    binary: bool,
}

impl Serialize for SerializedMarker<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        // registerLegacyMarker runs last and replaces Arc's reverse class tag.
        let name = match self.marker.kind {
            MarkerKind::Point(_) => "Minimap",
            _ => self.marker.type_name(),
        };
        map.serialize_entry("class", name)?;
        self.marker.common.write_fields(&mut map, self)?;
        match &self.marker.kind {
            MarkerKind::ShapeText(marker) => marker.write_fields(&mut map, self)?,
            MarkerKind::Point(marker) => marker.write_fields(&mut map, self)?,
            MarkerKind::Shape(marker) => marker.write_fields(&mut map, self)?,
            MarkerKind::Text(marker) => marker.write_fields(&mut map, self)?,
            MarkerKind::Line(marker) => marker.write_fields(&mut map, self)?,
            MarkerKind::Texture(marker) => marker.write_fields(&mut map, self)?,
            MarkerKind::Quad(marker) => marker.write_fields(&mut map, self)?,
            MarkerKind::Light(marker) => marker.write_fields(&mut map, self)?,
        }
        map.end()
    }
}

trait MarkerField: Serialize + PartialEq {
    fn write_marker_field<M: SerializeMap>(
        &self,
        default: &Self,
        key: &str,
        map: &mut M,
        _binary: bool,
    ) -> Result<(), M::Error> {
        if self != default {
            map.serialize_entry(key, self)?;
        }
        Ok(())
    }
}
impl MarkerField for i32 {}
impl MarkerField for i8 {}
impl MarkerField for String {}
impl MarkerField for bool {}
impl MarkerField for Color {}

impl MarkerField for f32 {
    fn write_marker_field<M: SerializeMap>(
        &self,
        default: &Self,
        key: &str,
        map: &mut M,
        binary: bool,
    ) -> Result<(), M::Error> {
        if self.to_bits() != default.to_bits() {
            if binary {
                map.serialize_entry(key, self)?;
            } else {
                map.serialize_entry(key, &float_json(*self))?;
            }
        }
        Ok(())
    }
}

impl MarkerField for Vec2 {
    fn write_marker_field<M: SerializeMap>(
        &self,
        default: &Self,
        key: &str,
        map: &mut M,
        binary: bool,
    ) -> Result<(), M::Error> {
        struct Position(Vec2, bool);
        impl Serialize for Position {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let mut map = serializer.serialize_map(None)?;
                self.0.x.write_marker_field(&0.0, "x", &mut map, self.1)?;
                self.0.y.write_marker_field(&0.0, "y", &mut map, self.1)?;
                map.end()
            }
        }
        if self != default {
            map.serialize_entry(key, &Position(*self, binary))?;
        }
        Ok(())
    }
}

impl MarkerField for Vec<f32> {
    fn write_marker_field<M: SerializeMap>(
        &self,
        default: &Self,
        key: &str,
        map: &mut M,
        binary: bool,
    ) -> Result<(), M::Error> {
        if self
            .iter()
            .map(|v| v.to_bits())
            .ne(default.iter().map(|v| v.to_bits()))
        {
            if binary {
                map.serialize_entry(key, self)?;
            } else {
                let vertices: Vec<_> = self.iter().copied().map(float_json).collect();
                map.serialize_entry(key, &vertices)?;
            }
        }
        Ok(())
    }
}

impl ObjectiveMarker {
    /// Java TextureHolder.read calls world.build once; subsequent replacements
    /// at this position are not the building originally used by this marker.
    pub fn bind_texture_building(&mut self, world: &World) {
        if let Some(holder) = self.texture_mut() {
            if let TextureReference::PendingBuilding(position) = holder.value {
                holder.value = world
                    .current_build_ref(position)
                    .map_or(TextureReference::None, TextureReference::Building);
            }
        }
    }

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
    /// Text is fetched on its first draw. setText(..., false) has already
    /// supplied the literal string and must not run icon or locale expansion.
    pub fn prepare_text(
        &mut self,
        locales: &crate::type_::MapLocales,
        locale: &str,
        mobile: bool,
        bundle: &crate::ui::Bundle,
        icons: &crate::ui::fonts::ContentIcons,
    ) {
        let (text, fetched) = match &mut self.kind {
            MarkerKind::ShapeText(value) => (&value.text, &mut value.fetched_text),
            MarkerKind::Text(value) if !Mathf::equal(value.font_size, 0.0) => {
                (&value.text, &mut value.fetched_text)
            }
            _ => return,
        };
        fetched.get_or_insert_with(|| {
            let Some(key) = text.strip_prefix('@') else {
                return crate::ui::format::format_icons(text, icons);
            };
            let mobile_key = format!("{key}.mobile");
            let property = if mobile && locales.contains_property(locale, &mobile_key) {
                mobile_key.as_str()
            } else if locales.contains_property(locale, key) {
                key
            } else if mobile && bundle.get(&mobile_key).is_some() {
                mobile_key.as_str()
            } else {
                key
            };
            let text = locales.get_with_bundle(locale, property, Some(bundle));
            crate::ui::format::format_icons(&text, icons)
        });
    }

    pub fn draw_world(&self, draw: &mut DrawList, scale_factor: f32, context: &MarkerDrawContext<'_>) {
        let layer = self.common.draw_layer;
        draw.z = layer;
        match &self.kind {
            MarkerKind::ShapeText(value) => {
                let sides = value.sides.min(300);
                let radius = (value.radius + 1.0) * scale_factor;
                for (stroke, color) in [(3.0, Pal::GRAY), (1.0, value.color)] {
                    draw.color = color;
                    marker_poly(
                        draw,
                        value.pos,
                        sides,
                        radius,
                        value.rotation,
                        value.rotation + 360.0,
                        stroke * scale_factor,
                    );
                }
                draw.reset();
                if !Mathf::equal(value.font_size, 0.0) {
                    WorldLabel::draw_at(
                        value.fetched_text.as_deref(),
                        value.pos.x,
                        value.pos.y + value.radius * scale_factor + value.text_height * scale_factor,
                        layer,
                        i32::from(value.flags),
                        value.font_size * scale_factor,
                        value.text_align,
                        value.line_align,
                        context.labels,
                        draw,
                        &mut |font, text, scale| (context.measure)(font, text, scale),
                    );
                }
            }
            MarkerKind::Point(value) => {
                let fin = 1.0 - (1.0 - (context.global_time / 100.0) % 1.0).powi(2);
                let radius = value.radius * TILE_SIZE * scale_factor * fin;
                draw.color = value.color;
                marker_poly(
                    draw,
                    value.pos,
                    11 + (radius * 0.4) as i32,
                    radius,
                    0.0,
                    360.0,
                    context.labels.ui_scale * ((1.0 - fin) * value.stroke + 0.1),
                );
            }
            MarkerKind::Shape(value) => {
                let sides = value.sides.min(200);
                if value.fill {
                    let start = value.start_angle.min(value.end_angle);
                    let fraction = (value.end_angle - value.start_angle).abs() / 360.0;
                    let steps = Mathf::ceil(sides as f32 * fraction);
                    let radius = value.radius * scale_factor;
                    let rotation = value.rotation + start;
                    let mut points = vec![[value.pos.x, value.pos.y]];
                    for i in 0..=steps {
                        let angle = i as f32 / steps as f32 * fraction * 360.0 + rotation;
                        points.push([
                            value.pos.x + Mathf::cos_deg(angle) * radius,
                            value.pos.y + Mathf::sin_deg(angle) * radius,
                        ]);
                    }
                    points.push([value.pos.x, value.pos.y]);
                    draw.color = value.color;
                    draw.push(Primitive::Polygon(points));
                } else {
                    let mut outline = |stroke, color| {
                        draw.color = color;
                        marker_poly(
                            draw,
                            value.pos,
                            sides,
                            (value.radius + 1.0) * scale_factor,
                            value.rotation + value.start_angle,
                            value.rotation + value.end_angle,
                            stroke * scale_factor,
                        );
                    };
                    if value.outline {
                        outline(value.stroke + 2.0, Pal::GRAY);
                    }
                    outline(value.stroke, value.color);
                }
            }
            MarkerKind::Text(value) => {
                if !Mathf::equal(value.font_size, 0.0) {
                    WorldLabel::draw_at(
                        value.fetched_text.as_deref(),
                        value.pos.x,
                        value.pos.y,
                        layer,
                        i32::from(value.flags),
                        value.font_size * scale_factor,
                        value.text_align,
                        value.line_align,
                        context.labels,
                        draw,
                        &mut |font, text, scale| (context.measure)(font, text, scale),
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
                draw.color = Color::WHITE;
                marker_line(draw, value, value.stroke * scale_factor);
            }
            MarkerKind::Texture(value) => {
                let (binding, size) = (context.resolve_texture)(&value.texture.value);
                let width = if Mathf::equal(value.width, 0.0) {
                    size[0] * draw.scale[0]
                } else {
                    value.width
                };
                let height = if Mathf::equal(value.height, 0.0) {
                    size[1] * draw.scale[1]
                } else {
                    value.height
                };
                draw.color = value.color;
                draw_texture(
                    draw,
                    binding,
                    value.pos.x,
                    value.pos.y,
                    width * scale_factor,
                    height * scale_factor,
                    value.rotation,
                );
            }
            MarkerKind::Quad(value) => {
                let (binding, _) = (context.resolve_texture)(&value.texture.value);
                value.draw(draw, binding);
            }
            MarkerKind::Light(_) => {}
        }
        draw.reset();
    }
    pub fn draw_light(&self, draw: &mut DrawList, scale_factor: f32, context: &MarkerDrawContext<'_>) {
        use crate::graphics::light_renderer::LightRequest;
        match &self.kind {
            MarkerKind::Point(PointMarker { pos, radius, color, .. })
            | MarkerKind::Light(LightMarker { pos, radius, color }) => {
                draw.lights.push(LightRequest::Circle {
                    x: pos.x,
                    y: pos.y,
                    radius: *radius * TILE_SIZE * scale_factor,
                    color: *color,
                    opacity: color.a,
                    underwater: false,
                });
            }
            MarkerKind::Line(value) => {
                draw.lights.push(LightRequest::Line {
                    x: value.pos.x,
                    y: value.pos.y,
                    x2: value.end_pos.x,
                    y2: value.end_pos.y,
                    stroke: value.stroke,
                    color: value.color1,
                    opacity: value.color1.a,
                    underwater: false,
                });
            }
            _ => self.draw_world(draw, scale_factor, context),
        }
    }
    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<Value, String> {
        serde_json::to_value(self.serialized(registry, blocks, false)?)
            .map_err(|error| error.to_string())
    }
    pub(crate) fn serialized<'a>(
        &'a self,
        registry: &'a ContentRegistry,
        blocks: &'a BlockStore,
        binary: bool,
    ) -> Result<SerializedMarker<'a>, String> {
        let texture = match &self.kind {
            MarkerKind::Texture(value) => Some(&value.texture),
            MarkerKind::Quad(value) => Some(&value.texture),
            _ => None,
        };
        Ok(SerializedMarker {
            marker: self,
            binary,
            texture: texture
                .map(|texture| texture.serialized(registry, blocks))
                .transpose()?,
        })
    }
    pub fn from_ubjson(
        mut value: crate::io::ubjson::UbjsonValue,
        registry: &ContentRegistry,
    ) -> Result<Self, String> {
        use crate::io::ubjson;
        let UbjsonValue::Object(fields) = &mut value else {
            return Err("ObjectiveMarker must be an object".into());
        };
        for (name, value) in fields.iter_mut() {
            read_marker_field(name, value)?;
        }
        let texture = fields
            .iter()
            .find(|(name, _)| name == "texture")
            .map(|(_, value)| value.clone());
        let texture_name = fields
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("textureName"))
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
                let texture_name = texture_name.into_json().map_err(|error| error.to_string())?;
                holder.value = as_string(&texture_name, "textureName")?
                    .map(|name| TextureReference::String(name.into_owned()))
                    .unwrap_or(TextureReference::None);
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
                                value.set_uv(i as usize, p2 as f32, p3 as f32);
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

// Json.readFields converts values to each declared type. Keep floating-point
// values in the UBJSON DOM so packed vertex colors never pass through JSON null.
fn read_marker_field(key: &str, value: &mut UbjsonValue) -> Result<(), String> {
    use UbjsonValue::*;
    let json = |v: &UbjsonValue| v.clone().into_json().map_err(|error| error.to_string());
    let float = |v: &mut UbjsonValue| -> Result<(), std::string::String> {
        if matches!(v, String(_)) {
            *v = Float(f64::from(f32::read(&json(v)?, key)?));
        }
        Ok(())
    };
    match key {
        "world" | "minimap" | "light" => {
            // ObjectiveMarker.updateField preserves longValue indices and
            // converts every other Arc JsonValue through asBoolean().
            let visible = match value {
                Integer(index) => {
                    *index = *index as i32 as i64;
                    return Ok(());
                }
                Bool(value) => *value,
                Float(value) => *value != 0.0,
                String(value) => value.eq_ignore_ascii_case("true"),
                _ => return Err(format!("Cannot convert {key} to boolean")),
            };
            *value = Integer(if visible { 1 } else { -1 });
        }
        "text" => {
            let text = as_string(&json(value)?, key)?.unwrap_or_default().into_owned();
            *value = String(text);
        }
        "drawLayer" | "radius" | "rotation" | "stroke" | "startAngle" | "endAngle"
        | "width" | "height" | "fontSize" | "textHeight" => float(value)?,
        "pos" | "endPos" | "color" | "color1" | "color2" => {
            if let Object(fields) = value {
                for (component, value) in fields {
                    if matches!(component.as_str(), "x" | "y" | "r" | "g" | "b" | "a") {
                        float(value)?;
                    }
                }
            }
        }
        "vertices" => {
            if let Array(vertices) = value {
                for vertex in vertices {
                    float(vertex)?;
                }
            }
        }
        "autoscale" | "outline" | "fill" | "mapRegion" => {
            *value = Bool(bool::read(&json(value)?, key)?);
        }
        "sides" | "textAlign" | "lineAlign" => {
            *value = Integer(i64::from(i32::read(&json(value)?, key)?));
        }
        "flags" => {
            let byte = match value {
                Integer(value) => *value as i8,
                Float(value) => *value as i32 as i8,
                String(text) => text.parse().map_err(|error| format!("flags: {error}"))?,
                _ => return Err("flags cannot be converted to byte".into()),
            };
            *value = Integer(i64::from(byte));
        }
        _ => {}
    }
    Ok(())
}

impl QuadMarker {
    fn set_uv(&mut self, vertex: usize, u: f32, v: f32) {
        for (axis, mut coordinate) in [u, v].into_iter().enumerate() {
            if coordinate.is_nan() {
                continue;
            }
            if let Some(region) = self.fetched_region {
                if !region.repeat[axis] {
                    coordinate = Mathf::clamp(coordinate);
                }
                if axis == 1 {
                    coordinate = 1.0 - coordinate;
                }
                coordinate = Mathf::map_unit(coordinate, region.uv[axis], region.uv[axis + 2]);
            } else {
                // Logic can set one component before the desktop has bound its
                // texture, including on a save whose other UVs are already raw.
                self.pending_uv |= 1 << (vertex * 2 + axis);
            }
            self.vertices[vertex * 6 + 3 + axis] = coordinate;
        }
    }

    /// QuadMarker.setTexture: convert normalized UVs once. A later texture
    /// change first unmaps the old region, preserving the same local corners.
    pub fn prepare_region(&mut self, region: QuadRegion) {
        if self.fetched_region == Some(region) {
            return;
        }
        let previous = self.fetched_region.replace(region);
        for vertex in 0..4 {
            let coordinates = [0, 1].map(|axis| {
                let value = self.vertices[vertex * 6 + 3 + axis];
                if let Some(old) = previous {
                    let (from, to) = (old.uv[axis], old.uv[axis + 2]);
                    let normalized = if Mathf::equal(from, to) {
                        value
                    } else {
                        (value - from) / (to - from)
                    };
                    if axis == 0 { normalized } else { 1.0 - normalized }
                } else if self.map_region || self.pending_uv & (1 << (vertex * 2 + axis)) != 0 {
                    value
                } else {
                    f32::NAN
                }
            });
            self.set_uv(vertex, coordinates[0], coordinates[1]);
        }
        self.map_region = false;
        self.pending_uv = 0;
    }

    fn draw(&self, draw: &mut DrawList, binding: TextureBinding) {
        // Draw.vert receives absolute world positions, not autoscaled offsets.
        let vertices = std::array::from_fn(|index| {
            let offset = index * 6;
            RawVertex {
                position: [self.vertices[offset], self.vertices[offset + 1]],
                color: packed_color(self.vertices[offset + 2]),
                uv: [self.vertices[offset + 3], self.vertices[offset + 4]],
                mix: packed_color(self.vertices[offset + 5]),
            }
        });
        draw.raw_texture_quad(binding, vertices, false);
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
    if let TextureBinding::Atlas(name) = binding {
        // The explicit-width Draw.rect overload does not multiply by xscl again.
        draw.scale = [1.0, 1.0];
        draw.sprite(name, x, y, width, height, rotation);
        return;
    }
    let (sin, cos) = (Mathf::sin_deg(rotation), Mathf::cos_deg(rotation));
    let vertices = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].map(|uv| {
        let dx = (uv[0] - 0.5) * width;
        let dy = (0.5 - uv[1]) * height;
        RawVertex {
            position: [x + dx * cos - dy * sin, y + dx * sin + dy * cos],
            color: draw.color,
            uv,
            mix: draw.mix,
        }
    });
    draw.raw_texture_quad(binding, vertices, false);
}
// Arc Lines.poly joins each pair of adjacent edges at the common radial
// boundary; a polyline with flat segment ends leaves visible gaps at corners.
fn marker_poly(
    draw: &mut DrawList,
    pos: Vec2,
    sides: i32,
    radius: f32,
    start: f32,
    end: f32,
    stroke: f32,
) {
    let space = (end - start) / sides as f32;
    let half_step = stroke / 2.0 / Mathf::cos_deg(space / 2.0);
    let (inner, outer) = (radius - half_step, radius + half_step);
    for i in 0..sides {
        let angle = space * i as f32 + start;
        let (c1, s1) = (Mathf::cos_deg(angle), Mathf::sin_deg(angle));
        let (c2, s2) = (Mathf::cos_deg(angle + space), Mathf::sin_deg(angle + space));
        draw.quad([
            [pos.x + inner * c1, pos.y + inner * s1],
            [pos.x + inner * c2, pos.y + inner * s2],
            [pos.x + outer * c2, pos.y + outer * s2],
            [pos.x + outer * c1, pos.y + outer * s1],
        ]);
    }
}

fn marker_line(draw: &mut DrawList, value: &LineMarker, stroke: f32) {
    let (x, y) = (value.pos.x, value.pos.y);
    let (x2, y2) = (value.end_pos.x, value.end_pos.y);
    let len = Mathf::len(x2 - x, y2 - y);
    let dx = (x2 - x) / len * (stroke / 2.0);
    let dy = (y2 - y) / len * (stroke / 2.0);
    draw.textured_quad(
        "white",
        [
            [x - dx - dy, y - dy + dx],
            [x - dx + dy, y - dy - dx],
            [x2 + dx + dy, y2 + dy - dx],
            [x2 + dx - dy, y2 + dy + dx],
        ],
        [value.color1, value.color1, value.color2, value.color2],
    );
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
        let MarkerKind::Quad(quad) = &mut marker.kind else { unreachable!() };
        quad.prepare_region(QuadRegion {
            uv: [0.0, 0.0, 1.0, 1.0],
            repeat: [false; 2],
        });
        quad.draw(&mut draw, TextureBinding::Atlas("white".into()));
        let Primitive::RawTextureQuad {
            vertices,
            map_region,
            ..
        } = &draw.commands[0].primitive
        else {
            panic!("Quad marker must submit a textured quad");
        };
        assert!(!*map_region);
        assert_eq!(vertices[2].uv, [0.35, 1.0 - 0.8]);
        assert_eq!(vertices[0].uv, [0.0, 0.0]);
    }
}
