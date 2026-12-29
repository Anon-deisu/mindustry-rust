//! Rendering submission shared by the source-level graphics and scene ports.
//! Positions use Arc's bottom-left coordinate system; angles are degrees.
use crate::arc::{graphics::Color, math::Mat};
use crate::entities::part::PartEffect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    #[default]
    Normal,
    Additive,
    /// Arc's underwater blend: source alpha controls color while destination
    /// alpha caps the resulting coverage.  FloorRenderer applies this while
    /// replaying a queued object over each liquid cache layer.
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

/// The texture owner used by a raw vertex submission.  Atlas regions carry
/// their page and UV allocation in the desktop renderer; standalone bindings
/// refer to an already loaded Texture object and never become atlas entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextureBinding {
    Atlas(String),
    Standalone(String),
    /// A marker resolver could not produce a real texture object.  Keeping the
    /// command in the stream makes the renderer report the exact missing
    /// binding instead of drawing an error sprite or silently dropping it.
    Missing(String),
}

/// One Arc SpriteBatch vertex. `color` and `mix` are unpacked here while the
/// marker still owns the Java packed float representation.  The ordering is
/// bottom-left, bottom-right, top-right, top-left for a quad submission.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawVertex {
    pub position: [f32; 2],
    pub color: Color,
    pub uv: [f32; 2],
    pub mix: Color,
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
    Caustics {
        camera: [f32; 4],
        time: f32,
    },
    /// Minimap texture plus its entity/fog overlays. The submission is kept
    /// in the native renderer until command sorting reaches this draw call.
    Minimap { submission: usize },
    /// Direct SpriteBatch-style submission used by QuadMarker.  Unlike
    /// `TexturedQuad`, each vertex owns its UV and color, and the binding can
    /// be a real atlas page or an independently loaded texture.
    RawTextureQuad {
        binding: TextureBinding,
        vertices: [RawVertex; 4],
        /// Java QuadMarker starts with logical [0,1] UVs and maps them into an
        /// atlas region on first texture resolution.  `false` means the UVs
        /// already address the bound texture directly.
        map_region: bool,
    },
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
        /// BorderImage.forceNearest affects only this submission, not the atlas page.
        nearest: bool,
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
    /// Stable CacheLayer object key. FloorRenderer's begin/end boundaries
    /// follow object identity, even if adjacent layers use the same shader.
    pub cache_layer: Option<i32>,
    /// Marks commands queued by Drawf.underwater.  They are expanded once for
    /// every visible liquid layer before sorting, then rendered with the
    /// underwater blend inside that layer's effect buffer.
    pub underwater: bool,
    /// Batch transform captured at submission, independent of Z sort order.
    pub transform: Mat,
    pub primitive: Primitive,
}
impl DrawCommand {
    /// CacheLayer is a renderer phase, not a fake Z assignment. Keep each
    /// cached floor and underwater replay in its original layer iteration
    /// order while ordinary commands retain their source Draw.z value.
    pub fn render_sort_z(&self) -> f32 {
        match self.cache_layer {
            Some(layer) if layer != super::cache_layer::CacheLayer::WALLS => {
                super::Layer::FLOOR
            }
            _ => self.z,
        }
    }
}

