// Source: core/src/mindustry/ui/Fonts.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
// Source: Arc/extensions/freetype/src/arc/freetype/FreeTypeFontGenerator.java
// Source: Arc/extensions/freetype/src/arc/freetype/FreeType.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Font.java
// Source: Arc/arc-core/src/arc/graphics/g2d/GlyphLayout.java
// Source: Arc/arc-core/src/arc/scene/ui/Label.java
//! Original bundled font faces, FreeType glyphs and the shared UI icon registry.
use freetype::{
    Bitmap, Face, Library, RenderMode, Stroker, StrokerLineCap, StrokerLineJoin,
    bitmap::PixelMode,
    face::{KerningMode, LoadFlag},
};
use mindustry::{
    arc::graphics::Color,
    graphics::{
        draw::{FontKind, TextureRegion},
        unit_icons::RgbaImage,
    },
    ui::fonts::{ContentGlyph, ContentIcons, icon_code, icon_font},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::{self, Read},
    path::Path,
    rc::Rc,
};

const LOGIC_CHARACTERS: &str = "\0 ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz1234567890\"!\u{0060}?'.,;:()[]{}<>|/@\\^$€-%+=#_&~*";
const CAP_CHARACTERS: &str = "MNBDCEFKAGHIJLOPQRSTUVWXYZ";

pub struct Fonts {
    default: NativeFont,
    outline: NativeFont,
    icon: NativeFont,
    icon_large: NativeFont,
    tech: NativeFont,
    monospace: NativeFont,
    logic: NativeFont,
    japanese: Option<(NativeFont, NativeFont)>,
    content_icons: Option<ContentIcons>,
    large_icons: BTreeMap<String, TextureRegion>,
    icons: BTreeMap<String, TextureRegion>,
    ui_scale: f32,
}

struct NativeFont {
    face: Face,
    stroker: Option<Stroker>,
    glyphs: RefCell<HashMap<char, RasterGlyph>>,
    ascent: i32,
    descent: i32,
    line_height: i32,
    cap_height: i32,
    /// FontData override changes capHeight without changing ascent.
    baseline: i32,
    border_width: f32,
    space_x: i32,
    shadow_y: i32,
}

#[derive(Clone)]
pub struct RasterGlyph {
    pub pixels: Rc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    /// Bitmap top-left relative to the baseline, Y down.
    pub offset: [f32; 2],
    pub advance: f32,
    baseline: i32,
}

impl NativeFont {
    fn load(
        library: &Library,
        bytes: Rc<Vec<u8>>,
        size: u32,
        border_width: f32,
        space_x: i32,
        shadow_y: i32,
    ) -> Result<Self, Box<dyn Error>> {
        let face = library.new_memory_face(bytes, 0)?;
        face.set_pixel_sizes(0, size)?;
        let metrics = face
            .size_metrics()
            .expect("FreeType face has its configured pixel size");
        let mut cap_height = 1;
        for ch in CAP_CHARACTERS.chars() {
            if face.load_char(ch as usize, font_flags()).is_ok() {
                cap_height = ft_int(face.glyph().metrics().height) + shadow_y.abs();
                break;
            }
        }
        if cap_height == 1 {
            return Err("No cap character found in font".into());
        }
        let stroker = if border_width > 0.0 {
            let stroker = library.new_stroker()?;
            stroker.set(
                (border_width * 64.0) as _,
                StrokerLineCap::Round,
                StrokerLineJoin::Round,
                0,
            );
            Some(stroker)
        } else {
            None
        };
        let font = Self {
            face,
            stroker,
            glyphs: RefCell::new(HashMap::new()),
            ascent: ft_int(metrics.ascender),
            descent: ft_int(metrics.descender),
            line_height: ft_int(metrics.height),
            cap_height,
            baseline: ft_int(metrics.ascender),
            border_width,
            space_x,
            shadow_y,
        };
        // All original parameter sets include the missing glyph, and the
        // generator installs a space before a Japanese override is attached.
        font.glyph('\0')?;
        font.glyph(' ')?;
        Ok(font)
    }

    fn has(&self, ch: char) -> bool {
        self.face.get_char_index(ch as usize).is_some()
    }

