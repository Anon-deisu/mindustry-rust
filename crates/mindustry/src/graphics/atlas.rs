// Source: arc-core/src/arc/graphics/g2d/TextureAtlas.java
//! Arc AATLS metadata; GPU texture ownership belongs to the desktop backend.
use super::draw::{RegionIdentity, TextureRegion};
use crate::io::data::Reads;
use std::{
    collections::HashMap,
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct AtlasPage {
    pub image: String,
    pub width: i16,
    pub height: i16,
    pub min_filter: u8,
    pub mag_filter: u8,
    pub wrap_x: u8,
    pub wrap_y: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AtlasRegion {
    pub identity: RegionIdentity,
    pub name: String,
    pub page: usize,
    pub left: i16,
    pub top: i16,
    pub width: i16,
    pub height: i16,
    pub offset_x: i16,
    pub offset_y: i16,
    pub original_width: i16,
    pub original_height: i16,
    pub flip: bool,
    pub flip_x: bool,
    /// Left, right, top, bottom.
    pub splits: Option<[i16; 4]>,
    pub pads: Option<[i16; 4]>,
}

impl AtlasRegion {
    pub fn uv(&self, page: &AtlasPage) -> [f32; 4] {
        let u = self.left as f32 / page.width as f32;
        let u2 = (self.left as f32 + self.width as f32) / page.width as f32;
        let v = self.top as f32 / page.height as f32;
        let v2 = (self.top as f32 + self.height as f32) / page.height as f32;
        let (u, u2) = if self.flip_x { (u2, u) } else { (u, u2) };
        if self.flip {
            [u, v2, u2, v]
        } else {
            [u, v, u2, v2]
        }
    }
    pub fn texture_region(&self) -> TextureRegion {
        TextureRegion::with_identity(
            &self.name,
            self.width as f32,
            self.height as f32,
            self.identity,
        )
    }
    pub fn flip(&mut self, horizontal: bool, vertical: bool) {
        if horizontal {
            self.offset_x = self.original_width - self.offset_x - self.width;
            self.flip_x = !self.flip_x;
        }
        if vertical {
            self.offset_y = self.original_height - self.offset_y - self.height;
            self.flip = !self.flip;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TextureAtlas {
    pub pages: Vec<AtlasPage>,
    pub regions: Vec<AtlasRegion>,
    region_map: HashMap<String, usize>,
}

impl TextureAtlas {
    pub fn read(bytes: &[u8], flip: bool) -> io::Result<Self> {
        let mut input = Reads::new(Cursor::new(bytes));
        let mut header = [0; 5];
        input.read_exact(&mut header)?;
        if &header != b"AATLS" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid binary header. Have you re-packed sprites?",
            ));
        }
        let _version = input.read_u8()?;
        let mut atlas = Self::default();
        while (input.position() as usize) < bytes.len() {
            let page = AtlasPage {
                image: input.read_utf()?,
                width: input.read_i16()?,
                height: input.read_i16()?,
                min_filter: input.read_u8()?,
                mag_filter: input.read_u8()?,
                wrap_x: input.read_u8()?,
                wrap_y: input.read_u8()?,
            };
            let count = input.read_i32()?;
            let page_index = atlas.pages.len();
            atlas.pages.push(page);
            for _ in 0..count {
                let name = input.read_utf()?;
                let left = input.read_i16()?;
                let top = input.read_i16()?;
                let width = input.read_i16()?;
                let height = input.read_i16()?;
                let (offset_x, offset_y, original_width, original_height) = if input.read_bool()? {
                    (
                        input.read_i16()?,
                        input.read_i16()?,
                        input.read_i16()?,
                        input.read_i16()?,
                    )
                } else {
                    (0, 0, width, height)
                };
                let splits = if input.read_bool()? {
                    Some(read_four(&mut input)?)
                } else {
                    None
                };
                let pads = if input.read_bool()? {
                    Some(read_four(&mut input)?)
                } else {
                    None
                };
                let mut region = AtlasRegion {
                    identity: RegionIdentity::fresh(),
                    name: name.clone(),
                    page: page_index,
                    left,
                    top,
                    width,
                    height,
                    offset_x,
                    offset_y,
                    original_width,
                    original_height,
                    flip: false,
                    flip_x: false,
                    splits,
                    pads,
                };
                if flip {
                    region.flip(false, true);
                }
                atlas.region_map.insert(name, atlas.regions.len());
                atlas.regions.push(region);
            }
        }
        Ok(atlas)
    }
    pub fn load(path: impl AsRef<Path>, flip: bool) -> io::Result<Self> {
        Self::read(&fs::read(path)?, flip)
    }
    pub fn find(&self, name: &str) -> Option<&AtlasRegion> {
        self.region_map.get(name).map(|&index| &self.regions[index])
    }
    pub fn has(&self, name: &str) -> bool {
        self.region_map.contains_key(name)
    }
}

fn read_four<R: io::Read>(input: &mut Reads<R>) -> io::Result<[i16; 4]> {
    Ok([
        input.read_i16()?,
        input.read_i16()?,
        input.read_i16()?,
        input.read_i16()?,
    ])
}

/// Build-time raw sprites before Arc's packer creates its page textures.
#[derive(Clone, Debug)]
pub struct LooseSprite {
    pub name: String,
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub nine_patch: bool,
}

pub fn index_loose_sprites(directory: impl AsRef<Path>) -> io::Result<Vec<LooseSprite>> {
    let mut result = Vec::new();
    collect_loose(directory.as_ref(), &mut result)?;
    result.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}

fn collect_loose(directory: &Path, out: &mut Vec<LooseSprite>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_loose(&path, out)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("png") {
            let bytes = fs::read(&path)?;
            if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Invalid PNG: {}", path.display()),
                ));
            }
            let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
            let stem = path.file_stem().unwrap().to_str().unwrap();
            let nine_patch = stem.ends_with(".9");
            let name = if nine_patch {
                &stem[..stem.len() - 2]
            } else {
                stem
            };
            out.push(LooseSprite {
                name: name.to_owned(),
                path,
                width,
                height,
                nine_patch,
            });
        }
    }
    Ok(())
}
