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
