// Source: core/src/mindustry/core/Renderer.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Batch.java
// Source: Arc/arc-core/src/arc/graphics/g2d/ScissorStack.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: core/src/mindustry/mod/DataImagePacker.java
// Source: core/src/mindustry/ui/BorderImage.java
// Source: Arc/arc-core/src/arc/graphics/g2d/PixmapPacker.java
// Source: core/src/mindustry/ui/dialogs/ColorPicker.java
// Source: core/src/mindustry/ui/Fonts.java
// Source: tools/src/mindustry/tools/Generators.java
// Source: Arc/arc-core/src/arc/graphics/g2d/TextureAtlas.java
// Source: Arc/arc-core/src/arc/graphics/Texture.java
// Source: Arc/arc-core/src/arc/graphics/GLTexture.java
// Source: Arc/arc-core/src/arc/graphics/g2d/GlyphLayout.java
// Source: Arc/arc-core/src/arc/graphics/Colors.java
//! Native OpenGL submission backend for the ported Arc draw command stream.
#[path = "mod_atlas.rs"]
pub(crate) mod mod_atlas;
#[path = "mod_catalog_gpu.rs"]
mod mod_catalog_gpu;
#[path = "logic_gpu.rs"]
mod logic_gpu;
#[path = "building_cache_gpu.rs"]
mod building_cache_gpu;
#[path = "editor_cache_gpu.rs"]
mod editor_cache_gpu;
#[path = "block_shadow_gpu.rs"]
mod block_shadow_gpu;
#[path = "block_cache_frame.rs"]
pub(crate) mod block_cache_frame;
#[path = "schematic_gpu.rs"]
mod schematic_gpu;
#[path = "minimap_gpu.rs"]
mod minimap_gpu;
#[path = "marker_vertices_gpu.rs"]
mod marker_vertices_gpu;
#[path = "marker_gpu.rs"]
pub(crate) mod marker_gpu;
#[path = "marker_runtime.rs"]
pub(crate) mod marker_runtime;
#[path = "map_preview_textures.rs"]
mod map_preview_textures;
#[path = "effect_assets.rs"]
mod effect_assets;
#[path = "effect_preview.rs"]
mod effect_preview;
#[path = "pixelator_gpu.rs"]
mod pixelator_gpu;
#[path = "shield_gpu.rs"]
mod shield_gpu;
#[path = "build_beam_gpu.rs"]
mod build_beam_gpu;
#[path = "game_bloom_gpu.rs"]
mod game_bloom_gpu;
#[path = "env_renderers_gpu.rs"]
mod env_renderers_gpu;
#[path = "floor_surface_gpu.rs"]
mod floor_surface_gpu;
#[path = "floor_draw_frame.rs"]
mod floor_draw_frame;
#[path = "weather_gpu.rs"]
pub(crate) mod weather_gpu;
#[path = "particle_gpu.rs"]
mod particle_gpu;
#[path = "nv_gpu_info.rs"]
pub(crate) mod nv_gpu_info;
use crate::font::{Fonts, font_size};
use glow::HasContext;
use mindustry::{
    arc::{graphics::Color, math::Mat},
    core::perf_counter::PerfCounter,
    graphics::{
        atlas::{TextureAtlas, index_loose_sprites},
        draw::{
            BlendMode, DrawCommand, DrawList, FontKind, Primitive, RegionIdentity, RegionSource, TextureRegion,
            WorldDrawKind, WorldDrawRequest, align,
        },
    },
};
use std::{
    collections::HashMap,
    error::Error,
    path::{Path, PathBuf},
};

enum RenderOperation<'a, T> {
    Command(&'a DrawCommand),
    World(T),
    PostProcess(PostProcessBoundary),
}
#[derive(Clone, Copy)]
enum PostProcessBoundary {
    BloomCapture,
    BloomComposite,
    BuildBeamCapture,
    BuildBeamComposite,
}
impl PostProcessBoundary {
    fn z(self) -> f32 {
        use mindustry::graphics::Layer;
        match self {
            Self::BloomCapture => Layer::BULLET - 0.02,
            Self::BloomComposite => Layer::EFFECT + 0.02,
            Self::BuildBeamCapture => Layer::BUILD_BEAM - 1.0,
            Self::BuildBeamComposite => Layer::BUILD_BEAM + 1.0,
        }
    }
}
#[derive(Clone, Copy)]
struct GameBloomSettings {
    intensity: f32,
    blur_passes: i32,
}
struct RenderStep<'a, T> {
    z: f32,
    command_index: usize,
    request_order: Option<usize>,
    operation: RenderOperation<'a, T>,
}
impl<'a, T> RenderStep<'a, T> {
    fn command(command_index: usize, command: &'a DrawCommand) -> Self {
        Self { z: command.z, command_index, request_order: None,
            operation: RenderOperation::Command(command) }
    }
    fn post_process(boundary: PostProcessBoundary) -> Self {
        Self { z: boundary.z(), command_index: 0, request_order: None,
            operation: RenderOperation::PostProcess(boundary) }
    }
}

#[derive(Clone)]
struct Texture {
    allocation: mindustry::graphics::draw::TextureAllocation,
    width: u32,
    height: u32,
    fixed_linear: Option<bool>,
}
impl Texture {
    fn binding(&self) -> Option<glow::Texture> {
        std::num::NonZeroU32::new(self.allocation.handle()).map(glow::NativeTexture)
    }
    fn dispose(&self) { self.allocation.dispose(); }
}

struct SpriteRun {
    texture: Texture,
    mix: Color,
    blend: BlendMode,
    transform: Mat,
}
impl SpriteRun {
    fn matches(&self, other: &Self) -> bool {
        self.texture.binding() == other.texture.binding()
            && self.blend == other.blend
            && [self.mix.r, self.mix.g, self.mix.b, self.mix.a]
                == [other.mix.r, other.mix.g, other.mix.b, other.mix.a]
            && self.transform == other.transform
    }
}

#[derive(Clone)]
struct Region {
    identity: RegionIdentity,
    image: PathBuf,
    uv: [f32; 4],
    width: f32,
    height: f32,
    original: [f32; 2],
    offset: [f32; 2],
    splits: Option<[f32; 4]>,
    pads: Option<[f32; 4]>,
    raw_nine: bool,
}

impl Region {
    // Arc ImageProcessor.stripWhitespaceCenter: trim opposite sides together
    // and retain one transparent texel inside the packed region.
    fn strip_whitespace_center(&mut self, image: &mut mindustry::graphics::unit_icons::RgbaImage) {
        let (w, h) = (image.width, image.height);
        if w <= 3 || h <= 3 {
            return;
        }
        let limit = w.min(h) / 2 - 1;
        let mut y = 0;
        while y < limit && (0..w).all(|x| {
            image.get_raw(x, y)[3] == 0 && image.get_raw(x, h - 1 - y)[3] == 0
        }) {
            y += 1;
        }
        let mut x = 0;
        while x < limit && (0..h).all(|y| {
            image.get_raw(x, y)[3] == 0 && image.get_raw(w - 1 - x, y)[3] == 0
        }) {
            x += 1;
        }
        let (x, y) = (x.saturating_sub(1), y.saturating_sub(1));
        if x == 0 && y == 0 {
            return;
        }
        // Loose images each own one texture. Keep that allocation and the
        // original atlas dimensions, but publish the same crop to CPU and GL.
        self.offset = [x as f32, y as f32];
        self.uv = [
            x as f32 / w as f32, y as f32 / h as f32,
            (w - x) as f32 / w as f32, (h - y) as f32 / h as f32,
        ];
        *image = image.crop(x as i32, y as i32, w - x * 2, h - y * 2);
        self.width = image.width as f32;
        self.height = image.height as f32;
    }
}

/// Opaque restoration capability. The renderer retains the original region,
/// CPU source and GPU allocation until this capability is restored.
pub struct PatchRegionSnapshot {
    generation: u64,
}

struct PatchRegionState {
    generation: u64,
    atlas: Option<u64>,
    region: Option<Region>,
    source_image: Option<mindustry::graphics::unit_icons::RgbaImage>,
    generated_texture: Option<Texture>,
    owned_texture: Option<PathBuf>,
}

pub use mindustry::arc::graphics::pixmap_packer::{
    PackedPage as PatchAtlasPage, PackedRegion as PatchAtlasRegion,
};

pub struct PatchAtlasSnapshot {
    generation: u64,
}

#[derive(Default)]
struct PatchAtlasState {
    pages: Vec<PathBuf>,
    regions: HashMap<String, Vec<PatchRegionSnapshot>>,
    environment: Option<PatchEnvironmentState>,
}

struct PatchEnvironmentState {
    image: PathBuf,
    position: [u32; 2],
    pixels: mindustry::graphics::unit_icons::RgbaImage,
    source_image: Option<mindustry::graphics::unit_icons::RgbaImage>,
}
#[derive(Clone)]
struct Glyph {
    texture: Option<Texture>,
    size: [f32; 2],
    offset: [f32; 2],
    advance: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModPixmapLifetime {
    Retained,
    Disposed,
}

pub struct Renderer {
    screen_target: Option<glow::Framebuffer>,
    gl: std::rc::Rc<glow::Context>,
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    viewport: glow::UniformLocation,
    mix_uniform: glow::UniformLocation,
    transform_uniform: glow::UniformLocation,
    white: Texture,
    textures: HashMap<PathBuf, Texture>,
    regions: HashMap<String, Region>,
    error_region: Option<(String, Region)>,
    source_images: HashMap<String, mindustry::graphics::unit_icons::RgbaImage>,
    // Non-UI published identities; patch regions sharing a page own other pixels.
    mod_pixmap_lifetimes: HashMap<RegionIdentity, ModPixmapLifetime>,
    packed_atlas: bool,
    base_generated: bool,
    atlas_order: Vec<String>,
    mod_region_scales: HashMap<String, f32>,
    patch_regions: HashMap<String, Vec<PatchRegionState>>,
    patch_atlases: HashMap<u64, PatchAtlasState>,
    stream_textures: HashMap<usize, HashMap<String, PathBuf>>,
    next_patch_generation: u64,
    glyphs: HashMap<(u8, char), Glyph>,
    fonts: Fonts,
    clips: Vec<[f32; 4]>,
    linear: bool,
    fog: crate::fog_gpu::FogGpu,
    logic_gpu: logic_gpu::LogicGpu,
    marker_vertices: Option<marker_vertices_gpu::MarkerVerticesGpu>,
    building_caches: building_cache_gpu::BuildingCacheGpu,
    editor_caches: editor_cache_gpu::EditorCacheGpu,
    building_cache_capture: std::cell::RefCell<Option<building_cache_gpu::BuildingCacheCapture>>,
    block_shadows: std::rc::Rc<block_shadow_gpu::BlockShadowGpu>,
    light: crate::light_gpu::LightGpu,
    light_ambient: Option<Color>,
    pixelator: pixelator_gpu::PixelatorGpu,
    shields: shield_gpu::ShieldGpu,
    build_beam: build_beam_gpu::BuildBeamGpu,
    bloom_sources: game_bloom_gpu::BloomSources,
    game_bloom: Option<game_bloom_gpu::GameBloomGpu>,
    effect_mask_alpha_blending: bool,
    environment: env_renderers_gpu::EnvironmentGpu,
    floor_surface: floor_surface_gpu::FloorSurfaceGpu,
    // Floor meshes and their underwater replay require Arc's separate alpha factors.
    floor_alpha_blending: bool,
    pub(crate) draw_weather: bool,
    construction: crate::construct_gpu::ConstructGpu,
    particles: particle_gpu::ParticleGpu,
    effect_bubbles: Vec<TextureRegion>,
    effect_fire_regions: Option<Vec<TextureRegion>>,
    effect_draw_scale: f32,
    planets: crate::planet_gpu::PlanetGpu,
    schematics: schematic_gpu::SchematicGpu,
    pub minimap: mindustry::graphics::minimap_renderer::MinimapRenderer,
    minimap_submissions: Vec<std::rc::Rc<minimap_gpu::MinimapSubmission>>,
    save_previews: HashMap<PathBuf, TextureRegion>,
}

/// Borrowed view of the one atlas; no texture or region registry is copied.
pub struct RuntimeRegionView<'a> {
    pub fonts: &'a Fonts,
    pub content_icons: &'a mindustry::ui::fonts::ContentIcons,
    textures: &'a HashMap<PathBuf, Texture>,
    gl: &'a glow::Context,
    scales: &'a HashMap<String, f32>,
    regions: &'a HashMap<String, Region>,
    error_region: &'a Option<(String, Region)>,
}
impl RegionSource for RuntimeRegionView<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        let (name, region) = match self.regions.get(name) {
            Some(region) => (name, region),
            None => { let (name, region) = self.error_region.as_ref().expect("Atlas has an error region"); (name.as_str(), region) },
        };
        { let mut out = TextureRegion::with_identity(name, region.width, region.height, region.identity); if let Some(scale) = self.scales.get(name) { out.scale *= *scale; }
          out.native = Some(mindustry::graphics::draw::NativeRegion { texture: self.textures[&region.image].allocation.clone(), uv: region.uv }); out }
    }
    fn has_region(&self, name: &str) -> bool { self.regions.contains_key(name) }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.error_region.as_ref().is_none_or(|(_, error)| region.identity != error.identity)
    }
}

enum RenderStage<T> {
    Request(T),
    Lights { target: Option<glow::Framebuffer> },
}