    fn glyph(&self, ch: char) -> Result<RasterGlyph, Box<dyn Error>> {
        if let Some(glyph) = self.glyphs.borrow().get(&ch) {
            return Ok(glyph.clone());
        }
        self.face.load_char(ch as usize, font_flags())?;
        let slot = self.face.glyph();
        let advance = ft_int(slot.metrics().horiAdvance) + self.border_width as i32 + self.space_x;
        let outline = slot.get_glyph()?;
        let main = outline.to_bitmap(RenderMode::Normal, None)?;
        let mut image = bitmap_pixmap(&main.bitmap(), [255; 4])?;
        let mut left = main.left();
        let mut top = main.top();

        if image.width != 0 && image.height != 0 {
            if let Some(stroker) = &self.stroker {
                let border = outline.stroke_border(stroker, false)?;
                let border = border.to_bitmap(RenderMode::Normal, None)?;
                let mut border_image = bitmap_pixmap(&border.bitmap(), [63, 63, 63, 255])?;
                let offset_x = left - border.left();
                let offset_y = border.top() - top;
                for _ in 0..2 {
                    border_image.draw(&image, offset_x, offset_y, true);
                }
                image = border_image;
                left = border.left();
                top = border.top();
            }
            if self.shadow_y != 0 {
                let mut shadow =
                    RgbaImage::new(image.width, image.height + self.shadow_y.unsigned_abs());
                for y in 0..image.height {
                    for x in 0..image.width {
                        let alpha = image.get_raw(x, y)[3];
                        if alpha != 0 {
                            shadow.set_raw(x, y + self.shadow_y.max(0) as u32, [63, 63, 63, alpha]);
                        }
                    }
                }
                for _ in 0..2 {
                    shadow.draw(&image, 0, (-self.shadow_y).max(0), true);
                }
                image = shadow;
            } else if self.stroker.is_none() {
                // FreeTypeFontParameter.renderCount = 2, including plain fonts.
                let original = image.clone();
                image.draw(&original, 0, 0, true);
            }
        }

        let glyph = RasterGlyph {
            width: image.width,
            height: image.height,
            pixels: Rc::new(image.pixels),
            offset: [left as f32, -top as f32],
            advance: advance as f32,
            baseline: self.baseline,
        };
        self.glyphs.borrow_mut().insert(ch, glyph.clone());
        Ok(glyph)
    }
}

/// The startup loader's independently loaded tech face. This is the same
/// FreeType rasterizer used by Fonts, without opening the other UI font files.
/// Original Fonts.loadFonts modifies FontData.down, not Font.getLineHeight.
pub(crate) struct TechFont {
    font: NativeFont,
}

impl TechFont {
    pub(crate) fn load(assets: &Path, ui_scale: f32) -> Result<Self, Box<dyn Error>> {
        let library = Library::init()?;
        unsafe { freetype::ffi::FT_Set_Default_Properties(library.raw()) };
        Ok(Self {
            font: NativeFont::load(
                &library,
                Rc::new(fs::read(assets.join("fonts/tech.ttf"))?),
                (18.0 * ui_scale) as u32,
                0.0,
                0,
                0,
            )?,
        })
    }

    fn resolved(&self, character: char) -> char {
        if Fonts::character_allowed(FontKind::Tech, character) && self.font.has(character) {
            character
        } else {
            '\0'
        }
    }

    pub(crate) fn glyph(&self, character: char) -> Result<RasterGlyph, Box<dyn Error>> {
        self.font.glyph(self.resolved(character))
    }

    /// LoadRenderer explicitly enables markup on the tech font. Parse with the
    /// shared Arc color-markup reader, then apply FontData's UTF-16 glyph rules.
    pub(crate) fn characters(
        &self,
        text: &str,
        color: Color,
        markup: bool,
    ) -> Vec<(char, Color)> {
        let characters = if markup {
            crate::renderer::markup_runs(text, color).0
        } else {
            text.chars().map(|character| (character, color)).collect()
        };
        let mut output = Vec::new();
        for (character, tint) in characters {
            let mut units = [0; 2];
            for &unit in character.encode_utf16(&mut units).iter() {
                let character = char::from_u32(unit as u32).unwrap_or('\0');
                if character != '\n' && self.resolved(character) == '\0' {
                    let missing = self.font.glyph('\0').expect("FreeType missing glyph");
                    if missing.width == 0 || missing.height == 0 {
                        continue;
                    }
                }
                output.push((character, tint));
            }
        }
        output
    }

    pub(crate) fn cap_height(&self) -> f32 {
        self.font.cap_height as f32
    }

    pub(crate) fn line_height(&self) -> f32 {
        self.font.line_height as f32
    }

    pub(crate) fn line_advance(&self) -> f32 {
        self.line_height() * 1.5
    }

