// Source: core/src/mindustry/editor/MapObjectivesDialog.java and game/MapObjectives.java.
//! Public marker fields used by the objective editor's original field interpreters.
use crate::{
    arc::{graphics::Color, math::Vec2},
    game::objective_markers::{
        LightMarker, LineMarker, MarkerKind, ObjectiveMarker, PointMarker, QuadMarker, ShapeMarker,
        ShapeTextMarker, TextMarker, TextureHolder, TextureMarker, TextureReference,
    },
    world::TILE_SIZE,
};

pub const TYPE_NAMES: [&str; 8] = [
    "ShapeText",
    "Point",
    "Shape",
    "Text",
    "Line",
    "Texture",
    "Quad",
    "Light",
];

#[derive(Clone, Debug)]
pub enum MarkerValue {
    Bool(bool),
    Int(i32),
    Float(f32),
    Text(String),
    Color(Color),
}

#[derive(Clone, Debug)]
pub enum MarkerWidget {
    Bool,
    IndexBool,
    Int,
    Float { scale: f32 },
    Text { multiline: bool },
    Color,
    Alignment { hor: bool, ver: bool },
    LabelFlag,
}

#[derive(Clone, Debug)]
pub struct MarkerField {
    pub path: String,
    pub name: String,
    pub widget: MarkerWidget,
    /// The actual field value. Float widgets display this divided by their scale.
    pub value: MarkerValue,
}

impl MarkerField {
    fn new(path: &str, widget: MarkerWidget, value: MarkerValue) -> Self {
        Self {
            path: path.to_owned(),
            name: path.rsplit('.').next().unwrap().to_owned(),
            widget,
            value,
        }
    }
    fn float(path: &str, value: f32) -> Self {
        Self::scaled(path, value, 1.0)
    }
    fn scaled(path: &str, value: f32, scale: f32) -> Self {
        Self::new(
            path,
            MarkerWidget::Float { scale },
            MarkerValue::Float(value),
        )
    }
    fn int(path: &str, value: i32) -> Self {
        Self::new(path, MarkerWidget::Int, MarkerValue::Int(value))
    }
    fn boolean(path: &str, value: bool) -> Self {
        Self::new(path, MarkerWidget::Bool, MarkerValue::Bool(value))
    }
    fn color(path: &str, value: Color) -> Self {
        Self::new(path, MarkerWidget::Color, MarkerValue::Color(value))
    }
    fn text(path: &str, value: String, multiline: bool) -> Self {
        Self::new(
            path,
            MarkerWidget::Text { multiline },
            MarkerValue::Text(value),
        )
    }
    fn alignment(path: &str, value: i32, ver: bool) -> Self {
        Self::new(
            path,
            MarkerWidget::Alignment { hor: true, ver },
            MarkerValue::Int(value),
        )
    }
    fn flags(value: i8) -> Self {
        Self::new(
            "flags",
            MarkerWidget::LabelFlag,
            MarkerValue::Int(value as i32),
        )
    }
}

fn position(out: &mut Vec<MarkerField>, name: &str, value: Vec2) {
    out.push(MarkerField::scaled(
        &format!("{name}.x"),
        value.x,
        TILE_SIZE,
    ));
    out.push(MarkerField::scaled(
        &format!("{name}.y"),
        value.y,
        TILE_SIZE,
    ));
}