impl Renderer {
    /// Observe the published atlas allocation. Disposed mod pixmaps are inspected
    /// directly on the GPU; this diagnostic never reloads source files or revives
    /// disposed gameplay pixmaps.
    pub fn inspect_atlas(
        &self,
        name: &str,
        capture: Option<&Path>,
    ) -> Result<String, Box<dyn Error>> {
        use std::fmt::Write;
        let region = self.regions.get(name).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, format!("Atlas region not published: {name}"))
        })?;
        let texture = self.textures.get(&region.image).ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, format!("Atlas page not resident: {:?}", region.image))
        })?;
        let gpu_readback = self.mod_pixmap_lifetimes.get(&region.identity)
            == Some(&ModPixmapLifetime::Disposed);
        let pixels = self.region_source_pixels(name)?;
        let pixel_source = if gpu_readback { "published_gpu_region" } else { "published_cpu_crop" };
        let digest = mindustry::modding::data_asset_cache::DataAssetCache::hash(&pixels.pixels);
        let mut hash = String::with_capacity(64);
        for byte in digest { write!(&mut hash, "{byte:02x}")?; }
        let mut scale = TextureRegion::with_identity(name, region.width, region.height, region.identity).scale;
        if let Some(multiplier) = self.mod_region_scales.get(name) { scale *= *multiplier; }
        let observation = format!(
            "name={name:?} identity={:?} page={:?} texture={:?} page_size={:?} uv={:?} size={:?} original={:?} offset={:?} splits={:?} pads={:?} raw_nine={} scale={scale:?} fixed_linear={:?} cpu_size={:?} rgba_bytes={} rgba_sha256={hash} pixel_source={pixel_source} gpu_readback={gpu_readback}",
            region.identity, region.image, texture.allocation.handle(), [texture.width, texture.height],
            region.uv, [region.width, region.height], region.original, region.offset,
            region.splits, region.pads, region.raw_nine, texture.fixed_linear,
            [pixels.width, pixels.height], pixels.pixels.len(),
        );
        if let Some(path) = capture {
            image::save_buffer_with_format(
                path, &pixels.pixels, pixels.width, pixels.height,
                image::ColorType::Rgba8, image::ImageFormat::Png,
            )?;
            std::fs::write(path.with_extension("atlas.txt"), &observation)?;
        }
        Ok(observation)
    }

    /// Read the authoritative source selected by this exact region's lifetime.
    /// GPU-only published regions are not reloaded or reinserted into the CPU map.
    fn region_source_pixels(
        &self,
        name: &str,
    ) -> Result<std::borrow::Cow<'_, mindustry::graphics::unit_icons::RgbaImage>, Box<dyn Error>> {
        let region = &self.regions[name];
        if self.mod_pixmap_lifetimes.get(&region.identity) == Some(&ModPixmapLifetime::Disposed) {
            let texture = &self.textures[&region.image];
            Ok(std::borrow::Cow::Owned(self.read_gpu_region(region, texture)?))
        } else {
            Ok(std::borrow::Cow::Borrowed(self.source_images.get(name).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, format!("Atlas CPU crop not retained: {name}"))
            })?))
        }
    }

    /// Read of the currently published RGBA8 texture region for inspection or
    /// late DataPatch consumers, not revival of disposed Mod createIcons pages.
    /// Framebuffer readback works on desktop GL and GLES; texture row order is
    /// retained, unlike screenshots. The borrowed atlas texture is not modified.
    fn read_gpu_region(
        &self,
        region: &Region,
        texture: &Texture,
    ) -> Result<mindustry::graphics::unit_icons::RgbaImage, Box<dyn Error>> {
        let mut pixels = mindustry::graphics::unit_icons::RgbaImage::new(
            region.width as u32, region.height as u32,
        );
        let x = (region.uv[0].min(region.uv[2]) * texture.width as f32).round() as i32;
        let y = (region.uv[1].min(region.uv[3]) * texture.height as f32).round() as i32;
        unsafe {
            let previous = self.gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
            let framebuffer = self.gl.create_framebuffer()?;
            self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(framebuffer));
            self.gl.framebuffer_texture_2d(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D, texture.binding(), 0);
            let status = self.gl.check_framebuffer_status(glow::READ_FRAMEBUFFER);
            if status == glow::FRAMEBUFFER_COMPLETE {
                let alignment = self.gl.get_parameter_i32(glow::PACK_ALIGNMENT);
                self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                self.gl.read_buffer(glow::COLOR_ATTACHMENT0);
                self.gl.read_pixels(x, y, pixels.width as i32, pixels.height as i32,
                    glow::RGBA, glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut pixels.pixels)));
                self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, alignment);
            }
            self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, previous);
            self.gl.delete_framebuffer(framebuffer);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("Atlas pixel read framebuffer incomplete: {status:#x}").into());
            }
        }
        Ok(pixels)
    }

    /// Mods disposes non-UI pixmaps only after the synchronous AtlasPackEvent.
    /// Keep actual patch-owned pixels, while ending every view of these pages.
    pub fn finish_mod_atlas_pixels(&mut self) {
        for lifetime in self.mod_pixmap_lifetimes.values_mut() {
            *lifetime = ModPixmapLifetime::Disposed;
        }
        let originals = &self.mod_pixmap_lifetimes;
        let regions = &self.regions;
        self.source_images.retain(|name, _| {
            !regions.get(name).is_some_and(|region| originals.contains_key(&region.identity))
        });
        for states in self.patch_regions.values_mut() {
            for state in states {
                if state.region.as_ref().is_some_and(|region| originals.contains_key(&region.identity)) {
                    state.source_image = None;
                }
            }
        }
    }

    pub fn runtime_region_parts(&mut self) -> (RuntimeRegionView<'_>, &mut mindustry::graphics::minimap_renderer::MinimapRenderer) {
        (RuntimeRegionView { fonts: &self.fonts, content_icons: self.fonts.content_icons(), textures: &self.textures, gl: &self.gl, scales: &self.mod_region_scales, regions: &self.regions, error_region: &self.error_region }, &mut self.minimap)
    }
    pub fn font_metrics(&self) -> &Fonts {
        &self.fonts
    }
    /// Fonts.loadDefaultFont/loadFonts/loadExtraFonts with the existing Scl and locale.
    pub fn load_fonts(&mut self, assets: &Path, ui_scale: f32, locale: &str) -> Result<(), Box<dyn Error>> {
        let fonts = Fonts::load_scaled(assets, ui_scale, locale)?;
        for glyph in self.glyphs.drain().map(|(_, glyph)| glyph) {
            if let Some(texture) = &glyph.texture {
                unsafe { texture.dispose(); }
            }
        }
        self.fonts = fonts;
        Ok(())
    }
    pub fn prepare_large_icons(&mut self, names: &[&str]) -> Result<(), Box<dyn Error>> {
        for name in names {
            if self.fonts.has_large_icon(name) {
                continue;
            }
            let region = if let Some(glyph) = self.fonts.large_icon_glyph(name)? {
                let region_name = format!("font-icon-large-{name}");
                self.register_linear_rgba(&region_name, glyph.width, glyph.height, &glyph.pixels)?;
                RegionSource::region(self, &region_name)
            } else {
                // Fonts.getLargeIcon uses the atlas only when iconLarge has no glyph.
                RegionSource::region(self, name)
            };
            self.fonts.cache_large_icon(name, region);
        }
        Ok(())
    }
    pub fn large_icon_region(&self, name: &str) -> TextureRegion {
        self.fonts.large_icon_region(name).clone()
    }
    /// AssetsProcess's generated Icon.load uses Fonts.icon, not iconLarge.
    pub fn prepare_icons(&mut self, names: &[&str]) -> Result<(), Box<dyn Error>> {
        for name in names {
            if self.fonts.has_icon(name) {
                continue;
            }
            let glyph = self.fonts.icon_glyph(name)?;
            let region_name = format!("font-icon-{name}");
            self.register_linear_rgba(&region_name, glyph.width, glyph.height, &glyph.pixels)?;
            let region = RegionSource::region(self, &region_name);
            self.fonts.cache_icon(name, region);
        }
        Ok(())
    }
    pub fn icon_region(&self, name: &str) -> TextureRegion {
        self.fonts.icon_region(name).clone()
    }
    pub fn glyph_min_size(&self, character: char, font: FontKind) -> f32 {
        self.fonts.glyph_min_size(character, font)
    }
    pub fn content_icons(&self) -> &mindustry::ui::fonts::ContentIcons {
        self.fonts.content_icons()
    }
    /// Fonts.loadContentIcons runs after the generated UI regions are published.
    pub fn load_content_icons(&mut self, assets: &Path) -> Result<(), Box<dyn Error>> {
        let source = std::fs::read_to_string(assets.join("icons/icons.properties"))?;
        let packed = assets.join("sprites/sprites.aatls").exists();
        let ui_image = &self.regions["logo"].image;
        let raw_ui = assets.join("sprites-raw/ui");
        let staged_ui = assets.join("sprites/ui");
        let icons = mindustry::ui::fonts::ContentIcons::load_rendered(&source, |name| {
            let region = RegionSource::region(self, name);
            let native = &self.regions[&region.name];
            let on_ui_page = if packed || native.image.to_string_lossy().starts_with("mod-atlas:") {
                &native.image == ui_image
            } else {
                // Generators writes these exact content families to ../ui/.
                // Loose sprites keep that directory; generated textures retain
                // the same canonical names before there is a packed UI page.
                let generated_ui = native.image.to_string_lossy().starts_with("generated:")
                    && ((name.ends_with("-ui")
                        && ["block-", "unit-", "item-", "liquid-", "status-"]
                            .iter()
                            .any(|prefix| name.starts_with(*prefix)))
                        || name.starts_with("team-"));
                native.image.starts_with(&raw_ui)
                    || native.image.starts_with(&staged_ui)
                    || generated_ui
            };
            Ok((region, on_ui_page))
        })?;
        for team in mindustry::game::Team::base_teams() {
            team.set_emoji(icons.unicode_str(&team.name).to_owned());
        }
        self.fonts.set_content_icons(icons);
        Ok(())
    }
    pub fn new(gl: std::rc::Rc<glow::Context>, assets: &Path, files: &mindustry::core::FileTree) -> Result<Self, Box<dyn Error>> {
        Self::new_with_target(gl, assets, files, None)
    }

    /// Host drawable FBO; draw dimensions remain physical pixels.
    pub fn new_with_target(gl: std::rc::Rc<glow::Context>, assets: &Path, files: &mindustry::core::FileTree, screen_target: Option<glow::Framebuffer>) -> Result<Self, Box<dyn Error>> {
        unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, screen_target); }
        nv_gpu_info::log_startup(&gl);
        let fonts = Fonts::load(assets)?;
        let schematics = schematic_gpu::SchematicGpu::new(&gl, 64)?;
        let (regions, atlas_order) = load_regions(assets)?;
        let error_region = regions.get("error").cloned().map(|region| ("error".into(), region));
        let fog = crate::fog_gpu::FogGpu::new(&gl)?;
        let light = crate::light_gpu::LightGpu::new(&gl)?;
        let pixelator = pixelator_gpu::PixelatorGpu::new(&gl)?;
        let shields = shield_gpu::ShieldGpu::new(&gl, files)?;
        let build_beam = build_beam_gpu::BuildBeamGpu::new(&gl, files)?;
        let bloom_sources = game_bloom_gpu::BloomSources::load(assets)?;
        let environment = env_renderers_gpu::EnvironmentGpu::new(&gl, assets, files)?;
        let floor_surface = floor_surface_gpu::FloorSurfaceGpu::new(&gl, files)?;
        let construction = crate::construct_gpu::ConstructGpu::new(&gl)?;
        let particles = particle_gpu::ParticleGpu::new(&gl)?;
        let planets = crate::planet_gpu::PlanetGpu::new(&gl, assets)?;
        let building_caches = building_cache_gpu::BuildingCacheGpu::new(std::rc::Rc::clone(&gl))?;
        let editor_caches = editor_cache_gpu::EditorCacheGpu::new(gl.clone(), files)?;
        let block_shadows = std::rc::Rc::new(block_shadow_gpu::BlockShadowGpu::new(gl.clone(), files)?);
        let (program, vao, buffer, viewport, mix_uniform, transform_uniform, white) = unsafe {
            let program = gl.create_program()?;
            let vertex = shader(
                &gl,
                glow::VERTEX_SHADER, crate::shader_dialect::InlinePrecision::SpriteBatch,
                r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec2 texture_coordinates;
layout(location=2) in vec4 color;
uniform vec2 viewport;
uniform mat3 transform;
out vec2 uv;
out vec4 tint;
void main(){ vec2 p=(transform*vec3(position,1.0)).xy; gl_Position=vec4(p/viewport*2.0-1.0,0.0,1.0); uv=texture_coordinates; tint=color; }
"#,
            )?;
            let fragment = shader(
                &gl,
                glow::FRAGMENT_SHADER, crate::shader_dialect::InlinePrecision::SpriteBatch,
                r#"#version 330 core
in vec2 uv;
in vec4 tint;
uniform sampler2D image;
uniform vec4 mix_color;
out vec4 out_color;
void main(){ vec4 sampled=texture(image,uv); out_color=vec4(mix(sampled.rgb,mix_color.rgb,mix_color.a),sampled.a)*tint; }
"#,
            )?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program).into());
            }
            gl.detach_shader(program, vertex);
            gl.detach_shader(program, fragment);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            gl.use_program(Some(program));
            let viewport = gl
                .get_uniform_location(program, "viewport")
                .expect("viewport shader uniform");
            let mix_uniform = gl
                .get_uniform_location(program, "mix_color")
                .expect("mix color shader uniform");
            let transform_uniform = gl
                .get_uniform_location(program, "transform")
                .expect("transform shader uniform");
            gl.uniform_1_i32(gl.get_uniform_location(program, "image").as_ref(), 0);
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (index, count, offset) in [(0, 2, 0), (1, 2, 8), (2, 4, 16)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, 32, offset);
            }
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.disable(glow::DEPTH_TEST);
            let white = upload(&gl, 1, 1, &[255, 255, 255, 255])?;
            (
                program,
                vao,
                buffer,
                viewport,
                mix_uniform,
                transform_uniform,
                white,
            )
        };
        let mut renderer = Self {
            screen_target,
            gl,
            program,
            vao,
            buffer,
            viewport,
            mix_uniform,
            transform_uniform,
            white,
            textures: HashMap::new(),
            regions,
            error_region,
            source_images: HashMap::new(),
            mod_pixmap_lifetimes: HashMap::new(),
            atlas_order,
            mod_region_scales: HashMap::new(),
            packed_atlas: assets.join("sprites/sprites.aatls").is_file(),
            base_generated: false,
            patch_regions: HashMap::new(),
            patch_atlases: HashMap::new(),
            stream_textures: HashMap::new(),
            next_patch_generation: 0,
            glyphs: HashMap::new(),
            fonts,
            schematics,
            minimap: mindustry::graphics::minimap_renderer::MinimapRenderer::new(),
            minimap_submissions: Vec::new(),
            save_previews: HashMap::new(),
            clips: Vec::new(),
            linear: true,
            fog,
            logic_gpu: logic_gpu::LogicGpu::default(),
            marker_vertices: None,
            building_caches,
            editor_caches,
            building_cache_capture: std::cell::RefCell::new(None),
            block_shadows,
            light,
            light_ambient: None,
            pixelator,
            shields,
            build_beam,
            bloom_sources,
            // No game Bloom buffers are allocated for a pure menu startup.
            game_bloom: None,
            effect_mask_alpha_blending: false,
            environment,
            floor_surface,
            floor_alpha_blending: false,
            draw_weather: true,
            construction,
            particles,
            effect_bubbles: Vec::new(),
            effect_fire_regions: None,
            effect_draw_scale: 1.0,
            planets,
        };
        renderer.load_map_preview_error_asset(assets)?;
        // TextureAtlas owns all of its page textures before content/JSON readers
        // can retain a fetched region. Multiple regions share the same page.
        for name in renderer.atlas_order.clone() { Self::region(&mut renderer, &name)?; }
        Ok(renderer)
    }

    /// Update after drawable recreation in the same current GL context.
    pub fn set_screen_target(&mut self, target: Option<glow::Framebuffer>) {
        self.screen_target = target;
    }

    pub fn sync_planet_meshes(
        &mut self,
        renderer: &mut mindustry::graphics::g3d::PlanetRenderer,
    ) -> Result<(), Box<dyn Error>> {
        self.planets.sync_meshes(&self.gl, renderer)?;
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
        }
        Ok(())
    }

    /// Renderer.load's standalone clouds texture is not packed into the atlas.
    /// Core/Accelerator use scrolling UVs beyond [0,1], with fixed linear repeat.
    pub fn register_launch_clouds(&mut self, assets: &Path) -> Result<(), Box<dyn Error>> {
        let path = assets.join("sprites/clouds.png");
        let image = image::open(&path)?.into_rgba8();
        let mut texture = unsafe { upload(&self.gl, image.width(), image.height(), image.as_raw())? };
        texture.fixed_linear = Some(true);
        self.filter(&texture);
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, texture.binding());
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
            texture.allocation.set_wrap([true; 2]);
        }
        self.textures.insert(path.clone(), texture);
        self.regions.insert("sprites/clouds.png".into(), Region {
            identity: RegionIdentity::fresh(), image: path, uv: [0.0,0.0,1.0,1.0],
            width: image.width() as f32, height: image.height() as f32,
            original: [image.width() as f32,image.height() as f32], offset: [0.0;2],
            splits: None, pads: None, raw_nine: false,
        });
        Ok(())
    }

    pub fn render_planet_scene(
        &mut self,
        scene: &mut mindustry::graphics::g3d::PlanetScene,
        mut fire: impl FnMut(
            mindustry::graphics::g3d::UniverseDrawPhase,
            &mut Renderer,
            &mut mindustry::graphics::g3d::PlanetScene,
        ) -> std::io::Result<()>,
    ) -> Result<(), Box<dyn Error>> {
        use mindustry::graphics::g3d::UniverseDrawPhase;
        let frame = self.planets.begin_scene(&self.gl, scene, self.screen_target);
        fire(UniverseDrawPhase::Begin, self, scene)?;
        self.planets.capture_scene(&self.gl, scene, &frame)?;
        fire(UniverseDrawPhase::Draw, self, scene)?;
        self.planets.draw_scene(&self.gl, scene);
        self.planets.compose_bloom(&self.gl, &frame, self.screen_target)?;
        fire(UniverseDrawPhase::End, self, scene)?;
        self.planets.begin_projections(&self.gl);
        self.render_planet_projections(scene)?;
        self.planets.end_scene(&self.gl);
        scene.camera.update();
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
        }
        Ok(())
    }

    pub(crate) fn draw_universe_mesh(
        &mut self,
        scene: &mindustry::graphics::g3d::PlanetScene,
        mesh: &mindustry::graphics::g3d::mesh_builder::MeshData,
        transform: &mindustry::graphics::g3d::camera::Matrix4,
        cull: bool,
    ) {
        self.planets.draw_mesh(&self.gl, &scene.camera.combined, mesh, transform, cull);
    }

    pub(crate) fn draw_universe_projection(
        &mut self,
        scene: &mindustry::graphics::g3d::PlanetScene,
        projection: &mindustry::graphics::g3d::planet_renderer::PlanetProjection,
    ) -> Result<(), Box<dyn Error>> {
        let (region, texture) = self.region(&projection.region)?;
        self.planets.projection_quad(
            &self.gl, scene, texture.binding(), region.uv, projection.points, projection.color,
        );
        Ok(())
    }

    /// Consume the real sprite command stream at a universe trigger's current
    /// framebuffer/depth/cull state, rather than postponing it to the UI pass.
    pub(crate) fn draw_universe_commands(
        &mut self,
        list: &mut DrawList,
        viewport: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.uniform_2_f32(Some(&self.viewport), viewport[0] as f32, viewport[1] as f32);
            self.gl.uniform_matrix_3_f32_slice(Some(&self.transform_uniform), false, &Mat::new().val);
        }
        self.clips.clear();
        list.commands.sort_by(|left, right| left.z.total_cmp(&right.z));
        for command in &list.commands {
            self.command(command)?;
        }
        Ok(())
    }

    /// Source PlanetRenderer.renderProjections: existing atlas and generated
    /// large-icon regions, submitted as perspective-correct 3D plane vertices.
    pub fn render_planet_projections(
        &mut self,
        scene: &mindustry::graphics::g3d::PlanetScene,
    ) -> Result<(), Box<dyn Error>> {
        for projection in &scene.projections {
            let (region, texture) = self.region(&projection.region)?;
            self.planets.projection_quad(&self.gl, scene, texture.binding(), region.uv, projection.points, projection.color);
        }
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
        }
        Ok(())
    }

    /// PlanetRenderer.renderProjections and the dialog's 2D controls share the
    /// existing Arc command consumer without clearing the completed 3D scene.
    pub fn draw_planet_overlay(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.gl.viewport(0, 0, width as i32, height as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.disable(glow::DEPTH_TEST);
            self.gl.disable(glow::CULL_FACE);
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.uniform_2_f32(Some(&self.viewport), width as f32, height as f32);
            self.gl.uniform_matrix_3_f32_slice(Some(&self.transform_uniform), false, &Mat::new().val);
        }
        self.clips.clear();
        list.commands.sort_by(|a, b| a.z.total_cmp(&b.z));
        for command in &list.commands {
            self.command(command)?;
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn Error>> {
        self.draw_with_fog(list, width, height, None)
    }
    pub fn draw_with_fog(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
        fog: Option<(
            &mindustry::graphics::fog_renderer::FogFrame,
            mindustry::graphics::Viewport,
        )>,
    ) -> Result<(), Box<dyn Error>> {
        self.draw_world(list, width, height, fog, None)
    }

    pub fn draw_world(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
        fog: Option<(
            &mindustry::graphics::fog_renderer::FogFrame,
            mindustry::graphics::Viewport,
        )>,
        pixel_size: Option<[u32; 2]>,
    ) -> Result<(), Box<dyn Error>> {
        let steps: Vec<RenderStep<'_, std::convert::Infallible>> = list.commands.iter()
            .enumerate().map(|(index, command)| RenderStep::command(index, command)).collect();
        self.draw_steps(steps, width, height, fog, pixel_size, None, None,
            |renderer, stage, _, extent| match stage {
                RenderStage::Request(value) => match value {},
                RenderStage::Lights { target } => { renderer.composite_prepared_light(extent, target); Ok(()) },
            })
    }
    pub(crate) fn draw_world_with_blocks(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
        fog: Option<(
            &mindustry::graphics::fog_renderer::FogFrame,
            mindustry::graphics::Viewport,
        )>,
        pixel_size: Option<[u32; 2]>,
        blocks: &mut block_cache_frame::BlockFrame<'_>,
        weather: &mut weather_gpu::WeatherFrame<'_>,
    ) -> Result<(), Box<dyn Error>> {
        let shields = blocks.settings.get_bool("animatedwater").then_some(shield_gpu::ShieldFrame {
            view: blocks.view,
            time: blocks.world.time,
            ui_scale: blocks.ui_scale,
        });
        let bloom = blocks.settings.get_bool_or("bloom", true).then_some(GameBloomSettings {
            intensity: blocks.settings.get_int_or("bloomintensity", 6) as f32 / 4.0 + 1.0,
            blur_passes: blocks.settings.get_int_or("bloomblur", 1),
        });
        self.sync_game_bloom(bloom.is_some())?;
        let underwater = &mut list.underwater_draw;
        let mut steps: Vec<RenderStep<'_, &WorldDrawRequest>> = list.commands.iter()
            .enumerate().map(|(index, command)| RenderStep::command(index, command)).collect();
        steps.extend(list.world_requests.iter().enumerate().map(|(order, request)| RenderStep {
            z: request.z,
            command_index: request.command_index,
            request_order: Some(order),
            operation: RenderOperation::World(request),
        }));
        self.draw_steps(steps, width, height, fog, pixel_size, shields, bloom,
            |renderer, stage, outer, extent| {
                let request = match stage {
                    RenderStage::Lights { target } => {
                        blocks.prepare_marker_lights(renderer, &weather.definitions.definitions)?;
                        renderer.composite_prepared_light(extent, target);
                        return Ok(());
                    }
                    RenderStage::Request(request) => request,
                };
                let mut transform = request.transform;
                if let Some(outer) = outer { transform.mul_left(outer); }
                renderer.set_draw_state(request.mix, request.blend, &transform);
                match &request.kind {
                    WorldDrawKind::Floor { view, process_changes, ignore_walls } => {
                        renderer.draw_floor_frame(blocks, underwater, mindustry::graphics::Viewport {
                            x: view[0], y: view[1], width: view[2], height: view[3],
                        }, *process_changes, *ignore_walls, &transform, extent)
                    }
                    WorldDrawKind::FloorWalls { view } => {
                        renderer.draw_floor_walls(blocks, mindustry::graphics::Viewport {
                            x: view[0], y: view[1], width: view[2], height: view[3],
                        }, &transform, extent)
                    }
                    WorldDrawKind::WeatherLayer { state, layer } => {
                        let view = mindustry::type_::weather::render::WeatherView {
                            camera: blocks.view,
                            screen_width: blocks.screen_size[0] as f32,
                            screen_height: blocks.screen_size[1] as f32,
                            min_scale: weather.min_scale,
                            time: blocks.world.time,
                        };
                        renderer.draw_weather_layer(
                            blocks.world, weather.definitions, state, *layer, view,
                            *weather.weather_alpha, &transform,
                        )
                    }
                    WorldDrawKind::BuildingCacheLayer { layer } => {
                        blocks.draw_cached_layer(renderer, *layer, &transform, extent)
                    }
                    WorldDrawKind::LogicDisplay(pass) => {
                        renderer.run_display_pass(blocks.world, blocks.units, pass, request, transform)
                    }
                    WorldDrawKind::BlockMask { kind, view } => {
                        blocks.draw_mask(renderer, *kind, mindustry::graphics::Viewport {
                            x: view[0], y: view[1], width: view[2], height: view[3],
                        }, &transform)
                    }
                }
            })
    }
    fn draw_steps<T>(
        &mut self,
        mut steps: Vec<RenderStep<'_, T>>,
        width: u32,
        height: u32,
        fog: Option<(
            &mindustry::graphics::fog_renderer::FogFrame,
            mindustry::graphics::Viewport,
        )>,
        pixel_size: Option<[u32; 2]>,
        shields: Option<shield_gpu::ShieldFrame>,
        bloom: Option<GameBloomSettings>,
        mut world_request: impl FnMut(&mut Self, RenderStage<T>, Option<&Mat>, [u32; 2]) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let mut performance_ui = false;
        PerfCounter::Render.begin_part();
        let result = (|| {
        self.building_caches.collect();
        if let Some((frame, _)) = fog {
            self.fog.prepare(&self.gl, frame, self.screen_target)?;
        }
        let mut target = self.screen_target;
        let mut extent = [width, height];
        let pixel_transform = pixel_size.map(|[w, h]| Mat::from_values([
            w as f32 / width as f32, 0.0, 0.0,
            0.0, h as f32 / height as f32, 0.0,
            0.0, 0.0, 1.0,
        ]));
        if let Some(size) = pixel_size {
            self.pixelator.begin(&self.gl, size)?;
            target = Some(self.pixelator.framebuffer());
            extent = size;
        }
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            self.gl.viewport(0, 0, extent[0] as i32, extent[1] as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            // Renderer.draw clears its current target after Pixelator's
            // transparent begin, just as the source drawPixelate -> draw pair.
            self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl
                .uniform_2_f32(Some(&self.viewport), extent[0] as f32, extent[1] as f32);
            self.gl.uniform_matrix_3_f32_slice(
                Some(&self.transform_uniform),
                false,
                &mindustry::arc::math::Mat::new().val,
            );
        }
        self.clips.clear();
        // Renderer.draw registers these callbacks even if the enclosed layer
        // range happens to be empty. They precede equal-Z entity submissions.
        if bloom.is_some() {
            steps.push(RenderStep::post_process(PostProcessBoundary::BloomCapture));
            steps.push(RenderStep::post_process(PostProcessBoundary::BloomComposite));
        }
        if shields.is_some() {
            steps.push(RenderStep::post_process(PostProcessBoundary::BuildBeamCapture));
            steps.push(RenderStep::post_process(PostProcessBoundary::BuildBeamComposite));
        }
        // Requests occupy their original submission positions before the
        // primitive at command_index. Preserve same-Z request and primitive
        // ordering without mutating the source indices after one draw.
        steps.sort_by(|a, b| a.z.total_cmp(&b.z)
            .then_with(|| matches!(&b.operation, RenderOperation::PostProcess(_))
                .cmp(&matches!(&a.operation, RenderOperation::PostProcess(_))))
            .then_with(|| a.command_index.cmp(&b.command_index))
            .then_with(|| match (a.request_order, b.request_order) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }));
        let mut composited = false;
        let mut light_composited = false;
        let mut pixel_finished = pixel_size.is_none();
        let mut sprite_run = None;
        let mut sprite_vertices = Vec::new();
        let mut shield_active = false;
        let mut beam_active = false;
        let mut bloom_active = false;
        let mut bloom_extent = [width, height];
        let mut bloom_transform = None;
        for step in steps {
            // Draw.drawRange(Layer.shields, 1): combine every shield into one
            // mask before applying the original ripples, outline and alpha.
            if let Some(frame) = shields {
                if shield_active && step.z >= mindustry::graphics::Layer::SHIELDS + 1.0 {
                    self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                    self.composite_shields(frame, target, extent);
                    shield_active = false;
                }
                if !shield_active
                    && step.z >= mindustry::graphics::Layer::SHIELDS - 1.0
                    && step.z < mindustry::graphics::Layer::SHIELDS + 1.0
                {
                    self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                    self.shields.begin(&self.gl, [width, height])?;
                    self.effect_mask_alpha_blending = true;
                    shield_active = true;
                    unsafe {
                        self.gl.use_program(Some(self.program));
                        self.gl.bind_vertex_array(Some(self.vao));
                        self.gl.uniform_2_f32(Some(&self.viewport), width as f32, height as f32);
                    }
                }
            }
            if !light_composited && step.z >= mindustry::graphics::Layer::LIGHT {
                self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                world_request(self, RenderStage::Lights { target }, None, extent)?;
                light_composited = true;
            }
            if !composited && step.z >= mindustry::graphics::Layer::FOG_OF_WAR {
                self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                if let Some((frame, view)) = fog {
                    self.fog.composite(&self.gl, frame, view, extent[0], extent[1], target);
                    unsafe {
                        self.gl.use_program(Some(self.program));
                        self.gl.bind_vertex_array(Some(self.vao));
                    }
                }
                composited = true;
            }
            // register() is queued at Layer.end, before world end overlays and
            // the full-resolution UI. Fog/light must remain inside the same FBO.
            if !pixel_finished && step.z >= mindustry::graphics::Layer::END {
                self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                self.pixelator.end(&self.gl, [width, height], self.screen_target);
                extent = [width, height];
                target = self.screen_target;
                pixel_finished = true;
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                    self.gl.uniform_2_f32(Some(&self.viewport), width as f32, height as f32);
                }
            }
            // effectBuffer keeps full graphics dimensions inside Pixelator.
            // Bloom likewise has its own full-size capture; its original resize
            // updates only when quarter-size dimensions change, hence the
            // explicit projection for the actual retained capture extent.
            let outer = if bloom_active { bloom_transform.as_ref() }
                else if pixel_finished || shield_active || beam_active { None }
                else { pixel_transform.as_ref() };
            let draw_extent = if bloom_active { bloom_extent }
                else if shield_active || beam_active { [width, height] }
                else { extent };
            // UI.draw follows Renderer.draw in the original loop. This backend
            // submits both in one stream; switch timing without splitting a run.
            if !performance_ui && step.z > mindustry::graphics::Layer::MAX {
                PerfCounter::Render.end_part();
                PerfCounter::Ui.begin_part();
                performance_ui = true;
            }
            match step.operation {
                RenderOperation::PostProcess(boundary) => {
                    self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                    match boundary {
                        PostProcessBoundary::BloomCapture => {
                            let gpu = self.game_bloom.as_mut().unwrap();
                            gpu.begin(&self.gl, [width, height])?;
                            bloom_extent = gpu.capture_size();
                            bloom_transform = Some(Mat::from_values([
                                bloom_extent[0] as f32 / width as f32, 0.0, 0.0,
                                0.0, bloom_extent[1] as f32 / height as f32, 0.0,
                                0.0, 0.0, 1.0,
                            ]));
                            bloom_active = true;
                            self.restore_post_process_state(bloom_extent);
                        }
                        PostProcessBoundary::BloomComposite => {
                            let settings = bloom.unwrap();
                            self.game_bloom.as_ref().unwrap().composite(&self.gl,
                                settings.intensity, settings.blur_passes, target, extent)?;
                            bloom_active = false;
                            self.restore_post_process_state(extent);
                        }
                        PostProcessBoundary::BuildBeamCapture => {
                            self.shields.begin(&self.gl, [width, height])?;
                            self.effect_mask_alpha_blending = true;
                            beam_active = true;
                            self.restore_post_process_state([width, height]);
                        }
                        PostProcessBoundary::BuildBeamComposite => {
                            self.build_beam.composite(&self.gl, shields.unwrap(),
                                self.shields.texture(), target, extent);
                            self.effect_mask_alpha_blending = false;
                            beam_active = false;
                            self.restore_post_process_state(extent);
                        }
                    }
                }
                RenderOperation::Command(command) => {
                    // Flush even on the same atlas page before a temporary filter change.
                    if let (false, Primitive::Sprite { region, center, size, origin, rotation }) =
                        (command.force_nearest, &command.primitive)
                    {
                        let (points, uv, texture) = self.sprite_geometry(region, *center, *size, *origin, *rotation)?;
                        let mut transform = command.transform;
                        if let Some(outer) = outer { transform.mul_left(outer); }
                        let run = SpriteRun { texture, mix: command.mix, blend: command.blend, transform };
                        if sprite_run.as_ref().is_some_and(|active| !active.matches(&run)) {
                            self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                        }
                        sprite_run = Some(run);
                        append_quad(&mut sprite_vertices, points, uv, command.color);
                    } else {
                        self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                        self.command_with_transform(command, outer)?;
                    }
                }
                RenderOperation::World(request) => {
                    self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                    world_request(self, RenderStage::Request(request), outer, draw_extent)?;
                }
            }
        }
        self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
        if shield_active {
            self.composite_shields(shields.unwrap(), target, extent);
        }
        if !light_composited {
            world_request(self, RenderStage::Lights { target }, None, extent)?;
        }
        if !composited {
            if let Some((frame, view)) = fog {
                self.fog.composite(&self.gl, frame, view, extent[0], extent[1], target);
            }
        }
        if !pixel_finished {
            self.pixelator.end(&self.gl, [width, height], self.screen_target);
        }
        Ok(())
        })();
        if performance_ui {
            PerfCounter::Ui.end_part();
        } else {
            PerfCounter::Render.end_part();
        }
        result
    }
    fn sync_game_bloom(&mut self, enabled: bool) -> Result<(), Box<dyn Error>> {
        if enabled {
            if self.game_bloom.is_none() {
                self.game_bloom = Some(game_bloom_gpu::GameBloomGpu::new(&self.gl, &self.bloom_sources)?);
            }
        } else if let Some(bloom) = self.game_bloom.take() {
            bloom.dispose(&self.gl);
        }
        Ok(())
    }
    fn restore_post_process_state(&self, extent: [u32; 2]) {
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.uniform_2_f32(Some(&self.viewport), extent[0] as f32, extent[1] as f32);
        }
    }
    fn composite_shields(
        &mut self, frame: shield_gpu::ShieldFrame,
        target: Option<glow::Framebuffer>, extent: [u32; 2],
    ) {
        self.shields.composite(&self.gl, frame, target, extent);
        self.effect_mask_alpha_blending = false;
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.uniform_2_f32(Some(&self.viewport), extent[0] as f32, extent[1] as f32);
        }
    }
    fn composite_prepared_light(&mut self, extent: [u32; 2], target: Option<glow::Framebuffer>) {
        if let Some(ambient) = self.light_ambient {
            self.light.composite(&self.gl, ambient, extent[0], extent[1], target);
            unsafe { self.gl.use_program(Some(self.program)); self.gl.bind_vertex_array(Some(self.vao)); }
        }
    }

    pub fn prepare_light(
        &mut self,
        mut list: Option<DrawList>,
        view: mindustry::graphics::Viewport,
        width: u32,
        height: u32,
        ambient: Color,
    ) -> Result<(), Box<dyn Error>> {
        self.light_ambient = list.as_ref().map(|_| ambient);
        if let Some(list) = &mut list {
            let [w, h] = self.light.begin(&self.gl, width, height)?;
            let scale = w as f32 / view.width;
            crate::camera::Camera {
                x: view.x,
                y: view.y,
                scale,
                target_scale: scale,
                pixelated_view: None,
            }
            .project_view(list, w, h, view);
            unsafe {
                self.gl.use_program(Some(self.program));
                self.gl.bind_vertex_array(Some(self.vao));
                self.gl
                    .uniform_2_f32(Some(&self.viewport), w as f32, h as f32);
                self.gl.uniform_matrix_3_f32_slice(
                    Some(&self.transform_uniform),
                    false,
                    &mindustry::arc::math::Mat::new().val,
                );
            }
            for command in &list.commands {
                self.command(command)?;
            }
            self.light.finish(&self.gl, width, height, self.screen_target);
        }
        Ok(())
    }

    fn set_transform(&self, matrix: Option<&mindustry::arc::math::Mat>) {
        unsafe {
            self.gl.uniform_matrix_3_f32_slice(
                Some(&self.transform_uniform),
                false,
                &matrix
                    .map(|m| m.val)
                    .unwrap_or(mindustry::arc::math::Mat::new().val),
            );
        }
    }
    // Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
    pub(crate) fn upload_logic_pixels(
        &mut self,
        name: &str,
        image: &mindustry::graphics::unit_icons::RgbaImage,
    ) -> Result<(), Box<dyn Error>> {
        self.upload_logic_rgba(name, image.width, image.height, &image.pixels)
    }

    fn upload_logic_rgba(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), Box<dyn Error>> {
        let path = PathBuf::from(format!("logic-pixels://{name}"));
        let original = self.textures.get(&path).cloned();
        self.upload_logic_rgba_owned(name, width, height, pixels, original)?;
        Ok(())
    }

    fn upload_canvas_texture(
        &mut self, name: &str,
        canvas: &mut mindustry::world::blocks::logic::canvas_block::CanvasTexture,
    ) -> Result<(), Box<dyn Error>> {
        let original = canvas.allocation.as_ref().map(|allocation| Texture {
            allocation: allocation.clone(), width: canvas.width as u32,
            height: canvas.height as u32, fixed_linear: Some(false),
        });
        let allocation = self.upload_logic_rgba_owned(name, canvas.width as u32,
            canvas.height as u32, &canvas.rgba, original)?;
        canvas.allocation = Some(allocation);
        Ok(())
    }

    fn upload_logic_rgba_owned(
        &mut self, name: &str, width: u32, height: u32, pixels: &[u8], original: Option<Texture>,
    ) -> Result<mindustry::graphics::draw::TextureAllocation, Box<dyn Error>> {
        let path = PathBuf::from(format!("logic-pixels://{name}"));
        let mut texture = if let Some(texture) = original {
            unsafe {
                self.gl.bind_texture(glow::TEXTURE_2D, texture.binding());
                if texture.width == width && texture.height == height {
                    self.gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        0,
                        width as i32,
                        height as i32,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(pixels)),
                    );
                } else {
                    self.gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        width as i32,
                        height as i32,
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(Some(pixels)),
                    );
                }
            }
            Texture {
                width,
                height,
                ..texture
            }
        } else {
            unsafe { upload(&self.gl, width, height, pixels)? }
        };
        texture.fixed_linear = Some(false);
        self.filter(&texture);
        let allocation = texture.allocation.clone();
        self.textures.insert(path.clone(), texture);
        let identity = self
            .regions
            .get(name)
            .map(|region| region.identity)
            .unwrap_or_else(RegionIdentity::fresh);
        self.regions.insert(
            name.into(),
            Region {
                identity,
                image: path,
                uv: [0.0, 0.0, 1.0, 1.0],
                width: width as f32,
                height: height as f32,
                original: [width as f32, height as f32],
                offset: [0.0; 2],
                splits: None,
                pads: None,
                raw_nine: false,
            },
        );
        Ok(allocation)
    }

    pub(crate) fn remove_logic_pixels(&mut self, name: &str) {
        let texture = self
            .textures
            .remove(&PathBuf::from(format!("logic-pixels://{name}")))
            .unwrap();
        self.regions.remove(name);
        unsafe {
            texture.dispose();
        }
    }

    pub fn capture(&self, path: &Path, width: u32, height: u32) -> Result<(), Box<dyn Error>> {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            self.gl.finish();
            self.gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        let mut image = image::RgbaImage::from_raw(width, height, pixels).unwrap();
        image::imageops::flip_vertical_in_place(&mut image);
        image.save(path)?;
        Ok(())
    }

    pub fn set_linear(&mut self, linear: bool) {
        self.linear = linear;
        for texture in self.textures.values() {
            self.filter(texture);
        }
    }
    pub fn register_rgba(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), Box<dyn Error>> {
        self.register_filtered_rgba(name, width, height, pixels, None)
    }

    /// UI ColorPicker's hue texture is always linear, even when world sprites
    /// switch to nearest filtering. The sampler policy stays with the texture.
    pub fn register_linear_rgba(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), Box<dyn Error>> {
        self.register_filtered_rgba(name, width, height, pixels, Some(true))
    }

    /// A new standalone Texture uses nearest filtering independently of atlas settings.
    pub fn register_nearest_rgba(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), Box<dyn Error>> {
        self.register_filtered_rgba(name, width, height, pixels, Some(false))
    }

    /// Dispose a standalone generated Texture, such as Maps.removeMap's preview.
    pub fn remove_generated_texture(&mut self, name: &str) {
        let region = self.regions.remove(name).unwrap();
        let texture = self.textures.remove(&region.image).unwrap();
        self.source_images.remove(name);
        unsafe { texture.dispose() };
    }

    fn register_filtered_rgba(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
        fixed_linear: Option<bool>,
    ) -> Result<(), Box<dyn Error>> {
        let mut texture = unsafe { upload(&self.gl, width, height, pixels)? };
        texture.fixed_linear = fixed_linear;
        self.filter(&texture);
        self.source_images.insert(name.to_owned(), mindustry::graphics::unit_icons::RgbaImage { width, height, pixels: pixels.to_vec() });
        let path = PathBuf::from(format!("generated://{name}"));
        if let Some(old) = self.textures.insert(path.clone(), texture) {
            unsafe {
                old.dispose();
            }
        }
        self.regions.insert(
            name.into(),
            Region {
                identity: RegionIdentity::fresh(),
                image: path,
                uv: [0.0, 0.0, 1.0, 1.0],
                width: width as f32,
                height: height as f32,
                original: [width as f32, height as f32],
                offset: [0.0; 2],
                splits: None,
                pads: None,
                raw_nine: false,
            },
        );
        Ok(())
    }

    /// Repeated writes replace only the patch allocation; the first write owns
    /// the original region's complete atlas metadata and generated GPU texture.
    pub fn replace_patch_region(
        &mut self,
        name: &str,
        image: &mindustry::graphics::unit_icons::RgbaImage,
    ) -> Result<PatchRegionSnapshot, Box<dyn Error>> {
        let texture = unsafe { upload(&self.gl, image.width, image.height, &image.pixels)? };
        self.filter(&texture);
        let snapshot = self.snapshot_patch_region(name, None);
        let path = PathBuf::from(format!("patch://region/{}", snapshot.generation));
        self.discard_owned_patch_texture(name);
        self.textures.insert(path.clone(), texture);
        self.patch_regions.get_mut(name).unwrap().last_mut().unwrap().owned_texture = Some(path.clone());
        self.regions.insert(
            name.into(),
            Region {
                identity: RegionIdentity::fresh(),
                image: path,
                uv: [0.0, 0.0, 1.0, 1.0],
                width: image.width as f32,
                height: image.height as f32,
                original: [image.width as f32, image.height as f32],
                offset: [0.0; 2],
                splits: None,
                pads: None,
                raw_nine: false,
            },
        );
        self.source_images.insert(name.into(), image.clone());
        Ok(snapshot)
    }

    fn snapshot_patch_region(&mut self, name: &str, atlas: Option<u64>) -> PatchRegionSnapshot {
        if let Some(state) = self.patch_regions.get(name).and_then(|states| states.last()) {
            if state.atlas == atlas {
                return PatchRegionSnapshot { generation: state.generation };
            }
        }
        let region = self.regions.remove(name);
        // Atlas pages stay with their owner. A one-region generated allocation
        // moves into the snapshot until this layer is restored or unlinked.
        let generated_texture = region.as_ref().and_then(|region| {
            region.image.to_string_lossy().starts_with("generated://")
                .then(|| self.textures.remove(&region.image)).flatten()
        });
        let generation = self.next_patch_generation;
        self.next_patch_generation += 1;
        self.patch_regions.entry(name.into()).or_default().push(PatchRegionState {
            generation,
            atlas,
            region,
            source_image: self.source_images.remove(name),
            generated_texture,
            owned_texture: None,
        });
        PatchRegionSnapshot { generation }
    }

    fn record_patch_atlas_region(
        &mut self,
        atlas: u64,
        name: &str,
        snapshot: PatchRegionSnapshot,
    ) {
        let snapshots = self.patch_atlases.get_mut(&atlas).unwrap()
            .regions.entry(name.into()).or_default();
        if snapshots.last().is_none_or(|previous| previous.generation != snapshot.generation) {
            snapshots.push(snapshot);
        }
    }

    fn discard_owned_patch_texture(&mut self, name: &str) {
        if let Some(path) = self.patch_regions.get_mut(name).unwrap().last_mut().unwrap().owned_texture.take() {
            let texture = self.textures.remove(&path).unwrap();
            unsafe { texture.dispose() };
        }
    }

    pub fn restore_patch_region(
        &mut self,
        name: &str,
        snapshot: PatchRegionSnapshot,
    ) -> Result<(), Box<dyn Error>> {
        let mut states = self.patch_regions.remove(name).unwrap();
        let index = states.iter().position(|state| state.generation == snapshot.generation).unwrap();
        let state = states.remove(index);
        if let Some(path) = state.owned_texture {
            let texture = self.textures.remove(&path).unwrap();
            unsafe { texture.dispose() };
        }
        if let Some(covering) = states.get_mut(index) {
            // Another owner still covers this slot. Unlink only this layer:
            // its successor must restore what preceded us, not our disposed
            // atlas page. The currently published region is left untouched.
            if let Some(texture) = covering.generated_texture.take() {
                unsafe { texture.dispose() };
            }
            covering.region = state.region;
            covering.source_image = state.source_image;
            covering.generated_texture = state.generated_texture;
        } else {
            self.regions.remove(name);
            if let Some(region) = state.region {
                if let Some(texture) = state.generated_texture.clone() {
                    self.filter(&texture);
                    if let Some(replaced) = self.textures.insert(region.image.clone(), texture) {
                        replaced.dispose();
                    }
                }
                self.regions.insert(name.into(), region);
            }
            self.source_images.remove(name);
            if let Some(image) = state.source_image {
                self.source_images.insert(name.into(), image);
            }
        }
        if !states.is_empty() {
            self.patch_regions.insert(name.into(), states);
        }
        Ok(())
    }

    /// MapImagesView's rename moves the existing atlas region, not its page.
    /// The old slot retains its original undo record; the new slot gets its own
    /// record under the same atlas owner, so unload restores both names.
    pub(super) fn map_asset_rename_region(&mut self, old: &str, new: &str) {
        let Some(region) = self.regions.remove(old) else {
            // The original UI still permits renaming an unpacked image asset.
            return;
        };
        let source_image = self.source_images.remove(old);
        let atlas = self.patch_regions.get(old)
            .and_then(|states| states.last()).and_then(|state| state.atlas);
        if let Some(generation) = atlas {
            let previous = self.snapshot_patch_region(new, Some(generation));
            self.record_patch_atlas_region(generation, new, previous);
        }
        // Moving Region preserves its identity, texture allocation, UVs,
        // dimensions, nine-patch metadata, and filtering on the shared page.
        self.regions.insert(new.into(), region);
        self.source_images.remove(new);
        if let Some(image) = source_image {
            self.source_images.insert(new.into(), image);
        }
    }

    /// MapImagesView's delete removes the atlas lookup and drawable lookup.
    /// Drawables use this same region table in the native renderer; there is no
    /// second dynamic drawable cache. Page allocation and undo ownership stay
    /// alive until the owning DataImagePacker is unloaded.
    pub(super) fn map_asset_remove_region(&mut self, name: &str) {
        self.regions.remove(name);
        self.source_images.remove(name);
    }

    pub fn maximum_texture_size(&self) -> i32 {
        unsafe { self.gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) }
    }

    /// DataImagePacker.addTexture publishes an independent net-prefixed atlas
    /// region. Its ordinary Texture sampler is nearest, not the patch filter.
    pub fn install_stream_texture(
        &mut self,
        owner: usize,
        name: &str,
        image: mindustry::graphics::unit_icons::RgbaImage,
    ) -> Result<String, Box<dyn Error>> {
        self.remove_stream_texture(owner, name);
        let mut texture = unsafe { upload(&self.gl, image.width, image.height, &image.pixels)? };
        texture.fixed_linear = Some(false);
        self.filter(&texture);
        let path = PathBuf::from(format!("stream-texture://{owner}/{name}"));
        let region_name = format!("net-{name}");
        self.textures.insert(path.clone(), texture);
        self.stream_textures.entry(owner).or_default().insert(name.into(), path.clone());
        self.regions.insert(region_name.clone(), Region {
            identity: RegionIdentity::fresh(),
            image: path,
            uv: [0.0, 0.0, 1.0, 1.0],
            width: image.width as f32,
            height: image.height as f32,
            original: [image.width as f32, image.height as f32],
            offset: [0.0; 2],
            splits: None,
            pads: None,
            raw_nine: false,
        });
        self.source_images.insert(region_name.clone(), image);
        Ok(region_name)
    }

    pub fn remove_stream_texture(&mut self, owner: usize, name: &str) {
        if let Some(path) = self.stream_textures.get_mut(&owner).and_then(|images| images.remove(name)) {
            self.regions.remove(&format!("net-{name}"));
            self.source_images.remove(&format!("net-{name}"));
            let texture = self.textures.remove(&path).unwrap();
            unsafe { texture.dispose() };
        }
    }

    pub fn clear_stream_textures(&mut self, owner: usize) {
        let Some(images) = self.stream_textures.remove(&owner) else {
            return;
        };
        for (name, path) in images {
            self.regions.remove(&format!("net-{name}"));
            self.source_images.remove(&format!("net-{name}"));
            let texture = self.textures.remove(&path).unwrap();
            unsafe { texture.dispose() };
        }
    }

    pub fn has_stream_textures(&self, owner: usize) -> bool {
        self.stream_textures.get(&owner).is_some_and(|images| !images.is_empty())
    }

    pub fn patch_environment_size(&self) -> Result<[u32; 2], String> {
        let region = self.regions.get("data-patch-reserved-env")
            .ok_or("Missing atlas region: data-patch-reserved-env")?;
        Ok([region.width as u32, region.height as u32])
    }

    /// Allocate the undo owner before uploading the first page, so a partially
    /// installed atlas still has the same real unload path as a complete one.
    pub fn begin_patch_atlas(&mut self) -> PatchAtlasSnapshot {
        let generation = self.next_patch_generation;
        self.next_patch_generation += 1;
        self.patch_atlases.insert(generation, PatchAtlasState::default());
        PatchAtlasSnapshot { generation }
    }

    pub fn install_patch_page(
        &mut self,
        snapshot: &PatchAtlasSnapshot,
        page: &PatchAtlasPage,
    ) -> Result<(), Box<dyn Error>> {
        let texture = unsafe {
            upload(&self.gl, page.image.width, page.image.height, &page.image.pixels)?
        };
        self.filter(&texture);
        let state = self.patch_atlases.get_mut(&snapshot.generation).unwrap();
        let path = PathBuf::from(format!("patch://atlas/{}/{}", snapshot.generation, state.pages.len()));
        state.pages.push(path.clone());
        self.textures.insert(path.clone(), texture.clone());
        self.install_patch_page_regions(snapshot, page, &path, texture, [0, 0]);
        Ok(())
    }

    pub fn install_patch_environment(
        &mut self,
        snapshot: &PatchAtlasSnapshot,
        page: &PatchAtlasPage,
    ) -> Result<(), Box<dyn Error>> {
        let (reserved, texture) = self.region("data-patch-reserved-env")?;
        let position = [
            (reserved.uv[0] * texture.width as f32).round() as u32,
            (reserved.uv[1] * texture.height as f32).round() as u32,
        ];
        // Read the actual original GPU texels, not a disk image or regenerated
        // approximation: other users continue sharing this exact atlas texture.
        let mut original = mindustry::graphics::unit_icons::RgbaImage::new(texture.width, texture.height);
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, texture.binding());
            if self.gl.version().is_embedded {
                let read_framebuffer = self.gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
                let draw_framebuffer = self.gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
                let framebuffer = self.gl.create_framebuffer()?;
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(framebuffer));
                self.gl.framebuffer_texture_2d(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D, texture.binding(), 0);
                self.gl.read_buffer(glow::COLOR_ATTACHMENT0);
                // Preserve texture row order; screenshot Y inversion does not apply.
                self.gl.read_pixels(0, 0, texture.width as i32, texture.height as i32,
                    glow::RGBA, glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut original.pixels)));
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read_framebuffer);
                self.gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw_framebuffer);
                self.gl.delete_framebuffer(framebuffer);
            } else {
                self.gl.get_tex_image(glow::TEXTURE_2D, 0, glow::RGBA, glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut original.pixels)));
            }
        }
        let mut pixels = mindustry::graphics::unit_icons::RgbaImage::new(page.image.width, page.image.height);
        pixels.draw_region(&original, position[0] as i32, position[1] as i32,
            page.image.width as i32, page.image.height as i32, 0, 0, false);
        let source_image = self.source_images.insert("data-patch-reserved-env".into(), page.image.clone());
        self.patch_atlases.get_mut(&snapshot.generation).unwrap().environment = Some(PatchEnvironmentState {
            image: reserved.image.clone(), position, pixels, source_image,
        });
        self.write_patch_texture(texture.clone(), position, &page.image);
        self.install_patch_page_regions(snapshot, page, &reserved.image, texture, position);
        Ok(())
    }

    fn write_patch_texture(
        &self,
        texture: Texture,
        position: [u32; 2],
        image: &mindustry::graphics::unit_icons::RgbaImage,
    ) {
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, texture.binding());
            self.gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, position[0] as i32, position[1] as i32,
                image.width as i32, image.height as i32, glow::RGBA, glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&image.pixels)));
        }
    }

    fn install_patch_page_regions(
        &mut self,
        atlas: &PatchAtlasSnapshot,
        page: &PatchAtlasPage,
        path: &Path,
        texture: Texture,
        origin: [u32; 2],
    ) {
        for rect in &page.regions {
            let previous = self.snapshot_patch_region(&rect.name, Some(atlas.generation));
            self.discard_owned_patch_texture(&rect.name);
            self.record_patch_atlas_region(atlas.generation, &rect.name, previous);
            let x = origin[0] + rect.x;
            let y = origin[1] + rect.y;
            self.regions.insert(rect.name.clone(), Region {
                identity: RegionIdentity::fresh(),
                image: path.to_path_buf(),
                uv: [x as f32 / texture.width as f32, y as f32 / texture.height as f32,
                    (x + rect.width) as f32 / texture.width as f32,
                    (y + rect.height) as f32 / texture.height as f32],
                width: rect.width as f32, height: rect.height as f32,
                original: rect.original.map(|value| value as f32),
                offset: [rect.offset[0] as f32, rect.original[1] as f32 - rect.height as f32 - rect.offset[1] as f32],
                splits: rect.splits.map(|values| values.map(|value| value as f32)),
                pads: rect.splits.and(rect.pads).map(|values| values.map(|value| value as f32)),
                raw_nine: false,
            });
            let mut image = mindustry::graphics::unit_icons::RgbaImage::new(rect.width, rect.height);
            image.draw_region(&page.image, rect.x as i32, rect.y as i32,
                rect.width as i32, rect.height as i32, 0, 0, false);
            self.source_images.insert(rect.name.clone(), image);
        }
    }

    pub fn restore_patch_atlas(&mut self, snapshot: PatchAtlasSnapshot) -> Result<(), Box<dyn Error>> {
        let atlas = self.patch_atlases.remove(&snapshot.generation).unwrap();
        for (name, snapshots) in atlas.regions {
            for previous in snapshots.into_iter().rev() {
                self.restore_patch_region(&name, previous)?;
            }
        }
        if let Some(environment) = atlas.environment {
            let texture = self.textures[&environment.image].clone();
            self.write_patch_texture(texture.clone(), environment.position, &environment.pixels);
            self.source_images.remove("data-patch-reserved-env");
            if let Some(image) = environment.source_image {
                self.source_images.insert("data-patch-reserved-env".into(), image);
            }
        }
        for page in atlas.pages {
            let texture = self.textures.remove(&page).unwrap();
            unsafe { texture.dispose() };
        }
        Ok(())
    }

    /// TextureAtlas.setErrorRegion initializes an unset error object once.
    /// The reference survives replacement of its old name in the atlas map.
    pub fn set_error_region(&mut self, name: &str) -> bool {
        if self.error_region.is_some() || !self.regions.contains_key(name) {
            return false;
        }
        self.error_region = Some((name.into(), self.regions[name].clone()));
        true
    }
    pub fn prepare_units(
        &mut self,
        units: &mut mindustry::entities::UnitTypeStore,
    ) -> Result<(), Box<dyn Error>> {
        use mindustry::graphics::unit_icons::{self, RgbaImage};
        let mut images = self.source_images.clone();
        for (name, region) in &self.regions {
            // Mod createIcons already ran against the live packer. Do not
            // reconstruct its disposed pixmaps during later content binding.
            if region.image.to_string_lossy().starts_with("mod-atlas:") {
                continue;
            }
            if self.patch_regions.contains_key(name) || region.image.to_string_lossy().starts_with("stream-texture:") {
                images.insert(name.clone(), self.source_images[name].clone());
                continue;
            }
            if region.image.to_string_lossy().starts_with("generated:") {
                continue;
            }
            let image = image::open(&region.image)?.into_rgba8();
            let left = (region.uv[0] * image.width() as f32).round() as u32;
            let top = (region.uv[1] * image.height() as f32).round() as u32;
            let cropped = image::imageops::crop_imm(
                &image,
                left,
                top,
                region.width as u32,
                region.height as u32,
            )
            .to_image();
            images.insert(
                name.clone(),
                RgbaImage {
                    width: cropped.width(),
                    height: cropped.height(),
                    pixels: cropped.into_raw(),
                },
            );
        }
        let mut generated = Vec::new();
        for unit in units.values().filter(|unit| {
            !self.packed_atlas
                && !self.base_generated
                && !matches!(&unit.minfo.origin, Some(mindustry::ctype::ModOrigin::Mod { .. }))
        }) {
            generated.extend(unit_icons::generate(
                unit,
                |name| images.get(name).cloned(),
                |name| images.contains_key(name),
            )?);
        }
        self.source_images = images;
        for (name, image) in generated {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
        }
        units.for_each_active_mut(|unit| {
            unit.load_icon(self);
            unit.load_regions(self, self.linear);
        });
        Ok(())
    }
    pub fn prepare_content_icons(&mut self, world:&mindustry::core::World, statuses:&mindustry::type_::StatusEffectStore) -> Result<(),Box<dyn Error>> {
        if self.packed_atlas || self.base_generated { return Ok(()); }
        let images=mindustry::graphics::content_icons::generate(&world.items,&world.liquids,statuses,mindustry::game::Team::all(),|name|self.source_images.get(name).cloned())?;
        for (name,image) in images { self.register_rgba(&name,image.width,image.height,&image.pixels)?; }
        // Generators.item-icons reads the original images before packing.
        for item in world.items.iter().filter(|item| !matches!(
            &item.minfo.origin, Some(mindustry::ctype::ModOrigin::Mod { .. })
        )) {
            let name = format!("item-{}", item.name);
            self.regions.get_mut(&name).unwrap()
                .strip_whitespace_center(self.source_images.get_mut(&name).unwrap());
        }
        Ok(())
    }
    pub fn prepare_blocks(
        &mut self,
        world: &mut mindustry::core::World,
        assets: &Path,
    ) -> Result<Vec<mindustry::graphics::block_icons::MissingIconRegion>, Box<dyn Error>> {
        self.prepare_blocks_phase(world, assets, false)
    }
    fn prepare_base_blocks(
        &mut self,
        world: &mut mindustry::core::World,
        assets: &Path,
    ) -> Result<Vec<mindustry::graphics::block_icons::MissingIconRegion>, Box<dyn Error>> {
        self.prepare_blocks_phase(world, assets, true)
    }
    fn prepare_blocks_phase(
        &mut self,
        world: &mut mindustry::core::World,
        assets: &Path,
        base_only: bool,
    ) -> Result<Vec<mindustry::graphics::block_icons::MissingIconRegion>, Box<dyn Error>> {
        let mut missing = Vec::new();
        if !self.packed_atlas && !self.base_generated {
        // Original ImagePacker gas-frames pass. Packed atlases already contain
        // this family; raw sources supply its real fluid stencil before mods.
        let fluid_frames = mindustry::graphics::fluid_generator::generate_fluid_frames(
            self.source_images.get("fluid").ok_or("Missing base atlas fluid stencil")?,
        );
        for (name, image) in fluid_frames {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
        }
        for (name, image) in mindustry::graphics::crack_generator::generate_cracks() {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
        }
        let source_images = mindustry::world::blocks::environment::runtime::EnvironmentRuntime::generate_source_images(
            world, |name| self.source_images.get(name).cloned(),
        )?;
          for (name, image) in source_images.images {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            self.source_images.insert(name, image);
        }
        let mut generated = Vec::new();
          let mut colors = Vec::new();
        for block in world.blocks.active() {
            if !block.generate_icons || matches!(block.minfo.origin, Some(mindustry::ctype::ModOrigin::Mod { .. })) {
                continue;
            }
            let icons = mindustry::graphics::BlockRenderer::generated_icons(world, &block.reference(), self);
            let outlines =
                mindustry::graphics::BlockRenderer::outline_regions(world, &block.reference(), self);
            let floor = world.floor(&block.reference());
            match mindustry::graphics::block_icons::generate(
                block,
                &icons,
                &[],
                &outlines,
                  floor.as_deref(),
                  source_images.gens.get(&block.id()),
                  self,
                |name| self.source_images.get(name).cloned(),
            ) {
                  Ok(result) => {
                      generated.extend(result.images);
                      if let Some(color)=result.map_color {colors.push((block.reference(),color.rgba()));}
                  },
                Err(error) => missing.push(error),
            }
        }
        // Compose all layers at their source coordinates before packing. The
        // environment directory has its own pack.json with center trim disabled.
        let blocks = assets.join("sprites-raw/blocks");
        let environment = blocks.join("environment");
        for (name, region) in &mut self.regions {
            if region.image.starts_with(&blocks) && !region.image.starts_with(&environment)
                && region.splits.is_none()
            {
                region.strip_whitespace_center(self.source_images.get_mut(name).unwrap());
            }
        }
        for (name, image) in generated {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            if !name.ends_with("-ui") {
                self.regions.get_mut(&name).unwrap()
                    .strip_whitespace_center(self.source_images.get_mut(&name).unwrap());
            }
        }
        // The vanilla tools finish ore variants and floor edges before the
        // atlas is published. Use the existing source crops and gens previews.
        self.prepare_terrain_layers(world, &source_images.gens, &mut missing)?;
          for (reference,color) in colors { mindustry::graphics::block_icons::load_color(world.resolve_block_mut(&reference),color); }
          }else if self.packed_atlas {
              let colors=image::open(assets.join("sprites/block_colors.png"))?.into_rgba8();
              for x in 0..colors.width() {
                  if (x as usize)<world.blocks.len() {
                      mindustry::core::ContentLoader::load_block_color(world,x as mindustry::ContentId,u32::from_be_bytes(colors.get_pixel(x,0).0));
                  }
              }
        }
        world.color_mapper.load(&world.blocks);
        let logistics = &world.logistics;
        world.blocks.for_each_active_mut(|block| {
            if !base_only || !matches!(block.minfo.origin, Some(mindustry::ctype::ModOrigin::Mod { .. })) {
                block.load_icon(self);
                // DuctJunction.load sets squareSprite after loading the base regions.
                if matches!(logistics.definition(&block.reference()).as_deref(),
                    Some(mindustry::world::blocks::distribution::runtime::LogisticsBlock::DuctJunction(_))) {
                    block.square_sprite = true;
                }
            }
        });
        // Original drawer load resolves newly packed outline/name regions.
        mindustry::world::blocks::production::runtime::ProductionRuntime::load(world, self);
        mindustry::world::blocks::defense::runtime::DefenseRuntime::load_drawers(
            world, self,
        );
        Ok(missing)
    }
    pub fn logic_font_metrics(&self) -> (i32, i32, Vec<u16>) {
        // Fonts.logic includes a non-empty missingGlyph. FontData.hasGlyph
        // accepts every UTF-16 unit; getGlyph is checked only after unpacking.
        let glyphs = (0u16..=u16::MAX).collect();
        (
            self.fonts.advance(FontKind::Logic, ' ', 16.0) as i32,
            self.fonts.line_height(FontKind::Logic, 16.0) as i32,
            glyphs,
        )
    }
    fn filter(&self, texture: &Texture) {
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, texture.binding());
            let filter = if texture.fixed_linear.unwrap_or(self.linear) {
                glow::LINEAR
            } else {
                glow::NEAREST
            };
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filter as i32);
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, filter as i32);
        }
    }

    // Source: tools/src/mindustry/tools/Generators.java (ore-icons, edges).
    // Only the raw vanilla atlas goes through this pass. Mod createIcons and
    // editor asset regeneration have separate packers and different ore rules.
    fn prepare_terrain_layers(
        &mut self,
        world: &mindustry::core::World,
        gens: &std::collections::BTreeMap<mindustry::ContentId, mindustry::graphics::unit_icons::RgbaImage>,
        missing: &mut Vec<mindustry::graphics::block_icons::MissingIconRegion>,
    ) -> Result<(), Box<dyn Error>> {
        for block in world.blocks.active().filter(|b| b.is_vanilla() && b.kind == mindustry::world::BlockKind::OreBlock) {
            for i in 1..=block.variants {
                let name = format!("{}{i}", block.name);
                let Some(source) = self.source_images.get(&name) else {
                    missing.push(mindustry::graphics::block_icons::MissingIconRegion {
                        block: block.name.clone(), region: name,
                    });
                    continue;
                };
                let image = crate::floor_icons::ore_variant(source)?;
                self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            }
        }
        for block in world.blocks.active() {
            if block.is_modded() || block.is_air() || block.is_overlay() {
                continue;
            }
            let Some(floor) = world.floor(&block.reference()) else { continue };
            let edge_name = format!("{}-edge", block.name);
            if !floor.draw_edge_out || floor.blend_group != block.reference() || self.regions.contains_key(&edge_name) {
                continue;
            }
            // Generators.shallows replaces gens[floor] on each iteration:
            // the *last* blended variant, not name1, supplies the shoreline.
            let base = match gens.get(&block.id()) {
                Some(image) => image,
                None => {
                    let icons = mindustry::graphics::BlockRenderer::generated_icons(world, &block.reference(), self);
                    let icon = &icons[0];
                    if !self.is_found(icon) {
                        continue;
                    }
                    &self.source_images[&icon.name]
                }
            };
            let stencil = &self.source_images["edge-stencil"];
            let pixels = mindustry::graphics::floor_renderer::FloorRenderer::create_edge_pixels(
                &base.pixels, base.width, base.height, &stencil.pixels, stencil.width, stencil.height,
            );
            self.register_rgba(&edge_name, stencil.width, stencil.height, &pixels)?;
        }
        Ok(())
    }

    pub fn prepare_world(&mut self, world: &mindustry::core::World) -> Result<(), Box<dyn Error>> {
        // Packed vanilla and mod atlases already contain their final edges.
        // Only map content is installed after those atlases are published.
        for block in world.blocks.active().filter(|block| block.is_patch_content()) {
            // OreBlock.createIcons and ShallowLiquid.createIcons do not call
            // Floor.createIcons. An explicit edge in the map atlas still wins.
            let Some(owner) = world.environment.definitions.get(&block.object_id()) else { continue };
            use mindustry::world::blocks::environment::EnvironmentBlock;
            if matches!(&*owner.borrow(), EnvironmentBlock::OreBlock(_) | EnvironmentBlock::ShallowLiquid(_)) {
                continue;
            }
            let Some(floor) = world.floor(&block.reference()) else { continue; };
            let name = &block.name;
            let edge_name = format!("{name}-edge");
            if floor.blend_group != block.reference()
                || !block.generate_icons
                || self.regions.contains_key(&edge_name)
            {
                continue;
            }
            let icon = if block.variants > 0 {
                format!("{name}1")
            } else {
                name.clone()
            };
            let icon = if self.regions.contains_key(&icon) {
                icon
            } else if self.regions.contains_key(name) {
                name.clone()
            } else {
                continue;
            };
            let stencil_name = format!("{name}-edge-stencil");
            let stencil = if self.regions.contains_key(&stencil_name) { &stencil_name } else { "edge-stencil" };
            let (pixels, width, height) = {
                let base = self.region_source_pixels(&icon)?;
                let stencil = self.region_source_pixels(stencil)?;
                let pixels = mindustry::graphics::floor_renderer::FloorRenderer::create_edge_pixels(
                    &base.pixels, base.width, base.height,
                    &stencil.pixels, stencil.width, stencil.height,
                );
                (pixels, stencil.width, stencil.height)
            };
            self.register_rgba(&edge_name, width, height, &pixels)?;
        }
        Ok(())
    }

    fn command(&mut self, command: &DrawCommand) -> Result<(), Box<dyn Error>> {
        self.command_with_transform(command, None)
    }

    fn set_command_state(&self, command: &DrawCommand, transform: &Mat) {
        self.set_draw_state(command.mix, command.blend, transform);
    }
    fn flush_sprite_run(&self, run: &mut Option<SpriteRun>, vertices: &mut Vec<f32>) {
        if let Some(run) = run.take() {
            self.set_draw_state(run.mix, run.blend, &run.transform);
            self.submit(vertices, run.texture);
            vertices.clear();
        }
    }
    fn set_draw_state(&self, mix: Color, blend: BlendMode, transform: &Mat) {
        self.set_transform(Some(transform));
        unsafe {
            self.gl.uniform_4_f32(
                Some(&self.mix_uniform),
                mix.r,
                mix.g,
                mix.b,
                mix.a,
            );
            match blend {
                BlendMode::Normal => {
                    self.gl.enable(glow::BLEND);
                    if self.floor_alpha_blending || self.effect_mask_alpha_blending {
                        self.gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA,
                            glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    } else {
                        self.gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    }
                }
                BlendMode::Additive => {
                    self.gl.enable(glow::BLEND);
                    if self.floor_alpha_blending || self.effect_mask_alpha_blending {
                        self.gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE,
                            glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    } else {
                        self.gl.blend_func(glow::SRC_ALPHA, glow::ONE);
                    }
                }
                BlendMode::Underwater => {
                    self.gl.enable(glow::BLEND);
                    self.gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA,
                        glow::DST_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                }
                BlendMode::Disabled => self.gl.disable(glow::BLEND),
            }
        }
    }

    fn command_with_transform(
        &mut self,
        command: &DrawCommand,
        outer: Option<&Mat>,
    ) -> Result<(), Box<dyn Error>> {
        let mut transform = command.transform;
        if let Some(outer) = outer {
            transform.mul_left(outer);
        }
        self.set_command_state(command, &transform);
        self.draw_primitive(command, transform)
    }

    fn draw_primitive(&mut self, command: &DrawCommand, transform: Mat) -> Result<(), Box<dyn Error>> {
        match &command.primitive {
            Primitive::EditorMap { draw, transform: local } => {
                let mut combined = *local;
                combined.mul_left(&transform);
                let mut viewport = [0; 4];
                unsafe { self.gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport); }
                self.draw_editor_caches(draw, &combined, [viewport[2] as u32, viewport[3] as u32]);
                self.set_command_state(command, &transform);
            }
            Primitive::TextureSprite { texture_path, center, size, uv, rotation } => {
                let texture = self.environment.texture(texture_path);
                let mut points = rect(center[0] - size[0] / 2.0, center[1] - size[1] / 2.0, size[0], size[1]);
                rotate(&mut points, *center, *rotation);
                self.quad(points, *uv, texture.clone(), command.color);
            }
            Primitive::Caustics { camera, time } => {
                self.environment.caustics(&self.gl, *camera, *time);
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
            }
            Primitive::ParticlePoints { vertices, scaling } => {
                self.particles.draw(&self.gl, vertices, *scaling, &transform);
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
            }
            Primitive::BlockBuild {
                region,
                center,
                size,
                rotation,
                progress,
                time,
                alpha,
            } => {
                let (points, uv, texture) = self.sprite_geometry(
                    region, *center, *size, [size[0] * 0.5, size[1] * 0.5], *rotation,
                )?;
                let mut viewport = [0i32; 4];
                unsafe {
                    self.gl
                        .get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
                }
                self.construction.draw(
                    &self.gl,
                    &crate::construct_gpu::BlockBuildDraw {
                        texture: texture.binding(),
                        texture_size: [texture.width, texture.height],
                        uv,
                        points,
                        color: command.color,
                        progress: *progress,
                        time: *time,
                        alpha: *alpha,
                    },
                    [viewport[2] as f32, viewport[3] as f32],
                    &transform,
                );
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
            }
            Primitive::UnitBuild {
                region,
                center,
                size,
                rotation,
                progress,
                time,
                color,
            } => {
                let (points, uv, texture) = self.sprite_geometry(
                    region, *center, *size, [size[0] * 0.5, size[1] * 0.5], *rotation,
                )?;
                let mut viewport = [0i32; 4];
                unsafe {
                    self.gl
                        .get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
                }
                self.construction.draw_unit(
                    &self.gl,
                    &crate::construct_gpu::UnitBuildDraw {
                        texture: texture.binding(),
                        uv,
                        points,
                        color: command.color,
                        build_color: *color,
                        progress: *progress,
                        time: *time,
                    },
                    [viewport[2] as f32, viewport[3] as f32],
                    &transform,
                );
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
            }
            Primitive::UnitArmor {
                region,
                center,
                size,
                rotation,
                progress,
                time,
            } => {
                let (metadata, texture) = self.region(region)?;
                let sx = size[0] / metadata.original[0];
                let sy = size[1] / metadata.original[1];
                let mut points = rect(
                    center[0] - size[0] * 0.5 + metadata.offset[0] * sx,
                    center[1] - size[1] * 0.5 + metadata.offset[1] * sy,
                    metadata.width * sx,
                    metadata.height * sy,
                );
                rotate(&mut points, *center, *rotation);
                let mut viewport = [0i32; 4];
                unsafe {
                    self.gl
                        .get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
                }
                self.construction.draw_armor(
                    &self.gl,
                    &crate::construct_gpu::UnitArmorDraw {
                        texture: texture.binding(),
                        uv: metadata.uv,
                        points,
                        color: command.color,
                        progress: *progress,
                        time: *time,
                    },
                    [viewport[2] as f32, viewport[3] as f32],
                    &transform,
                );
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
            }
            Primitive::RawTextureVertices { texture, vertices } => {
                self.draw_marker_vertices(texture, vertices, &transform)?;
            }
            Primitive::TexturedQuad {
                region,
                points,
                colors,
            } => {
                let (region, texture) = self.region(region)?;
                let uv = region.uv;
                let uvs = [
                    [uv[0], uv[3]],
                    [uv[2], uv[3]],
                    [uv[2], uv[1]],
                    [uv[0], uv[1]],
                ];
                let mut vertices = Vec::with_capacity(48);
                for index in [0, 1, 2, 2, 3, 0] {
                    vertex(&mut vertices, points[index], uvs[index], colors[index]);
                }
                self.submit(&vertices, texture.clone());
            }
            Primitive::Quad(points) => {
                self.quad(*points, [0.0, 0.0, 1.0, 1.0], self.white.clone(), command.color)
            }
            Primitive::Polygon(points) => {
                let mut vertices = Vec::new();
                for index in 1..points.len().saturating_sub(1) {
                    for p in [points[0], points[index], points[index + 1]] {
                        vertex(&mut vertices, p, [0.0; 2], command.color);
                    }
                }
                self.submit(&vertices, self.white.clone());
            }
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
                for index in 0..count {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let len = dx.hypot(dy);
                    if len == 0.0 {
                        continue;
                    }
                    let offset = [-dy / len * stroke * 0.5, dx / len * stroke * 0.5];
                    self.quad(
                        [
                            [a[0] + offset[0], a[1] + offset[1]],
                            [a[0] - offset[0], a[1] - offset[1]],
                            [b[0] - offset[0], b[1] - offset[1]],
                            [b[0] + offset[0], b[1] + offset[1]],
                        ],
                        [0.0, 0.0, 1.0, 1.0],
                        self.white.clone(),
                        command.color,
                    );
                }
            }
            Primitive::Sprite {
                region,
                center,
                size,
                origin,
                rotation,
            } => {
                let (points, uv, texture) = self.sprite_geometry(region, *center, *size, *origin, *rotation)?;
                if command.force_nearest {
                    unsafe {
                        let gl = &self.gl;
                        gl.active_texture(glow::TEXTURE0);
                        gl.bind_texture(glow::TEXTURE_2D, texture.binding());
                        let min = gl.get_tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER);
                        let mag = gl.get_tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
                        self.quad(points, uv, texture, command.color);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, min);
                        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, mag);
                    }
                } else {
                    self.quad(points, uv, texture, command.color);
                }
            }
            Primitive::SpriteSlice {
                region,
                crop,
                center,
                size,
                rotation,
            } => {
                let (metadata, texture) = self.region(region)?;
                let [u, v, u2, v2] = metadata.uv;
                let uv = [
                    u + (u2 - u) * crop[0] / metadata.width,
                    v + (v2 - v) * crop[1] / metadata.height,
                    u + (u2 - u) * (crop[0] + crop[2]) / metadata.width,
                    v + (v2 - v) * (crop[1] + crop[3]) / metadata.height,
                ];
                let mut points = rect(
                    center[0] - size[0] * 0.5,
                    center[1] - size[1] * 0.5,
                    size[0],
                    size[1],
                );
                rotate(&mut points, *center, *rotation);
                self.quad(points, uv, texture.clone(), command.color);
            }
            Primitive::NinePatch {
                region,
                rect: bounds,
                scale,
            } => self.nine_patch(region, *bounds, *scale, command.color)?,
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
            } => self.text(
                text,
                *position,
                *scale,
                *rotation,
                *align,
                *font,
                command.color,
                *integer_positions,
                *markup,
                *rotation_alignment,
            )?,
            Primitive::GlyphDrawable { character, font, bounds, fit } => {
                self.glyph_drawable(*character, *font, *bounds, *fit, command.color)?;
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
            } => self.text_wrapped(
                text,
                *position,
                *width,
                *scale,
                *align,
                *font,
                command.color,
                *integer_positions,
                *markup,
            )?,
            Primitive::Minimap { submission } => {
                self.draw_prepared_minimap(*submission, &transform, command.color)?;
            }
            Primitive::PushClip(bounds) => {
                let mut clip = transformed_clip(*bounds, &transform);
                if let Some(parent) = self.clips.last() {
                    let x = clip[0].max(parent[0]);
                    let y = clip[1].max(parent[1]);
                    let right = (clip[0] + clip[2]).min(parent[0] + parent[2]);
                    let top = (clip[1] + clip[3]).min(parent[1] + parent[3]);
                    clip = [x, y, (right - x).max(0.0), (top - y).max(0.0)];
                }
                self.clips.push(clip);
                self.set_clip();
            }
            Primitive::PopClip => {
                self.clips.pop();
                self.set_clip();
            }
        }
        Ok(())
    }

    fn set_clip(&self) {
        unsafe {
            if let Some(clip) = self.clips.last() {
                self.gl.enable(glow::SCISSOR_TEST);
                self.gl.scissor(
                    clip[0] as i32,
                    clip[1] as i32,
                    clip[2] as i32,
                    clip[3] as i32,
                );
            } else {
                self.gl.disable(glow::SCISSOR_TEST);
            }
        }
    }

    fn region(&mut self, name: &str) -> Result<(Region, Texture), Box<dyn Error>> {
        let mut region = self
            .regions
            .get(name)
            .ok_or_else(|| format!("Missing atlas region: {name}"))?
            .clone();
        if !self.textures.contains_key(&region.image) {
            let image = image::open(&region.image)?.into_rgba8();
            let texture =
                unsafe { upload(&self.gl, image.width(), image.height(), image.as_raw())? };
            self.filter(&texture);
            if region.raw_nine {
                let w = image.width();
                let h = image.height();
                let black = |x, y| {
                    let p = image.get_pixel(x, y).0;
                    p[3] != 0 && p[0] == 0 && p[1] == 0 && p[2] == 0
                };
                let horizontal: Vec<_> = (1..w - 1).filter(|x| black(*x, 0)).collect();
                let vertical: Vec<_> = (1..h - 1).filter(|y| black(0, *y)).collect();
                let left = *horizontal
                    .first()
                    .ok_or("NinePatch has no horizontal stretch region")?
                    - 1;
                let right = w - 2 - *horizontal.last().unwrap();
                let top = *vertical
                    .first()
                    .ok_or("NinePatch has no vertical stretch region")?
                    - 1;
                let bottom = h - 2 - *vertical.last().unwrap();
                region.splits = Some([left as f32, right as f32, top as f32, bottom as f32]);
                region.uv = [
                    1.0 / w as f32,
                    1.0 / h as f32,
                    (w - 1) as f32 / w as f32,
                    (h - 1) as f32 / h as f32,
                ];
                region.width = (w - 2) as f32;
                region.height = (h - 2) as f32;
                region.original = [region.width, region.height];
                self.regions.insert(name.into(), region.clone());
            }
            self.textures.insert(region.image.clone(), texture);
        }
        Ok((region.clone(), self.textures[&region.image].clone()))
    }

    fn sprite_geometry(
        &mut self,
        region: &str,
        center: [f32; 2],
        size: [f32; 2],
        origin: [f32; 2],
        rotation: f32,
    ) -> Result<([[f32; 2]; 4], [f32; 4], Texture), Box<dyn Error>> {
        let (metadata, texture) = self.region(region)?;
        // Arc SpriteBatch.constructVertices receives the final rectangle from
        // Draw.rect. Atlas offsets describe packing, not a second resize.
        let x = center[0] - size[0] * 0.5;
        let y = center[1] - size[1] * 0.5;
        let mut points = rect(x, y, size[0], size[1]);
        rotate(&mut points, [x + origin[0], y + origin[1]], rotation);
        Ok((points, metadata.uv, texture))
    }

    fn nine_patch(
        &mut self,
        name: &str,
        bounds: [f32; 4],
        scale: f32,
        color: Color,
    ) -> Result<(), Box<dyn Error>> {
        let (region, texture) = self.region(name)?;
        let Some([left, right, top, bottom]) = region.splits else {
            self.quad(
                rect(bounds[0], bounds[1], bounds[2], bounds[3]),
                region.uv,
                texture.clone(),
                color,
            );
            return Ok(());
        };
        let [x, y, w, h] = bounds;
        let xs = [x, x + left * scale, x + w - right * scale, x + w];
        let ys = [y, y + bottom * scale, y + h - top * scale, y + h];
        let [u, v, u2, v2] = region.uv;
        let us = [
            u,
            u + (u2 - u) * left / region.width,
            u2 - (u2 - u) * right / region.width,
            u2,
        ];
        let vs = [
            v2,
            v2 - (v2 - v) * bottom / region.height,
            v + (v2 - v) * top / region.height,
            v,
        ];
        for row in 0..3 {
            for col in 0..3 {
                self.quad(
                    rect(
                        xs[col],
                        ys[row],
                        xs[col + 1] - xs[col],
                        ys[row + 1] - ys[row],
                    ),
                    [us[col], vs[row + 1], us[col + 1], vs[row]],
                    texture.clone(),
                    color,
                );
            }
        }
        Ok(())
    }

    fn glyph(&mut self, kind: FontKind, ch: char, size: f32) -> Result<Glyph, Box<dyn Error>> {
        let key = (font_index(kind), ch);
        if !self.glyphs.contains_key(&key) {
            let raster = self.fonts.rasterize(kind, ch)?;
            let texture = if raster.width == 0 || raster.height == 0 {
                None
            } else {
                Some(unsafe { upload(&self.gl, raster.width, raster.height, &raster.pixels)? })
            };
            self.glyphs.insert(key, Glyph {
                texture,
                size: [raster.width as f32, raster.height as f32],
                offset: raster.offset,
                advance: raster.advance,
            });
        }
        let mut glyph = self.glyphs[&key].clone();
        let scale = self.fonts.glyph_scale(kind, size);
        glyph.size = glyph.size.map(|value| value * scale);
        glyph.offset = glyph.offset.map(|value| value * scale);
        glyph.advance *= scale;
        Ok(glyph)
    }

    /// Fonts.getGlyph's Drawable and Icon.getRegion Image share the same bitmap;
    /// their natural/fit layout contracts differ before the parent transform.
    fn glyph_drawable(
        &mut self,
        character: char,
        font: FontKind,
        bounds: [f32; 4],
        fit: bool,
        color: Color,
    ) -> Result<(), Box<dyn Error>> {
        let (texture, uv, width, height) = if let Some(glyph) = self.fonts.content_glyph(font, character) {
            let name = glyph.region.name.clone();
            let bitmap = [glyph.width as f32, glyph.height as f32];
            let (region, texture) = self.region(&name)?;
            let [width, height] = if fit {
                [region.width, region.height]
            } else {
                bitmap
            };
            (texture, region.uv, width, height)
        } else {
            let glyph = self.glyph(font, character, self.fonts.native_size(font))?;
            let Some(texture) = glyph.texture else { return Ok(()) };
            (texture, [0.0, 0.0, 1.0, 1.0], glyph.size[0], glyph.size[1])
        };
        let min_size = if fit {
            // TextureRegionDrawable.setRegion applies Scl to its minimum size.
            [width * self.fonts.ui_scale(), height * self.fonts.ui_scale()]
        } else {
            [width, height]
        };
        let [x, y, width, height] = mindustry::graphics::draw::glyph_drawable_rect(
            bounds, min_size, fit,
        );
        self.quad(rect(x, y, width, height), uv, texture.clone(), color);
        Ok(())
    }

    fn text(
        &mut self,
        text: &str,
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        alignment: i32,
        kind: FontKind,
        color: Color,
        integer_positions: bool,
        markup: bool,
        rotation_alignment: Option<i32>,
    ) -> Result<(), Box<dyn Error>> {
        self.text_glyphs(
            &self.fonts.characters(text, kind, color, markup),
            position,
            scale,
            rotation,
            alignment,
            kind,
            integer_positions,
            rotation_alignment,
        )
    }
    fn text_wrapped(
        &mut self,
        text: &str,
        position: [f32; 2],
        width: f32,
        scale: f32,
        alignment: i32,
        kind: FontKind,
        color: Color,
        integer_positions: bool,
        markup: bool,
    ) -> Result<(), Box<dyn Error>> {
        let size = font_size(kind) * scale;
        let wrapped = self.fonts.wrap_text(text, kind, size, width, color, markup);
        self.text_glyphs(&wrapped, position, scale, 0.0, alignment, kind, integer_positions, None)
    }
    fn text_glyphs(
        &mut self,
        glyphs: &[(char, Color)],
        position: [f32; 2],
        scale: f32,
        rotation: f32,
        alignment: i32,
        kind: FontKind,
        integer_positions: bool,
        rotation_alignment: Option<i32>,
    ) -> Result<(), Box<dyn Error>> {
        let size = font_size(kind) * scale;
        let line_height = self.fonts.line_advance(kind, size);
        let glyph_scale = self.fonts.glyph_scale(kind, size);
        let lines: Vec<_> = glyphs.split(|(ch, _)| *ch == '\n').collect();
        let height = self.fonts.layout_height(kind, size, lines.len());
        let rotation_pivot = if let Some(alignment) = rotation_alignment {
            let vertical_fraction = if alignment & align::BOTTOM != 0 {
                1.0
            } else if alignment & align::TOP != 0 {
                0.0
            } else {
                0.5
            };
            [position[0], position[1] - height * vertical_fraction]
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
        for (line_number, line) in lines.iter().enumerate() {
            let width = self.fonts.line_width(line, kind, size);
            let mut x = if alignment & align::LEFT != 0 {
                position[0]
            } else if alignment & align::RIGHT != 0 {
                position[0] - width
            } else {
                position[0] - width * 0.5
            };
            if let Some((ch, _)) = line.first() {
                x += self.fonts.first_offset(kind, *ch, size);
            }
            let baseline = top - line_number as f32 * line_height - self.fonts.cap_height(kind, size);
            for (index, (ch, tint)) in line.iter().enumerate() {
                if index > 0 {
                    x += self.fonts.kern(kind, line[index - 1].0, *ch, size);
                }
                if let Some(glyph) = self.fonts.content_glyph(kind, *ch) {
                    let name = glyph.region.name.clone();
                    let advance = glyph.x_advance as f32 * glyph_scale;
                    let mut points = glyph_rect(
                        x + glyph.x_offset as f32 * glyph_scale,
                        baseline + self.fonts.ascent(kind, size) + glyph.y_offset as f32 * glyph_scale,
                        glyph.width as f32 * glyph_scale,
                        glyph.height as f32 * glyph_scale,
                        integer_positions,
                    );
                    rotate(&mut points, rotation_pivot, rotation);
                    let (region, texture) = self.region(&name)?;
                    // registerIcon installs atlas glyphs as-is in both fonts:
                    // outline text does not stroke or shadow the content image.
                    self.quad(points, region.uv, texture.clone(), *tint);
                    x += advance;
                    continue;
                }
                let glyph = self.glyph(kind, *ch, size)?;
                if let Some(texture) = &glyph.texture {
                    let mut points = glyph_rect(
                        x + glyph.offset[0],
                        baseline - glyph.offset[1] - glyph.size[1],
                        glyph.size[0],
                        glyph.size[1],
                        integer_positions,
                    );
                    rotate(&mut points, rotation_pivot, rotation);
                    self.quad(points, [0.0, 0.0, 1.0, 1.0], texture.clone(), *tint);
                }
                x += glyph.advance;
            }
        }
        Ok(())
    }

    fn quad(&self, points: [[f32; 2]; 4], uv: [f32; 4], texture: Texture, color: Color) {
        let mut vertices = Vec::with_capacity(48);
        append_quad(&mut vertices, points, uv, color);
        self.submit(&vertices, texture.clone());
    }
    fn submit(&self, vertices: &[f32], texture: Texture) {
        if self.capture_building_vertices(vertices, texture.clone()) { return; }
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, texture.binding());
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            let bytes = std::slice::from_raw_parts(
                vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(vertices),
            );
            self.gl
                .buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            self.gl
                .draw_arrays(glow::TRIANGLES, 0, (vertices.len() / 8) as i32);
        }
    }
}