    pub(crate) fn advance(&self, character: char) -> f32 {
        self.glyph(character).expect("FreeType glyph advance").advance
    }

    pub(crate) fn kern(&self, left: char, right: char) -> f32 {
        let left = self.resolved(left);
        let right = self.resolved(right);
        let amount = self.font.face.get_kerning(
            self.font.face.get_char_index(left as usize).unwrap_or(0),
            self.font.face.get_char_index(right as usize).unwrap_or(0),
            KerningMode::KerningDefault,
        ).expect("FreeType kerning").x;
        // Arc stores each kerning amount in a signed byte.
        ft_int(amount) as i8 as f32
    }

    pub(crate) fn first_offset(&self, character: char) -> f32 {
        -self.glyph(character).expect("FreeType glyph metrics").offset[0]
    }

    pub(crate) fn line_width(&self, line: &[(char, Color)]) -> f32 {
        let Some(&(first, _)) = line.first() else { return 0.0; };
        let mut width = self.first_offset(first);
        for pair in line.windows(2) {
            width += self.advance(pair[0].0) + self.kern(pair[0].0, pair[1].0);
        }
        let last = line.last().unwrap().0;
        let glyph = self.glyph(last).expect("FreeType glyph metrics");
        let last_width = if last == ' ' && glyph.width == 0 {
            glyph.advance
        } else {
            glyph.width as f32
        };
        width + last_width + glyph.offset[0]
    }

    /// Original GlyphLayout height, excluding Label's descent padding.
    pub(crate) fn layout_height(&self, lines: usize) -> f32 {
        self.cap_height() + (lines - 1) as f32 * self.line_advance()
    }

    pub(crate) fn width(&self, text: &str) -> f32 {
        let characters = self.characters(text, Color::WHITE, true);
        characters.split(|(character, _)| *character == '\n')
            .map(|line| self.line_width(line))
            .fold(0.0_f32, f32::max)
    }

    pub(crate) fn height(&self, text: &str) -> f32 {
        let characters = self.characters(text, Color::WHITE, true);
        self.layout_height(characters.split(|(character, _)| *character == '\n').count())
    }
}

impl mindustry::graphics::load_renderer::LoadTextMetrics for TechFont {
    fn width(&self, text: &str) -> f32 {
        TechFont::width(self, text)
    }

    fn height(&self, text: &str) -> f32 {
        TechFont::height(self, text)
    }

    fn line_height(&self) -> f32 {
        TechFont::line_height(self)
    }
}

fn ft_int(value: freetype::ffi::FT_Pos) -> i32 {
    ((value + 63) >> 6) as i32
}

fn font_flags() -> LoadFlag {
    LoadFlag::DEFAULT | LoadFlag::FORCE_AUTOHINT | LoadFlag::TARGET_NORMAL
}

fn bitmap_pixmap(bitmap: &Bitmap, color: [u8; 4]) -> Result<RgbaImage, Box<dyn Error>> {
    let width = bitmap.width() as u32;
    let height = bitmap.rows() as u32;
    let pitch = bitmap.pitch().unsigned_abs() as usize;
    let mono = bitmap.pixel_mode()? == PixelMode::Mono;
    let bytes = bitmap.buffer();
    let mut image = RgbaImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let coverage = if mono {
                if bytes[y as usize * pitch + x as usize / 8] & (1 << (7 - x % 8)) != 0 {
                    255
                } else {
                    0
                }
            } else {
                bytes[y as usize * pitch + x as usize]
            };
            let alpha = match coverage {
                0 => 0,
                255 => color[3],
                value => {
                    let gamma = ((value as f32 / 255.0) as f64).powf(1.8_f32 as f64) as f32;
                    (color[3] as f32 * gamma) as u8
                }
            };
            image.set_raw(
                x,
                y,
                if mono && coverage == 0 {
                    [0; 4]
                } else {
                    [color[0], color[1], color[2], alpha]
                },
            );
        }
    }
    Ok(image)
}

pub(crate) fn font_size(kind: FontKind) -> f32 {
    match kind {
        FontKind::Icon => 30.0,
        FontKind::Logic | FontKind::Monospace => 16.0,
        _ => 18.0,
    }
}

impl Fonts {
    pub fn load(assets: &Path) -> Result<Self, Box<dyn Error>> {
        Self::load_scaled(assets, 1.0, "en")
    }

