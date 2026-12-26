// Source: core/src/mindustry/world/blocks/environment/RuneOverlay.java
use super::{OverlayFloor, character_overlay::CharacterOverlay};
use crate::{
    ContentId,
    arc::graphics::Color,
    graphics::draw::{DrawList, RegionSource},
    world::{Tile, draw::sprite},
};
#[derive(Clone, Debug)]
pub struct RuneOverlay {
    pub overlay: OverlayFloor,
    pub color: Color,
    pub last_config: Option<i32>,
}
impl RuneOverlay {
    pub const CHARACTERS: u32 = 109;
    pub const UNICODE_OFFSET: u32 = 0x142b;
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut overlay = OverlayFloor::new(id, name);
        let block = &mut overlay.floor.block;
        block.save_data = true;
        block.variants = 0;
        block.save_config = true;
        block.editor_configurable = true;
        Self {
            overlay,
            color: Color::WHITE,
            last_config: None,
        }
    }
    pub fn bytes_to_string(data: &[i8]) -> String {
        data.iter()
            .map(|&byte| char::from_u32(byte as u8 as u32 + Self::UNICODE_OFFSET).unwrap())
            .collect()
    }
    pub fn string_to_bytes(value: &str) -> Vec<i8> {
        value
            .encode_utf16()
            .map(|value| value.wrapping_sub(Self::UNICODE_OFFSET as u16) as i8)
            .collect()
    }
    pub fn get_config(&self, tile: &Tile) -> i32 {
        tile.overlay_data as i32
    }
    pub fn picked_rotation(&self, tile: &Tile) -> i32 {
        CharacterOverlay::rotation(tile.overlay_data) as i32
    }
    pub fn place_ended(&self, tile: &mut Tile, config: Option<i32>) {
        if let Some(value) = config {
            tile.overlay_data = value as i8;
        }
    }
    pub fn editor_picked(&mut self, tile: &Tile) {
        self.last_config = Some(tile.overlay_data as i32);
    }
    pub fn valid_editor_input(value: &str) -> bool {
        !value.is_empty()
            && value.bytes().all(|b| b.is_ascii_digit())
            && value
                .parse::<u32>()
                .is_ok_and(|value| value < Self::CHARACTERS)
    }
    pub fn draw_base(&self, tile: &Tile, regions: &impl RegionSource, draw: &mut DrawList) {
        self.draw_character(
            tile.overlay_data as u8 as u32,
            tile.worldx(),
            tile.worldy(),
            regions,
            draw,
        );
    }
    pub fn draw_plan(
        &self,
        x: f32,
        y: f32,
        config: Option<i32>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let index = config.unwrap_or(0) as i8 as u8 as u32;
        self.draw_character(index, x, y, regions, draw);
    }
    fn draw_character(
        &self,
        index: u32,
        x: f32,
        y: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.color = self.color;
        if index < Self::CHARACTERS {
            let name = format!("{}{}", self.overlay.floor.block.name, index);
            let name = if regions.has_region(&name) {
                name
            } else {
                format!("rune-overlay{index}")
            };
            sprite(draw, &regions.region(&name), x, y, 0.0);
        }
        draw.color = Color::WHITE;
    }
}
