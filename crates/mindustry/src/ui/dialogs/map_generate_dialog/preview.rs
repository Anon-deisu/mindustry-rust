// Source: core/src/mindustry/editor/MapGenerateDialog.java
// Source: core/src/mindustry/maps/filters/GenerateFilter.java
use super::MapGenerateDialog;
use crate::{
    ContentId,
    content::Blocks,
    core::World,
    ctype::ContentRef,
    game::team::DERELICT,
    graphics::{minimap_renderer::map_color_for, unit_icons::RgbaImage},
    maps::filters::{Filter, FilterContent, GenerateInput, PackTile, TileProvider, TileSample},
    world::BlockKind,
};
use std::{collections::HashMap, thread::JoinHandle};

pub enum PreviewUpdate {
    Upload(&'static str, RgbaImage),
    Dispose(&'static str),
}

#[derive(Default)]
pub(super) struct Preview {
    pub width: i32,
    pub height: i32,
    scaling: i32,
    result: Option<JoinHandle<Vec<i64>>>,
    update_queued: bool,
    image: Option<RgbaImage>,
    pub uploaded: bool,
}

impl Preview {
    pub fn setup(&mut self, world: &World, mobile: bool) {
        self.scaling = if mobile { 3 } else { 1 };
        self.width = world.width() / self.scaling;
        self.height = world.height() / self.scaling;
    }

    pub fn generating(&self) -> bool {
        self.result.is_some()
    }

    pub fn finish(&mut self) {
        if let Some(result) = self.result.take() {
            // MapGenerateDialog.apply waits for the preview but does not use its result.
            let _ = result.join();
        }
        self.update_queued = false;
        self.image = None;
    }

    fn colorize(&self, world: &World, packed: Option<&[i64]>) -> RgbaImage {
        let mut image = RgbaImage::new(self.width as u32, self.height as u32);
        for px in 0..self.width {
            for py in 0..self.height {
                let color = if let Some(packed) = packed {
                    let index = (px + py * self.width) as usize;
                    let (block, floor, overlay) = PackTile::unpack(packed[index], world);
                    map_color_for(world, &block, &floor, &overlay, DERELICT)
                } else {
                    let tile = world.tiles.getn(px * self.scaling, py * self.scaling);
                    map_color_for(world, &tile.block, &tile.floor, &tile.overlay, DERELICT)
                };
                image.set_raw(
                    px as u32,
                    (self.height - 1 - py) as u32,
                    color.to_be_bytes(),
                );
            }
        }
        image
    }
}

impl MapGenerateDialog {
    pub(super) fn preview_region(&self) -> &'static str {
        if self.applied {
            "editor-generate-preview"
        } else {
            "editor-info-generate-preview"
        }
    }

    pub fn update_preview(&mut self, world: &World) {
        let preview = &mut self.preview;
        if preview.generating() {
            preview.update_queued = true;
            return;
        }
        preview.update_queued = false;
        if self.filters.is_empty() {
            preview.image = Some(preview.colorize(world, None));
            return;
        }
        let mut input = vec![0; (preview.width * preview.height) as usize];
        for px in 0..preview.width {
            for py in 0..preview.height {
                let tile = world.tiles.getn(px * preview.scaling, py * preview.scaling);
                input[(px + py * preview.width) as usize] = PackTile::get(
                    world.resolve_block(&tile.block).id,
                    world.resolve_block(&tile.floor).id,
                    world.resolve_block(&tile.overlay).id,
                );
            }
        }
        let content = PreviewContent::new(world);
        let filters = self.filters.clone();
        let (width, height, scaling) = (world.width(), world.height(), preview.scaling);
        preview.result = Some(std::thread::spawn(move || {
            generate(input, filters, &content, width, height, scaling)
        }));
    }

    /// Publish a completed pass on the render thread, then coalesce UI edits into one more pass.
    pub fn take_preview_update(&mut self, world: &World) -> Option<PreviewUpdate> {
        let region = self.preview_region();
        if !self.shown {
            if std::mem::take(&mut self.preview.uploaded) {
                return Some(PreviewUpdate::Dispose(region));
            }
            return None;
        }
        if self
            .preview
            .result
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            match self.preview.result.take().unwrap().join() {
                Ok(output) => {
                    self.preview.image = Some(self.preview.colorize(world, Some(&output)))
                }
                Err(error) => crate::arc::util::log::error!("[MapGenerateDialog] {error:?}"),
            }
            if self.preview.update_queued {
                self.update_preview(world);
            }
        }
        self.preview.image.take().map(|image| {
            self.preview.uploaded = true;
            PreviewUpdate::Upload(region, image)
        })
    }
}