    pub fn load_scaled(assets: &Path, ui_scale: f32, locale: &str) -> Result<Self, Box<dyn Error>> {
        let library = Library::init()?;
        // freetype-rs performs FT_New_Library + FT_Add_Default_Modules; Arc's
        // FT_Init_FreeType also applies the configured default properties.
        unsafe { freetype::ffi::FT_Set_Default_Properties(library.raw()) };
        let main = Rc::new(decode_woff(&fs::read(assets.join("fonts/font.woff"))?)?);
        let icon = Rc::new(fs::read(assets.join("fonts/icon.ttf"))?);
        let default =
            NativeFont::load(&library, main.clone(), (18.0 * ui_scale) as u32, 0.0, 0, 2)?;
        let outline = NativeFont::load(
            &library,
            main,
            (18.0 * ui_scale) as u32,
            2.0 * ui_scale,
            -(2.0 * ui_scale) as i32,
            0,
        )?;
        let japanese = if locale.split(['_', '-']).next() == Some("ja") {
            let bytes = Rc::new(decode_woff(&fs::read(assets.join("fonts/font_jp.woff"))?)?);
            let mut regular =
                NativeFont::load(&library, bytes.clone(), (18.0 * ui_scale) as u32, 0.0, 0, 2)?;
            let mut bordered = NativeFont::load(
                &library,
                bytes,
                (18.0 * ui_scale) as u32,
                2.0 * ui_scale,
                -(2.0 * ui_scale) as i32,
                0,
            )?;
            regular.baseline += default.cap_height - regular.cap_height;
            regular.cap_height = default.cap_height;
            bordered.baseline += outline.cap_height - bordered.cap_height;
            bordered.cap_height = outline.cap_height;
            Some((regular, bordered))
        } else {
            None
        };
        Ok(Self {
            default,
            outline,
            icon: NativeFont::load(&library, icon.clone(), (30.0 * ui_scale) as u32, 0.0, 0, 0)?,
            icon_large: NativeFont::load(&library, icon, 48, 5.0, 0, 0)?,
            tech: NativeFont::load(
                &library,
                Rc::new(fs::read(assets.join("fonts/tech.ttf"))?),
                (18.0 * ui_scale) as u32,
                0.0,
                0,
                0,
            )?,
            monospace: NativeFont::load(
                &library,
                Rc::new(decode_woff(&fs::read(
                    assets.join("fonts/monospace.woff"),
                )?)?),
                (16.0 * ui_scale) as u32,
                0.0,
                0,
                0,
            )?,
            logic: NativeFont::load(
                &library,
                Rc::new(fs::read(assets.join("fonts/logic.ttf"))?),
                16,
                0.0,
                0,
                0,
            )?,
            japanese,
            content_icons: None,
            large_icons: BTreeMap::new(),
            icons: BTreeMap::new(),
            ui_scale,
        })
    }

    pub fn content_icons(&self) -> &ContentIcons {
        self.content_icons
            .as_ref()
            .expect("Fonts.loadContentIcons follows content icon generation")
    }

    pub fn set_content_icons(&mut self, icons: ContentIcons) {
        self.content_icons = Some(icons);
    }