/// Arc Json.getFields walks superclass declarations before subclass declarations.
/// Only public fields reach the interpreter: drawLayer, mapRegion and caches do not.
/// Texture text is supplied by the real content/building context, like String.valueOf.
pub fn fields(
    marker: &ObjectiveMarker,
    texture_text: impl Fn(&TextureHolder) -> String,
) -> Vec<MarkerField> {
    let mut out = vec![
        MarkerField::new(
            "world",
            MarkerWidget::IndexBool,
            MarkerValue::Int(marker.common.world),
        ),
        MarkerField::new(
            "minimap",
            MarkerWidget::IndexBool,
            MarkerValue::Int(marker.common.minimap),
        ),
        MarkerField::new(
            "light",
            MarkerWidget::IndexBool,
            MarkerValue::Int(marker.common.light),
        ),
        MarkerField::boolean("autoscale", marker.common.autoscale),
    ];
    match &marker.kind {
        MarkerKind::ShapeText(value) => {
            position(&mut out, "pos", value.pos);
            out.extend([
                MarkerField::text("text", value.text.clone().unwrap_or_default(), true),
                MarkerField::float("fontSize", value.font_size),
                MarkerField::float("textHeight", value.text_height),
                MarkerField::flags(value.flags),
                MarkerField::alignment("textAlign", value.text_align, true),
                MarkerField::alignment("lineAlign", value.line_align, false),
                MarkerField::float("radius", value.radius),
                MarkerField::float("rotation", value.rotation),
                MarkerField::int("sides", value.sides),
                MarkerField::color("color", value.color),
            ]);
        }
        MarkerKind::Point(value) => {
            position(&mut out, "pos", value.pos);
            out.extend([
                MarkerField::float("radius", value.radius),
                MarkerField::float("stroke", value.stroke),
                MarkerField::color("color", value.color),
            ]);
        }
        MarkerKind::Shape(value) => {
            position(&mut out, "pos", value.pos);
            out.extend([
                MarkerField::float("radius", value.radius),
                MarkerField::float("rotation", value.rotation),
                MarkerField::float("stroke", value.stroke),
                MarkerField::float("startAngle", value.start_angle),
                MarkerField::float("endAngle", value.end_angle),
                MarkerField::boolean("fill", value.fill),
                MarkerField::boolean("outline", value.outline),
                MarkerField::int("sides", value.sides),
                MarkerField::color("color", value.color),
            ]);
        }
        MarkerKind::Text(value) => {
            position(&mut out, "pos", value.pos);
            out.extend([
                MarkerField::text("text", value.text.clone().unwrap_or_default(), true),
                MarkerField::float("fontSize", value.font_size),
                MarkerField::flags(value.flags),
                MarkerField::alignment("textAlign", value.text_align, true),
                MarkerField::alignment("lineAlign", value.line_align, false),
            ]);
        }
        MarkerKind::Line(value) => {
            position(&mut out, "pos", value.pos);
            position(&mut out, "endPos", value.end_pos);
            out.extend([
                MarkerField::float("stroke", value.stroke),
                MarkerField::boolean("outline", value.outline),
                MarkerField::color("color1", value.color1),
                MarkerField::color("color2", value.color2),
            ]);
        }
        MarkerKind::Texture(value) => {
            position(&mut out, "pos", value.pos);
            out.extend([
                MarkerField::float("rotation", value.rotation),
                // Unlike pos, the original width/height fields have no TilePos annotation.
                MarkerField::float("width", value.width),
                MarkerField::float("height", value.height),
                MarkerField::text("texture", texture_text(&value.texture), false),
                MarkerField::color("color", value.color),
            ]);
        }
        MarkerKind::Quad(value) => {
            out.push(MarkerField::text(
                "texture",
                texture_text(&value.texture),
                false,
            ));
            // The original Vertices interpreter has stride six but edits only x/y/color/u/v.
            for vertex in 0..value.vertices.len() / 6 {
                let base = vertex * 6;
                let mut color = Color::WHITE;
                color.set_abgr8888(value.vertices[base + 2]);
                out.extend([
                    MarkerField::scaled(
                        &format!("vertices.{vertex}.x"),
                        value.vertices[base],
                        TILE_SIZE,
                    ),
                    MarkerField::scaled(
                        &format!("vertices.{vertex}.y"),
                        value.vertices[base + 1],
                        TILE_SIZE,
                    ),
                    MarkerField::color(&format!("vertices.{vertex}.color"), color),
                    MarkerField::float(&format!("vertices.{vertex}.u"), value.vertices[base + 3]),
                    MarkerField::float(&format!("vertices.{vertex}.v"), value.vertices[base + 4]),
                ]);
            }
        }
        MarkerKind::Light(value) => {
            position(&mut out, "pos", value.pos);
            out.extend([
                MarkerField::float("radius", value.radius),
                MarkerField::color("color", value.color),
            ]);
        }
    }
    out
}

impl MarkerValue {
    fn boolean(self) -> bool {
        let Self::Bool(value) = self else {
            unreachable!()
        };
        value
    }
    fn int(self) -> i32 {
        let Self::Int(value) = self else {
            unreachable!()
        };
        value
    }
    fn float(self) -> f32 {
        let Self::Float(value) = self else {
            unreachable!()
        };
        value
    }
    fn text(self) -> String {
        let Self::Text(value) = self else {
            unreachable!()
        };
        value
    }
    fn color(self) -> Color {
        let Self::Color(value) = self else {
            unreachable!()
        };
        value
    }
}