/// Operations whose body must read the live world at the renderer's sorted
/// submission point. Weather keeps the original entity handle and layer.
#[derive(Clone, Debug)]
pub enum WorldDrawKind {
    NoiseEffect(std::rc::Rc<crate::entities::effect::NoiseEffect>),
    WeatherLayer {
        state: crate::entities::entity_pool::EntityHandle,
        layer: crate::type_::weather::render::WeatherDrawLayer,
    },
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
    drown_mix: Option<Color>,
    control_selection: super::overlay_renderer::ControlSelection,
}
impl PayloadDrawState {
    pub fn capture(draw: &DrawList) -> Self {
        Self {
            z: draw.z,
            color: draw.color,
            mix: draw.mix,
            blend: draw.blend,
            stroke: draw.stroke,
            scale: draw.scale,
            transform: draw.transform,
            z_transform: draw.z_transform,
            text_integer_positions: draw.text_integer_positions,
            text_markup: draw.text_markup,
            drown_mix: draw.drown_mix,
            control_selection: draw.control_selection.clone(),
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
        draw.drown_mix = self.drown_mix;
        draw.control_selection = self.control_selection.clone();
    }
}
#[derive(Clone, Debug)]
pub struct PayloadTransferDraw {
    pub data:
        std::rc::Rc<crate::world::blocks::payloads::payload_mass_driver::PayloadMassDriverData>,
    pub progress: f32,
    pub rotation: f32,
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

/// EffectSpawnerPart runs while submitting the visible world, not when a
/// command buffer is copied, sorted or replayed.
#[derive(Debug, Default)]
struct PartEffectPass {
    clock: Option<(f32, f32)>,
    events: Vec<PartEffect>,
}
impl Clone for PartEffectPass {
    fn clone(&self) -> Self {
        Self::default()
    }
}

#[derive(Clone, Debug)]
pub struct DrawList {
    pub commands: Vec<DrawCommand>,
    pub world_requests: Vec<WorldDrawRequest>,
    pub lights: Vec<super::light_renderer::LightRequest>,
    pub builder_plans: Vec<BuilderPlanDraw>,
    pub payload_transfers: Vec<PayloadTransferDraw>,
    pub payload_holders: Vec<PayloadHolderDraw>,
    pub z: f32,
    pub color: Color,
    pub mix: Color,
    pub blend: BlendMode,
    pub cache_layer: Option<i32>,
    pub underwater: bool,
    pub stroke: f32,
    pub scale: [f32; 2],
    pub transform: Mat,
    /// UI.loadSync enables integer glyph geometry; world font helpers opt out.
    pub text_integer_positions: bool,
    pub text_markup: bool,
    pub cursor: crate::arc::scene::event::CursorHit,
    /// UnitType.applyColor's drowning tint, resolved from the live floor once
    /// per unit and consumed by every body/weapon/part pass.
    pub drown_mix: Option<Color>,
    pub(crate) control_selection: super::overlay_renderer::ControlSelection,
    part_effects: PartEffectPass,
    transform_stack: Vec<Mat>,
    z_transform: Option<ZTransform>,
}

impl Default for DrawList {
    fn default() -> Self {
        Self {
            commands: Vec::new(),
            world_requests: Vec::new(),
            lights: Vec::new(),
            builder_plans: Vec::new(),
            payload_transfers: Vec::new(),
            payload_holders: Vec::new(),
            z: 0.0,
            color: Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
            mix: Color::CLEAR,
            blend: BlendMode::Normal,
            cache_layer: None,
            underwater: false,
            stroke: 1.0,
            scale: [1.0, 1.0],
            transform: Mat::new(),
            text_integer_positions: true,
            text_markup: true,
            cursor: Default::default(),
            drown_mix: None,
            control_selection: Default::default(),
            part_effects: PartEffectPass::default(),
            transform_stack: Vec::new(),
            z_transform: None,
        }
    }
}

impl DrawList {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn begin_part_effects(&mut self, time: f32, delta: f32, paused: bool) {
        self.part_effects.clock = (!paused).then_some((time, delta));
        self.part_effects.events.clear();
    }
    pub fn end_part_effects(&mut self) {
        self.part_effects.clock = None;
    }
    pub(crate) fn part_effects(&mut self) -> Option<(f32, f32, &mut Vec<PartEffect>)> {
        let (time, delta) = self.part_effects.clock?;
        Some((time, delta, &mut self.part_effects.events))
    }
    pub fn drain_part_effects(&mut self) -> impl Iterator<Item = PartEffect> {
        self.part_effects.events.drain(..)
    }
    /// A carried block/unit draws into a temporary submission at this point in
    /// the same world pass. It inherits the clock, not already emitted effects.
    pub fn payload_submission(&self, state: &PayloadDrawState) -> Self {
        let mut submission = state.draw_list();
        submission.part_effects.clock = self.part_effects.clock;
        submission
    }
    pub fn push(&mut self, primitive: Primitive) {
        self.commands.push(DrawCommand {
            z: self
                .z_transform
                .map_or(self.z, |transform| transform.apply(self.z)),
            color: self.color,
            mix: self.mix,
            blend: self.blend,
            cache_layer: self.cache_layer,
            underwater: self.underwater,
            transform: self.transform,
            primitive,
        });
    }
    pub fn defer_world(&mut self, kind: WorldDrawKind) {
        self.world_requests.push(WorldDrawRequest {
            command_index: self.commands.len(),
            z: self.z_transform.map_or(self.z, |transform| transform.apply(self.z)),
            color: self.color,
            mix: self.mix,
            blend: self.blend,
            transform: self.transform,
            kind,
        });
    }
    pub fn insert_commands(&mut self, index: usize, commands: Vec<DrawCommand>) {
        let count = commands.len();
        for request in &mut self.world_requests {
            if request.command_index > index { request.command_index += count; }
        }
        self.commands.splice(index..index, commands);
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
    pub fn defer_payload_transfer(
        &mut self,
        data: std::rc::Rc<
            crate::world::blocks::payloads::payload_mass_driver::PayloadMassDriverData,
        >,
        progress: f32,
        rotation: f32,
    ) {
        self.payload_transfers.push(PayloadTransferDraw {
            data,
            progress,
            rotation,
            command_index: self.commands.len(),
            state: PayloadDrawState::capture(self),
        });
    }
    pub fn defer_payload_holder(&mut self, building: &crate::world::BuildingRef) {
        self.payload_holders.push(PayloadHolderDraw {
            building: building.clone(),
            command_index: self.commands.len(),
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
            if request.command_index > index {
                request.command_index += count;
            }
        }
        for request in &mut submission.builder_plans {
            request.command_index += index;
        }
        self.builder_plans.append(&mut submission.builder_plans);
        self.builder_plans
            .sort_by_key(|request| request.command_index);
        for request in &mut self.world_requests {
            if request.command_index > index { request.command_index += count; }
        }
        for request in &mut submission.world_requests { request.command_index += index; }
        self.world_requests.append(&mut submission.world_requests);
        self.world_requests.sort_by_key(|request| request.command_index);
        self.lights.append(&mut submission.lights);
        self.part_effects
            .events
            .append(&mut submission.part_effects.events);
        self.commands.splice(index..index, submission.commands);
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
        self.blend = BlendMode::Normal;
        self.scale = [1.0, 1.0];
    }
    pub fn quad(&mut self, points: [[f32; 2]; 4]) {
        self.push(Primitive::Quad(points));
    }
    pub fn raw_texture_quad(
        &mut self,
        binding: TextureBinding,
        vertices: [RawVertex; 4],
        map_region: bool,
    ) {
        self.push(Primitive::RawTextureQuad {
            binding,
            vertices,
            map_region,
        });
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
        // Arc Lines.line defaults to a capped segment: each endpoint extends
        // by half the current stroke along the segment direction.  The native
        // Polyline consumer emits flat quads, so bake that cap extension into
        // the submitted endpoints while leaving explicit polyline calls flat.
        let dx = to[0] - from[0];
        let dy = to[1] - from[1];
        let len = dx.hypot(dy);
        let (from, to) = if len > 0.0 {
            let amount = self.stroke * 0.5 / len;
            (
                [from[0] - dx * amount, from[1] - dy * amount],
                [to[0] + dx * amount, to[1] + dy * amount],
            )
        } else {
            (from, to)
        };
        self.push(Primitive::Polyline {
            points: vec![from, to],
            stroke: self.stroke,
            closed: false,
        });
    }
    /// Arc Draw.alpha and Draw.color(color, alpha) clamp the requested opacity.
    pub fn alpha(&mut self, alpha: f32) {
        self.color.a = crate::arc::math::Mathf::clamp(alpha);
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
        self.sprite_sized(region, [x, y], size, rotation);
    }
    /// Draw.rect with explicit world dimensions does not apply Draw.xscl/yscl.
    pub fn sprite_sized(
        &mut self,
        region: impl Into<String>,
        center: [f32; 2],
        size: [f32; 2],
        rotation: f32,
    ) {
        self.push(Primitive::Sprite {
            region: region.into(),
            center,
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
            nearest: false,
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
    pub fn cursor_hit(&mut self, rect: [f32; 4], cursor: crate::ui::fonts::Cursor) {
        self.cursor.enter(rect, self.transform, cursor);
    }
    pub fn push_clip(&mut self, rect: [f32; 4]) {
        self.cursor.push_clip(rect, self.transform);
        self.push(Primitive::PushClip(rect));
    }
    pub fn pop_clip(&mut self) {
        self.cursor.pop_clip();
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

/// Texture metadata passed to Drawf helpers. Atlas lookup owns the UVs/page.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRegion {
    pub identity: RegionIdentity,
    pub name: String,
    pub width: f32,
    pub height: f32,
    /// Arc Draw.scl: one image pixel is one quarter of a world unit.
    pub scale: f32,
}

/// A Java TextureRegion array can itself be null and can contain null
/// entries (in particular when ContentParser runs without Core.atlas).
pub type TextureRegionArray = Option<Vec<Option<TextureRegion>>>;
pub type TextureRegionRows = Option<Vec<TextureRegionArray>>;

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
    /// Loose sprites occupy a whole texture. Packed atlases supply their
    /// actual page coordinates for FloorRenderBatch's 16-bit UV encoding.
    fn floor_region(&self, name: &str) -> (TextureRegion, [f32; 4]) {
        (self.region(name), [0.0, 0.0, 1.0, 1.0])
    }
}
