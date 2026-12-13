// Source: core/src/mindustry/world/blocks/environment/CharacterOverlay.java
use super::OverlayFloor;
use crate::{
    arc::graphics::Color,
    graphics::draw::{DrawList, RegionSource},
    world::{Tile, draw::sprite},
};
use crate::{ctype::ContentRef, io::type_io::Object, world::Block};
use std::rc::Rc;

#[derive(Debug)]
pub struct CharacterOverlay {
    pub overlay: OverlayFloor,
    pub color: Color,
    pub(crate) declared_regions: Vec<String>,
}
impl CharacterOverlay {
    pub const CHARS: &'static str =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890\"!?.,;:()[]{}<>|/@\\^-%+=#_&~";
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        let overlay = OverlayFloor::new(block, air, registry);
        block.save_data = true;
        block.variants = 0;
        block.rotate = true;
        block.draw_arrow = false;
        block.save_config = true;
        block.editor_configurable = true;
        Self {
            overlay,
            color: Color::WHITE,
            declared_regions: Vec::new(),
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
    fn character_index(c: char) -> Option<i8> {
        // Character.toUpperCase(char) has one UTF-16 result; multi-character
        // full-case mappings do not denote a character in this six-bit set.
        let mut upper = c.to_uppercase();
        let first = upper.next().unwrap();
        if upper.next().is_some() {
            return None;
        }
        Self::CHARS.find(first).map(|index| index as i8)
    }
    pub fn char_to_data(c: char) -> i8 {
        Self::character_index(c).unwrap_or(0)
    }
    pub fn valid_editor_input(value: &str) -> bool {
        value.encode_utf16().count() == 1
            && Self::character_index(value.chars().next().unwrap()).is_some()
    }
    pub fn editor_input(block: &mut Block, value: char) {
        block.last_config = Some(Rc::new(Object::Integer(Self::char_to_data(value) as i32)));
    }
    pub fn editor_value(block: &Block) -> char {
        let index = match block.last_config.as_deref() {
            Some(Object::Integer(data)) => Self::character(*data as i8),
            _ => 0,
        };
        Self::CHARS.as_bytes()[index as usize] as char
    }
    pub fn get_config(&self, tile: &Tile) -> i32 {
        tile.overlay_data as i32
    }
    pub fn editor_picked(&self, block: &mut Block, tile: &Tile) {
        let character = Self::character(tile.overlay_data);
        block.last_config = Some(Rc::new(Object::Integer(character as i32)));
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
        let alpha = draw.color.a;
        draw.color = Color { a: alpha, ..self.color };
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
        draw.color = Color { a: alpha, ..Color::WHITE };
    }
}