impl RegionSource for Renderer {
    fn region(&self, name: &str) -> TextureRegion {
        let (name, region) = if let Some(region) = self.regions.get(name) {
            (name, region)
        } else {
            let (name, region) = self.error_region.as_ref().expect("Atlas has an error region");
            (name.as_str(), region)
        };
        let mut out = TextureRegion::with_identity(name, region.width, region.height, region.identity);
        if let Some(scale) = self.mod_region_scales.get(name) { out.scale *= *scale; }
        out.native = Some(mindustry::graphics::draw::NativeRegion { texture: self.textures[&region.image].allocation.clone(), uv: region.uv });
        out
    }
    fn has_region(&self, name: &str) -> bool {
        self.regions.contains_key(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.error_region.as_ref().is_none_or(|(_, error)| region.identity != error.identity)
    }
}

impl mindustry::ui::menu_builder::MenuAssetSource for Renderer {
    fn drawable_padding(&self, name: &str) -> [f32; 4] {
        let region = self.regions.get(name).unwrap_or_else(|| &self.error_region.as_ref().expect("Atlas has an error region").1);
        match region.splits {
            Some(splits) => match region.pads {
                Some(pads) => std::array::from_fn(|index| if pads[index] == -1.0 { splits[index] } else { pads[index] }),
                None => splits,
            },
            None => [0.0; 4],
        }
    }
    fn glyph_min_size(&self, character: char, font: FontKind) -> f32 {
        self.fonts.glyph_min_size(character, font)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.schematics.dispose(&self.gl);
        self.fog.dispose(&self.gl);
        self.light.dispose(&self.gl);
        self.pixelator.dispose(&self.gl);
        self.shields.dispose(&self.gl);
        self.build_beam.dispose(&self.gl);
        if let Some(bloom) = &self.game_bloom { bloom.dispose(&self.gl); }
        self.environment.dispose(&self.gl);
        self.floor_surface.dispose(&self.gl);
        self.construction.dispose(&self.gl);
        self.particles.dispose(&self.gl);
        self.planets.dispose(&self.gl);
        self.logic_gpu.dispose();
        if let Some(vertices) = &self.marker_vertices { vertices.dispose(&self.gl); }
        self.block_shadows.dispose(&self.gl);
        unsafe {
            for texture in self.textures.values() {
                if !texture.allocation.disposed() {
                    texture.dispose();
                }
            }
            for states in self.patch_regions.values() {
                for state in states {
                    if let Some(texture) = state.generated_texture.clone() {
                        texture.dispose();
                    }
                }
            }
            for glyph in self.glyphs.values() {
                if let Some(texture) = &glyph.texture {
                    texture.dispose();
                }
            }
            self.white.dispose();
            self.gl.delete_buffer(self.buffer);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }
    }
}

unsafe fn shader(
    gl: &glow::Context,
    kind: u32,
    precision: crate::shader_dialect::InlinePrecision,
    source: &str,
) -> Result<glow::Shader, Box<dyn Error>> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        let source = crate::shader_dialect::inline_source(gl, kind, source, precision);
        gl.shader_source(shader, &source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader).into());
        }
        Ok(shader)
    }
}
fn texture_allocation(gl: &std::rc::Rc<glow::Context>, texture: glow::Texture) -> mindustry::graphics::draw::TextureAllocation {
    let gl = std::rc::Rc::clone(gl);
    mindustry::graphics::draw::TextureAllocation::new(texture.0.get(), move |handle| unsafe {
        gl.delete_texture(glow::NativeTexture(std::num::NonZeroU32::new(handle).unwrap()));
    })
}
unsafe fn upload(
    gl: &std::rc::Rc<glow::Context>,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<Texture, Box<dyn Error>> {
    unsafe {
        let id = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(id));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            width as i32,
            height as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(pixels)),
        );
        Ok(Texture { allocation: texture_allocation(gl, id), width, height, fixed_linear: None })
    }
}
fn append_quad(vertices: &mut Vec<f32>, points: [[f32; 2]; 4], uv: [f32; 4], color: Color) {
    let uvs = [
        [uv[0], uv[3]],
        [uv[2], uv[3]],
        [uv[2], uv[1]],
        [uv[0], uv[1]],
    ];
    for index in [0, 1, 2, 2, 3, 0] {
        vertex(vertices, points[index], uvs[index], color);
    }
}
fn vertex(vertices: &mut Vec<f32>, point: [f32; 2], uv: [f32; 2], color: Color) {
    vertices.extend_from_slice(&[
        point[0], point[1], uv[0], uv[1], color.r, color.g, color.b, color.a,
    ]);
}
fn rect(x: f32, y: f32, width: f32, height: f32) -> [[f32; 2]; 4] {
    [
        [x, y],
        [x + width, y],
        [x + width, y + height],
        [x, y + height],
    ]
}
fn transformed_clip(bounds: [f32; 4], transform: &Mat) -> [f32; 4] {
    let m = &transform.val;
    let points = rect(bounds[0], bounds[1], bounds[2], bounds[3]).map(|[x, y]| {
        [m[0] * x + m[3] * y + m[6], m[1] * x + m[4] * y + m[7]]
    });
    let [mut left, mut bottom] = points[0];
    let [mut right, mut top] = points[0];
    for [x, y] in points {
        left = left.min(x);
        bottom = bottom.min(y);
        right = right.max(x);
        top = top.max(y);
    }
    // ScissorStack.fix rounds window-space bounds before intersecting them.
    [left, bottom, right - left, top - bottom].map(|value| (value + 0.5).floor())
}
fn rotate(points: &mut [[f32; 2]; 4], pivot: [f32; 2], degrees: f32) {
    let (s, c) = degrees.to_radians().sin_cos();
    for p in points {
        let x = p[0] - pivot[0];
        let y = p[1] - pivot[1];
        *p = [pivot[0] + x * c - y * s, pivot[1] + x * s + y * c];
    }
}
fn font_index(kind: FontKind) -> u8 {
    match kind {
        FontKind::Default => 0,
        FontKind::Outline => 1,
        FontKind::Icon => 2,
        FontKind::Tech => 3,
        FontKind::Monospace => 4,
        FontKind::Logic => 5,
    }
}

