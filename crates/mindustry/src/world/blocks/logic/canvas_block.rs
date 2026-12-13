// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/CanvasBlock.java
use crate::{
    arc::math::{Mathf, geom::Geometry},
    core::World,
    entities::units::BuildPlan,
    graphics::{DrawList, draw::RegionSource},
    io::{
        data::{Reads, Writes},
        type_io::Object,
    },
    logic::{LVar, LogicAccess},
    world::{Block, Building, TILE_SIZE},
};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    num::ParseIntError,
};

/// The canvas's CPU pixmap, in Arc's top-left row order and RGBA8888 byte order.
/// GPU texture ownership remains with the renderer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanvasPixmap {
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
}
impl CanvasPixmap {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }
    pub fn get(&self, x: i32, y: i32) -> u32 {
        let offset = ((x + y * self.width) * 4) as usize;
        u32::from_be_bytes(self.rgba[offset..offset + 4].try_into().unwrap())
    }
    pub fn set(&mut self, x: i32, y: i32, color: u32) {
        let offset = ((x + y * self.width) * 4) as usize;
        self.rgba[offset..offset + 4].copy_from_slice(&color.to_be_bytes());
    }
}

#[derive(Clone, Debug)]
pub struct CanvasBlock {
    pub padding: f32,
    pub canvas_size: i32,
    pub palette: Vec<u32>,
    pub bits_per_pixel: usize,
    pub color_to_index: HashMap<u32, i32>,
}
impl Default for CanvasBlock {
    fn default() -> Self {
        Self {
            padding: 0.0,
            canvas_size: 8,
            palette: vec![
                0x362944ff, 0xc45d9fff, 0xe39aacff, 0xf0dab1ff, 0x6461c2ff, 0x2ba9b4ff, 0x93d4b5ff,
                0xf0f6e8ff,
            ],
            bits_per_pixel: 0,
            color_to_index: HashMap::new(),
        }
    }
}
impl CanvasBlock {
    pub fn apply(&self, block: &mut Block) {
        block.configurable = true;
        block.destructible = true;
        block.can_overdrive = false;
        block.solid = true;
    }
    /// Called after Block.init, as in the Java override.
    pub fn init(&mut self, block: &mut Block) {
        for (index, &color) in self.palette.iter().enumerate() {
            self.color_to_index.insert(color, index as i32);
        }
        self.bits_per_pixel = Mathf::log2_int(Mathf::next_power_of_two(self.palette.len() as i32)) as usize;
        block.clip_size = Mathf::max(block.clip_size, block.size as f32 * TILE_SIZE - self.padding);
    }
    pub fn set_palette_from_string(&mut self, value: &str) -> Result<(), ParseIntError> {
        let mut lines: Vec<_> = value.split('\n').collect();
        // Java String.split removes all trailing empty fields, but an empty
        // input itself produces one empty field and therefore a parse error.
        if !value.is_empty() {
            while lines.last() == Some(&"") {
                lines.pop();
            }
        }
        self.palette = vec![0; lines.len()];
        for (index, line) in lines.into_iter().enumerate() {
            self.palette[index] = ((i32::from_str_radix(line, 16)? as u32) << 8) | 0xff;
        }
        Ok(())
    }
    pub fn data_length(&self) -> usize {
        let bits = self.canvas_size.wrapping_mul(self.canvas_size).wrapping_mul(self.bits_per_pixel as i32);
        Mathf::ceil(bits as f32 / 8.0) as usize
    }
    pub fn get_byte(&self, data: &[u8], bit_offset: usize) -> i32 {
        let mut result = 0;
        for i in 0..self.bits_per_pixel {
            result |= (((data[(i + bit_offset) >> 3] >> ((i + bit_offset) & 7)) & 1) as i32) << i;
        }
        result
    }
    pub fn set_byte(&self, bytes: &mut [u8], bit_offset: usize, value: i32) {
        for i in 0..self.bits_per_pixel {
            let word = (i + bit_offset) >> 3;
            let mask = 1 << ((i + bit_offset) & 7);
            if (value >> i) & 1 == 0 {
                bytes[word] &= !mask;
            } else {
                bytes[word] |= mask;
            }
        }
    }
    pub fn make_pixmap(&self, data: &[u8], target: &mut CanvasPixmap) {
        for i in 0..self.canvas_size * self.canvas_size {
            let palette = self.get_byte(data, i as usize * self.bits_per_pixel) as usize;
            target.set(
                i % self.canvas_size,
                i / self.canvas_size,
                self.palette[palette.min(self.palette.len())],
            );
        }
    }
    pub fn plan_blending(&self, block: &Block, plan: &BuildPlan, plans: &[&BuildPlan]) -> u8 {
        let mut blending = 0;
        for other in plans.iter().filter(|other| other.block.as_ref() == Some(&block.reference())) {
            for (i, direction) in Geometry::D4.iter().enumerate() {
                if other.x == plan.x + direction.x * block.size
                    && other.y == plan.y + direction.y * block.size
                {
                    blending |= 1 << i;
                }
            }
        }
        blending
    }
    /// Schematic-only preview. The returned pixmap must be uploaded before
    /// drawing this submission; distinct previews retain distinct textures.
    pub fn draw_plan_region(
        &self,
        block: &Block,
        plan: &BuildPlan,
        plans: &[&BuildPlan],
        texture_region: &str,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) -> Option<CanvasPixmap> {
        if plan.world_context {
            return None;
        }
        let Some(Object::Bytes(data)) = plan.config.as_deref() else {
            return None;
        };
        let mut pixmap = CanvasPixmap::new(self.canvas_size, self.canvas_size);
        self.make_pixmap(&data.borrow(), &mut pixmap);
        let blending = self.plan_blending(block, plan, plans);
        let x = plan.x as f32 * TILE_SIZE + block.offset;
        let y = plan.y as f32 * TILE_SIZE + block.offset;
        self.draw_image(block, blending, x, y, texture_region, regions, draw);
        Some(pixmap)
    }
    fn draw_image(
        &self,
        block: &Block,
        blending: u8,
        x: f32,
        y: f32,
        texture_region: &str,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        let padding = if blending == 0 { self.padding } else { 0.0 };
        let size = block.size as f32 * TILE_SIZE - padding;
        draw.sprite(texture_region, x, y, size, size, 0.0);
        for i in 0..4 {
            if blending & (1 << i) != 0 {
                continue;
            }
            let variant = if i >= 2 { 2 } else { 1 };
            let side = regions.region(&format!("{}-side{variant}", block.name));
            draw.sprite(
                &side.name,
                x,
                y,
                side.width * side.scale,
                side.height * side.scale,
                i as f32 * 90.0,
            );
            let corner = regions.region(&format!("{}-corner{variant}", block.name));
            if blending & (1 << ((i + 1) % 4)) != 0 {
                draw.sprite(
                    &corner.name,
                    x,
                    y,
                    corner.width * corner.scale,
                    corner.height * corner.scale,
                    i as f32 * 90.0,
                );
            }
            if blending & (1 << ((i + 3) % 4)) != 0 {
                draw.sprite(
                    &corner.name,
                    x,
                    y,
                    corner.width * corner.scale,
                    -corner.height * corner.scale,
                    i as f32 * 90.0,
                );
            }
        }
    }
}

