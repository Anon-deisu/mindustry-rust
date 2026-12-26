//! Rendering submission shared by the source-level graphics and scene ports.
//! Positions use Arc's bottom-left coordinate system; angles are degrees.
// Source: Arc/arc-core/src/arc/util/Align.java
use crate::arc::{graphics::Color, math::Mat};
use std::{cell::Cell, rc::Rc};

/// One original native GL texture allocation. Disposing any owner clears the
/// same handle observed by retained regions and already submitted vertices.
struct TextureAllocationState {
    handle: Cell<u32>,
    wrap: Cell<[bool; 2]>,
    release: Box<dyn Fn(u32)>,
}
#[derive(Clone)]
pub struct TextureAllocation(Rc<TextureAllocationState>);
impl TextureAllocation {
    pub fn new(handle: u32, release: impl Fn(u32) + 'static) -> Self {
        Self(Rc::new(TextureAllocationState {
            handle: Cell::new(handle), wrap: Cell::new([false; 2]), release: Box::new(release),
        }))
    }
    pub fn handle(&self) -> u32 { self.0.handle.get() }
    pub fn dispose(&self) {
        let handle = self.handle();
        if handle == 0 { return; }
        (self.0.release)(handle);
        self.0.handle.set(0);
    }
    pub fn disposed(&self) -> bool { self.handle() == 0 }
    pub fn wrap(&self) -> [bool; 2] { self.0.wrap.get() }
    pub fn set_wrap(&self, repeat: [bool; 2]) { self.0.wrap.set(repeat); }
}
impl std::fmt::Debug for TextureAllocation {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("TextureAllocation").field("handle", &self.handle())
            .field("wrap", &self.wrap()).finish()
    }
}
impl PartialEq for TextureAllocation {
    fn eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
}
impl Eq for TextureAllocation {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    #[default]
    Normal,
    Additive,
    /// FloorRenderer.underwaterBlend: RGB srcAlpha/oneMinusSrcAlpha,
    /// alpha dstAlpha/oneMinusSrcAlpha, preserving the liquid surface mask.
    Underwater,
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
    pub const TOP_LEFT: i32 = TOP | LEFT;
    pub const TOP_RIGHT: i32 = TOP | RIGHT;
    pub const BOTTOM_LEFT: i32 = BOTTOM | LEFT;
    pub const BOTTOM_RIGHT: i32 = BOTTOM | RIGHT;

    pub fn is_left(alignment: i32) -> bool {
        alignment & LEFT != 0
    }

    pub fn is_right(alignment: i32) -> bool {
        alignment & RIGHT != 0
    }

    pub fn is_top(alignment: i32) -> bool {
        alignment & TOP != 0
    }

    pub fn is_bottom(alignment: i32) -> bool {
        alignment & BOTTOM != 0
    }

    pub fn is_center_vertical(alignment: i32) -> bool {
        alignment & (TOP | BOTTOM) == 0
    }

    pub fn is_center_horizontal(alignment: i32) -> bool {
        alignment & (LEFT | RIGHT) == 0
    }

