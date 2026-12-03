// Source: reference/Mindustry/core/src/mindustry/world/blocks/power/LightBlock.java
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, geom::Point2},
    },
    graphics::{DrawList, Drawf, Pal, draw::RegionSource},
    input::placement::Placement,
    io::data::{Reads, Writes},
    world::{Block, Building, TILE_SIZE, meta::env},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct LightBlock {
    pub brightness: f32,
    pub radius: f32,
}
impl Default for LightBlock {
    fn default() -> Self {
        Self {
            brightness: 0.9,
            radius: 200.0,
        }
    }
}
impl LightBlock {
    pub fn apply(&self, block: &mut Block) {
        block.has_power = true;
        block.update = true;
        block.configurable = true;
        block.save_config = true;
        block.env_enabled |= env::SPACE;
        block.swap_diagonal_placement = true;
    }
    /// The light-specific fields are initialized before Block.init.
    pub fn init(&self, block: &mut Block) {
        block.light_radius = self.radius * 2.5;
        block.light_clip_size = block.light_clip_size.max(block.light_radius * 3.0);
        block.emit_light = true;
    }
    pub fn draw_place(&self, block: &Block, x: i32, y: i32, draw: &mut DrawList) {
        Drawf::dash_circle(
            draw,
            x as f32 * TILE_SIZE + block.offset,
            y as f32 * TILE_SIZE + block.offset,
            self.radius * 0.75,
            Pal::PLACING,
        );
    }
    /// `valid` is the caller's Build.validPlace(block, player.team, x, y, rotation).
    pub fn change_placement_path(
        &self,
        points: &mut Vec<Point2>,
        valid: impl FnMut(Point2) -> bool,
    ) {
        let radius_squared = (self.radius * 0.7 / TILE_SIZE).powi(2) * 3.0;
        Placement::calculate_nodes(points, valid, |point, other| {
            let dx = (point.x - other.x) as f32;
            let dy = (point.y - other.y) as f32;
            dx * dx + dy * dy <= radius_squared
        });
    }
    pub fn minimap_color(building: Option<&LightBuild>) -> u32 {
        building.map_or(0, |building| building.color as u32 | 0xff)
    }
}

#[derive(Clone, Debug)]
pub struct LightBuild {
    pub color: i32,
    pub smooth_time: f32,
    /// LightBuild.configured/control explicitly invalidate the minimap tile.
    /// A client consumes this flag after updating that tile's minimap color.
    pub minimap_dirty: bool,
}
impl Default for LightBuild {
    fn default() -> Self {
        Self {
            color: Pal::ACCENT.rgba() as i32,
            smooth_time: 1.0,
            minimap_dirty: false,
        }
    }
}
impl LightBuild {
    pub const VERSION: u8 = 0;
    pub fn configure(&mut self, color: i32) {
        self.color = color;
        self.minimap_dirty = true;
    }
    pub fn control_color(&mut self, value: f64) {
        self.color = Color::from_double(value).rgba() as i32;
        self.minimap_dirty = true;
    }
    pub fn sense_color(&self) -> f64 {
        Color::rgba8888(self.color as u32).to_double_bits()
    }
    pub fn config(&self) -> i32 {
        self.color
    }
    pub fn update(&mut self, building: &Building, delta: f32) {
        self.smooth_time = Mathf::lerp_delta(self.smooth_time, building.time_scale, 0.1, delta);
    }
    pub fn draw(
        &self,
        building: &Building,
        block: &Block,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        crate::graphics::BlockRenderer::draw_building_default(building, block, regions, draw);
        draw.color = Color::rgba8888(self.color as u32);
        draw.color.a = 0.6;
        let top = regions.region(&format!("{}-top", block.name));
        draw.sprite(
            &top.name,
            building.x,
            building.y,
            top.width * top.scale,
            top.height * top.scale,
            0.0,
        );
        draw.color = Color::WHITE;
    }
    pub fn draw_light(
        &self,
        definition: &LightBlock,
        building: &Building,
        block: &Block,
        draw: &mut DrawList,
    ) {
        Drawf::light_circle(
            draw,
            building.x,
            building.y,
            block.light_radius * self.smooth_time.min(2.0),
            Color::rgba8888(self.color as u32),
            definition.brightness * building.efficiency,
        );
    }
    pub fn on_configure_build_tapped(own_id: crate::EntityId, other_id: crate::EntityId) -> bool {
        own_id != other_id
    }
    pub fn write_saved<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        output.write_i32(self.color)
    }
    pub fn read_saved<R: Read>(&mut self, input: &mut Reads<R>) -> io::Result<()> {
        self.color = input.read_i32()?;
        Ok(())
    }
}