    pub fn content_glyph(&self, kind: FontKind, ch: char) -> Option<ContentGlyph<'_>> {
        let uses_default = matches!(kind, FontKind::Default | FontKind::Outline)
            || kind == FontKind::Monospace && !self.monospace.has(ch);
        if !uses_default {
            return None;
        }
        if self.japanese.as_ref().is_some_and(|(font, _)| font.has(ch)) {
            return None;
        }
        self.content_icons
            .as_ref()?
            .glyph(ch, self.default.line_height as f32, 1.0)
    }

    pub fn large_icon_glyph(&self, name: &str) -> Result<Option<RasterGlyph>, Box<dyn Error>> {
        let ch = icon_code(name).unwrap_or('\u{f8d4}');
        if !self.icon_large.has(ch) {
            return Ok(None);
        }
        self.icon_large.glyph(ch).map(Some)
    }

    pub fn icon_glyph(&self, name: &str) -> Result<RasterGlyph, Box<dyn Error>> {
        let character = icon_code(name).expect("Icon.load uses the generated official glyph names");
        self.font(icon_font(name)).glyph(character)
    }

    /// Fonts.getGlyph's minimum layout size is the natural bitmap's larger side.
    pub fn glyph_min_size(&self, character: char, font: FontKind) -> f32 {
        if let Some(glyph) = self.content_glyph(font, character) {
            glyph.width.max(glyph.height) as f32
        } else {
            let glyph = self
                .rasterize(font, character)
                .expect("Fonts.getGlyph creates its original bitmap");
            glyph.width.max(glyph.height) as f32
        }
    }

    pub fn cache_icon(&mut self, name: &str, region: TextureRegion) {
        self.icons.insert(name.to_owned(), region);
    }

    pub fn has_icon(&self, name: &str) -> bool {
        self.icons.contains_key(name)
    }

    pub fn icon_region(&self, name: &str) -> &TextureRegion {
        self.icons
            .get(name)
            .expect("Icon.load precedes glyph-region drawing")
    }

    pub fn cache_large_icon(&mut self, name: &str, region: TextureRegion) {
        self.large_icons.insert(name.to_owned(), region);
    }

    pub fn has_large_icon(&self, name: &str) -> bool {
        self.large_icons.contains_key(name)
    }

    pub fn large_icon_region(&self, name: &str) -> &TextureRegion {
        self.large_icons
            .get(name)
            .expect("Fonts.getLargeIcon was prepared before projection drawing")
    }

    fn font(&self, kind: FontKind) -> &NativeFont {
        match kind {
            FontKind::Default => &self.default,
            FontKind::Outline => &self.outline,
            FontKind::Icon => &self.icon,
            FontKind::Tech => &self.tech,
            FontKind::Monospace => &self.monospace,
            FontKind::Logic => &self.logic,
        }
    }

    fn character_allowed(kind: FontKind, ch: char) -> bool {
        match kind {
            FontKind::Logic => LOGIC_CHARACTERS.contains(ch),
            FontKind::Tech => LOGIC_CHARACTERS.contains(ch) || ('\u{7f}'..='\u{ff}').contains(&ch),
            _ => true,
        }
    }

    fn font_for(&self, kind: FontKind, ch: char) -> (&NativeFont, char) {
        let font = self.font(kind);
        let default_kind = match kind {
            FontKind::Default => Some(false),
            FontKind::Outline => Some(true),
            FontKind::Monospace if !font.has(ch) => Some(false),
            _ => None,
        };
        if let Some(outline) = default_kind {
            if let Some((regular, bordered)) = &self.japanese {
                let japanese = if outline { bordered } else { regular };
                if japanese.has(ch) {
                    return (japanese, ch);
                }
            }
            let default = if outline {
                &self.outline
            } else {
                &self.default
            };
            if default.has(ch) {
                return (default, ch);
            }
        }
        if Self::character_allowed(kind, ch) && font.has(ch) {
            (font, ch)
        } else {
            (font, '\0')
        }
    }

    pub fn has_glyph(&self, kind: FontKind, ch: char) -> bool {
        self.content_glyph(kind, ch).is_some() || {
            let (_, resolved) = self.font_for(kind, ch);
            resolved == ch && ch != '\0'
        }
    }

    pub fn glyph_scale(&self, kind: FontKind, size: f32) -> f32 {
        size / self.native_size(kind)
    }

    /// The Scl value used when these native UI glyphs were loaded.
    pub fn ui_scale(&self) -> f32 {
        self.ui_scale
    }

    pub fn native_size(&self, kind: FontKind) -> f32 {
        font_size(kind)
            * if kind == FontKind::Logic {
                1.0
            } else {
                self.ui_scale
            }
    }

    pub fn line_height(&self, kind: FontKind, size: f32) -> f32 {
        self.font(kind).line_height as f32 * self.glyph_scale(kind, size)
    }

    pub fn line_advance(&self, kind: FontKind, size: f32) -> f32 {
        self.line_height(kind, size) * if kind == FontKind::Tech { 1.5 } else { 1.0 }
    }

    pub fn ascent(&self, kind: FontKind, size: f32) -> f32 {
        self.font(kind).ascent as f32 * self.glyph_scale(kind, size)
    }

    pub fn cap_height(&self, kind: FontKind, size: f32) -> f32 {
        self.font(kind).cap_height as f32 * self.glyph_scale(kind, size)
    }

    pub fn layout_height(&self, kind: FontKind, size: f32, lines: usize) -> f32 {
        self.cap_height(kind, size) + (lines - 1) as f32 * self.line_advance(kind, size)
    }

    /// GlyphLayout.setText with the source FontData.setScale value. Unlike
    /// Label.getPrefHeight, this height does not include descent padding.
    pub fn glyph_layout_metrics(
        &self,
        kind: FontKind,
        text: &str,
        font_data_scale: f32,
    ) -> [f32; 2] {
        let size = self.native_size(kind) * font_data_scale;
        let characters = self.characters(text, kind, Color::WHITE, true);
        let mut width = 0.0_f32;
        let mut lines = 0;
        for line in characters.split(|(ch, _)| *ch == '\n') {
            width = width.max(self.line_width(line, kind, size));
            lines += 1;
        }
        [width, self.layout_height(kind, size, lines)]
    }

    pub fn advance(&self, kind: FontKind, ch: char, size: f32) -> f32 {
        let advance = if let Some(glyph) = self.content_glyph(kind, ch) {
            glyph.x_advance as f32
        } else {
            let (font, ch) = self.font_for(kind, ch);
            font.glyph(ch).expect("FreeType glyph generation").advance
        };
        advance * self.glyph_scale(kind, size)
    }

    pub fn kern(&self, kind: FontKind, a: char, b: char, size: f32) -> f32 {
        if self.content_glyph(kind, a).is_some() || self.content_glyph(kind, b).is_some() {
            return 0.0;
        }
        let (font, a) = self.font_for(kind, a);
        let amount = font
            .face
            .get_kerning(
                font.face.get_char_index(a as usize).unwrap_or(0),
                font.face.get_char_index(b as usize).unwrap_or(0),
                KerningMode::KerningDefault,
            )
            .expect("FreeType kerning")
            .x;
        // Font.Glyph stores kerning amounts as signed bytes.
        ft_int(amount) as i8 as f32 * self.glyph_scale(kind, size)
    }

    pub fn rasterize(&self, kind: FontKind, ch: char) -> Result<RasterGlyph, Box<dyn Error>> {
        let (font, ch) = self.font_for(kind, ch);
        let mut glyph = font.glyph(ch)?;
        glyph.offset[1] += (glyph.baseline - self.font(kind).ascent) as f32;
        Ok(glyph)
    }

    pub fn first_offset(&self, kind: FontKind, ch: char, size: f32) -> f32 {
        if self.content_glyph(kind, ch).is_some() {
            0.0
        } else {
            -self
                .rasterize(kind, ch)
                .expect("FreeType glyph metrics")
                .offset[0]
                * self.glyph_scale(kind, size)
        }
    }

    fn last_extent(&self, kind: FontKind, ch: char, size: f32) -> f32 {
        if let Some(glyph) = self.content_glyph(kind, ch) {
            glyph.x_advance as f32 * self.glyph_scale(kind, size)
        } else {
            let glyph = self.rasterize(kind, ch).expect("FreeType glyph metrics");
            let width = if ch == ' ' && glyph.width == 0 {
                glyph.advance
            } else {
                glyph.width as f32
            };
            (width + glyph.offset[0]) * self.glyph_scale(kind, size)
        }
    }

    pub fn line_width(&self, line: &[(char, Color)], kind: FontKind, size: f32) -> f32 {
        let Some(&(first, _)) = line.first() else {
            return 0.0;
        };
        let mut width = self.first_offset(kind, first, size);
        for pair in line.windows(2) {
            width +=
                self.advance(kind, pair[0].0, size) + self.kern(kind, pair[0].0, pair[1].0, size);
        }
        width + self.last_extent(kind, line.last().unwrap().0, size)
    }

    pub fn characters(
        &self,
        text: &str,
        kind: FontKind,
        color: Color,
        markup: bool,
    ) -> Vec<(char, Color)> {
        self.character_runs(text, kind, color, markup).0
    }

    fn character_runs(
        &self,
        text: &str,
        kind: FontKind,
        color: Color,
        markup: bool,
    ) -> (Vec<(char, Color)>, Vec<usize>) {
        let (characters, run_starts) =
            if markup && matches!(kind, FontKind::Default | FontKind::Outline) {
                crate::renderer::markup_runs(text, color)
            } else {
                (text.chars().map(|ch| (ch, color)).collect(), vec![0])
            };
        let mut output = Vec::new();
        let mut runs = Vec::new();
        let mut starts = run_starts.into_iter().peekable();
        for (index, (ch, color)) in characters.into_iter().enumerate() {
            if starts.peek() == Some(&index) {
                runs.push(output.len());
                starts.next();
            }
            // FontData shapes Java UTF-16 chars, not Unicode scalar pairs.
            let mut units = [0; 2];
            for &unit in ch.encode_utf16(&mut units).iter() {
                let ch = char::from_u32(unit as u32).unwrap_or('\0');
                if ch != '\n' && self.content_glyph(kind, ch).is_none() {
                    let (font, resolved) = self.font_for(kind, ch);
                    if resolved == '\0' {
                        let missing = font.glyph('\0').expect("FreeType missing glyph");
                        if missing.width == 0 || missing.height == 0 {
                            continue;
                        }
                    }
                }
                output.push((ch, color));
            }
        }
        runs.dedup();
        (output, runs)
    }

    fn glyph_whitespace(&self, kind: FontKind, ch: char) -> bool {
        font_whitespace(self.font_for(kind, ch).1)
    }

    fn visual_extent(&self, kind: FontKind, ch: char, size: f32) -> f32 {
        if let Some(glyph) = self.content_glyph(kind, ch) {
            (glyph.width + glyph.x_offset) as f32 * self.glyph_scale(kind, size)
        } else {
            self.last_extent(kind, ch, size)
        }
    }

    pub fn wrap_text(
        &self,
        text: &str,
        kind: FontKind,
        size: f32,
        width: f32,
        color: Color,
        markup: bool,
    ) -> Vec<(char, Color)> {
        let (text, run_starts) = self.character_runs(text, kind, color, markup);
        // GlyphLayout disables wrapping below three space advances.
        if width <= self.advance(kind, ' ', size) * 3.0 {
            return text;
        }
        let mut output = Vec::new();
        let mut line_start = 0;
        let mut pen = 0.0;
        let mut trim_leading = false;
        let mut starts = run_starts.into_iter().peekable();
        let mut run_start = 0;
        let mut run_x = 0.0;
        for (index, (ch, color)) in text.into_iter().enumerate() {
            if starts.peek() == Some(&index) {
                run_start = output.len();
                run_x = pen;
                // GlyphLayout.wrap trims whitespace only inside the current
                // color run. A later run retains its own leading spaces.
                trim_leading = false;
                starts.next();
            }
            if ch == '\n' {
                output.push((ch, color));
                line_start = output.len();
                pen = 0.0;
                trim_leading = false;
                run_start = line_start;
                run_x = 0.0;
                continue;
            }
            if trim_leading && self.glyph_whitespace(kind, ch) {
                continue;
            }
            trim_leading = false;
            if line_start == output.len() {
                pen = self.first_offset(kind, ch, size);
            } else {
                let previous = output.last().unwrap().0;
                pen += self.advance(kind, previous, size) + self.kern(kind, previous, ch, size);
            }
            output.push((ch, color));
            // GlyphLayout starts checking at the second glyph of each color run.
            if output.len() - run_start <= 1 {
                continue;
            }
            while output.len() - line_start > 1 && pen + self.visual_extent(kind, ch, size) > width
            {
                let overflow = output.len() - 1;
                let split = if self.glyph_whitespace(kind, ch) {
                    overflow
                } else {
                    (run_start + 1..overflow)
                        .rev()
                        .find(|&index| self.glyph_whitespace(kind, output[index].0))
                        .map_or(if run_x == 0.0 { overflow } else { run_start }, |index| {
                            index + 1
                        })
                };
                let mut before = split;
                while before > line_start && self.glyph_whitespace(kind, output[before - 1].0) {
                    before -= 1;
                }
                let mut after = split;
                while after < output.len() && self.glyph_whitespace(kind, output[after].0) {
                    after += 1;
                }
                output.splice(before..after, [('\n', color)]);
                line_start = before + 1;
                run_start = line_start;
                run_x = 0.0;
                trim_leading = line_start == output.len();
                pen = if trim_leading {
                    0.0
                } else {
                    self.line_width(&output[line_start..], kind, size)
                        - self.last_extent(kind, ch, size)
                };
            }
        }
        output
    }
}

