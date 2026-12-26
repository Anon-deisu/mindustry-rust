// Source: core/src/mindustry/game/MapObjectives.java
use crate::{
    TilePosition,
    arc::{graphics::Color, math::Vec2},
    content::ContentRegistry,
    ctype::ContentValue,
    logic::LMarkerControl,
    world::BlockStore,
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
