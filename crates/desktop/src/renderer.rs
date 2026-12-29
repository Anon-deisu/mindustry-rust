// Source: core/src/mindustry/core/Renderer.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Bloom.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Batch.java
// Source: Arc/arc-core/src/arc/graphics/g2d/ScissorStack.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: core/src/mindustry/mod/DataImagePacker.java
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
#[path = "background_gpu.rs"]
mod background_gpu;
#[path = "darkness_gpu.rs"]
mod darkness_gpu;
#[path = "effect_assets.rs"]
mod effect_assets;
#[path = "effect_preview.rs"]
mod effect_preview;
#[path = "env_renderers_gpu.rs"]
mod env_renderers_gpu;
#[path = "logic_gpu.rs"]
mod logic_gpu;
#[path = "map_preview_textures.rs"]
mod map_preview_textures;
#[path = "map_screenshot.rs"]
pub(super) mod map_screenshot;
#[path = "minimap_gpu.rs"]
mod minimap_gpu;
#[path = "mod_atlas.rs"]
pub(crate) mod mod_atlas;
#[path = "mod_catalog_gpu.rs"]
mod mod_catalog_gpu;
#[path = "nv_gpu_info.rs"]
pub(crate) mod nv_gpu_info;
#[path = "pixelator_gpu.rs"]
mod pixelator_gpu;
#[path = "render_lines.rs"]
pub(crate) mod render_lines;
#[path = "schematic_gpu.rs"]
mod schematic_gpu;
#[path = "surface_gpu.rs"]
mod surface_gpu;
#[path = "weather_gpu.rs"]
mod weather_gpu;
use crate::font::{Fonts, font_size};
use crate::planet_gpu::{BloomPass, Target};
use crate::gl_profiler as glow;
use mindustry::{
    arc::{graphics::Color, math::Mat},
    graphics::{
        atlas::{TextureAtlas, index_loose_sprites},
        draw::{
            BlendMode, DrawCommand, DrawList, FontKind, Primitive, RawVertex, RegionIdentity,
            RegionSource, TextureBinding, TextureRegion, align,
        },
    },
};
use std::{
    collections::HashMap,
    error::Error,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
struct Texture {
    id: glow::Texture,
    width: u32,
    height: u32,
    fixed_linear: Option<bool>,
    // Arc GLTexture.dispose leaves the original Texture object with handle zero.
    disposed: bool,
}
impl Texture {
    fn binding(self) -> Option<glow::Texture> {
        if self.disposed { None } else { Some(self.id) }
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

/// CPU output of one original PixmapPacker page, before GPU publication.
pub struct PatchAtlasPage {
    pub image: mindustry::graphics::unit_icons::RgbaImage,
    pub regions: Vec<PatchAtlasRegion>,
}

#[derive(Clone)]
pub struct PatchAtlasRegion {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub original: [u32; 2],
    pub offset: [i32; 2],
    pub splits: Option<[i32; 4]>,
    pub pads: Option<[i32; 4]>,
}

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
#[derive(Clone, Copy)]
struct Glyph {
    texture: Option<Texture>,
    size: [f32; 2],
    offset: [f32; 2],
    advance: f32,
}

pub struct Renderer {
    gl: std::rc::Rc<glow::Context>,
    gl_errors: u32,
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    viewport: glow::UniformLocation,
    mix_uniform: glow::UniformLocation,
    transform_uniform: glow::UniformLocation,
    // Main-batch transform uniforms are stable across runs of commands. Keep
    // the last value so sprite-heavy frames do not upload the same 3x3 matrix
    // for every command. This cache only covers the main renderer program;
    // auxiliary passes use their own uniforms and never invalidate it.
    transform_cache: Option<Mat>,
    white: Texture,
    textures: HashMap<PathBuf, Texture>,
    regions: HashMap<String, Region>,
    error_region: Option<(String, Region)>,
    source_images: HashMap<String, mindustry::graphics::unit_icons::RgbaImage>,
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
    darkness: darkness_gpu::DarknessGpu,
    fog: crate::fog_gpu::FogGpu,
    logic_gpu: logic_gpu::LogicGpu,
    light: crate::light_gpu::LightGpu,
    light_ambient: Option<Color>,
    bloom_buffer: Option<Target>,
    pixelator: pixelator_gpu::PixelatorGpu,
    environment: env_renderers_gpu::EnvironmentGpu,
    surface: surface_gpu::SurfaceGpu,
    surface_camera: Option<[f32; 4]>,
    surface_time: f32,
    surface_ui_scale: f32,
    /// Mirrors Renderer.animateWater.  CacheLayer commands remain tagged when
    /// animation is disabled so underwater replay still runs, but shader/FBO
    /// passes are skipped just like Java ShaderLayer.begin/end.
    surface_animate: bool,
    construction: crate::construct_gpu::ConstructGpu,
    effect_bubbles: Vec<TextureRegion>,
    effect_fire_regions: Option<Vec<TextureRegion>>,
    effect_draw_scale: f32,
    planets: crate::planet_gpu::PlanetGpu,
    background: background_gpu::WorldBackground,
    schematics: schematic_gpu::SchematicGpu,
    pub minimap: mindustry::graphics::minimap_renderer::MinimapRenderer,
    pub minimap_submissions: Vec<std::rc::Rc<minimap_gpu::MinimapSubmission>>,
    pub draw_weather: bool,
    pub(super) last_ui_nanos: u64,
    save_previews: HashMap<PathBuf, TextureRegion>,
}

/// Borrowed view of the one atlas; no texture or region registry is copied.
pub struct RuntimeRegionView<'a> {
    pub content_icons: &'a mindustry::ui::fonts::ContentIcons,
    scales: &'a HashMap<String, f32>,
    regions: &'a HashMap<String, Region>,
    error_region: &'a Option<(String, Region)>,
}

/// MapObjectives.lookupRegion uses the same resident assets for every channel.
pub(super) struct MarkerAssets<'a> {
    pub regions: &'a dyn RegionSource,
    pub fonts: &'a Fonts,
    textures: &'a HashMap<PathBuf, Texture>,
}
impl MarkerAssets<'_> {
    pub fn texture(&self, name: &str) -> (TextureBinding, [f32; 2]) {
        let region = self.regions.region(name);
        if !self.regions.is_found(&region) {
            if let Some(texture) = self.textures.get(Path::new(name)) {
                return (
                    TextureBinding::Standalone(name.to_owned()),
                    [texture.width as f32 * 0.25, texture.height as f32 * 0.25],
                );
            }
        }
        // TextureAtlas.find returns the atlas error region for unknown names.
        (
            TextureBinding::Atlas(region.name),
            [region.width * region.scale, region.height * region.scale],
        )
    }
}
// FloorRenderBatch binds the single page containing grass1. The loose
// sprite pipeline uses independent whole images until Mods packs the atlas.
fn floor_region(
    source: &impl RegionSource,
    regions: &HashMap<String, Region>,
    name: &str,
) -> (TextureRegion, [f32; 4]) {
    let page = &regions["grass1"];
    let mut sprite = source.region(name);
    if !source.is_found(&sprite)
        || (page.uv != [0.0, 0.0, 1.0, 1.0] && regions[&sprite.name].image != page.image)
    {
        sprite = source.region("env-error");
    }
    let uv = regions[&sprite.name].uv;
    (sprite, uv)
}

impl RegionSource for RuntimeRegionView<'_> {
    fn floor_region(&self, name: &str) -> (TextureRegion, [f32; 4]) {
        floor_region(self, self.regions, name)
    }
    fn region(&self, name: &str) -> TextureRegion {
        let (name, region) = match self.regions.get(name) {
            Some(region) => (name, region),
            None => {
                let (name, region) = self
                    .error_region
                    .as_ref()
                    .expect("Atlas has an error region");
                (name.as_str(), region)
            }
        };
        {
            let mut out =
                TextureRegion::with_identity(name, region.width, region.height, region.identity);
            if let Some(scale) = self.scales.get(name) {
                out.scale *= *scale;
            }
            out
        }
    }
    fn has_region(&self, name: &str) -> bool {
        self.regions.contains_key(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.error_region
            .as_ref()
            .is_none_or(|(_, error)| region.identity != error.identity)
    }
}

