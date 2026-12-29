// Source: core/src/mindustry/game/Schematic.java
use crate::{
    ctype::ContentRef,
    io::type_io::Object,
    type_::ItemSeq,
    world::{Block, BlockStore},
};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Stile {
    pub block: ContentRef,
    pub x: i16,
    pub y: i16,
    pub config: Object,
    pub rotation: i8,
}
impl Stile {
    pub fn new(block: ContentRef, x: i32, y: i32, config: Object, rotation: i8) -> Self {
        Self {
            block,
            x: x as i16,
            y: y as i16,
            config,
            rotation,
        }
    }
    pub fn set(&mut self, other: &Self) -> &mut Self {
        *self = other.clone();
        self
    }
    pub fn copy(&self) -> Self {
        self.clone()
    }
}

#[derive(Clone, Debug)]
pub struct Schematic {
    pub tiles: Vec<Stile>,
    pub labels: Vec<String>,
    pub tags: HashMap<String, String>,
    pub width: i32,
    pub height: i32,
    pub file: Option<PathBuf>,
    pub mod_name: Option<String>,
}
impl Schematic {
    pub fn new(tiles: Vec<Stile>, tags: HashMap<String, String>, width: i32, height: i32) -> Self {
        Self {
            tiles,
            labels: Vec::new(),
            tags,
            width,
            height,
            file: None,
            mod_name: None,
        }
    }
    /// `production` returns PowerGenerator.getDisplayedPowerProduction, or 0 for other blocks.
    pub fn power_production(&self, mut production: impl FnMut(&ContentRef) -> f32) -> f32 {
        self.tiles
            .iter()
            .fold(0.0, |sum, tile| sum + production(&tile.block))
    }
    pub fn power_consumption(&self, blocks: &BlockStore) -> f32 {
        self.tiles.iter().fold(0.0, |sum, tile| {
            sum + blocks
                .resolve(&tile.block)
                .cons_power
                .as_ref()
                .map_or(0.0, |power| power.power().usage)
        })
    }
    pub fn requirements(&self, blocks: &BlockStore, item_count: usize) -> ItemSeq {
        let mut requirements = ItemSeq::new(item_count);
        for tile in &self.tiles {
            requirements.add_stacks(&blocks.resolve(&tile.block).requirements);
        }
        requirements
    }
    // CoreBlock instances include the anonymous subclasses in Blocks.java.
    // BlockFlag.core is an index hint, not a test of the block's type.
    pub(crate) fn is_core(block: &Block) -> bool {
        block.subclass.as_deref() == Some("CoreBlock")
    }
    pub(crate) fn core_tile(&self, blocks: &BlockStore) -> Option<&Stile> {
        self.tiles
            .iter()
            .find(|tile| Self::is_core(blocks.resolve(&tile.block)))
    }
    pub fn has_core(&self, blocks: &BlockStore) -> bool {
        self.core_tile(blocks).is_some()
    }
    pub fn find_core(&self, blocks: &BlockStore) -> Result<ContentRef, &'static str> {
        self.core_tile(blocks)
            .map(|tile| tile.block.clone())
            .ok_or("Schematic is missing a core!")
    }
    pub fn name(&self) -> &str {
        self.tags
            .get("name")
            .map(String::as_str)
            .unwrap_or("unknown")
    }
    pub fn description(&self) -> &str {
        self.tags
            .get("description")
            .map(String::as_str)
            .unwrap_or("")
    }
    pub fn steam_id(&self) -> Option<&str> {
        self.tags.get("steamid").map(String::as_str)
    }
    pub fn add_steam_id(
        &mut self,
        id: String,
        save: impl FnOnce(&mut Self) -> io::Result<()>,
    ) -> io::Result<()> {
        self.tags.insert("steamid".into(), id);
        save(self)
    }
    pub fn remove_steam_id(
        &mut self,
        save: impl FnOnce(&mut Self) -> io::Result<()>,
    ) -> io::Result<()> {
        self.tags.remove("steamid");
        save(self)
    }
    pub fn steam_title(&self) -> &str {
        self.name()
    }
    pub fn steam_description(&self) -> &str {
        self.description()
    }
    pub fn steam_tag(&self) -> &'static str {
        "schematic"
    }
    pub fn create_steam_folder(&self, id: &str, temporary_directory: &Path) -> io::Result<PathBuf> {
        let target = temporary_directory
            .join(format!("schematic_{id}"))
            .join("schematic.msch");
        std::fs::create_dir_all(target.parent().unwrap())?;
        std::fs::copy(
            self.file
                .as_ref()
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Schematic has no file"))?,
            &target,
        )?;
        Ok(target)
    }
    pub fn create_steam_preview(
        &self,
        id: &str,
        temporary_directory: &Path,
        save_preview: impl FnOnce(&Self, &Path) -> io::Result<()>,
    ) -> io::Result<PathBuf> {
        let target = temporary_directory.join(format!("schematic_preview_{id}.png"));
        save_preview(self, &target)?;
        Ok(target)
    }
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        self.name().encode_utf16().cmp(other.name().encode_utf16())
    }
}