/// Only the inputs of the per-tile filter predicates cross the executor boundary.
/// Retired objects retain their original identity until an explicit PackTile decode.
struct PreviewBlock {
    id: ContentId,
    is_floor: bool,
    overlay: bool,
    ore: bool,
    is_static: bool,
    synthetic: bool,
    solid: bool,
    surface: bool,
    needs_surface: bool,
}

struct PreviewContent {
    blocks: HashMap<ContentRef, PreviewBlock>,
    active: Vec<ContentRef>,
}

impl PreviewContent {
    fn new(world: &World) -> Self {
        let blocks = world
            .blocks
            .objects()
            .map(|block| {
                let reference = block.reference();
                let floor = world.floor(&reference);
                let data = PreviewBlock {
                    id: block.id,
                    is_floor: block.is_floor(),
                    overlay: block.is_overlay(),
                    ore: block.kind == BlockKind::OreBlock,
                    is_static: block.is_static(),
                    synthetic: block.synthetic(),
                    solid: block.solid,
                    surface: floor.as_ref().is_some_and(|floor| floor.has_surface(block)),
                    needs_surface: floor.as_ref().is_some_and(|floor| floor.needs_surface),
                };
                (reference, data)
            })
            .collect();
        Self {
            blocks,
            active: world.blocks.snapshot_membership(),
        }
    }
}

impl FilterContent for PreviewContent {
    fn air(&self) -> ContentRef {
        self.current_ref(Blocks::AIR)
    }
    fn spawn(&self) -> ContentRef {
        self.current_ref(Blocks::SPAWN)
    }
    fn current_ref(&self, id: ContentId) -> ContentRef {
        self.active[id as usize].clone()
    }
    fn block_id(&self, block: &ContentRef) -> ContentId {
        self.blocks[block].id
    }
    fn is_floor(&self, block: &ContentRef) -> bool {
        self.blocks[block].is_floor
    }
    fn is_overlay(&self, block: &ContentRef) -> bool {
        self.blocks[block].overlay
    }
    fn is_ore(&self, block: &ContentRef) -> bool {
        self.blocks[block].ore
    }
    fn is_static(&self, block: &ContentRef) -> bool {
        self.blocks[block].is_static
    }
    fn synthetic(&self, block: &ContentRef) -> bool {
        self.blocks[block].synthetic
    }
    fn solid(&self, block: &ContentRef) -> bool {
        self.blocks[block].solid
    }
    fn has_surface(&self, floor: &ContentRef) -> bool {
        self.blocks[floor].surface
    }
    fn needs_surface(&self, overlay: &ContentRef) -> bool {
        self.blocks[overlay].needs_surface
    }
}

struct PreviewTiles<'a> {
    packed: &'a [i64],
    active: &'a [ContentRef],
    width: i32,
    height: i32,
    scaling: i32,
}

impl TileProvider for PreviewTiles<'_> {
    fn sample(&self, x: i32, y: i32) -> TileSample<'_> {
        let px = (x / self.scaling).clamp(0, self.width - 1);
        let py = (y / self.scaling).clamp(0, self.height - 1);
        let tile = self.packed[(px + py * self.width) as usize];
        TileSample {
            block: &self.active[PackTile::block(tile) as usize],
            floor: &self.active[PackTile::floor(tile) as usize],
            overlay: &self.active[PackTile::overlay(tile) as usize],
            packed_data: 0,
        }
    }
}

fn generate(
    mut input: Vec<i64>,
    filters: Vec<Filter>,
    content: &PreviewContent,
    width: i32,
    height: i32,
    scaling: i32,
) -> Vec<i64> {
    let mut output = vec![0; input.len()];
    for mut filter in filters {
        let tiles = PreviewTiles {
            packed: &input,
            active: &content.active,
            width: width / scaling,
            height: height / scaling,
            scaling,
        };
        for px in 0..tiles.width {
            for py in 0..tiles.height {
                let (x, y) = (px * scaling, py * scaling);
                let tile = tiles.sample(x, y);
                let mut sample = GenerateInput {
                    x,
                    y,
                    width,
                    height,
                    block: tile.block.clone(),
                    floor: tile.floor.clone(),
                    overlay: tile.overlay.clone(),
                    packed_data: 0,
                };
                filter.apply_tile(&mut sample, &tiles, content);
                output[(px + py * tiles.width) as usize] = sample.pack(content);
            }
        }
        std::mem::swap(&mut input, &mut output);
    }
    input
}
