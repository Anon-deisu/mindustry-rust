// Source: core/src/mindustry/world/blocks/environment/RuneOverlay.java
use super::{OverlayFloor, character_overlay::CharacterOverlay};
use crate::{
    arc::graphics::Color,
    graphics::draw::{DrawList, RegionSource},
    world::{Tile, draw::sprite},
};
use crate::{arc::util::strings::parse_int, ctype::ContentRef, io::type_io::Object, world::Block};
use std::rc::Rc;
#[derive(Debug)]
pub struct RuneOverlay {
    pub overlay: OverlayFloor,
    pub color: Color,
    pub(crate) declared_regions: Vec<String>,
    pub last_config: Option<i32>,
}
impl RuneOverlay {
    pub const CHARACTERS: u32 = 109;
    pub const UNICODE_OFFSET: u32 = 0x142b;
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        let overlay = OverlayFloor::new(block, air, registry);
        block.save_data = true;
        block.variants = 0;
        block.save_config = true;
        block.editor_configurable = true;
        Self {
            overlay,
            color: Color::WHITE,
            declared_regions: Vec::new(),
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
    pub fn editor_picked(&mut self, block: &mut Block, tile: &Tile) {
        // Java boxes the sample as Byte, replacing the previous Integer.
        // Only Integer values are used by buildEditorConfig and placeEnded.
        self.last_config = Some(tile.overlay_data as i32);
        block.last_config = None;
    }
    pub fn editor_value(block: &Block) -> i32 {
        match block.last_config.as_deref() {
            Some(Object::Integer(value)) => *value,
            _ => 0,
        }
    }
    pub fn valid_editor_input(value: &str) -> bool {
        (0..Self::CHARACTERS as i32).contains(&parse_int(value, i32::MIN))
    }
    pub fn editor_input(block: &mut Block, value: &str) {
        block.last_config = Some(Rc::new(Object::Integer(parse_int(value, i32::MIN))));
    }
    pub fn draw_base(
        &self,
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.color = self.color;
        let index = tile.overlay_data as u8 as u32;
        if index < Self::CHARACTERS {
            self.draw_character(block, index, tile.worldx(), tile.worldy(), regions, draw);
        }
        draw.color = Color::WHITE;
    }
    pub fn draw_plan(
        &self,
        block: &Block,
        x: f32,
        y: f32,
        config: Option<i32>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let index = config.unwrap_or(0) as i8 as u8 as u32;
        if index < Self::CHARACTERS {
            let alpha = draw.color.a;
            draw.color = Color { a: alpha, ..self.color };
            self.draw_character(block, index, x, y, regions, draw);
            draw.color = Color { a: alpha, ..Color::WHITE };
        }
    }
    fn draw_character(
        &self,
        block: &Block,
        index: u32,
        x: f32,
        y: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let name = format!("{}{}", block.name, index);
        let name = if regions.has_region(&name) {
            name
        } else {
            format!("rune-overlay{index}")
        };
        sprite(draw, &regions.region(&name), x, y, 0.0);
    }
}