/// The original Canvas Texture and its staging pixels. The allocation is bound
/// by updateTexture's native upload; remove disposes that same object immediately.
#[derive(Clone, Debug)]
pub struct CanvasTexture {
    pixels: CanvasPixmap,
    pub allocation: Option<crate::graphics::draw::TextureAllocation>,
}
impl CanvasTexture {
    fn new(width: i32, height: i32) -> Self {
        Self { pixels: CanvasPixmap::new(width, height), allocation: None }
    }
}
impl std::ops::Deref for CanvasTexture {
    type Target = CanvasPixmap;
    fn deref(&self) -> &CanvasPixmap { &self.pixels }
}
impl std::ops::DerefMut for CanvasTexture {
    fn deref_mut(&mut self) -> &mut CanvasPixmap { &mut self.pixels }
}

#[derive(Clone, Debug)]
pub struct CanvasBuild {
    pub texture: Option<CanvasTexture>,
    pub data: crate::io::type_io::ObjectArrayRef<u8>,
    pub blending: u8,
    pub invalidated: bool,
}
impl CanvasBuild {
    pub const VERSION: u8 = 0;
    pub fn new(definition: &CanvasBlock) -> Self {
        Self {
            texture: None,
            data: vec![0; definition.data_length()].into(),
            blending: 0,
            invalidated: false,
        }
    }
    pub fn configure(&mut self, bytes: &crate::io::type_io::ObjectArrayRef<u8>) {
        if self.data.len() == bytes.len() {
            // System.arraycopy with the identical source/destination is a no-op.
            if !self.data.ptr_eq(bytes) {
                self.data.borrow_mut().copy_from_slice(&bytes.borrow());
            }
            self.invalidated = true;
        }
    }
    pub fn config(&self) -> crate::io::type_io::ObjectArrayRef<u8> {
        self.data.clone()
    }
    pub fn set_pixel(&mut self, definition: &CanvasBlock, position: i32, index: i32) {
        if position >= 0
            && position < definition.canvas_size * definition.canvas_size
            && index >= 0
            && (index as usize) < definition.palette.len()
        {
            definition.set_byte(
                &mut self.data.borrow_mut(),
                position as usize * definition.bits_per_pixel,
                index,
            );
            self.invalidated = true;
        }
    }
    pub fn get_pixel(&self, definition: &CanvasBlock, position: i32) -> f64 {
        if position >= 0 && position < definition.canvas_size * definition.canvas_size {
            definition.get_byte(&self.data.borrow(), position as usize * definition.bits_per_pixel) as f64
        } else {
            f64::NAN
        }
    }
    /// Returns true exactly when the renderer must upload the pixmap.
    pub fn update_texture(&mut self, definition: &CanvasBlock, headless: bool) -> bool {
        if headless || (self.texture.is_some() && !self.invalidated) {
            return false;
        }
        let pixmap = self.texture.get_or_insert_with(|| {
            CanvasTexture::new(definition.canvas_size, definition.canvas_size)
        });
        definition.make_pixmap(&self.data.borrow(), pixmap);
        self.invalidated = false;
        true
    }
    pub fn pack_pixmap(&self, definition: &CanvasBlock, pixmap: &CanvasPixmap) -> Vec<u8> {
        let mut bytes = vec![0; self.data.len()];
        for i in 0..definition.canvas_size * definition.canvas_size {
            let color = pixmap.get(i % definition.canvas_size, i / definition.canvas_size);
            // IntIntMap.get(key) returns zero for colors outside the palette.
            let index = definition.color_to_index.get(&color).copied().unwrap_or(0);
            definition.set_byte(&mut bytes, i as usize * definition.bits_per_pixel, index);
        }
        bytes
    }
    pub fn on_proximity_update(
        &mut self,
        _definition: &CanvasBlock,
        building: &Building,
        world: &World,
    ) {
        self.blending = Self::proximity_blending(building, world);
    }
    pub fn proximity_blending(building: &Building, world: &World) -> u8 {
        Self::proximity_blending_with(building, world, |reference| {
            let other = &world.buildings[&reference.id()];
            (other.block.clone(), other.tile_x(), other.tile_y())
        })
    }
    pub fn proximity_blending_with(
        building: &Building,
        world: &World,
        mut resolve: impl FnMut(&crate::world::BuildingRef) -> (crate::ctype::ContentRef, i32, i32),
    ) -> u8 {
        let size = world.resolve_block(&building.block).size;
        let mut blending = 0;
        for (i, direction) in Geometry::D4.iter().enumerate() {
            let x = building.tile_x() + direction.x * size;
            let y = building.tile_y() + direction.y * size;
            if world
                .tile(x, y)
                .and_then(|tile| tile.build.as_ref())
                .is_some_and(|reference| {
                    let (block, tile_x, tile_y) = resolve(reference);
                    block == building.block && tile_x == x && tile_y == y
                })
            {
                blending |= 1 << i;
            }
        }
        blending
    }
    pub fn after_picked_up(&mut self) {
        self.blending = 0;
    }
    pub fn dropped(&mut self, definition: &CanvasBlock, building: &Building, world: &World) {
        self.on_proximity_update(definition, building, world);
    }
    pub fn readable(building: &Building, access: LogicAccess) -> bool {
        !building.dead && (access.privileged || building.team == access.team)
    }
    pub fn writable(building: &Building, access: LogicAccess) -> bool {
        Self::readable(building, access)
    }
    pub fn read_pixel(&self, definition: &CanvasBlock, position: &LVar, output: &mut LVar) {
        output.setnum(self.get_pixel(definition, position.numi()));
    }
    pub fn write_pixel(&mut self, definition: &CanvasBlock, position: &LVar, value: &LVar) {
        self.set_pixel(definition, position.numi(), value.numi());
    }
    pub fn draw(
        &self,
        definition: &CanvasBlock,
        building: &Building,
        block: &Block,
        draw_displays: bool,
        texture_region: &str,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        if !draw_displays || self.blending == 0 {
            crate::graphics::BlockRenderer::draw_building_default(building, block, regions, draw);
        }
        if draw_displays {
            definition.draw_image(
                block,
                self.blending,
                building.x,
                building.y,
                texture_region,
                regions,
                draw,
            );
        }
    }
    pub fn remove(&mut self) {
        if let Some(texture) = &self.texture {
            if let Some(allocation) = &texture.allocation { allocation.dispose(); }
        }
        self.texture = None;
    }
    pub fn on_configure_build_tapped(own_id: crate::EntityId, other_id: crate::EntityId) -> bool {
        own_id != other_id
    }
    pub fn write_saved<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        output.write_i32(self.data.len() as i32)?;
        output.write_all(&self.data.borrow())
    }
    pub fn read_saved<R: Read>(&mut self, input: &mut Reads<R>) -> io::Result<()> {
        let length = input.read_i32()?;
        if length == self.data.len() as i32 {
            input.read_exact(&mut self.data.borrow_mut())?;
        } else if length > 0 {
            input.skip_bytes(length as usize)?;
        }
        Ok(())
    }
}