fn font_whitespace(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\t' | ' ')
}

impl mindustry::ui::element::TextMetrics for Fonts {
    fn has_glyph(&self, character: u16, font: FontKind) -> bool {
        // FontData.hasGlyph accepts every Java char when its missingGlyph is set.
        let missing = self.font(font).glyph('\0').expect("FreeType missing glyph");
        if missing.width != 0 && missing.height != 0 {
            return true;
        }
        char::from_u32(character as u32).is_some_and(|ch| Fonts::has_glyph(self, font, ch))
    }

    fn text_field_layout(
        &self,
        text: &[u16],
        font: FontKind,
        scale: f32,
    ) -> mindustry::ui::element::TextFieldLayout {
        let size = font_size(font) * scale;
        // TextField.updateDisplayText already projects each Java char to a
        // supported glyph/space/password glyph and replaces CR/LF with space.
        // Its GlyphLayout(true) never interprets markup.
        let characters: Vec<_> = text
            .iter()
            .map(|&unit| char::from_u32(unit as u32).unwrap_or('\0'))
            .collect();
        let mut positions = Vec::with_capacity(characters.len() + 1);
        let mut x = 0.0;
        for (index, &character) in characters.iter().enumerate() {
            positions.push(x);
            x += if let Some(&next) = characters.get(index + 1) {
                self.advance(font, character, size) + self.kern(font, character, next, size)
            } else {
                self.last_extent(font, character, size)
            };
        }
        positions.push(x);
        mindustry::ui::element::TextFieldLayout {
            positions,
            font_offset: characters
                .first()
                .map_or(0.0, |&ch| self.first_offset(font, ch, size)),
            cursor_x: 0.0,
            cap_height: self.cap_height(font, size),
            descent: self.font(font).descent as f32 * self.glyph_scale(font, size),
            line_height: Fonts::line_height(self, font, size),
        }
    }