fn glyph_rect(x: f32, y: f32, width: f32, height: f32, integer: bool) -> [[f32; 2]; 4] {
    let [x, y, width, height] = if integer {
        [x, y, width, height].map(|value| (value + 0.5).floor())
    } else {
        [x, y, width, height]
    };
    rect(x, y, width, height)
}

fn load_regions(assets: &Path) -> Result<(HashMap<String, Region>, Vec<String>), Box<dyn Error>> {
    let mut result = HashMap::new();
    let mut order = Vec::new();
    let packed = assets.join("sprites/sprites.aatls");
    if packed.exists() {
        let atlas = TextureAtlas::load(&packed, false)?;
        for region in &atlas.regions {
            order.push(region.name.clone());
            let page = &atlas.pages[region.page];
            result.insert(
                region.name.clone(),
                Region {
                    identity: region.identity,
                    image: assets.join("sprites").join(&page.image),
                    uv: region.uv(page),
                    width: region.width as f32,
                    height: region.height as f32,
                    original: [region.original_width as f32, region.original_height as f32],
                    offset: [region.offset_x as f32, region.offset_y as f32],
                    splits: region.splits.map(|s| s.map(|x| x as f32)),
                    pads: region.pads.map(|s| s.map(|x| x as f32)),
                    raw_nine: false,
                },
            );
        }
    } else {
        for directory in [assets.join("sprites-raw"), assets.join("sprites")] {
            for sprite in index_loose_sprites(directory)? {
                order.push(sprite.name.clone());
                result.insert(
                    sprite.name,
                    Region {
                        identity: RegionIdentity::fresh(),
                        image: sprite.path,
                        uv: [0.0, 0.0, 1.0, 1.0],
                        width: sprite.width as f32,
                        height: sprite.height as f32,
                        original: [sprite.width as f32, sprite.height as f32],
                        offset: [0.0; 2],
                        splits: None,
                        pads: None,
                        raw_nine: sprite.nine_patch,
                    },
                );
            }
        }
    }
    for name in ["serpulo", "erekir"] {
        let image = assets.join("sprites/planets").join(format!("{name}.png"));
        let (width,height) = image::image_dimensions(&image)?;
        result.insert(format!("planets/{name}"),Region {
            identity: RegionIdentity::fresh(),
            image, uv:[0.0,0.0,1.0,1.0], width:width as f32, height:height as f32,
            original:[width as f32,height as f32], offset:[0.0;2], splits:None, pads:None, raw_nine:false,
        });
    }
    for region in result.values_mut().filter(|region| region.raw_nine) {
        let rgba = image::open(&region.image)?.into_rgba8();
        let (width,height) = rgba.dimensions();
        let image = mindustry::graphics::unit_icons::RgbaImage { width,height,pixels:rgba.into_raw() };
        let splits = crate::asset_runtime::nine_splits(&image);
        region.splits = splits.map(|values| values.map(|value| value as f32));
        region.pads = crate::asset_runtime::nine_pads(&image,splits).map(|values| values.map(|value|value as f32));
        region.width=(width-2) as f32;
        region.height=(height-2) as f32;
        region.original=[region.width,region.height];
        region.uv=[1.0/width as f32,1.0/height as f32,(width-1) as f32/width as f32,(height-1) as f32/height as f32];
        region.raw_nine=false;
    }
    Ok((result, order))
}

