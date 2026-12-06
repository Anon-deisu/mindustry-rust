// Source: core/src/mindustry/game/MapObjectives.java
use crate::{
    TilePosition,
    arc::{graphics::Color, math::Vec2},
    content::ContentRegistry,
    ctype::ContentValue,
    logic::LMarkerControl,
    world::{BlockStore, BuildingRef},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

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
    #[serde(skip)]
    fetched_region: Option<crate::graphics::objective_marker_renderer::MarkerRegion> = None,
    color: Color = Color::WHITE,
});
marker_fields!(QuadMarker {
    #[serde(skip)] texture: TextureHolder = TextureHolder::default(),
    #[serde(skip)] fetched_region: Option<crate::graphics::objective_marker_renderer::MarkerRegion> = None,
    vertices: Vec<f32> = quad_vertices(), map_region: bool = true,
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
    Building(BuildingRef),
    /// setTexture retains other original objects even when the selected region is the error texture.
    Other(crate::logic::LogicObject),
    /// QuadMarker.setUv passes its own TextureHolder to setTexture on first use.
    SelfHolder,
    None,
}
impl TextureReference {
    pub fn from_logic(value: Option<crate::logic::LogicObject>) -> Self {
        use crate::logic::LogicObject;
        match value {
            Some(LogicObject::String(value)) => Self::String(String::from_utf16_lossy(&value)),
            Some(LogicObject::Item(reference)) => Self::Content(ContentValue::Item(reference)),
            Some(LogicObject::Liquid(reference)) => Self::Content(ContentValue::Liquid(reference)),
            Some(LogicObject::Status(reference)) => Self::Content(ContentValue::Status(reference)),
            Some(LogicObject::Block(reference)) => Self::Content(ContentValue::Block(reference)),
            Some(LogicObject::UnitType(reference)) => Self::Content(ContentValue::Unit(reference)),
            Some(LogicObject::Weather(reference)) => Self::Content(ContentValue::Weather(reference)),
            Some(LogicObject::TeamEntry(reference)) => Self::Content(ContentValue::TeamEntry(reference)),
            Some(LogicObject::Content { kind, id }) => Self::Content(ContentValue::Other(crate::ctype::ContentKey {
                content_type: crate::ctype::ContentType::from_ordinal(kind).unwrap(), id,
            })),
            Some(LogicObject::Building(reference)) => Self::Building(reference),
            Some(value) => Self::Other(value),
            None => Self::None,
        }
    }
    pub fn unlockable_content(&self) -> Option<&ContentValue> {
        use crate::ctype::ContentType;
        match self {
            Self::Content(content @ (ContentValue::Item(_) | ContentValue::Liquid(_) | ContentValue::Status(_) | ContentValue::Block(_) | ContentValue::Unit(_) | ContentValue::Weather(_) | ContentValue::TeamEntry(_))) => Some(content),
            Self::Content(content @ ContentValue::Other(key)) if matches!(key.content_type,
                ContentType::Sector | ContentType::Planet
            ) => Some(content),
            _ => None,
        }
    }
}

/// One original TextureHolder object shared by every retained reference.
#[derive(Clone, Debug)]
pub struct TextureHolder(Rc<RefCell<TextureHolderData>>);
#[derive(Debug)]
pub struct TextureHolderData {
    pub value: TextureReference,
}
impl Default for TextureHolder {
    fn default() -> Self {
        Self::new(TextureReference::String("white".into()))
    }
}
impl TextureHolder {
    fn new(value: TextureReference) -> Self {
        Self(Rc::new(RefCell::new(TextureHolderData { value })))
    }
    pub fn borrow(&self) -> Ref<'_, TextureHolderData> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, TextureHolderData> {
        self.0.borrow_mut()
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&BuildingRef) -> TilePosition) -> Result<Value, String> {
        let holder = self.borrow();
        Ok(match &holder.value {
            TextureReference::String(value) => serde_json::json!({"string": value}),
            TextureReference::Content(content) if holder.value.unlockable_content().is_some() => {
                let name = match content {
                    ContentValue::Item(reference) | ContentValue::Liquid(reference) | ContentValue::Status(reference) | ContentValue::Block(reference) | ContentValue::Unit(reference) | ContentValue::Weather(reference) | ContentValue::TeamEntry(reference) => reference.declared_name(),
                    ContentValue::Other(key) => registry
                        .name(key.content_type, key.id)
                        .ok_or("Unknown marker texture content")?,
                };
                serde_json::json!({"content": name})
            }
            TextureReference::Building(reference) => serde_json::json!({"building": position(reference)}),
            TextureReference::Content(_) | TextureReference::Other(_) | TextureReference::SelfHolder | TextureReference::None => serde_json::json!({}),
        })
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry, binding: &dyn Fn(TilePosition) -> Option<BuildingRef>) -> Result<Self, String> {
        let object = value.as_object().ok_or("TextureHolder must be an object")?;
        Ok(Self::new(if let Some(value) = object.get("string") {
                marker_json_string(value)?.map_or(TextureReference::None, TextureReference::String)
            } else if let Some(value) = object.get("content") {
                // ContentLoader.byName uses ObjectMap.get: null keys are rejected.
                let name = marker_json_string(value)?.ok_or("key cannot be null.")?;
                registry.by_name_value(&name).map_or(TextureReference::None, TextureReference::Content)
            } else if let Some(value) = object.get("building") {
                let position = marker_json_int(value)?;
                binding(position).map_or(TextureReference::None, TextureReference::Building)
            } else {
                TextureReference::String("white".into())
            }))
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
    /// The fixed MapObjectives markerNameToType registry, including its legacy aliases.
    pub fn constructor(name: &str) -> Option<fn() -> MarkerKind> {
        Some(match name {
            "shapeText" | "ShapeText" => || MarkerKind::ShapeText(ShapeTextMarker::default()),
            "point" | "Point" | "minimap" | "Minimap" => || MarkerKind::Point(PointMarker::default()),
            "shape" | "Shape" => || MarkerKind::Shape(ShapeMarker::default()),
            "text" | "Text" => || MarkerKind::Text(TextMarker::default()),
            "line" | "Line" => || MarkerKind::Line(LineMarker::default()),
            "texture" | "Texture" => || MarkerKind::Texture(TextureMarker::default()),
            "quad" | "Quad" => || MarkerKind::Quad(QuadMarker::default()),
            "light" | "Light" => || MarkerKind::Light(LightMarker::default()),
            _ => return None,
        })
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
                value.text = text;
                value.fetched_text = Some(if fetch {
                    fetch_text(&value.text)
                } else {
                    value.text.clone()
                });
            }
            MarkerKind::Text(value) => {
                value.text = text;
                value.fetched_text = Some(if fetch {
                    fetch_text(&value.text)
                } else {
                    value.text.clone()
                });
            }
            _ => {}
        }
    }
    pub fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&BuildingRef) -> TilePosition) -> Result<Value, String> {
        serde_json::to_value(self.serialized(registry, blocks, position)?).map_err(|error| error.to_string())
    }
    pub(crate) fn serialized(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &dyn Fn(&BuildingRef) -> TilePosition,
    ) -> Result<SerializedMarker<'_>, String> {
        let texture = match &self.kind {
            MarkerKind::Texture(value) => Some(&value.texture),
            MarkerKind::Quad(value) => Some(&value.texture),
            _ => None,
        };
        Ok(SerializedMarker {
            marker: self,
            texture: texture
                .map(|texture| texture.to_json(registry, blocks, position))
                .transpose()?,
        })
    }
    pub fn from_ubjson(
        mut value: crate::io::ubjson::UbjsonValue,
        registry: &ContentRegistry,
        binding: &dyn Fn(TilePosition) -> Option<BuildingRef>,
        textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>,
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
                    binding,
                )?;
            }
        }
        if let Some(texture_name) = texture_name {
            let name = marker_ubjson_string(&texture_name)?;
            marker.set_texture_string(name, textures).map_err(|error| error.to_string())?;
        }
        Ok(marker)
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry, binding: &dyn Fn(TilePosition) -> Option<BuildingRef>, textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>) -> Result<Self, String> {
        Self::from_ubjson(
            crate::io::ubjson::UbjsonValue::from_json(value.clone()),
            registry,
            binding,
            textures,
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

// The original JsonValue.asString/asInt conversions used by TextureHolder.read.
fn marker_json_string(value: &Value) -> Result<Option<String>, String> {
    marker_ubjson_string(&crate::io::ubjson::UbjsonValue::from_json(value.clone()))
}
fn marker_ubjson_string(value: &crate::io::ubjson::UbjsonValue) -> Result<Option<String>, String> {
    use crate::io::ubjson::UbjsonValue;
    match value {
        UbjsonValue::Null => Ok(None),
        UbjsonValue::String(value) => Ok(Some(value.clone())),
        UbjsonValue::Bool(value) => Ok(Some(value.to_string())),
        UbjsonValue::Integer(value) => Ok(Some(value.to_string())),
        UbjsonValue::Float(value) => Ok(Some(crate::arc::util::floating_decimal::double_to_java_string(*value))),
        _ => Err("Marker texture value cannot be converted to a string".into()),
    }
}
fn marker_json_int(value: &Value) -> Result<i32, String> {
    match value {
        Value::String(value) => value.parse::<i32>().map_err(|error| error.to_string()),
        Value::Bool(value) => Ok(i32::from(*value)),
        Value::Number(value) => Ok(if value.is_f64() { value.as_f64().unwrap() as i32 }
            else { value.as_i64().unwrap() as i32 }),
        _ => Err("Marker building position cannot be converted to an int".into()),
    }
}