impl Renderer {
    // Source: core/Renderer.update and Vars.maxGlErrors. This is the
    // periodic check in ordinary play, independent of the -gltrace profiler.
    pub(super) fn check_gl_errors(&mut self, frame_id: u64) {
        if self.gl_errors < 100 && frame_id % 10 == 0 {
            let message = match self.gl.get_error() {
                glow::NO_ERROR => return,
                glow::INVALID_VALUE => "invalid value".into(),
                glow::INVALID_OPERATION => "invalid operation".into(),
                glow::INVALID_FRAMEBUFFER_OPERATION => "invalid framebuffer operation".into(),
                glow::INVALID_ENUM => "invalid enum".into(),
                glow::OUT_OF_MEMORY => "out of memory".into(),
                code => format!("unknown error ({code})"),
            };
            crate::native_log::error!("[GL] Error: {message}");
            self.gl_errors += 1;
        }
    }

    pub(super) fn finish_gl_profile(&self) {
        self.gl.end_frame();
    }

    /// Observe the published atlas allocation and its retained CPU crop. This
    /// never resolves a missing name to the error region or reloads a source file.
    pub fn inspect_atlas(
        &self,
        name: &str,
        capture: Option<&Path>,
    ) -> Result<String, Box<dyn Error>> {
        use std::fmt::Write;
        let region = self.regions.get(name).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Atlas region not published: {name}"),
            )
        })?;
        let texture = self.textures.get(&region.image).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Atlas page not resident: {:?}", region.image),
            )
        })?;
        let pixels = self.source_images.get(name).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Atlas CPU crop not retained: {name}"),
            )
        })?;
        let digest = mindustry::modding::data_asset_cache::DataAssetCache::hash(&pixels.pixels);
        let mut hash = String::with_capacity(64);
        for byte in digest {
            write!(&mut hash, "{byte:02x}")?;
        }
        let mut scale =
            TextureRegion::with_identity(name, region.width, region.height, region.identity).scale;
        if let Some(multiplier) = self.mod_region_scales.get(name) {
            scale *= *multiplier;
        }
        let observation = format!(
            "name={name:?} identity={:?} page={:?} texture={:?} page_size={:?} uv={:?} size={:?} original={:?} offset={:?} splits={:?} pads={:?} raw_nine={} scale={scale:?} fixed_linear={:?} cpu_size={:?} rgba_bytes={} rgba_sha256={hash} pixel_source=published_cpu_crop gpu_readback=false",
            region.identity,
            region.image,
            texture.id,
            [texture.width, texture.height],
            region.uv,
            [region.width, region.height],
            region.original,
            region.offset,
            region.splits,
            region.pads,
            region.raw_nine,
            texture.fixed_linear,
            [pixels.width, pixels.height],
            pixels.pixels.len(),
        );
        if let Some(path) = capture {
            image::save_buffer_with_format(
                path,
                &pixels.pixels,
                pixels.width,
                pixels.height,
                image::ColorType::Rgba8,
                image::ImageFormat::Png,
            )?;
            std::fs::write(path.with_extension("atlas.txt"), &observation)?;
        }
        Ok(observation)
    }

    pub fn runtime_region_parts(
        &mut self,
    ) -> (
        RuntimeRegionView<'_>,
        &mut mindustry::graphics::minimap_renderer::MinimapRenderer,
    ) {
        (
            RuntimeRegionView {
                content_icons: self.fonts.content_icons(),
                scales: &self.mod_region_scales,
                regions: &self.regions,
                error_region: &self.error_region,
            },
            &mut self.minimap,
        )
    }
    pub(super) fn marker_assets(&self) -> MarkerAssets<'_> {
        MarkerAssets {
            regions: self,
            fonts: &self.fonts,
            textures: &self.textures,
        }
    }
    pub(super) fn marker_region_uv(
        &self,
        binding: &TextureBinding,
    ) -> mindustry::game::objective_markers::QuadRegion {
        use mindustry::game::objective_markers::QuadRegion;
        match binding {
            TextureBinding::Atlas(name) => {
                let region = &self.regions[name];
                QuadRegion {
                    uv: region.uv,
                    repeat: [region.image.ends_with("sprites/clouds.png"); 2],
                }
            }
            TextureBinding::Standalone(path) => QuadRegion {
                uv: [0.0, 0.0, 1.0, 1.0],
                repeat: [Path::new(path).ends_with("sprites/clouds.png"); 2],
            },
            TextureBinding::Missing(_) => unreachable!("lookupRegion binds the atlas error region"),
        }
    }
    pub fn font_metrics(&self) -> &Fonts {
        &self.fonts
    }
    /// Fonts.loadDefaultFont/loadFonts/loadExtraFonts with the existing Scl and locale.
    pub fn load_fonts(
        &mut self,
        assets: &Path,
        ui_scale: f32,
        locale: &str,
    ) -> Result<(), Box<dyn Error>> {
        let fonts = Fonts::load_scaled(assets, ui_scale, locale)?;
        for glyph in self.glyphs.drain().map(|(_, glyph)| glyph) {
            if let Some(texture) = glyph.texture {
                unsafe {
                    self.gl.delete_texture(texture.id);
                }
            }
        }
        self.fonts = fonts;
        // UI.loadSync -> Icon.load: DataPatcher may name any Icon.icons
        // drawable, including a Small variant not used by a native widget.
        for &(name, _) in mindustry::ui::fonts::ICON_CODES {
            self.prepare_icons(&[&format!("{name}Small"), name])?;
        }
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
    pub fn new(
        gl: std::rc::Rc<glow::Context>,
        assets: &Path,
        files: &mindustry::core::FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        nv_gpu_info::log_startup(&gl);
        let fonts = Fonts::load(assets)?;
        let schematics = schematic_gpu::SchematicGpu::new(&gl, 64)?;
        let (regions, atlas_order) = load_regions(assets)?;
        let error_region = regions
            .get("error")
            .cloned()
            .map(|region| ("error".into(), region));
        let darkness = darkness_gpu::DarknessGpu::new(&gl, files)?;
        let fog = crate::fog_gpu::FogGpu::new(&gl, files)?;
        let light = crate::light_gpu::LightGpu::new(&gl, files)?;
        let pixelator = pixelator_gpu::PixelatorGpu::new(&gl, files)?;
        let environment = env_renderers_gpu::EnvironmentGpu::new(&gl, assets, files)?;
        let surface = surface_gpu::SurfaceGpu::new(&gl, assets, files)?;
        let construction = crate::construct_gpu::ConstructGpu::new(&gl, files)?;
        let planets = crate::planet_gpu::PlanetGpu::new(&gl, assets, files)?;
        let (program, vao, buffer, viewport, mix_uniform, transform_uniform, white) = unsafe {
            let program = gl.create_program()?;
            let vertex = shader(
                &gl,
                glow::VERTEX_SHADER,
                r#"#version 330 core
layout(location=0) in vec2 position;
layout(location=1) in vec2 texture_coordinates;
layout(location=2) in vec4 color;
layout(location=3) in vec4 vertex_mix;
uniform vec2 viewport;
uniform mat3 transform;
out vec2 uv;
out vec4 tint;
out vec4 mix_tint;
void main(){ vec2 p=(transform*vec3(position,1.0)).xy; gl_Position=vec4(p/viewport*2.0-1.0,0.0,1.0); uv=texture_coordinates; tint=color; mix_tint=vertex_mix; }
"#,
            )?;
            let fragment = shader(
                &gl,
                glow::FRAGMENT_SHADER,
                r#"#version 330 core
in vec2 uv;
in vec4 tint;
in vec4 mix_tint;
uniform sampler2D image;
uniform vec4 mix_color;
out vec4 out_color;
void main(){ vec4 sampled=texture(image,uv); vec4 selected_mix = mix_tint.a >= 0.0 ? mix_tint : mix_color; out_color=vec4(mix(sampled.rgb,selected_mix.rgb,selected_mix.a),sampled.a)*tint; }
"#,
            )?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.bind_attrib_location(program, 0, "position");
            gl.bind_attrib_location(program, 1, "texture_coordinates");
            gl.bind_attrib_location(program, 2, "color");
            gl.bind_attrib_location(program, 3, "vertex_mix");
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
            for (index, count, offset) in [(0, 2, 0), (1, 2, 8), (2, 4, 16), (3, 4, 32)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, 48, offset);
            }
            gl.enable(glow::BLEND);
            // Arc's Blending.normal keeps alpha independent of the RGB source
            // factor (`srcAlpha, 1, 1-srcAlpha`), rather than applying the
            // color factors to alpha as `blend_func` does.
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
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
            gl,
            gl_errors: 0,
            program,
            vao,
            buffer,
            viewport,
            mix_uniform,
            transform_uniform,
            transform_cache: None,
            white,
            textures: HashMap::new(),
            regions,
            error_region,
            source_images: HashMap::new(),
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
            draw_weather: true,
            last_ui_nanos: 0,
            save_previews: HashMap::new(),
            clips: Vec::new(),
            linear: true,
            darkness,
            fog,
            logic_gpu: logic_gpu::LogicGpu::default(),
            light,
            light_ambient: None,
            bloom_buffer: None,
            pixelator,
            environment,
            surface,
            surface_camera: None,
            surface_time: 0.0,
            surface_ui_scale: 1.0,
            surface_animate: true,
            construction,
            effect_bubbles: Vec::new(),
            effect_fire_regions: None,
            effect_draw_scale: 1.0,
            planets,
            background: background_gpu::WorldBackground::default(),
        };
        renderer.load_map_preview_error_asset(assets)?;
        Ok(renderer)
    }

    pub fn weather_enabled(&self) -> bool {
        self.draw_weather
    }

    /// Supplies the camera values used by Java SurfaceShader uniforms for the
    /// next world draw.  The draw command stream itself intentionally remains
    /// free of camera ownership.
    pub fn set_surface_frame(&mut self, camera: [f32; 4], time: f32, ui_scale: f32) {
        self.surface_camera = Some(camera);
        self.surface_time = time;
        self.surface_ui_scale = ui_scale;
    }

    pub fn set_surface_animation(&mut self, enabled: bool) {
        self.surface_animate = enabled;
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
        let mut texture =
            unsafe { upload(&self.gl, image.width(), image.height(), image.as_raw())? };
        texture.fixed_linear = Some(true);
        self.filter(texture);
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
        }
        self.textures.insert(path.clone(), texture);
        self.regions.insert(
            "sprites/clouds.png".into(),
            Region {
                identity: RegionIdentity::fresh(),
                image: path,
                uv: [0.0, 0.0, 1.0, 1.0],
                width: image.width() as f32,
                height: image.height() as f32,
                original: [image.width() as f32, image.height() as f32],
                offset: [0.0; 2],
                splits: None,
                pads: None,
                raw_nine: false,
            },
        );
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
            self.planets.projection_quad(
                &self.gl,
                scene,
                texture.id,
                region.uv,
                projection.points,
                projection.color,
            );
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
            self.gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl
                .uniform_2_f32(Some(&self.viewport), width as f32, height as f32);
            self.gl.uniform_matrix_3_f32_slice(
                Some(&self.transform_uniform),
                false,
                &Mat::new().val,
            );
        }
        self.clips.clear();
        self.transform_cache = None;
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
        self.draw_world(list, width, height, None, fog, None, None, None)
    }

    pub(crate) fn prepare_world_bloom(
        &mut self,
        settings: &mindustry::arc::settings::Settings,
        size: [u32; 2],
    ) -> Result<Option<BloomPass>, String> {
        if !settings.get_bool_or("bloom", true) {
            if let Some(buffer) = self.bloom_buffer.take() {
                buffer.dispose(&self.gl);
            }
            return Ok(None);
        }
        if self.bloom_buffer.is_none() {
            self.bloom_buffer = Some(Target::new(&self.gl, false)?);
        }
        let buffer = self.bloom_buffer.as_mut().unwrap();
        if buffer.size != size {
            buffer.bind(&self.gl, size)?;
        }
        Ok(Some(BloomPass::World {
            intensity: settings.get_int_or("bloomintensity", 6) as f32 / 4.0 + 1.0,
            passes: settings.get_int_or("bloomblur", 1),
        }))
    }

    fn begin_world_bloom(&self, projection: [u32; 2]) {
        let buffer = self.bloom_buffer.as_ref().unwrap();
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(buffer.framebuffer));
            self.gl.viewport(0, 0, buffer.size[0] as i32, buffer.size[1] as i32);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            self.gl.uniform_2_f32(
                Some(&self.viewport),
                projection[0] as f32,
                projection[1] as f32,
            );
        }
    }

    fn finish_world_bloom(
        &mut self,
        pass: BloomPass,
        target: Option<glow::Framebuffer>,
        extent: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        let buffer = self.bloom_buffer.as_ref().unwrap();
        self.planets.render_bloom(
            &self.gl, buffer.texture, buffer.size, target, extent, pass,
        )?;
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.uniform_2_f32(Some(&self.viewport), extent[0] as f32, extent[1] as f32);
        }
        Ok(())
    }

    pub fn draw_world(
        &mut self,
        list: &mut DrawList,
        width: u32,
        height: u32,
        masks: Option<(
            &mindustry::graphics::block_renderer::DarknessFrame,
            &mindustry::graphics::block_renderer::DarknessFrame,
        )>,
        fog: Option<(
            &mindustry::graphics::fog_renderer::FogFrame,
            mindustry::graphics::Viewport,
        )>,
        pixel_size: Option<[u32; 2]>,
        bloom: Option<BloomPass>,
        screenshot: Option<&Target>,
    ) -> Result<(), Box<dyn Error>> {
        let (mut shadows, mut darkness) = if let Some((shadows, dark)) = masks {
            self.darkness.prepare(&self.gl, shadows, dark)?;
            (Some(shadows.uv), Some(dark.uv))
        } else {
            (None, None)
        };
        if let Some((frame, _)) = fog {
            self.fog.prepare(&self.gl, frame)?;
        }
        let mut target = screenshot.map(|buffer| buffer.framebuffer);
        let mut extent = screenshot.map_or([width, height], |buffer| buffer.size);
        // The camera projects into graphics pixels. The primary target may
        // instead be the pixelated view or the full map at one pixel per unit.
        let output_size = pixel_size.or_else(|| screenshot.map(|buffer| buffer.size));
        let output_transform = output_size.map(|[w, h]| {
            Mat::from_values([
                w as f32 / width as f32,
                0.0,
                0.0,
                0.0,
                h as f32 / height as f32,
                0.0,
                0.0,
                0.0,
                1.0,
            ])
        });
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
        self.transform_cache = None;
        list.commands
            .sort_by(|a, b| a.render_sort_z().total_cmp(&b.render_sort_z()));
        let mut composited = false;
        let mut light_composited = false;
        let mut capturing_bloom = None;
        let mut pixel_finished = pixel_size.is_none();
        let scene_target = target;
        let surface_extent = extent;
        let mut surface_layer: Option<surface_gpu::EffectShader> = None;
        let mut ui_start = None;
        let surface_buffer_extent = [width, height];
        let finish_surface =
            |renderer: &mut Self,
             active: &mut Option<surface_gpu::EffectShader>| {
                if let Some(shader) = active.take() {
                    renderer.surface.blit(
                        &renderer.gl,
                        shader,
                        scene_target,
                        surface_extent,
                        renderer
                            .surface_camera
                            .expect("SurfaceShader draw requires the active camera frame"),
                        renderer.surface_time,
                        renderer.surface_ui_scale,
                    );
                    unsafe {
                        renderer.gl.use_program(Some(renderer.program));
                        renderer.gl.bind_vertex_array(Some(renderer.vao));
                        renderer.gl.uniform_2_f32(
                            Some(&renderer.viewport),
                            surface_extent[0] as f32,
                            surface_extent[1] as f32,
                        );
                    }
                }
            };
        for command in &list.commands {
            let render_z = command.render_sort_z();
            let command_surface = if self.surface_animate {
                self.surface.shader_for(command.cache_layer, render_z)
            } else {
                None
            };
            if surface_layer != command_surface {
                finish_surface(self, &mut surface_layer);
            }
            if render_z >= mindustry::graphics::Layer::BLOCK - 1.0 {
                if let Some(uv) = shadows.take() {
                    finish_surface(self, &mut surface_layer);
                    self.composite_shadows(uv);
                }
            }
            if render_z >= mindustry::graphics::Layer::DARKNESS {
                if let Some(uv) = darkness.take() {
                    finish_surface(self, &mut surface_layer);
                    self.composite_darkness(uv);
                }
            }
            // The alpha bloom buffer covers bullets and effects only. It uses
            // the graphics resolution even inside Pixelator's smaller target.
            if let Some(pass) = bloom {
                use mindustry::graphics::Layer;
                if render_z >= Layer::EFFECT + 0.02 {
                    if let Some(active) = capturing_bloom.take() {
                        self.finish_world_bloom(active, target, extent)?;
                    }
                } else if render_z >= Layer::BULLET - 0.02 && capturing_bloom.is_none() {
                    self.begin_world_bloom([width, height]);
                    capturing_bloom = Some(pass);
                }
            }
            if !light_composited && render_z >= mindustry::graphics::Layer::LIGHT {
                finish_surface(self, &mut surface_layer);
                if let Some(ambient) = self.light_ambient {
                    self.light
                        .composite(&self.gl, ambient, extent[0], extent[1], target);
                    unsafe {
                        self.gl.use_program(Some(self.program));
                        self.gl.bind_vertex_array(Some(self.vao));
                    }
                }
                light_composited = true;
            }
            if !composited && render_z >= mindustry::graphics::Layer::FOG_OF_WAR {
                finish_surface(self, &mut surface_layer);
                if let Some((frame, view)) = fog {
                    self.fog
                        .composite(&self.gl, frame, view, extent[0], extent[1], target);
                    unsafe {
                        self.gl.use_program(Some(self.program));
                        self.gl.bind_vertex_array(Some(self.vao));
                    }
                }
                composited = true;
            }
            // register() is queued at Layer.end, before world end overlays and
            // the full-resolution UI. Fog/light must remain inside the same FBO.
            if !pixel_finished && render_z >= mindustry::graphics::Layer::END {
                finish_surface(self, &mut surface_layer);
                self.pixelator.end(&self.gl, [width, height]);
                extent = [width, height];
                target = None;
                pixel_finished = true;
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                    self.gl
                        .uniform_2_f32(Some(&self.viewport), width as f32, height as f32);
                }
            }
            if ui_start.is_none() && render_z > mindustry::graphics::Layer::MAX {
                ui_start = Some(std::time::Instant::now());
            }
            // Complete earlier sorted callbacks (darkness and bloom) before
            // switching to the shared effect buffer for the next draw range.
            if surface_layer != command_surface {
                self.surface.begin(&self.gl, surface_buffer_extent)?;
                surface_layer = command_surface;
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                    self.gl.uniform_2_f32(
                        Some(&self.viewport),
                        surface_buffer_extent[0] as f32,
                        surface_buffer_extent[1] as f32,
                    );
                }
            }
            self.command_with_transform(
                command,
                if (pixel_finished && screenshot.is_none())
                    || surface_layer.is_some()
                    || capturing_bloom.is_some()
                {
                    None
                } else {
                    output_transform.as_ref()
                },
            )?;
        }
        finish_surface(self, &mut surface_layer);
        if let Some(active) = capturing_bloom {
            self.finish_world_bloom(active, target, extent)?;
        }
        if let Some(uv) = shadows {
            self.composite_shadows(uv);
        }
        if let Some(uv) = darkness {
            self.composite_darkness(uv);
        }
        if !light_composited {
            if let Some(ambient) = self.light_ambient {
                self.light
                    .composite(&self.gl, ambient, extent[0], extent[1], target);
            }
        }
        if !composited {
            if let Some((frame, view)) = fog {
                self.fog
                    .composite(&self.gl, frame, view, extent[0], extent[1], target);
            }
        }
        if !pixel_finished {
            self.pixelator.end(&self.gl, [width, height]);
        }
        self.last_ui_nanos = ui_start.map_or(0, |start| start.elapsed().as_nanos() as u64);
        Ok(())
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
            self.transform_cache = None;
            for command in &list.commands {
                self.command(command)?;
            }
            self.light.finish(&self.gl, width, height);
        }
        Ok(())
    }

    fn set_transform(&mut self, matrix: Option<&mindustry::arc::math::Mat>) {
        let matrix = matrix
            .copied()
            .unwrap_or_else(mindustry::arc::math::Mat::new);
        if self.transform_cache == Some(matrix) {
            return;
        }
        unsafe {
            self.gl
                .uniform_matrix_3_f32_slice(Some(&self.transform_uniform), false, &matrix.val);
        }
        self.transform_cache = Some(matrix);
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
        let mut texture = if let Some(texture) = self.textures.get(&path).copied() {
            unsafe {
                self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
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
        self.filter(texture);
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
        Ok(())
    }

    pub(crate) fn remove_logic_pixels(&mut self, name: &str) {
        let texture = self
            .textures
            .remove(&PathBuf::from(format!("logic-pixels://{name}")))
            .unwrap();
        self.regions.remove(name);
        unsafe {
            self.gl.delete_texture(texture.id);
        }
    }

    pub fn capture(&self, path: &Path, width: u32, height: u32) -> Result<(), Box<dyn Error>> {
        self.read_framebuffer(width, height).save(path)?;
        Ok(())
    }

    fn read_framebuffer(&self, width: u32, height: u32) -> image::RgbaImage {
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
        image
    }

    pub fn set_linear(&mut self, linear: bool) {
        if self.linear == linear {
            return;
        }
        self.linear = linear;
        for texture in self.textures.values() {
            self.filter(*texture);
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
        unsafe { self.gl.delete_texture(texture.id) };
    }

    fn register_filtered_rgba(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
        fixed_linear: Option<bool>,
    ) -> Result<(), Box<dyn Error>> {
        let path = PathBuf::from(format!("generated://{name}"));
        // Generated assets are occasionally refreshed in place (mod reloads,
        // map previews, and icon rebuilds). Reuse the allocation when its
        // dimensions are unchanged and update only the texels. This keeps the
        // same sampler and texture identity while avoiding a create/delete pair
        // and the associated driver synchronization.
        let mut texture = if let Some(existing) = self.textures.get(&path).copied() {
            if existing.width == width && existing.height == height {
                unsafe {
                    self.gl.bind_texture(glow::TEXTURE_2D, Some(existing.id));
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
                }
                existing
            } else {
                let replacement = unsafe { upload(&self.gl, width, height, pixels)? };
                if let Some(old) = self.textures.remove(&path) {
                    unsafe {
                        self.gl.delete_texture(old.id);
                    }
                }
                replacement
            }
        } else {
            unsafe { upload(&self.gl, width, height, pixels)? }
        };
        texture.fixed_linear = fixed_linear;
        self.filter(texture);
        self.source_images.insert(
            name.to_owned(),
            mindustry::graphics::unit_icons::RgbaImage {
                width,
                height,
                pixels: pixels.to_vec(),
            },
        );
        self.textures.insert(path.clone(), texture);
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
        self.filter(texture);
        let snapshot = self.snapshot_patch_region(name, None);
        let path = PathBuf::from(format!("patch://region/{}", snapshot.generation));
        self.discard_owned_patch_texture(name);
        self.textures.insert(path.clone(), texture);
        self.patch_regions
            .get_mut(name)
            .unwrap()
            .last_mut()
            .unwrap()
            .owned_texture = Some(path.clone());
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
        if let Some(state) = self
            .patch_regions
            .get(name)
            .and_then(|states| states.last())
        {
            if state.atlas == atlas {
                return PatchRegionSnapshot {
                    generation: state.generation,
                };
            }
        }
        let region = self.regions.remove(name);
        // Atlas pages stay with their owner. A one-region generated allocation
        // moves into the snapshot until this layer is restored or unlinked.
        let generated_texture = region.as_ref().and_then(|region| {
            region
                .image
                .to_string_lossy()
                .starts_with("generated://")
                .then(|| self.textures.remove(&region.image))
                .flatten()
        });
        let generation = self.next_patch_generation;
        self.next_patch_generation += 1;
        self.patch_regions
            .entry(name.into())
            .or_default()
            .push(PatchRegionState {
                generation,
                atlas,
                region,
                source_image: self.source_images.remove(name),
                generated_texture,
                owned_texture: None,
            });
        PatchRegionSnapshot { generation }
    }

    fn record_patch_atlas_region(&mut self, atlas: u64, name: &str, snapshot: PatchRegionSnapshot) {
        let snapshots = self
            .patch_atlases
            .get_mut(&atlas)
            .unwrap()
            .regions
            .entry(name.into())
            .or_default();
        if snapshots
            .last()
            .is_none_or(|previous| previous.generation != snapshot.generation)
        {
            snapshots.push(snapshot);
        }
    }

    fn discard_owned_patch_texture(&mut self, name: &str) {
        if let Some(path) = self
            .patch_regions
            .get_mut(name)
            .unwrap()
            .last_mut()
            .unwrap()
            .owned_texture
            .take()
        {
            let texture = self.textures.remove(&path).unwrap();
            unsafe { self.gl.delete_texture(texture.id) };
        }
    }

    pub fn restore_patch_region(
        &mut self,
        name: &str,
        snapshot: PatchRegionSnapshot,
    ) -> Result<(), Box<dyn Error>> {
        let mut states = self.patch_regions.remove(name).unwrap();
        let index = states
            .iter()
            .position(|state| state.generation == snapshot.generation)
            .unwrap();
        let state = states.remove(index);
        if let Some(path) = state.owned_texture {
            let texture = self.textures.remove(&path).unwrap();
            unsafe { self.gl.delete_texture(texture.id) };
        }
        if let Some(covering) = states.get_mut(index) {
            // Another owner still covers this slot. Unlink only this layer:
            // its successor must restore what preceded us, not our disposed
            // atlas page. The currently published region is left untouched.
            if let Some(texture) = covering.generated_texture.take() {
                unsafe { self.gl.delete_texture(texture.id) };
            }
            covering.region = state.region;
            covering.source_image = state.source_image;
            covering.generated_texture = state.generated_texture;
        } else {
            self.regions.remove(name);
            if let Some(region) = state.region {
                if let Some(texture) = state.generated_texture {
                    self.filter(texture);
                    if let Some(replaced) = self.textures.insert(region.image.clone(), texture) {
                        unsafe { self.gl.delete_texture(replaced.id) };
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
        let atlas = self
            .patch_regions
            .get(old)
            .and_then(|states| states.last())
            .and_then(|state| state.atlas);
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
        self.filter(texture);
        let path = PathBuf::from(format!("stream-texture://{owner}/{name}"));
        let region_name = format!("net-{name}");
        self.textures.insert(path.clone(), texture);
        self.stream_textures
            .entry(owner)
            .or_default()
            .insert(name.into(), path.clone());
        self.regions.insert(
            region_name.clone(),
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
        self.source_images.insert(region_name.clone(), image);
        Ok(region_name)
    }

    pub fn remove_stream_texture(&mut self, owner: usize, name: &str) {
        if let Some(path) = self
            .stream_textures
            .get_mut(&owner)
            .and_then(|images| images.remove(name))
        {
            self.regions.remove(&format!("net-{name}"));
            self.source_images.remove(&format!("net-{name}"));
            let texture = self.textures.remove(&path).unwrap();
            unsafe { self.gl.delete_texture(texture.id) };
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
            unsafe { self.gl.delete_texture(texture.id) };
        }
    }

    pub fn has_stream_textures(&self, owner: usize) -> bool {
        self.stream_textures
            .get(&owner)
            .is_some_and(|images| !images.is_empty())
    }

    pub fn patch_environment_size(&self) -> Result<[u32; 2], String> {
        let region = self
            .regions
            .get("data-patch-reserved-env")
            .ok_or("Missing atlas region: data-patch-reserved-env")?;
        Ok([region.width as u32, region.height as u32])
    }

    /// Allocate the undo owner before uploading the first page, so a partially
    /// installed atlas still has the same real unload path as a complete one.
    pub fn begin_patch_atlas(&mut self) -> PatchAtlasSnapshot {
        let generation = self.next_patch_generation;
        self.next_patch_generation += 1;
        self.patch_atlases
            .insert(generation, PatchAtlasState::default());
        PatchAtlasSnapshot { generation }
    }

    pub fn install_patch_page(
        &mut self,
        snapshot: &PatchAtlasSnapshot,
        page: &PatchAtlasPage,
    ) -> Result<(), Box<dyn Error>> {
        let texture = unsafe {
            upload(
                &self.gl,
                page.image.width,
                page.image.height,
                &page.image.pixels,
            )?
        };
        self.filter(texture);
        let state = self.patch_atlases.get_mut(&snapshot.generation).unwrap();
        let path = PathBuf::from(format!(
            "patch://atlas/{}/{}",
            snapshot.generation,
            state.pages.len()
        ));
        state.pages.push(path.clone());
        self.textures.insert(path.clone(), texture);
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
        // GLES has no glGetTexImage. Read the reserved rectangle directly
        // from level zero of the shared atlas. Unlike a window capture, its
        // rows are already in upload order and must not be flipped.
        let mut pixels =
            mindustry::graphics::unit_icons::RgbaImage::new(page.image.width, page.image.height);
        unsafe {
            let previous = self.gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING);
            let reader = self.gl.create_framebuffer()?;
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(reader));
            self.gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture.id),
                0,
            );
            let status = self.gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status == glow::FRAMEBUFFER_COMPLETE {
                self.gl.read_pixels(
                    position[0] as i32,
                    position[1] as i32,
                    page.image.width as i32,
                    page.image.height as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut pixels.pixels)),
                );
            }
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, previous);
            self.gl.delete_framebuffer(reader);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("Patch atlas framebuffer incomplete: {status:#x}").into());
            }
        }
        let source_image = self
            .source_images
            .insert("data-patch-reserved-env".into(), page.image.clone());
        self.patch_atlases
            .get_mut(&snapshot.generation)
            .unwrap()
            .environment = Some(PatchEnvironmentState {
            image: reserved.image.clone(),
            position,
            pixels,
            source_image,
        });
        self.write_patch_texture(texture, position, &page.image);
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
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.id));
            self.gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                position[0] as i32,
                position[1] as i32,
                image.width as i32,
                image.height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&image.pixels)),
            );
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
            self.regions.insert(
                rect.name.clone(),
                Region {
                    identity: RegionIdentity::fresh(),
                    image: path.to_path_buf(),
                    uv: [
                        x as f32 / texture.width as f32,
                        y as f32 / texture.height as f32,
                        (x + rect.width) as f32 / texture.width as f32,
                        (y + rect.height) as f32 / texture.height as f32,
                    ],
                    width: rect.width as f32,
                    height: rect.height as f32,
                    original: rect.original.map(|value| value as f32),
                    offset: [
                        rect.offset[0] as f32,
                        rect.original[1] as f32 - rect.height as f32 - rect.offset[1] as f32,
                    ],
                    splits: rect.splits.map(|values| values.map(|value| value as f32)),
                    pads: rect
                        .splits
                        .and(rect.pads)
                        .map(|values| values.map(|value| value as f32)),
                    raw_nine: false,
                },
            );
            let mut image =
                mindustry::graphics::unit_icons::RgbaImage::new(rect.width, rect.height);
            image.draw_region(
                &page.image,
                rect.x as i32,
                rect.y as i32,
                rect.width as i32,
                rect.height as i32,
                0,
                0,
                false,
            );
            self.source_images.insert(rect.name.clone(), image);
        }
    }

    pub fn restore_patch_atlas(
        &mut self,
        snapshot: PatchAtlasSnapshot,
    ) -> Result<(), Box<dyn Error>> {
        let atlas = self.patch_atlases.remove(&snapshot.generation).unwrap();
        for (name, snapshots) in atlas.regions {
            for previous in snapshots.into_iter().rev() {
                self.restore_patch_region(&name, previous)?;
            }
        }
        if let Some(environment) = atlas.environment {
            let texture = self.textures[&environment.image];
            self.write_patch_texture(texture, environment.position, &environment.pixels);
            self.source_images.remove("data-patch-reserved-env");
            if let Some(image) = environment.source_image {
                self.source_images
                    .insert("data-patch-reserved-env".into(), image);
            }
        }
        for page in atlas.pages {
            let texture = self.textures.remove(&page).unwrap();
            unsafe { self.gl.delete_texture(texture.id) };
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
        units: &mut std::collections::BTreeMap<
            mindustry::ContentId,
            std::sync::Arc<mindustry::type_::UnitType>,
        >,
    ) -> Result<(), Box<dyn Error>> {
        self.prepare_base_unit_images(units)?;
        for unit in units.values_mut() {
            let unit = std::sync::Arc::get_mut(unit)
                .expect("Content assets loaded before sharing unit definitions");
            unit.load_icon(self);
            unit.load_regions(self, self.linear);
        }
        Ok(())
    }
    fn prepare_base_unit_images(
        &mut self,
        units: &std::collections::BTreeMap<
            mindustry::ContentId,
            std::sync::Arc<mindustry::type_::UnitType>,
        >,
    ) -> Result<(), Box<dyn Error>> {
        use mindustry::graphics::unit_icons::{self, RgbaImage};
        let mut images = self.source_images.clone();
        for (name, region) in &self.regions {
            if self.patch_regions.contains_key(name)
                || region
                    .image
                    .to_string_lossy()
                    .starts_with("stream-texture:")
                || region.image.to_string_lossy().starts_with("mod-atlas:")
            {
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
        // Generators runs before mods exist. Modded units resolve only after
        // Mods has loaded their actual sprites into the shadow atlas.
        for unit in units.values().filter(|unit| {
            !self.packed_atlas && !self.base_generated && unit.is_vanilla()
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
        Ok(())
    }
    pub fn prepare_content_icons(
        &mut self,
        world: &mindustry::core::World,
        statuses: &[mindustry::type_::StatusEffect],
    ) -> Result<(), Box<dyn Error>> {
        if self.packed_atlas || self.base_generated {
            return Ok(());
        }
        let images = mindustry::graphics::content_icons::generate(
            &world.items,
            &world.liquids,
            statuses,
            mindustry::game::Team::all(),
            |name| self.source_images.get(name).cloned(),
        )?;
        for (name, image) in images {
            self.register_rgba(&name, image.width, image.height, &image.pixels)?;
        }
        Ok(())
    }
    pub fn prepare_blocks(
        &mut self,
        world: &mut mindustry::core::World,
        assets: &Path,
    ) -> Result<Vec<mindustry::graphics::block_icons::MissingIconRegion>, Box<dyn Error>> {
        self.prepare_blocks_phase(world, assets, None)
    }
    /// Client-only Block.load overrides shared by the startup atlas, the Mods
    /// shadow atlas and DataPatcher's replacement content.
    pub(crate) fn load_block_regions(
        world: &mut mindustry::core::World,
        reference: &mindustry::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Result<(), String> {
        use mindustry::world::blocks::distribution::runtime::LogisticsBlock;
        let block = world.blocks.resolve_mut(reference);
        world.environment.load(block, regions);
        if let Some(LogisticsBlock::DuctJunction(duct)) =
            world.logistics.definition(reference).as_deref()
        {
            duct.load(block);
        }
        mindustry::world::draw::Drawer::load_for(world, reference, regions)
    }
    fn prepare_blocks_phase(
        &mut self,
        world: &mut mindustry::core::World,
        assets: &Path,
        base_environment: Option<&mut std::collections::HashSet<String>>,
    ) -> Result<Vec<mindustry::graphics::block_icons::MissingIconRegion>, Box<dyn Error>> {
        let base_only = base_environment.is_some();
        let mut missing = Vec::new();
        if !self.packed_atlas && !self.base_generated {
            use mindustry::{
                graphics::unit_icons::RgbaImage,
                world::blocks::environment::{EnvironmentRuntime, tiles_generator::LAYOUT_PNG},
            };
            let fluids = mindustry::graphics::surface_icons::generate_fluid_frames(
                &self.source_images["fluid"],
            );
            for (name, image) in fluids
                .into_iter()
                .chain(mindustry::graphics::crack_generator::generate_cracks())
                .chain(mindustry::graphics::surface_icons::generate_scorches())
            {
                self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            }
            let layout = image::load_from_memory(LAYOUT_PNG)?.into_rgba8();
            let layout = RgbaImage {
                width: layout.width(),
                height: layout.height(),
                pixels: layout.into_raw(),
            };
            let source_images =
                EnvironmentRuntime::generate_source_images(world, &layout, |name| {
                    self.source_images.get(name).cloned()
                })?;
            missing.extend(source_images.missing);
            // Raw autotile sheets are packer inputs, never atlas regions.
            self.atlas_order
                .retain(|name| !source_images.autotile_sources.contains(name));
            for name in source_images.autotile_sources {
                self.source_images.remove(&name);
                let region = self.regions.remove(&name).unwrap();
                if let Some(texture) = self.textures.remove(&region.image) {
                    unsafe { self.gl.delete_texture(texture.id) };
                }
            }
            if let Some(names) = base_environment {
                names.extend(source_images.images.iter().map(|(name, _)| name.clone()));
            }
            for (name, image) in source_images.images.into_iter().chain(source_images.icons) {
                self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            }
            let mut generated = Vec::new();
            let mut colors = Vec::new();
            for block in world.blocks.active() {
                // Generators skips ores in block-icons, including block_colors.
                if block.kind == mindustry::world::BlockKind::OreBlock
                    || !block.generate_icons
                    || matches!(
                        block.minfo.origin,
                        Some(mindustry::ctype::ModOrigin::Mod { .. })
                    )
                {
                    continue;
                }
                let icons = mindustry::graphics::BlockRenderer::generated_icons(
                    world,
                    &block.reference(),
                    self,
                );
                let outlines = mindustry::graphics::BlockRenderer::outline_regions(
                    world,
                    &block.reference(),
                    self,
                );
                let floor = world.floor(&block.reference());
                match mindustry::graphics::block_icons::generate(
                    block,
                    &icons,
                    &[],
                    &outlines,
                    floor.as_deref(),
                    source_images.gens.get(&block.id),
                    self,
                    |name| self.source_images.get(name).cloned(),
                ) {
                    Ok(result) => {
                        generated.extend(result.images);
                        if let Some(color) = result.map_color {
                            colors.push((block.reference(), color.rgba()));
                        }
                    }
                    Err(error) => missing.push(error),
                }
            }
            for (name, image) in generated {
                self.register_rgba(&name, image.width, image.height, &image.pixels)?;
            }
            for (reference, color) in colors {
                mindustry::graphics::block_icons::load_color(
                    world.resolve_block_mut(&reference),
                    color,
                );
            }
        } else if self.packed_atlas {
            let colors = image::open(assets.join("sprites/block_colors.png"))?.into_rgba8();
            for x in 0..colors.width() {
                if (x as usize) < world.blocks.len() {
                    mindustry::core::ContentLoader::load_block_color(
                        world,
                        x as mindustry::ContentId,
                        u32::from_be_bytes(colors.get_pixel(x, 0).0),
                    );
                }
            }
        }
        world.color_mapper.load(&world.blocks);
        for index in 0..world.blocks.len() {
            let block = &mut world.blocks[index];
            if !base_only
                || !matches!(
                    block.minfo.origin,
                    Some(mindustry::ctype::ModOrigin::Mod { .. })
                )
            {
                block.load_icon(self);
                let reference = block.reference();
                Self::load_block_regions(world, &reference, self)?;
            }
        }
        Ok(missing)
    }
    pub fn logic_font_metrics(&self) -> (i32, i32, Vec<u16>) {
        let glyphs = (0u16..=u16::MAX)
            .filter(|code| {
                mindustry::ui::element::TextMetrics::has_glyph(&self.fonts, *code, FontKind::Logic)
            })
            .collect();
        (
            self.fonts.advance(FontKind::Logic, ' ', 16.0) as i32,
            self.fonts.line_height(FontKind::Logic, 16.0) as i32,
            glyphs,
        )
    }
    fn filter(&self, texture: Texture) {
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

    fn command(&mut self, command: &DrawCommand) -> Result<(), Box<dyn Error>> {
        self.command_with_transform(command, None)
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
        self.set_transform(Some(&transform));
        unsafe {
            self.gl.uniform_4_f32(
                Some(&self.mix_uniform),
                command.mix.r,
                command.mix.g,
                command.mix.b,
                command.mix.a,
            );
            match command.blend {
                BlendMode::Normal => {
                    self.gl.enable(glow::BLEND);
                    self.gl.blend_func_separate(
                        glow::SRC_ALPHA,
                        glow::ONE_MINUS_SRC_ALPHA,
                        glow::ONE,
                        glow::ONE_MINUS_SRC_ALPHA,
                    );
                }
                BlendMode::Additive => {
                    self.gl.enable(glow::BLEND);
                    self.gl.blend_func_separate(
                        glow::SRC_ALPHA,
                        glow::ONE,
                        glow::ONE,
                        glow::ONE_MINUS_SRC_ALPHA,
                    );
                }
                BlendMode::Underwater => {
                    self.gl.enable(glow::BLEND);
                    self.gl.blend_func_separate(
                        glow::SRC_ALPHA,
                        glow::ONE_MINUS_SRC_ALPHA,
                        glow::DST_ALPHA,
                        glow::ONE_MINUS_SRC_ALPHA,
                    );
                }
                BlendMode::Disabled => self.gl.disable(glow::BLEND),
            }
        }
        match &command.primitive {
            Primitive::TextureSprite {
                texture_path,
                center,
                size,
                uv,
                rotation,
            } => {
                let texture = self.environment.texture(texture_path);
                let mut points = rect(
                    center[0] - size[0] / 2.0,
                    center[1] - size[1] / 2.0,
                    size[0],
                    size[1],
                );
                rotate(&mut points, *center, *rotation);
                self.quad(points, *uv, texture, command.color);
            }
            Primitive::Caustics { camera, time } => {
                self.environment.caustics(&self.gl, *camera, *time);
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
            }
            Primitive::Minimap { submission } => {
                self.draw_prepared_minimap(*submission, &transform, command.color)?;
            }
            Primitive::RawTextureQuad {
                binding,
                vertices,
                map_region,
            } => {
                let (texture, region_uv) = match binding {
                    TextureBinding::Atlas(name) => {
                        let (metadata, texture) = self.region(name)?;
                        (texture, Some(metadata.uv))
                    }
                    TextureBinding::Standalone(path) => {
                        let path = PathBuf::from(path);
                        let texture =
                            self.textures.get(&path).copied().ok_or_else(|| {
                                format!("Standalone texture not resident: {path:?}")
                            })?;
                        (texture, None)
                    }
                    TextureBinding::Missing(reason) => {
                        return Err(format!("Marker texture unresolved: {reason}").into());
                    }
                };
                let mut packet = [0.0f32; 72];
                for (vertex_index, index) in [0usize, 1, 2, 2, 3, 0].into_iter().enumerate() {
                    let vertex = vertices[index];
                    let uv = if *map_region {
                        let [u, v, u2, v2] = region_uv.ok_or_else(
                            || "Raw texture quad requested atlas UV mapping for standalone texture",
                        )?;
                        [
                            u + vertex.uv[0] * (u2 - u),
                            v + (1.0 - vertex.uv[1]) * (v2 - v),
                        ]
                    } else {
                        vertex.uv
                    };
                    raw_vertex_array(&mut packet, vertex_index * 12, vertex, uv);
                }
                unsafe {
                    self.gl
                        .uniform_4_f32(Some(&self.mix_uniform), 0.0, 0.0, 0.0, 0.0);
                }
                self.submit(&packet, texture);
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
                let mut viewport = [0.0; 2];
                unsafe {
                    self.gl
                        .get_uniform_f32(self.program, &self.viewport, &mut viewport);
                }
                self.construction.draw(
                    &self.gl,
                    &crate::construct_gpu::ConstructDraw {
                        pass: crate::construct_gpu::ConstructPass::Block { alpha: *alpha },
                        texture: texture.binding(),
                        texture_size: [texture.width, texture.height],
                        uv: metadata.uv,
                        points,
                        color: command.color,
                        progress: *progress,
                        time: *time,
                    },
                    viewport,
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
                let mut viewport = [0.0; 2];
                unsafe {
                    self.gl
                        .get_uniform_f32(self.program, &self.viewport, &mut viewport);
                }
                self.construction.draw(
                    &self.gl,
                    &crate::construct_gpu::ConstructDraw {
                        pass: crate::construct_gpu::ConstructPass::Unit { color: *color },
                        texture: texture.binding(),
                        texture_size: [texture.width, texture.height],
                        uv: metadata.uv,
                        points,
                        color: command.color,
                        progress: *progress,
                        time: *time,
                    },
                    viewport,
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
                let mut viewport = [0.0; 2];
                unsafe {
                    self.gl
                        .get_uniform_f32(self.program, &self.viewport, &mut viewport);
                }
                self.construction.draw(
                    &self.gl,
                    &crate::construct_gpu::ConstructDraw {
                        pass: crate::construct_gpu::ConstructPass::Armor,
                        texture: texture.binding(),
                        texture_size: [texture.width, texture.height],
                        uv: metadata.uv,
                        points,
                        color: command.color,
                        progress: *progress,
                        time: *time,
                    },
                    viewport,
                    &transform,
                );
                unsafe {
                    self.gl.use_program(Some(self.program));
                    self.gl.bind_vertex_array(Some(self.vao));
                }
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
                let mut vertices = [0.0f32; 72];
                for (vertex_index, index) in [0, 1, 2, 2, 3, 0].into_iter().enumerate() {
                    vertex_array(
                        &mut vertices,
                        vertex_index * 12,
                        points[index],
                        uvs[index],
                        colors[index],
                    );
                }
                self.submit(&vertices, texture);
            }
            Primitive::Quad(points) => {
                self.quad(*points, [0.0, 0.0, 1.0, 1.0], self.white, command.color)
            }
            Primitive::Polygon(points) => {
                // Fan triangulation emits exactly 3 vertices per interior
                // point. Reserve the complete packet once for large polygons
                // (map outlines and editor shapes commonly have many points).
                let mut vertices = Vec::with_capacity(points.len().saturating_sub(2) * 24);
                for index in 1..points.len().saturating_sub(1) {
                    for p in [points[0], points[index], points[index + 1]] {
                        vertex(&mut vertices, p, [0.0; 2], command.color);
                    }
                }
                self.submit(&vertices, self.white);
            }
            Primitive::Polyline {
                points,
                stroke,
                closed,
            } => {
                render_lines::polyline(points, *stroke, *closed, |quad| {
                    self.quad(quad, [0.0, 0.0, 1.0, 1.0], self.white, command.color);
                });
            }
            Primitive::Sprite {
                region,
                center,
                size,
                origin,
                rotation,
            } => {
                let (metadata, texture) = self.region(region)?;
                let sx = size[0] / metadata.original[0];
                let sy = size[1] / metadata.original[1];
                let x = center[0] - size[0] * 0.5 + metadata.offset[0] * sx;
                let y = center[1] - size[1] * 0.5 + metadata.offset[1] * sy;
                let mut points = rect(x, y, metadata.width * sx, metadata.height * sy);
                let pivot = [
                    center[0] - size[0] * 0.5 + origin[0],
                    center[1] - size[1] * 0.5 + origin[1],
                ];
                rotate(&mut points, pivot, *rotation);
                self.quad(points, metadata.uv, texture, command.color);
            }
            Primitive::SpriteSlice {
                region,
                crop,
                center,
                size,
                rotation,
                nearest,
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
                if *nearest {
                    // BorderImage saves both filters: this atlas page is shared by
                    // the ordinary image rows and the enlarged nearest preview.
                    unsafe {
                        self.gl.active_texture(glow::TEXTURE0);
                        self.gl.bind_texture(glow::TEXTURE_2D, texture.binding());
                        let filters = [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER];
                        let previous = filters.map(|p| self.gl.get_tex_parameter_i32(glow::TEXTURE_2D, p));
                        for parameter in filters {
                            self.gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::NEAREST as i32);
                        }
                        self.quad(points, uv, texture, command.color);
                        for (parameter, value) in filters.into_iter().zip(previous) {
                            self.gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value);
                        }
                    }
                } else {
                    self.quad(points, uv, texture, command.color);
                }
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
            Primitive::GlyphDrawable {
                character,
                font,
                bounds,
                fit,
            } => {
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
            self.filter(texture);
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
        Ok((region.clone(), self.textures[&region.image]))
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
                texture,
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
                    texture,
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
            self.glyphs.insert(
                key,
                Glyph {
                    texture,
                    size: [raster.width as f32, raster.height as f32],
                    offset: raster.offset,
                    advance: raster.advance,
                },
            );
        }
        let mut glyph = self.glyphs[&key];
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
        let (texture, uv, width, height) =
            if let Some(glyph) = self.fonts.content_glyph(font, character) {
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
                let Some(texture) = glyph.texture else {
                    return Ok(());
                };
                (texture, [0.0, 0.0, 1.0, 1.0], glyph.size[0], glyph.size[1])
            };
        let min_size = if fit {
            // TextureRegionDrawable.setRegion applies Scl to its minimum size.
            [
                width * self.fonts.ui_scale(),
                height * self.fonts.ui_scale(),
            ]
        } else {
            [width, height]
        };
        let [x, y, width, height] =
            mindustry::graphics::draw::glyph_drawable_rect(bounds, min_size, fit);
        self.quad(rect(x, y, width, height), uv, texture, color);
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
        let mut glyphs = self.fonts.characters(text, kind, color, markup);
        // Drawf.text calls FontCache.setAlphas after markup, overriding every
        // glyph (including translucent color tags) with the same packed alpha.
        if rotation_alignment.is_some() && color.a < 1.0 {
            let alpha = ((254.0 * color.a) as i32 & 0xfe) as f32 / 254.0;
            for (_, tint) in &mut glyphs {
                tint.a = alpha;
            }
        }
        self.text_glyphs(
            &glyphs,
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
        self.text_glyphs(
            &wrapped,
            position,
            scale,
            0.0,
            alignment,
            kind,
            integer_positions,
            None,
        )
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
            let baseline =
                top - line_number as f32 * line_height - self.fonts.cap_height(kind, size);
            for (index, (ch, tint)) in line.iter().enumerate() {
                if index > 0 {
                    x += self.fonts.kern(kind, line[index - 1].0, *ch, size);
                }
                if let Some(glyph) = self.fonts.content_glyph(kind, *ch) {
                    let name = glyph.region.name.clone();
                    let advance = glyph.x_advance as f32 * glyph_scale;
                    let mut points = glyph_rect(
                        x + glyph.x_offset as f32 * glyph_scale,
                        baseline
                            + self.fonts.ascent(kind, size)
                            + glyph.y_offset as f32 * glyph_scale,
                        glyph.width as f32 * glyph_scale,
                        glyph.height as f32 * glyph_scale,
                        integer_positions,
                    );
                    rotate(&mut points, rotation_pivot, rotation);
                    let (region, texture) = self.region(&name)?;
                    // registerIcon installs atlas glyphs as-is in both fonts:
                    // outline text does not stroke or shadow the content image.
                    self.quad(points, region.uv, texture, *tint);
                    x += advance;
                    continue;
                }
                let glyph = self.glyph(kind, *ch, size)?;
                if let Some(texture) = glyph.texture {
                    let mut points = glyph_rect(
                        x + glyph.offset[0],
                        baseline - glyph.offset[1] - glyph.size[1],
                        glyph.size[0],
                        glyph.size[1],
                        integer_positions,
                    );
                    rotate(&mut points, rotation_pivot, rotation);
                    self.quad(points, [0.0, 0.0, 1.0, 1.0], texture, *tint);
                }
                x += glyph.advance;
            }
        }
        Ok(())
    }

    fn quad(&self, points: [[f32; 2]; 4], uv: [f32; 4], texture: Texture, color: Color) {
        // A quad is always exactly six vertices. Keeping this packet on the
        // stack avoids a heap allocation for every sprite, glyph, and line
        // segment while preserving the existing interleaved vertex layout.
        let mut vertices = [0.0f32; 72];
        let uvs = [
            [uv[0], uv[3]],
            [uv[2], uv[3]],
            [uv[2], uv[1]],
            [uv[0], uv[1]],
        ];
        for (vertex_index, index) in [0, 1, 2, 2, 3, 0].into_iter().enumerate() {
            vertex_array(
                &mut vertices,
                vertex_index * 12,
                points[index],
                uvs[index],
                color,
            );
        }
        self.submit(&vertices, texture);
    }
    fn submit(&self, vertices: &[f32], texture: Texture) {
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
                .draw_arrays(glow::TRIANGLES, 0, (vertices.len() / 12) as i32);
        }
    }
}

impl RegionSource for Renderer {
    fn floor_region(&self, name: &str) -> (TextureRegion, [f32; 4]) {
        floor_region(self, &self.regions, name)
    }
    fn region(&self, name: &str) -> TextureRegion {
        let (name, region) = if let Some(region) = self.regions.get(name) {
            (name, region)
        } else {
            let (name, region) = self
                .error_region
                .as_ref()
                .expect("Atlas has an error region");
            (name.as_str(), region)
        };
        let mut out =
            TextureRegion::with_identity(name, region.width, region.height, region.identity);
        if let Some(scale) = self.mod_region_scales.get(name) {
            out.scale *= *scale;
        }
        out
    }
    fn has_region(&self, name: &str) -> bool {
        self.regions.contains_key(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.error_region
            .as_ref()
            .is_none_or(|(_, error)| region.identity != error.identity)
    }
}

impl mindustry::ui::menu_builder::MenuAssetSource for Renderer {
    fn drawable_padding(&self, name: &str) -> [f32; 4] {
        let region = self.regions.get(name).unwrap_or_else(|| {
            &self
                .error_region
                .as_ref()
                .expect("Atlas has an error region")
                .1
        });
        match region.splits {
            Some(splits) => match region.pads {
                Some(pads) => std::array::from_fn(|index| {
                    if pads[index] == -1.0 {
                        splits[index]
                    } else {
                        pads[index]
                    }
                }),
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
        if self.gl.is_lost() {
            return;
        }
        self.dispose_background_buffer();
        self.schematics.dispose(&self.gl);
        self.darkness.dispose(&self.gl);
        self.fog.dispose(&self.gl);
        self.light.dispose(&self.gl);
        self.pixelator.dispose(&self.gl);
        if let Some(buffer) = self.bloom_buffer.take() {
            buffer.dispose(&self.gl);
        }
        self.environment.dispose(&self.gl);
        self.surface.dispose(&self.gl);
        self.construction.dispose(&self.gl);
        self.planets.dispose(&self.gl);
        self.logic_gpu.dispose(&self.gl);
        unsafe {
            for texture in self.textures.values() {
                if !texture.disposed {
                    self.gl.delete_texture(texture.id);
                }
            }
            for states in self.patch_regions.values() {
                for state in states {
                    if let Some(texture) = state.generated_texture {
                        self.gl.delete_texture(texture.id);
                    }
                }
            }
            for glyph in self.glyphs.values() {
                if let Some(texture) = glyph.texture {
                    self.gl.delete_texture(texture.id);
                }
            }
            self.gl.delete_texture(self.white.id);
            self.gl.delete_buffer(self.buffer);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }
    }
}

unsafe fn shader(
    gl: &glow::Context,
    kind: u32,
    source: &str,
) -> Result<glow::Shader, Box<dyn Error>> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader).into());
        }
        Ok(shader)
    }
}
unsafe fn upload(
    gl: &glow::Context,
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
        Ok(Texture {
            id,
            width,
            height,
            fixed_linear: None,
            disposed: false,
        })
    }
}
fn vertex(vertices: &mut Vec<f32>, point: [f32; 2], uv: [f32; 2], color: Color) {
    vertices.extend_from_slice(&[
        point[0], point[1], uv[0], uv[1], color.r, color.g, color.b, color.a, 0.0, 0.0, 0.0, -1.0,
    ]);
}
fn vertex_array(
    vertices: &mut [f32; 72],
    offset: usize,
    point: [f32; 2],
    uv: [f32; 2],
    color: Color,
) {
    vertices[offset..offset + 12].copy_from_slice(&[
        point[0], point[1], uv[0], uv[1], color.r, color.g, color.b, color.a, 0.0, 0.0, 0.0, -1.0,
    ]);
}
fn raw_vertex_array(vertices: &mut [f32; 72], offset: usize, vertex: RawVertex, uv: [f32; 2]) {
    vertices[offset..offset + 12].copy_from_slice(&[
        vertex.position[0],
        vertex.position[1],
        uv[0],
        uv[1],
        vertex.color.r,
        vertex.color.g,
        vertex.color.b,
        vertex.color.a,
        vertex.mix.r,
        vertex.mix.g,
        vertex.mix.b,
        vertex.mix.a,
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
    let points = rect(bounds[0], bounds[1], bounds[2], bounds[3])
        .map(|[x, y]| [m[0] * x + m[3] * y + m[6], m[1] * x + m[4] * y + m[7]]);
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
        let (width, height) = image::image_dimensions(&image)?;
        result.insert(
            format!("planets/{name}"),
            Region {
                identity: RegionIdentity::fresh(),
                image,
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
    }
    for region in result.values_mut().filter(|region| region.raw_nine) {
        let rgba = image::open(&region.image)?.into_rgba8();
        let (width, height) = rgba.dimensions();
        let image = mindustry::graphics::unit_icons::RgbaImage {
            width,
            height,
            pixels: rgba.into_raw(),
        };
        let splits = crate::asset_runtime::nine_splits(&image);
        region.splits = splits.map(|values| values.map(|value| value as f32));
        region.pads = crate::asset_runtime::nine_pads(&image, splits)
            .map(|values| values.map(|value| value as f32));
        region.width = (width - 2) as f32;
        region.height = (height - 2) as f32;
        region.original = [region.width, region.height];
        region.uv = [
            1.0 / width as f32,
            1.0 / height as f32,
            (width - 1) as f32 / width as f32,
            (height - 1) as f32 / height as f32,
        ];
        region.raw_nine = false;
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
