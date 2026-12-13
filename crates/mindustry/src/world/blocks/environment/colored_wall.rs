// Source: core/src/mindustry/world/blocks/environment/ColoredWall.java
use super::StaticWall;
use crate::{
    arc::graphics::Color,
    ctype::ContentRef,
    io::type_io::Object,
    world::{Block, Tile},
};
use std::rc::Rc;
#[derive(Debug)]
pub struct ColoredWall {
    pub wall: StaticWall,
    pub default_color: Color,
    pub default_color_rgba: i32,
}
impl ColoredWall {
    pub const FLAG_IGNORE_DIFFERENT_COLOR: i32 = 1;
    pub const FLAG_APPLY_DARKNESS: i32 = 2;
    pub fn new(block: &mut Block) -> Self {
        let wall = StaticWall::new(block);
        block.save_data = true;
        block.editor_configurable = true;
        block.save_config = true;
        Self {
            wall,
            default_color: Color::WHITE,
            default_color_rgba: 0,
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        self.default_color_rgba = self.default_color.rgba() as i32;
        block.last_config = Some(Rc::new(Object::Integer(self.default_color_rgba)));
    }
    pub fn get_config(&self, tile: &Tile) -> i32 {
        tile.extra_data
    }
    pub fn block_changed(&self, tile: &mut Tile) {
        if tile.extra_data == 0 {
            tile.extra_data = self.default_color_rgba;
        }
    }
    pub fn place_ended(&self, tile: &mut Tile, config: Option<i32>) {
        if let Some(color) = config {
            tile.extra_data = color;
        }
    }
    pub fn editor_picked(&mut self, block: &mut Block, tile: &Tile) {
        block.last_config = Some(Rc::new(Object::Integer(tile.extra_data)));
    }
    pub fn minimap_color(&self, tile: &Tile) -> i32 {
        tile.extra_data | 0xff
    }
    pub fn check_autotile_same(
        &self,
        reference: &ContentRef,
        tile: &Tile,
        other: Option<&Tile>,
    ) -> bool {
        other.is_some_and(|other| {
            &other.block == reference
                && (tile.extra_data == Self::FLAG_IGNORE_DIFFERENT_COLOR
                    || tile.extra_data == other.extra_data)
        })
    }
    pub fn is_darkened(&self, tile: &Tile) -> bool {
        tile.extra_data == Self::FLAG_APPLY_DARKNESS
    }
}