    pub fn to_string(alignment: i32) -> String {
        let vertical = if is_top(alignment) {
            "top"
        } else if is_bottom(alignment) {
            "bottom"
        } else {
            "center"
        };
        let horizontal = if is_left(alignment) {
            "left"
        } else if is_right(alignment) {
            "right"
        } else {
            "center"
        };
        format!("{vertical},{horizontal}")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Primitive {
    /// Original six-float SpriteBatch vertices, retaining one native allocation.
    RawTextureVertices { texture: TextureAllocation, vertices: Vec<f32> },
    /// A standalone Texture drawn by Draw.wrap, including repeating UVs.
    /// Unlike Sprite, this is not resolved through the sprite atlas.
    TextureSprite {
        texture_path: String,
        center: [f32; 2],
        size: [f32; 2],
        uv: [f32; 4],
        rotation: f32,
    },
    /// SurfaceShader's screen-space caustics blit. Camera coordinates remain
    /// in world units; the active framebuffer/viewport supplies the geometry.
    Caustics { camera: [f32; 4], time: f32 },
    /// ParticleRenderer point sprites. Each vertex is x, y, diameter, packed color.
    ParticlePoints { vertices: Vec<f32>, scaling: f32 },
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
    /// Shaders.UnitBuildShader: progress alpha and source sinusoidal scan tint.
    UnitBuild {
        region: String,
        center: [f32; 2],
        size: [f32; 2],
        rotation: f32,
        progress: f32,
        time: f32,
        color: Color,
    },
    /// Shaders.UnitArmorShader, using the current batch tint and original scan.
    UnitArmor {
        region: String,
        center: [f32; 2],
        size: [f32; 2],
        rotation: f32,
        progress: f32,
        time: f32,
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
        integer_positions: bool,
        markup: bool,
        /// Some preserves FontCache.setRotation's original alignment pivot.
        rotation_alignment: Option<i32>,
    },
    TextWrapped {
        text: String,
        position: [f32; 2],
        width: f32,
        scale: f32,
        align: i32,
        font: FontKind,
        integer_positions: bool,
        markup: bool,
    },
    /// Glyph bitmap: Fonts.getGlyph's native Drawable, or its TextureRegion
    /// displayed by an Image with Scaling.fit.
    GlyphDrawable {
        character: char,
        font: FontKind,
        bounds: [f32; 4],
        fit: bool,
    },
    /// EditorRenderer retained geometry, drawn between MapView scissor and overlays.
    EditorMap { draw: Rc<crate::editor::editor_renderer::EditorDraw>, transform: Mat },
    /// Prepared Minimap actor: texture, entities, fog, then mutable marker continuation.
    Minimap { submission: usize },
    PushClip([f32; 4]),
    PopClip,
}

/// Shared bitmap geometry for native drawing and effect bounds. Image.layout
/// truncates its local centered offsets, whereas Fonts.getGlyph truncates the
/// absolute lower-left bitmap position. The captured parent transform is applied
/// only after this local geometry is computed.
pub fn glyph_drawable_rect(bounds: [f32; 4], min_size: [f32; 2], fit: bool) -> [f32; 4] {
    let [width, height] = min_size;
    if fit {
        // Arc Scaling.fit chooses which dimension limits the aspect-preserving size.
        let scale = if bounds[3] / bounds[2] > height / width {
            bounds[2] / width
        } else {
            bounds[3] / height
        };
        let image_width = width * scale;
        let image_height = height * scale;
        [
            bounds[0] + (bounds[2] / 2.0 - image_width / 2.0) as i32 as f32,
            bounds[1] + (bounds[3] / 2.0 - image_height / 2.0) as i32 as f32,
            image_width,
            image_height,
        ]
    } else {
        [
            (bounds[0] + bounds[2] / 2.0 - width / 2.0) as i32 as f32,
            (bounds[1] + bounds[3] / 2.0 - height / 2.0) as i32 as f32,
            width,
            height,
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawCommand {
    pub z: f32,
    pub color: Color,
    pub mix: Color,
    pub blend: BlendMode,
    /// BorderImage.forceNearest applies only to this sprite's texture draw.
    pub force_nearest: bool,
    /// Batch transform captured at submission, independent of Z sort order.
    pub transform: Mat,
    pub primitive: Primitive,
}

/// Operations whose actual consumer borrows the current world frame. They are
/// not ordinary batch primitives, and retain their original submission boundary.
#[derive(Clone, Debug)]
pub enum WorldDrawKind {
    Floor { view: [f32; 4], process_changes: bool, ignore_walls: bool },
    FloorWalls { view: [f32; 4] },
    WeatherLayer {
        state: crate::entities::entity_pool::EntityHandle,
        layer: crate::type_::weather::render::WeatherDrawLayer,
    },
    BuildingCacheLayer { layer: usize },
    BlockMask { kind: super::block_shadow::BlockMaskKind, view: [f32; 4] },
    LogicDisplay(DisplayPass),
}

/// LogicDisplay schedules buffer creation and command execution at the building's
/// Z. A tileable display samples its root later, below the separate frame.
#[derive(Clone, Debug)]
pub enum DisplayPass {
    Ensure(crate::world::BuildingRef),
    Process(crate::world::BuildingRef),
    Screen { member: crate::world::BuildingRef, full: bool, scale: [f32; 2] },
}
#[derive(Clone, Debug)]
pub struct WorldDrawRequest {
    pub command_index: usize,
    pub z: f32,
    pub color: Color,
    pub mix: Color,
    pub blend: BlendMode,
    pub transform: Mat,
    pub kind: WorldDrawKind,
}

/// Deferred Drawf.underwater bodies retain the original allocation, not a draw
/// snapshot. FloorRenderer replays every body once for each visible liquid layer.
#[derive(Clone, Debug)]
pub enum UnderwaterDraw {
    Bullet(crate::entities::entity_pool::EntityHandle),
}

/// Draw.zTransform source mapping, applied when a draw is submitted, while
/// DrawList.z remains the untransformed value returned by Draw.z().
#[derive(Clone, Copy, Debug)]
pub enum ZTransform {
    BuildPayload { base_z: f32 },
}
impl ZTransform {
    fn apply(self, z: f32) -> f32 {
        match self {
            Self::BuildPayload { base_z } => {
                if z >= super::Layer::FLYING_UNIT_LOW + 1.0 {
                    z
                } else {
                    0.0011
                        + (((z - base_z) / 100.0).clamp(-0.0009, 0.9) + base_z)
                            .min(super::Layer::FLYING_UNIT_LOW - 1.0)
                }
            }
        }
    }
}

/// BuilderComp.drawBuilding's UI-dependent plan passes retain the original unit
/// and submission transform until the client supplies its live input plans.
#[derive(Clone, Debug)]
pub struct BuilderPlanDraw {
    pub unit: crate::entities::unit_ref::UnitRef,
    pub command_index: usize,
    transform: Mat,
    z_transform: Option<ZTransform>,
}

#[derive(Clone, Debug)]
pub struct PayloadDrawState {
    z: f32,
    color: Color,
    mix: Color,
    blend: BlendMode,
    stroke: f32,
    scale: [f32; 2],
    transform: Mat,
    z_transform: Option<ZTransform>,
    text_integer_positions: bool,
    text_markup: bool,
}
impl PayloadDrawState {
    pub fn capture(draw: &DrawList) -> Self {
        Self {
            z: draw.z, color: draw.color, mix: draw.mix, blend: draw.blend,
            stroke: draw.stroke, scale: draw.scale, transform: draw.transform,
            z_transform: draw.z_transform,
            text_integer_positions: draw.text_integer_positions,
            text_markup: draw.text_markup,
        }
    }
    pub fn draw_list(&self) -> DrawList {
        let mut draw = DrawList::new();
        self.apply(&mut draw);
        draw
    }
    pub fn apply(&self, draw: &mut DrawList) {
        draw.z = self.z;
        draw.color = self.color;
        draw.mix = self.mix;
        draw.blend = self.blend;
        draw.stroke = self.stroke;
        draw.scale = self.scale;
        draw.transform = self.transform;
        draw.z_transform = self.z_transform;
        draw.text_integer_positions = self.text_integer_positions;
        draw.text_markup = self.text_markup;
    }
}
#[derive(Clone, Debug)]
pub struct PayloadTransferDraw {
    pub data: std::rc::Rc<crate::world::blocks::payloads::payload_mass_driver::PayloadMassDriverData>,
    pub progress: f32,
    pub rotation: f32,
    pub command_index: usize,
    pub state: PayloadDrawState,
}
#[derive(Clone, Debug)]
pub struct PayloadReferenceDraw {
    pub payload: crate::world::blocks::payloads::PayloadRef,
    pub transform: crate::world::blocks::payloads::render::PayloadTransform,
    pub draw_body: bool,
    pub command_index: usize,
    pub state: PayloadDrawState,
}
#[derive(Clone, Debug)]
pub struct PayloadHolderDraw {
    pub building: crate::world::BuildingRef,
    pub command_index: usize,
    pub state: PayloadDrawState,
}
impl BuilderPlanDraw {
    pub fn draw_list(&self) -> DrawList {
        let mut draw = DrawList::new();
        draw.transform = self.transform;
        draw.z_transform = self.z_transform;
        draw
    }
}

#[derive(Clone, Debug)]
pub struct DrawList {
    pub commands: Vec<DrawCommand>,
    pub world_requests: Vec<WorldDrawRequest>,
    pub underwater_draw: Vec<UnderwaterDraw>,
    pub lights: Vec<super::light_renderer::LightRequest>,
    pub builder_plans: Vec<BuilderPlanDraw>,
    pub payload_transfers: Vec<PayloadTransferDraw>,
    pub payload_holders: Vec<PayloadHolderDraw>,
    pub payload_references: Vec<PayloadReferenceDraw>,
    pub z: f32,
    pub color: Color,
    pub mix: Color,
    pub blend: BlendMode,
    pub stroke: f32,
    pub scale: [f32; 2],
    pub transform: Mat,
    /// UI.loadSync enables integer glyph geometry; world font helpers opt out.
    pub text_integer_positions: bool,
    pub text_markup: bool,
    transform_stack: Vec<Mat>,
    z_transform: Option<ZTransform>,
}

impl Default for DrawList {
    fn default() -> Self {
        Self {
            commands: Vec::new(),
            world_requests: Vec::new(),
            underwater_draw: Vec::new(),
            lights: Vec::new(),
            builder_plans: Vec::new(),
            payload_transfers: Vec::new(),
            payload_holders: Vec::new(),
            payload_references: Vec::new(),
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
            transform: Mat::new(),
            text_integer_positions: true,
            text_markup: true,
            transform_stack: Vec::new(),
            z_transform: None,
        }
    }
}

impl DrawList {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push(&mut self, primitive: Primitive) {
        self.commands.push(DrawCommand {
            z: self
                .z_transform
                .map_or(self.z, |transform| transform.apply(self.z)),
            color: self.color,
            mix: self.mix,
            blend: self.blend,
            force_nearest: false,
            transform: self.transform,
            primitive,
        });
    }
    pub fn defer_world(&mut self, kind: WorldDrawKind) {
        self.world_requests.push(WorldDrawRequest {
            command_index: self.commands.len(),
            z: self.z_transform.map_or(self.z, |transform| transform.apply(self.z)),
            color: self.color, mix: self.mix, blend: self.blend,
            transform: self.transform, kind,
        });
    }
    /// Insertion happens after already-submitted requests at this exact boundary.
    pub fn insert_commands(&mut self, index: usize, commands: Vec<DrawCommand>) {
        let count = commands.len();
        for request in &mut self.world_requests {
            if request.command_index > index { request.command_index += count; }
        }
        self.commands.splice(index..index, commands);
    }
    pub fn insert_command(&mut self, index: usize, command: DrawCommand) {
        self.insert_commands(index, vec![command]);
    }
    pub fn set_z_transform(&mut self, transform: Option<ZTransform>) {
        self.z_transform = transform;
    }
    pub fn defer_builder_plan(&mut self, unit: &crate::entities::unit_ref::UnitRef) {
        self.builder_plans.push(BuilderPlanDraw {
            unit: unit.clone(),
            command_index: self.commands.len(),
            transform: self.transform,
            z_transform: self.z_transform,
        });
    }
    pub fn defer_payload(
        &mut self,
        payload: &crate::world::blocks::payloads::PayloadRef,
        transform: crate::world::blocks::payloads::render::PayloadTransform,
        draw_body: bool,
    ) {
        self.payload_references.push(PayloadReferenceDraw {
            payload: payload.clone(), transform, draw_body,
            command_index: self.commands.len(), state: PayloadDrawState::capture(self),
        });
    }
    pub fn defer_payload_transfer(
        &mut self,
        data: std::rc::Rc<crate::world::blocks::payloads::payload_mass_driver::PayloadMassDriverData>,
        progress: f32,
        rotation: f32,
    ) {
        self.payload_transfers.push(PayloadTransferDraw {
            data, progress, rotation, command_index: self.commands.len(),
            state: PayloadDrawState::capture(self),
        });
    }
    pub fn defer_payload_holder(&mut self, building: &crate::world::BuildingRef) {
        self.payload_holders.push(PayloadHolderDraw {
            building: building.clone(), command_index: self.commands.len(),
            state: PayloadDrawState::capture(self),
        });
    }
    /// Inserts a synchronous mutable draw at its original read-only submission
    /// position, including the nested builder passes and generated lights.
    pub fn insert_submission(&mut self, index: usize, mut submission: DrawList) -> usize {
        let count = submission.commands.len();
        for request in &mut self.builder_plans {
            // Existing markers at this exact boundary were submitted before
            // the synchronous payload request and remain before its commands.
            if request.command_index > index { request.command_index += count; }
        }
        for request in &mut submission.builder_plans {
            request.command_index += index;
        }
        self.builder_plans.append(&mut submission.builder_plans);
        self.builder_plans.sort_by_key(|request| request.command_index);
        for request in &mut self.payload_references {
            if request.command_index > index { request.command_index += count; }
        }
        for request in &mut submission.payload_references { request.command_index += index; }
        self.payload_references.append(&mut submission.payload_references);
        self.payload_references.sort_by_key(|request| request.command_index);
        self.lights.append(&mut submission.lights);
        self.underwater_draw.append(&mut submission.underwater_draw);
        for request in &mut submission.world_requests { request.command_index += index; }
        self.insert_commands(index, submission.commands);
        self.world_requests.append(&mut submission.world_requests);
        self.world_requests.sort_by_key(|request| request.command_index);
        count
    }
    /// Group.applyTransform composes the parent's transform with its local
    /// affine transform. Commands keep that matrix when later sorted by Z.
    pub fn push_transform(&mut self, local: Mat) {
        self.transform_stack.push(self.transform);
        self.transform.mul(&local);
    }
    pub fn pop_transform(&mut self) {
        self.transform = self.transform_stack.pop().unwrap();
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
    pub fn sprite_nearest(
        &mut self,
        region: impl Into<String>,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        rotation: f32,
    ) {
        self.sprite(region, x, y, width, height, rotation);
        self.commands.last_mut().unwrap().force_nearest = true;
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
    pub fn glyph_drawable(&mut self, character: char, font: FontKind, bounds: [f32; 4]) {
        self.push(Primitive::GlyphDrawable {
            character,
            font,
            bounds,
            fit: false,
        });
    }
    /// Icon.getRegion displayed as an Image with Scaling.fit and center alignment.
    pub fn glyph_region_fit(&mut self, character: char, font: FontKind, bounds: [f32; 4]) {
        self.push(Primitive::GlyphDrawable {
            character,
            font,
            bounds,
            fit: true,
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
        self.text_with_rotation_alignment(text, position, scale, rotation, align, font, None);
    }
    pub fn text_with_rotation_alignment(
        &mut self,
        text: impl Into<String>,
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        align: i32,
        font: FontKind,
        rotation_alignment: Option<i32>,
    ) {
        self.push(Primitive::Text {
            text: text.into(),
            position,
            scale,
            rotation,
            align,
            font,
            integer_positions: self.text_integer_positions,
            markup: self.text_markup,
            rotation_alignment,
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
            integer_positions: self.text_integer_positions,
            markup: self.text_markup,
        });
    }
}

/// Atlas object identity is independent of its name and pixel contents.
/// Clones retain identity; a new region allocation receives a fresh identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RegionIdentity(u64);
impl RegionIdentity {
    pub fn fresh() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

/// Native data of this exact TextureRegion, not a later lookup of its name.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeRegion {
    pub texture: TextureAllocation,
    pub uv: [f32; 4],
}

/// Texture metadata passed to Drawf helpers. Atlas lookup owns the UVs/page.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRegion {
    pub native: Option<NativeRegion>,
    pub identity: RegionIdentity,
    pub name: String,
    pub width: f32,
    pub height: f32,
    /// Arc Draw.scl: one image pixel is one quarter of a world unit.
    pub scale: f32,
}

impl TextureRegion {
    pub fn new(name: impl Into<String>, width: f32, height: f32) -> Self {
        Self::with_identity(name, width, height, RegionIdentity::fresh())
    }
    pub fn with_identity(
        name: impl Into<String>,
        width: f32,
        height: f32,
        identity: RegionIdentity,
    ) -> Self {
        Self {
            native: None,
            identity,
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
    /// Arc TextureAtlas.isFound compares the object with the atlas error region.
    fn is_found(&self, region: &TextureRegion) -> bool;
}
