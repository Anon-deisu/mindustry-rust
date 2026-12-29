// Source: Arc/arc-core/src/arc/graphics/g2d/TextureAtlas.java
// Source: core/src/mindustry/ClientLauncher.java (atlas before mods.loadScripts)
//! The CPU atlas belongs to the client. The renderer, script realm and runtime
//! views resolve names against the same allocations, independently of GL lifetime.
use super::{Region, RegionSource, TextureRegion, floor_region, load_regions};
use std::{
    cell::{Ref, RefCell},
    collections::HashMap,
    error::Error,
    path::Path,
    rc::Rc,
};

pub(crate) struct ClientAtlas {
    pub(super) packed: bool,
    pub(super) entries: RefCell<HashMap<String, Region>>,
    pub(super) order: RefCell<Vec<String>>,
    pub(super) scales: RefCell<HashMap<String, f32>>,
    error: RefCell<Option<(String, Region)>>,
}

impl ClientAtlas {
    pub(crate) fn load(
        assets: &Path,
        gl: &crate::gl_profiler::Context,
    ) -> Result<Rc<Self>, Box<dyn Error>> {
        // ClientLauncher picks the page set before scripts or generated icons
        // see the atlas. Source checkouts instead contain only loose sprites.
        let sprites = assets.join("sprites");
        let full = sprites.join("sprites.aatls");
        let small = sprites.join("fallback/sprites.aatls");
        let packed = full.is_file() || small.is_file();
        let max_size = unsafe { gl.get_parameter_i32(crate::gl_profiler::MAX_TEXTURE_SIZE) };
        let atlas = if max_size < 4096 { small } else { full };
        let (entries, order) = load_regions(assets, packed.then_some(atlas.as_path()))?;
        let error = entries.get("error").cloned().map(|region| ("error".into(), region));
        Ok(Rc::new(Self {
            packed,
            entries: RefCell::new(entries),
            order: RefCell::new(order),
            scales: RefCell::default(),
            error: RefCell::new(error),
        }))
    }

    pub(super) fn get(&self, name: &str) -> Option<Ref<'_, Region>> {
        Ref::filter_map(self.entries.borrow(), |map| map.get(name)).ok()
    }

    pub(super) fn contains_key(&self, name: &str) -> bool {
        self.entries.borrow().contains_key(name)
    }

    pub(super) fn insert(&self, name: String, region: Region) -> Option<Region> {
        self.entries.borrow_mut().insert(name, region)
    }

    pub(super) fn remove(&self, name: &str) -> Option<Region> {
        self.entries.borrow_mut().remove(name)
    }

    pub(super) fn error(&self) -> Ref<'_, Region> {
        Ref::map(self.error.borrow(), |error| &error.as_ref().unwrap().1)
    }

    /// TextureAtlas keeps the error object even when a patch replaces its name.
    pub(super) fn set_error_region(&self, name: &str) -> bool {
        if self.error.borrow().is_some() || !self.contains_key(name) {
            return false;
        }
        self.publish_error(name);
        true
    }

    /// Publishing a newly packed atlas installs the new error region as well.
    pub(super) fn publish_error(&self, name: &str) {
        self.error.replace(Some((name.to_owned(), self.entries.borrow()[name].clone())));
    }
}

impl RegionSource for ClientAtlas {
    fn floor_region(&self, name: &str) -> (TextureRegion, [f32; 4]) {
        floor_region(self, &self.entries.borrow(), name)
    }

    fn region(&self, name: &str) -> TextureRegion {
        let entries = self.entries.borrow();
        let error = self.error.borrow();
        let (name, region) = if let Some(region) = entries.get(name) {
            (name, region)
        } else {
            let (name, region) = error.as_ref().expect("Atlas has an error region");
            (name.as_str(), region)
        };
        let mut out =
            TextureRegion::with_identity(name, region.width, region.height, region.identity);
        if let Some(scale) = self.scales.borrow().get(name) {
            out.scale *= *scale;
        }
        out
    }

    fn has_region(&self, name: &str) -> bool {
        self.contains_key(name)
    }

    fn is_found(&self, region: &TextureRegion) -> bool {
        self.error.borrow().as_ref()
            .is_none_or(|(_, error)| region.identity != error.identity)
    }
}