pub(crate) fn markup_runs(text: &str, base: Color) -> (Vec<(char, Color)>, Vec<usize>) {
    let mut output = Vec::new();
    let mut runs = vec![0];
    let mut colors = vec![base];
    let chars: Vec<_> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '[' {
            if chars.get(index + 1) == Some(&'[') {
                output.push(('[', *colors.last().unwrap()));
                index += 2;
                continue;
            }
            if let Some(end) = chars[index + 1..]
                .iter()
                .position(|c| *c == ']')
                .map(|p| index + 1 + p)
            {
                let tag: String = chars[index + 1..end].iter().collect();
                if tag.is_empty() {
                    if colors.len() > 1 {
                        colors.pop();
                    }
                    runs.push(output.len());
                    index = end + 1;
                    continue;
                }
                if let Some(color) = markup_color(&tag, base.a) {
                    colors.push(color);
                    runs.push(output.len());
                    index = end + 1;
                    continue;
                }
            }
        }
        output.push((chars[index], *colors.last().unwrap()));
        index += 1;
    }
    runs.dedup();
    (output, runs)
}
fn markup_color(tag: &str, alpha: f32) -> Option<Color> {
    let mut color = if let Some(hex) = tag.strip_prefix('#') {
        if !hex.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        let rgba = match hex.len() {
            1..=6 => (value << ((8 - hex.len()) * 4)) | 0xff,
            8 => value,
            _ => return None,
        };
        Color::rgba8888(rgba)
    } else {
        mindustry::arc::graphics::Colors::get(tag)?
    };
    color.a *= alpha;
    Some(color)
}
