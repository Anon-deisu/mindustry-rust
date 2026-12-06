// Source: core/src/mindustry/game/Schematic.java
use super::{SchematicMap, SchematicSeq};
use crate::{ctype::ContentRef, io::type_io::Object, type_::{ItemSeq, ItemStore}, world::BlockStore};
use std::{
    collections::HashMap,
    cell::RefCell,
    rc::Rc,
    io,
    path::{Path, PathBuf},
};

pub type StileRef = Rc<RefCell<Stile>>;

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
    pub tiles: SchematicSeq<StileRef>,
    pub labels: SchematicSeq<String>,
    pub tags: SchematicMap,
    pub width: i32,
    pub height: i32,
    pub file: Option<PathBuf>,
    pub mod_name: Option<String>,
}
impl Schematic {
    pub fn new(tiles: Vec<Stile>, tags: HashMap<String, String>, width: i32, height: i32) -> Self {
        Self::from_shared(
            tiles.into_iter().map(|tile| Rc::new(RefCell::new(tile))).collect(),
            tags.into(),
            width,
            height,
        )
    }
    /// The Java constructor retains the supplied Seq and StringMap objects.
    pub fn from_shared(
        tiles: SchematicSeq<StileRef>, tags: SchematicMap, width: i32, height: i32,
    ) -> Self {
        Self {
            tiles,
            labels: SchematicSeq::new(),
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
            .borrow()
            .iter()
            .fold(0.0, |sum, tile| sum + production(&tile.borrow().block))
    }
    pub fn power_consumption(&self, blocks: &BlockStore) -> f32 {
        self.tiles.borrow().iter().fold(0.0, |sum, tile| {
            let tile = tile.borrow();
            sum + blocks
                .resolve(&tile.block)
                .cons_power
                .as_ref()
                .map_or(0.0, |power| power.power().usage)
        })
    }
    pub fn requirements(&self, blocks: &BlockStore, items: &ItemStore) -> ItemSeq {
        let mut requirements = ItemSeq::new(items.len());
        for tile in self.tiles.borrow().iter() {
            let tile = tile.borrow();
            requirements.add_stacks(&blocks.resolve(&tile.block).requirements, |item| items.resolve(item).id());
        }
        requirements
    }
    pub fn has_core(&self, is_core: impl Fn(&ContentRef) -> bool) -> bool {
        self.tiles.borrow().iter().any(|tile| is_core(&tile.borrow().block))
    }
    pub fn find_core(
        &self,
        is_core: impl Fn(&ContentRef) -> bool,
    ) -> Result<ContentRef, &'static str> {
        self.tiles
            .borrow()
            .iter()
            .find(|tile| is_core(&tile.borrow().block))
            .map(|tile| tile.borrow().block.clone())
            .ok_or("Schematic is missing a core!")
    }
    pub fn name(&self) -> String {
        self.tags.borrow().get("name").cloned().unwrap_or_else(|| "unknown".into())
    }
    pub fn description(&self) -> String {
        self.tags.borrow().get("description").cloned().unwrap_or_default()
    }
    pub fn steam_id(&self) -> Option<String> {
        self.tags.borrow().get("steamid").cloned()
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
    pub fn steam_title(&self) -> String {
        self.name()
    }
    pub fn steam_description(&self) -> String {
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
