// Source: core/src/mindustry/world/blocks/environment/CharacterOverlay.java
use super::{OverlayFloor, plan_render::tint};
use crate::{
    arc::graphics::Color,
    graphics::draw::{DrawList, RegionSource},
    io::type_io::Object,
    world::{Tile, draw::sprite},
};
use crate::{ctype::ContentRef, world::Block};
use std::rc::Rc;

#[derive(Debug)]
pub struct CharacterOverlay {
    pub overlay: OverlayFloor,
    pub color: Color,
}
impl CharacterOverlay {
    pub const CHARS: &'static str =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890\"!?.,;:()[]{}<>|/@\\^-%+=#_&~";
    pub fn new(block: &mut Block, air: &ContentRef) -> Self {
        let overlay = OverlayFloor::new(block, air);
        block.save_data = true;
        block.variants = 0;
        block.rotate = true;
        block.draw_arrow = false;
        block.save_config = true;
        block.editor_configurable = true;
        Self {
            overlay,
            color: Color::WHITE,
        }
    }
    pub fn character(data: i8) -> u8 {
        data as u8 & 0x3f
    }
    pub fn rotation(data: i8) -> u8 {
        (data as u8 >> 6) & 3
    }
    pub fn encode(character: i8, rotation: i8) -> i8 {
        ((character as u8 & 0x3f) | ((rotation as u8 & 3) << 6)) as i8
    }
    fn char_index(c: char) -> Option<usize> {
        // Java Character.toUpperCase(char) never expands a character into
        // multiple glyphs (for example ß does not map to the first S of SS).
        let mut uppercase = c.to_uppercase();
        let first = uppercase.next()?;
        if uppercase.next().is_some() {
            return None;
        }
        Self::CHARS.find(first)
    }
    pub fn char_to_data(c: char) -> i8 {
        Self::char_index(c).map_or(0, |index| index as i8)
    }
    pub fn valid_editor_input(value: &str) -> bool {
        value.encode_utf16().count() == 1
            && value.chars().next().and_then(Self::char_index).is_some()
    }
    pub fn editor_input(block: &mut Block, value: &str) {
        if value.encode_utf16().count() == 1 {
            let index = Self::char_to_data(value.chars().next().unwrap());
            block.last_config = Some(Rc::new(Object::Integer(index as i32)));
        }
    }
    pub fn editor_value(data: i32) -> char {
        Self::CHARS.as_bytes()[Self::character(data as i8) as usize] as char
    }
    pub fn get_config(&self, tile: &Tile) -> i32 {
        tile.overlay_data as i32
    }
    pub fn editor_picked(&self, block: &mut Block, tile: &Tile) {
        let index = Self::character(tile.overlay_data);
        block.last_config = Some(Rc::new(Object::Integer(index as i32)));
    }
    pub fn place_ended(&self, tile: &mut Tile, rotation: i32, config: Option<i32>) {
        tile.overlay_data = Self::encode(config.unwrap_or(0) as i8, rotation as i8);
    }
    pub fn draw_base(&self, tile: &Tile, regions: &impl RegionSource, draw: &mut DrawList) {
        draw.color = self.color;
        sprite(
            draw,
            &regions.region(&format!(
                "character-overlay{}",
                Self::character(tile.overlay_data)
            )),
            tile.worldx(),
            tile.worldy(),
            Self::rotation(tile.overlay_data) as f32 * 90.0,
        );
        draw.color = Color::WHITE;
    }
    pub fn draw_plan(
        &self,
        x: f32,
        y: f32,
        rotation: i32,
        config: Option<i32>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        tint(draw, self.color);
        sprite(
            draw,
            &regions.region(&format!(
                "character-overlay{}",
                Self::character(config.unwrap_or(0) as i8)
            )),
            x,
            y,
            rotation as f32 * 90.0,
        );
        tint(draw, Color::WHITE);
    }
}
