// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
use super::logic_display::{LogicDisplay, LogicDisplayBuild};
use crate::{
    arc::{graphics::Color, math::geom::Geometry},
    core::World,
    graphics::{
        DrawList, Layer,
        draw::{BlendMode, RegionSource},
    },
    world::{Block, Building, BuildingRef, TILE_SIZE, blocks::tile_bitmask::TileBitmask},
};
/// Identity belongs to a framebuffer, not a building. A display group can keep
/// its former framebuffer alive while its member buildings change roots.
pub type TileableBuffer = super::logic_display::LogicDisplayBuffer;

/// TileableLogicDisplayBuild.draw chooses a callback before Draw.draw runs.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum TileableDraw {
    DeferredTile,
    Tile,
    Full,
    AlreadyDrawn,
}
impl TileableBuffer {
    pub fn region_name(&self) -> String {
        format!("display-buffer-{}", self.id)
    }
}

#[derive(Clone, Debug)]
pub struct MergeBuffer {
    pub buffer: TileableBuffer,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A renderer creates/clears the new buffer, copies all previous buffers in
/// order, then releases previous GPU resources after all copies finish.
#[derive(Clone, Debug)]
pub struct TileableBufferInit {
    pub buffer: TileableBuffer,
    pub background_color: Color,
    pub origin_x: i32,
    pub origin_y: i32,
    pub previous: Vec<MergeBuffer>,
}
impl TileableBufferInit {
    /// Framebuffer regions use the same vertically flipped UV convention as
    /// LogicDisplay.getBufferRegion, so submitted sizes remain positive.
    pub fn draw_previous(&self, draw: &mut DrawList) {
        for previous in &self.previous {
            draw.sprite(
                previous.buffer.region_name(),
                (previous.x - self.origin_x) as f32 * 32.0 + previous.buffer.width as f32 / 2.0,
                (previous.y - self.origin_y) as f32 * 32.0 + previous.buffer.height as f32 / 2.0,
                previous.buffer.width as f32,
                previous.buffer.height as f32,
                0.0,
            );
        }
    }
}

#[derive(Clone, Debug)]
pub struct TileableLogicDisplay {
    pub display: LogicDisplay,
    pub max_display_dimensions: i32,
    pub frame_size: i32,
}
impl Default for TileableLogicDisplay {
    fn default() -> Self {
        Self {
            display: LogicDisplay {
                display_size: 32,
                ..LogicDisplay::default()
            },
            max_display_dimensions: 16,
            frame_size: 6,
        }
    }
}
impl TileableLogicDisplay {
    pub fn apply(&self, block: &mut Block) {
        self.display.apply(block);
        block.allow_rectangle_placement = true;
    }
    pub fn init(&self, block: &mut Block) {
        block.clip_size = block
            .clip_size
            .max(self.display.scale_factor * 0.25 * self.display.display_size as f32);
    }
}

#[derive(Clone, Debug)]
pub struct TileableLogicDisplayBuild {
    pub display: LogicDisplayBuild,
    pub tiles_width: i32,
    pub tiles_height: i32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub prev_buffers: Vec<MergeBuffer>,
    pub bits: u8,
    pub needs_update: bool,
    pub rectangular: bool,
    pub frame_id: i64,
}
impl std::ops::Deref for TileableLogicDisplayBuild {
    type Target = LogicDisplayBuild;
    fn deref(&self) -> &Self::Target {
        &self.display
    }
}
impl std::ops::DerefMut for TileableLogicDisplayBuild {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.display
    }
}
impl TileableLogicDisplayBuild {
    pub const VERSION: u8 = LogicDisplayBuild::VERSION;
    pub fn new(reference: BuildingRef, index: i32) -> Self {
        Self {
            display: LogicDisplayBuild::new(reference, index),
            tiles_width: 1,
            tiles_height: 1,
            origin_x: 0,
            origin_y: 0,
            prev_buffers: Vec::new(),
            bits: 0,
            needs_update: false,
            rectangular: false,
            frame_id: -1,
        }
    }
    pub fn is_root(&self, reference: &BuildingRef) -> bool {
        &self.display.root == reference
    }
    pub fn display_width(&self, definition: &TileableLogicDisplay) -> f64 {
        (self.tiles_width * 32 - definition.frame_size * 2) as f64
    }
    pub fn display_height(&self, definition: &TileableLogicDisplay) -> f64 {
        (self.tiles_height * 32 - definition.frame_size * 2) as f64
    }
    pub fn display_too_large(&self, definition: &TileableLogicDisplay) -> bool {
        self.tiles_width > definition.max_display_dimensions
            || self.tiles_height > definition.max_display_dimensions
    }
    pub fn on_proximity_update(&mut self, building: &Building, world: &World) {
        self.bits = Self::proximity_bits(building, world);
    }
    pub fn proximity_bits(building: &Building, world: &World) -> u8 {
        Self::proximity_bits_with(building, world, |reference| {
            world.buildings[&reference.id()].team
        })
    }
    pub fn proximity_bits_with(
        building: &Building,
        world: &World,
        mut team: impl FnMut(&crate::world::BuildingRef) -> crate::TeamId,
    ) -> u8 {
        let mut bits = 0;
        for (i, direction) in Geometry::D8.iter().enumerate() {
            let x = building.tile_x() + direction.x;
            let y = building.tile_y() + direction.y;
            if world
                .tile(x, y)
                .filter(|tile| tile.block == building.block)
                .and_then(|tile| tile.build.as_ref())
                .is_some_and(|reference| team(reference) == building.team)
            {
                bits |= 1 << i;
            }
        }
        bits
    }
    /// Tileable.draw's bounded, framebuffer-preserving allocation.
    /// Invoke on the root before processing its command queue.
    pub fn prepare_buffer(
        &mut self,
        definition: &TileableLogicDisplay,
    ) -> Option<TileableBufferInit> {
        if self.buffer.is_some() || self.display_too_large(definition) {
            return None;
        }
        let mut initialized = self.ensure_buffer(definition).unwrap();
        initialized.previous = std::mem::take(&mut self.prev_buffers);
        Some(initialized)
    }
    /// Exact ensureBuffer override: allocation itself has no max-size check
    /// and no merging; the ordinary draw path above provides both.
    pub fn ensure_buffer(
        &mut self,
        definition: &TileableLogicDisplay,
    ) -> Option<TileableBufferInit> {
        if self.buffer.is_some() {
            return None;
        }
        let buffer = TileableBuffer::new(
            self.tiles_width * 32 - 2 * definition.frame_size,
            self.tiles_height * 32 - 2 * definition.frame_size,
        );
        self.buffer = Some(buffer.clone());
        Some(TileableBufferInit {
            buffer,
            background_color: definition.display.background_color,
            origin_x: self.origin_x,
            origin_y: self.origin_y,
            previous: Vec::new(),
        })
    }
    pub fn claim_frame(&mut self, frame_id: i64) -> bool {
        if self.frame_id == frame_id {
            return false;
        }
        self.frame_id = frame_id;
        true
    }
    /// LogicDisplayBuild.remove disposes only this building's current buffer;
    /// display-list membership is removed by LogicRuntime.
    pub fn remove(&mut self) {
        self.display.remove_buffer();
    }
    /// The root framebuffer region has vertically flipped UVs, matching the
    /// existing LogicDisplay renderer; slices retain the six-pixel frame offset.
    pub fn draw(
        &self,
        definition: &TileableLogicDisplay,
        building: &Building,
        block: &Block,
        root_buffer: Option<TileableBuffer>,
        display_draw: TileableDraw,
        draw_displays: bool,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        let back = regions.region(&format!("{}-back", block.name));
        let tile = regions.region(&format!(
            "{}-{}",
            block.name,
            TileBitmask::VALUES[self.bits as usize]
        ));
        if !draw_displays {
            draw.sprite(
                &back.name,
                building.x,
                building.y,
                back.width * back.scale,
                back.height * back.scale,
                0.0,
            );
            draw.sprite(
                &tile.name,
                building.x,
                building.y,
                tile.width * tile.scale,
                tile.height * tile.scale,
                0.0,
            );
            return;
        }
        let offset = 0.001
            + root_buffer
                .as_ref()
                .filter(|_| display_draw != TileableDraw::DeferredTile)
                .map_or(0.0, |buffer| {
                    (buffer.id % 1_000_000) as f32 / 1_000_000.0 * 0.01
                });
        draw.z = Layer::BLOCK + offset;
        draw.blend = BlendMode::Disabled;
        if let Some(buffer) = root_buffer {
            match display_draw {
                TileableDraw::AlreadyDrawn => {}
                TileableDraw::Full => {
                    let x = building.x
                        + TILE_SIZE
                            * (self.tiles_width - 1 - 2 * (building.tile_x() - self.origin_x))
                                as f32
                            / 2.0;
                    let y = building.y
                        + TILE_SIZE
                            * (self.tiles_height - 1 - 2 * (building.tile_y() - self.origin_y))
                                as f32
                            / 2.0;
                    draw.sprite(
                        buffer.region_name(),
                        x,
                        y,
                        buffer.width as f32 * definition.display.scale_factor * 0.25,
                        buffer.height as f32 * definition.display.scale_factor * 0.25,
                        0.0,
                    );
                }
                TileableDraw::Tile | TileableDraw::DeferredTile => {
                    draw.sprite_slice(
                        buffer.region_name(),
                        [
                            ((building.tile_x() - self.origin_x) * 32 - definition.frame_size)
                                as f32,
                            // SpriteSlice crops the already flipped root region
                            // from its top-left, unlike the source raw FBO region.
                            (buffer.height
                                - ((building.tile_y() - self.origin_y) * 32
                                    - definition.frame_size
                                    + 32)) as f32,
                            32.0,
                            32.0,
                        ],
                        [building.x, building.y],
                        [TILE_SIZE, TILE_SIZE],
                        0.0,
                    );
                }
            }
        } else {
            draw.sprite(
                &back.name,
                building.x,
                building.y,
                back.width * back.scale,
                back.height * back.scale,
                0.0,
            );
        }
        draw.blend = BlendMode::Normal;
        if self.bits != 255 {
            draw.z = Layer::BLOCK + 0.02;
            draw.sprite(
                &tile.name,
                building.x,
                building.y,
                tile.width * tile.scale,
                tile.height * tile.scale,
                0.0,
            );
        }
    }
    pub fn write(&self, output: &mut impl std::io::Write) -> std::io::Result<()> {
        self.display.write(output)
    }
    pub fn read(&mut self, input: &mut impl std::io::Read, revision: u8) -> std::io::Result<()> {
        self.display.read(input, revision)
    }
}
