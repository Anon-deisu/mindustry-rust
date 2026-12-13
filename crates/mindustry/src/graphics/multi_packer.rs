// Source: core/src/mindustry/graphics/MultiPacker.java
//! The shared receiver used by icon generation, atlas publication and AtlasPackEvent.
use crate::arc::graphics::pixmap_packer::{PackedRegion, PixmapPacker};
use super::unit_icons::RgbaImage;
use std::{cell::{Ref, RefCell, RefMut}, collections::HashSet, fmt, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum PageType { Main, Environment, Ui, Rubble }
impl PageType {
    pub const ALL: [Self; 4] = [Self::Main, Self::Environment, Self::Ui, Self::Rubble];
    pub fn index(self) -> usize { self as usize }
    pub fn width(self) -> u32 { 4096 }
    pub fn height(self) -> u32 { if self == Self::Rubble { 2048 } else { 4096 } }
}

pub struct MultiPacker {
    packers: [PixmapPacker; 4],
    outlined: HashSet<String>,
}
impl MultiPacker {
    pub fn new(max_texture_size: u32) -> Self {
        Self {
            packers: PageType::ALL.map(|page| PixmapPacker::new(
                max_texture_size.min(page.width()), max_texture_size.min(page.height()),
            )),
            outlined: HashSet::new(),
        }
    }
    pub fn packers(&self) -> &[PixmapPacker; 4] { &self.packers }
    pub fn packers_mut(&mut self) -> &mut [PixmapPacker; 4] { &mut self.packers }
    /// Icon generation borrows both original fields from the one receiver.
    pub fn parts_mut(&mut self) -> (&mut [PixmapPacker; 4], &mut HashSet<String>) {
        (&mut self.packers, &mut self.outlined)
    }
    pub fn get_packed(&self, name: &str) -> Option<(&RgbaImage, &PackedRegion)> {
        self.packers.iter().find_map(|packer| packer.get_region(name))
    }
    pub fn has(&self, name: &str) -> bool { self.get_packed(name).is_some() }
    pub fn has_page(&self, page: PageType, name: &str) -> bool {
        self.packers[page.index()].has(name)
    }
    pub fn add(&mut self, page: PageType, name: String, image: RgbaImage) -> Result<(), String> {
        self.packers[page.index()].pack(name, image)
    }
    pub fn add_region(
        &mut self, page: PageType, name: String, image: RgbaImage,
        splits: Option<[i32; 4]>, pads: Option<[i32; 4]>,
    ) -> Result<(), String> {
        let original = [image.width, image.height];
        self.packers[page.index()].pack_region(name, image, splits, pads, original, [0, 0])
    }
    pub fn register_outlined(&mut self, name: String) -> bool { self.outlined.insert(name) }
    pub fn is_outlined(&self, name: &str) -> bool { self.outlined.contains(name) }
    /// Mods fires AtlasPackEvent after flush and before disposing these images.
    /// The UI page remains live for Fonts.mergeFontAtlas, as in MultiPacker.dispose.
    pub fn dispose(&mut self) {
        for page in PageType::ALL {
            if page != PageType::Ui { self.packers[page.index()].force_dispose(); }
        }
    }
}

#[derive(Clone)]
pub struct MultiPackerRef(Rc<RefCell<MultiPacker>>);
impl MultiPackerRef {
    pub fn new(value: MultiPacker) -> Self { Self(Rc::new(RefCell::new(value))) }
    pub fn borrow(&self) -> Ref<'_, MultiPacker> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, MultiPacker> { self.0.borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
}
impl fmt::Debug for MultiPackerRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MultiPackerRef").field(&self.allocation_id()).finish()
    }
}
impl PartialEq for MultiPackerRef { fn eq(&self, other: &Self) -> bool { self.ptr_eq(other) } }
impl Eq for MultiPackerRef {}
impl std::hash::Hash for MultiPackerRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}
