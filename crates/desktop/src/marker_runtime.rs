// Source: core/src/mindustry/game/MapObjectives.java (synchronous marker graphics)
// Source: core/src/mindustry/core/Renderer.java
use super::{Renderer, marker_gpu::NativeMarkerGraphics};
use mindustry::{
    core::World,
    graphics::{
        draw::{FontKind, RegionSource, TextureRegion},
        minimap_renderer::{MinimapMutation, MinimapWorld},
        objective_marker_renderer::{MarkerAtlas, MarkerGraphics, MarkerReadTextures, MarkerRegion},
    },
    ui::{
        announcements::AnnouncementLayout,
        element::{TextFieldLayout, TextMetrics},
        fonts::ContentIconSource,
    },
    world::Tile,
};
use std::{cell::RefCell, io};

/// Every capability addresses the same native renderer for the enclosing
/// synchronous operation. No atlas map, font, minimap or GPU owner is copied.
pub(crate) struct NativeMarkerResources<'a> {
    pub regions: &'a dyn RegionSource,
    pub icons: &'a dyn ContentIconSource,
    pub layout: &'a dyn AnnouncementLayout,
    pub marker_textures: MarkerReadTextures<'a>,
    pub minimap: &'a mut dyn MinimapMutation,
    pub marker_graphics: &'a mut dyn MarkerGraphics,
}

pub(crate) struct RendererView<'scope, 'renderer> {
    pub(crate) owner: &'scope RefCell<&'renderer mut Renderer>,
}
impl RegionSource for RendererView<'_, '_> {
    fn region(&self, name: &str) -> TextureRegion {
        RegionSource::region(&**self.owner.borrow(), name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.owner.borrow().has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.owner.borrow().is_found(region)
    }
}
impl MarkerAtlas for RendererView<'_, '_> {
    fn lookup_named_region(&self, name: &str) -> io::Result<MarkerRegion> {
        MarkerAtlas::lookup_named_region(&**self.owner.borrow(), name)
    }
}
impl ContentIconSource for RendererView<'_, '_> {
    fn unicode_str(&self, name: &str) -> String {
        self.owner.borrow().content_icons().unicode_str(name).to_owned()
    }
    fn has_unicode_str(&self, name: &str) -> bool {
        self.owner.borrow().content_icons().has_unicode_str(name)
    }
    fn unicode(&self, name: &str) -> Option<char> {
        self.owner.borrow().content_icons().unicode(name)
    }
}
impl TextMetrics for RendererView<'_, '_> {
    fn width(&self, text: &str, font: FontKind, scale: f32) -> f32 {
        self.owner.borrow().font_metrics().width(text, font, scale)
    }
    fn line_height(&self, font: FontKind, scale: f32) -> f32 {
        self.owner.borrow().font_metrics().line_height(font, scale)
    }
    fn wrapped_height(&self, text: &str, font: FontKind, scale: f32, width: f32) -> f32 {
        self.owner.borrow().font_metrics().wrapped_height(text, font, scale, width)
    }
    fn has_glyph(&self, character: u16, font: FontKind) -> bool {
        TextMetrics::has_glyph(self.owner.borrow().font_metrics(), character, font)
    }
    fn text_field_layout(&self, text: &[u16], font: FontKind, scale: f32) -> TextFieldLayout {
        self.owner.borrow().font_metrics().text_field_layout(text, font, scale)
    }
}
impl AnnouncementLayout for RendererView<'_, '_> {
    fn glyph_min_size(&self, character: char, font: FontKind) -> f32 {
        self.owner.borrow().font_metrics().glyph_min_size(character, font)
    }
}

struct RendererMinimap<'scope, 'renderer> {
    owner: &'scope RefCell<&'renderer mut Renderer>,
}
impl MinimapMutation for RendererMinimap<'_, '_> {
    fn world_loaded(&mut self, context: &MinimapWorld<'_>) -> io::Result<()> {
        self.owner.borrow_mut().minimap_world_loaded(context)
            .map_err(|error| io::Error::other(error.to_string()))
    }
    fn tile_pre_change(&mut self, world: &World, tile: &Tile) {
        self.owner.borrow_mut().minimap.tile_pre_change(world, tile);
    }
    fn update_tile(&mut self, world: &World, tile: &Tile, is_game: bool) {
        self.owner.borrow_mut().minimap.update_tile(world, tile, is_game);
    }
    fn update_pixel(&mut self, tile: &Tile) {
        self.owner.borrow_mut().minimap.update_pixel(tile);
    }
    fn update_all(&mut self, context: &MinimapWorld<'_>) {
        self.owner.borrow_mut().minimap.update_all(context);
    }
}

impl Renderer {
    pub(crate) fn with_marker_resources<R>(
        &mut self,
        action: impl for<'scope> FnOnce(NativeMarkerResources<'scope>) -> R,
    ) -> R {
        let owner = RefCell::new(self);
        let view = RendererView { owner: &owner };
        let mut minimap = RendererMinimap { owner: &owner };
        let mut graphics = NativeMarkerGraphics { renderer: &owner };
        action(NativeMarkerResources {
            regions: &view,
            icons: &view,
            layout: &view,
            marker_textures: MarkerReadTextures::Client(&view),
            minimap: &mut minimap,
            marker_graphics: &mut graphics,
        })
    }
}
