// Source: core/src/mindustry/graphics/MultiPacker.java
//! Runtime createIcons writes through the active packer. Mods immediately
//! replaces atlas entries; DataManager instead saves assets and rereads its
//! original image map until the next reload.
use super::{draw::RegionSource, unit_icons::RgbaImage};
use std::{collections::HashSet, error::Error};

#[derive(Clone, Copy)]
pub enum IconPage {
    Main,
    Environment,
    Ui,
    Rubble,
}

impl IconPage {
    pub const ALL: [Self; 4] = [Self::Main, Self::Environment, Self::Ui, Self::Rubble];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Environment => "environment",
            Self::Ui => "ui",
            Self::Rubble => "rubble",
        }
    }

    pub fn dimensions(self, max_texture_size: u32) -> (u32, u32) {
        let height: u32 = if matches!(self, Self::Rubble) {
            2048
        } else {
            4096
        };
        (4096.min(max_texture_size), height.min(max_texture_size))
    }
}

pub trait ContentIconPacker: RegionSource {
    /// MultiPacker.has is distinct from Core.atlas.has in DataManager.
    fn has_packed(&self, name: &str) -> bool;
    fn pixels(&mut self, name: &str) -> Result<RgbaImage, Box<dyn Error>>;
    fn add(
        &mut self,
        page: IconPage,
        name: String,
        image: RgbaImage,
    ) -> Result<(), Box<dyn Error>>;
    fn outlined(&mut self) -> &mut HashSet<String>;

    fn register_outlined(&mut self, name: &str) -> bool {
        self.outlined().insert(name.to_owned())
    }

    fn is_outlined(&mut self, name: &str) -> bool {
        self.outlined().contains(name)
    }
}

/// AtlasPackEvent runs after publication, while the original packer pages
/// are still alive. Each PixmapRegion points into a page, not a cropped copy.
#[derive(Clone, Copy, Debug)]
pub struct PackedRegion {
    pub page: [usize; 2],
    pub bounds: [i32; 4],
}

pub trait AtlasPacker {
    fn atlas(&self) -> &dyn RegionSource;
    fn outlined(&mut self, name: &str, register: bool) -> bool;
    fn has(&self, page: Option<usize>, name: &str) -> bool;
    fn get(&self, name: &str, packed: bool) -> Option<PackedRegion>;
    fn page(&mut self, page: [usize; 2]) -> &mut RgbaImage;
    fn add(
        &mut self,
        page: usize,
        name: String,
        image: RgbaImage,
        splits: Option<[i32; 4]>,
        pads: Option<[i32; 4]>,
    ) -> Result<(), String>;
    fn print_stats(&self);
}