    fn width(&self, text: &str, font: FontKind, scale: f32) -> f32 {
        let chars = self.characters(text, font, Color::WHITE, true);
        chars
            .split(|(ch, _)| *ch == '\n')
            .map(|line| self.line_width(line, font, font_size(font) * scale))
            .fold(0.0_f32, f32::max)
    }

    fn line_height(&self, font: FontKind, scale: f32) -> f32 {
        let size = font_size(font) * scale;
        self.cap_height(font, size)
            - self.font(font).descent as f32 * self.glyph_scale(font, size) * 2.0
    }

    fn wrapped_height(&self, text: &str, font: FontKind, scale: f32, width: f32) -> f32 {
        let size = font_size(font) * scale;
        let wrapped = self.wrap_text(text, font, size, width, Color::WHITE, true);
        let lines = 1 + wrapped.iter().filter(|(ch, _)| *ch == '\n').count();
        self.layout_height(font, size, lines)
            - self.font(font).descent as f32 * self.glyph_scale(font, size) * 2.0
    }
}

impl mindustry::ui::announcements::AnnouncementLayout for Fonts {
    fn glyph_min_size(&self, character: char, font: FontKind) -> f32 {
        Fonts::glyph_min_size(self, character, font)
    }
}

/// Reconstructs the SFNT table directory from WOFF1 without changing font data.
fn decode_woff(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    if bytes.len() < 44 || &bytes[..4] != b"wOFF" {
        return Err(invalid("Expected a WOFF1 font"));
    }
    let u16_at = |offset| u16::from_be_bytes(bytes[offset..offset + 2].try_into().unwrap());
    let u32_at = |offset| u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap());
    let count = u16_at(12) as usize;
    let size = u32_at(16) as usize;
    if bytes.len() < 44 + 20 * count {
        return Err(invalid("Truncated WOFF table directory"));
    }
    let mut result = vec![0u8; size];
    result[..4].copy_from_slice(&bytes[4..8]);
    result[4..6].copy_from_slice(&(count as u16).to_be_bytes());
    let selector = count.ilog2() as u16;
    let search_range = (1u16 << selector) * 16;
    result[6..8].copy_from_slice(&search_range.to_be_bytes());
    result[8..10].copy_from_slice(&selector.to_be_bytes());
    result[10..12].copy_from_slice(&((count as u16) * 16 - search_range).to_be_bytes());
    let mut output = 12 + 16 * count;
    for index in 0..count {
        let source = 44 + index * 20;
        let target = 12 + index * 16;
        let offset = u32_at(source + 4) as usize;
        let compressed = u32_at(source + 8) as usize;
        let original = u32_at(source + 12) as usize;
        if offset + compressed > bytes.len() || output + original > result.len() {
            return Err(invalid("WOFF table outside file"));
        }
        result[target..target + 4].copy_from_slice(&bytes[source..source + 4]);
        result[target + 4..target + 8].copy_from_slice(&bytes[source + 16..source + 20]);
        result[target + 8..target + 12].copy_from_slice(&(output as u32).to_be_bytes());
        result[target + 12..target + 16].copy_from_slice(&(original as u32).to_be_bytes());
        if compressed == original {
            result[output..output + original].copy_from_slice(&bytes[offset..offset + compressed]);
        } else {
            let mut zlib = flate2::read::ZlibDecoder::new(&bytes[offset..offset + compressed]);
            zlib.read_exact(&mut result[output..output + original])?;
        }
        output = (output + original + 3) & !3;
    }
    Ok(result)
}
