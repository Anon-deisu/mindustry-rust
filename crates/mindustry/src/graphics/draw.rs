//! Rendering submission shared by the source-level graphics and scene ports.
//! Positions use Arc's bottom-left coordinate system; angles are degrees.
use crate::arc::graphics::Color;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    #[default]
    Normal,
    Additive,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontKind {
    #[default]
    Default,
    Outline,
    Icon,
    Tech,
    Monospace,
    Logic,
}

/// Arc Align bit values, retained for both horizontal and vertical placement.
pub mod align {
    pub const CENTER: i32 = 1;
    pub const TOP: i32 = 2;
    pub const BOTTOM: i32 = 4;
    pub const LEFT: i32 = 8;
    pub const RIGHT: i32 = 16;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Primitive {
    Quad([[f32; 2]; 4]),
    /// Per-vertex absolute colors, ordered bottom-left, bottom-right,
    /// top-right, top-left. The region supplies its full UV rectangle.
    TexturedQuad {
        region: String,
        points: [[f32; 2]; 4],
        colors: [Color; 4],
    },
    /// Shaders.BlockBuildShader: batch color tints the outline, alpha affects
    /// the whole image. Progress is the diamond reveal, not sprite opacity.
    BlockBuild {
        region: String,
        center: [f32; 2],
        size: [f32; 2],
        rotation: f32,
        progress: f32,
        time: f32,
        alpha: f32,
    },
    Polygon(Vec<[f32; 2]>),
    Polyline {
        points: Vec<[f32; 2]>,
        stroke: f32,
        closed: bool,
    },
    Sprite {
        region: String,
        center: [f32; 2],
        size: [f32; 2],
        /// Rotation origin measured from the lower-left unrotated corner.
        origin: [f32; 2],
        rotation: f32,
    },
    SpriteSlice {
        region: String,
        /// Pixel rectangle measured from the original region's top-left.
        crop: [f32; 4],
        center: [f32; 2],
        size: [f32; 2],
        rotation: f32,
    },
    NinePatch {
        region: String,
        rect: [f32; 4],
        scale: f32,
    },
    Text {
        text: String,
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        align: i32,
        font: FontKind,
    },
    TextWrapped {
        text: String,
        position: [f32; 2],
        width: f32,
        scale: f32,
        align: i32,
        font: FontKind,
    },
    PushClip([f32; 4]),
    PopClip,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawCommand {
    pub z: f32,
    pub color: Color,
    pub mix: Color,
    pub blend: BlendMode,
    pub primitive: Primitive,
}

#[derive(Clone, Debug)]
pub struct DrawList {
    pub commands: Vec<DrawCommand>,
    pub lights: Vec<super::light_renderer::LightRequest>,
    pub z: f32,
    pub color: Color,
    pub mix: Color,
    pub blend: BlendMode,
    pub stroke: f32,
    pub scale: [f32; 2],
}

impl Default for DrawList {
    fn default() -> Self {
        Self {
            commands: Vec::new(),
            lights: Vec::new(),
            z: 0.0,
            color: Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
            mix: Color::CLEAR,
            blend: BlendMode::Normal,
            stroke: 1.0,
            scale: [1.0, 1.0],
        }
    }
}

impl DrawList {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push(&mut self, primitive: Primitive) {
        self.commands.push(DrawCommand {
            z: self.z,
            color: self.color,
            mix: self.mix,
            blend: self.blend,
            primitive,
        });
    }
    pub fn reset(&mut self) {
        self.color = Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        self.stroke = 1.0;
        self.mix = Color::CLEAR;
        self.scale = [1.0, 1.0];
    }
    pub fn quad(&mut self, points: [[f32; 2]; 4]) {
        self.push(Primitive::Quad(points));
    }
    pub fn textured_quad(
        &mut self,
        region: impl Into<String>,
        points: [[f32; 2]; 4],
        colors: [Color; 4],
    ) {
        self.push(Primitive::TexturedQuad {
            region: region.into(),
            points,
            colors,
        });
    }
    pub fn block_build(
        &mut self,
        region: impl Into<String>,
        center: [f32; 2],
        size: [f32; 2],
        rotation: f32,
        progress: f32,
        time: f32,
        alpha: f32,
    ) {
        self.push(Primitive::BlockBuild {
            region: region.into(),
            center,
            size,
            rotation,
            progress,
            time,
            alpha,
        });
    }
    pub fn triangle(&mut self, points: [[f32; 2]; 3]) {
        self.push(Primitive::Polygon(points.to_vec()));
    }
    pub fn rect(&mut self, x: f32, y: f32, width: f32, height: f32) {
        self.quad([
            [x, y],
            [x + width, y],
            [x + width, y + height],
            [x, y + height],
        ]);
    }
    pub fn line(&mut self, from: [f32; 2], to: [f32; 2]) {
        self.push(Primitive::Polyline {
            points: vec![from, to],
            stroke: self.stroke,
            closed: false,
        });
    }
    pub fn sprite(
        &mut self,
        region: impl Into<String>,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        rotation: f32,
    ) {
        let size = [width * self.scale[0], height * self.scale[1]];
        self.push(Primitive::Sprite {
            region: region.into(),
            center: [x, y],
            size,
            origin: [size[0] / 2.0, size[1] / 2.0],
            rotation,
        });
    }
    pub fn nine_patch(&mut self, region: impl Into<String>, rect: [f32; 4], scale: f32) {
        self.push(Primitive::NinePatch {
            region: region.into(),
            rect,
            scale,
        });
    }
    pub fn sprite_slice(
        &mut self,
        region: impl Into<String>,
        crop: [f32; 4],
        center: [f32; 2],
        size: [f32; 2],
        rotation: f32,
    ) {
        self.push(Primitive::SpriteSlice {
            region: region.into(),
            crop,
            center,
            size,
            rotation,
        });
    }
    pub fn push_clip(&mut self, rect: [f32; 4]) {
        self.push(Primitive::PushClip(rect));
    }
    pub fn pop_clip(&mut self) {
        self.push(Primitive::PopClip);
    }
    pub fn text(
        &mut self,
        text: impl Into<String>,
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        align: i32,
        font: FontKind,
    ) {
        self.push(Primitive::Text {
            text: text.into(),
            position,
            scale,
            rotation,
            align,
            font,
        });
    }
    pub fn text_wrapped(
        &mut self,
        text: impl Into<String>,
        position: [f32; 2],
        width: f32,
        scale: f32,
        align: i32,
        font: FontKind,
    ) {
        self.push(Primitive::TextWrapped {
            text: text.into(),
            position,
            width,
            scale,
            align,
            font,
        });
    }
}

/// Texture metadata passed to Drawf helpers. Atlas lookup owns the UVs/page.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRegion {
    pub name: String,
    pub width: f32,
    pub height: f32,
    /// Arc Draw.scl: one image pixel is one quarter of a world unit.
    pub scale: f32,
}

impl TextureRegion {
    pub fn new(name: impl Into<String>, width: f32, height: f32) -> Self {
        Self {
            name: name.into(),
            width,
            height,
            scale: 0.25,
        }
    }
}

/// The actual atlas supplies source dimensions; renderers never guess sizes.
pub trait RegionSource {
    fn region(&self, name: &str) -> TextureRegion;
    fn has_region(&self, name: &str) -> bool;
}