/// Apply the value from a field returned by fields to that same marker object.
/// Numeric scale conversion belongs to the float interpreter, before this call.
pub fn set(marker: &mut ObjectiveMarker, path: &str, value: MarkerValue) {
    match path {
        "world" => {
            marker.common.world = value.int();
            return;
        }
        "minimap" => {
            marker.common.minimap = value.int();
            return;
        }
        "light" => {
            marker.common.light = value.int();
            return;
        }
        "autoscale" => {
            marker.common.autoscale = value.boolean();
            return;
        }
        "pos.x" => {
            marker.position_mut().unwrap().x = value.float();
            return;
        }
        "pos.y" => {
            marker.position_mut().unwrap().y = value.float();
            return;
        }
        _ => {}
    }
    match &mut marker.kind {
        MarkerKind::ShapeText(marker) => match path {
            "text" => marker.text = Some(value.text()),
            "fontSize" => marker.font_size = value.float(),
            "textHeight" => marker.text_height = value.float(),
            "flags" => marker.flags = value.int() as i8,
            "textAlign" => marker.text_align = value.int(),
            "lineAlign" => marker.line_align = value.int(),
            "radius" => marker.radius = value.float(),
            "rotation" => marker.rotation = value.float(),
            "sides" => marker.sides = value.int(),
            "color" => marker.color = value.color(),
            _ => unreachable!(),
        },
        MarkerKind::Point(marker) => match path {
            "radius" => marker.radius = value.float(),
            "stroke" => marker.stroke = value.float(),
            "color" => marker.color = value.color(),
            _ => unreachable!(),
        },
        MarkerKind::Shape(marker) => match path {
            "radius" => marker.radius = value.float(),
            "rotation" => marker.rotation = value.float(),
            "stroke" => marker.stroke = value.float(),
            "startAngle" => marker.start_angle = value.float(),
            "endAngle" => marker.end_angle = value.float(),
            "fill" => marker.fill = value.boolean(),
            "outline" => marker.outline = value.boolean(),
            "sides" => marker.sides = value.int(),
            "color" => marker.color = value.color(),
            _ => unreachable!(),
        },
        MarkerKind::Text(marker) => match path {
            "text" => marker.text = Some(value.text()),
            "fontSize" => marker.font_size = value.float(),
            "flags" => marker.flags = value.int() as i8,
            "textAlign" => marker.text_align = value.int(),
            "lineAlign" => marker.line_align = value.int(),
            _ => unreachable!(),
        },
        MarkerKind::Line(marker) => match path {
            "endPos.x" => marker.end_pos.x = value.float(),
            "endPos.y" => marker.end_pos.y = value.float(),
            "stroke" => marker.stroke = value.float(),
            "outline" => marker.outline = value.boolean(),
            "color1" => marker.color1 = value.color(),
            "color2" => marker.color2 = value.color(),
            _ => unreachable!(),
        },
        MarkerKind::Texture(marker) => match path {
            "rotation" => marker.rotation = value.float(),
            "width" => marker.width = value.float(),
            "height" => marker.height = value.float(),
            "texture" => marker.texture.borrow_mut().value = TextureReference::String(value.text()),
            "color" => marker.color = value.color(),
            _ => unreachable!(),
        },
        MarkerKind::Quad(marker) => {
            if path == "texture" {
                marker.texture.borrow_mut().value = TextureReference::String(value.text());
            } else {
                let (vertex, component) = path
                    .strip_prefix("vertices.")
                    .unwrap()
                    .split_once('.')
                    .unwrap();
                let base = vertex.parse::<usize>().unwrap() * 6;
                match component {
                    "x" => marker.vertices[base] = value.float(),
                    "y" => marker.vertices[base + 1] = value.float(),
                    "color" => marker.vertices[base + 2] = value.color().to_float_bits(),
                    "u" => marker.vertices[base + 3] = value.float(),
                    "v" => marker.vertices[base + 4] = value.float(),
                    _ => unreachable!(),
                }
            }
        }
        MarkerKind::Light(marker) => match path {
            "radius" => marker.radius = value.float(),
            "color" => marker.color = value.color(),
            _ => unreachable!(),
        },
    }
}

/// The original allMarkerTypes order, with the existing canonical constructors.
pub fn create(index: usize) -> ObjectiveMarker {
    ObjectiveMarker::new(match index {
        0 => MarkerKind::ShapeText(ShapeTextMarker::default()),
        1 => MarkerKind::Point(PointMarker::default()),
        2 => MarkerKind::Shape(ShapeMarker::default()),
        3 => MarkerKind::Text(TextMarker::default()),
        4 => MarkerKind::Line(LineMarker::default()),
        5 => MarkerKind::Texture(TextureMarker::default()),
        6 => MarkerKind::Quad(QuadMarker::default()),
        7 => MarkerKind::Light(LightMarker::default()),
        _ => unreachable!(),
    })
}
