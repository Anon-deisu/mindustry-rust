// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
use crate::{
    ContentId,
    arc::graphics::Color,
    graphics::draw::{DrawList, RegionSource},
    type_::Item,
    world::{
        Block, Building, TILE_SIZE,
        meta::{BlockGroup, Stat, StatUnit, Stats, env},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct ItemSource {
    pub items_per_second: i32,
}

impl Default for ItemSource {
    fn default() -> Self {
        Self {
            items_per_second: 100,
        }
    }
}

impl ItemSource {
    pub fn apply(&self, block: &mut Block) {
        block.has_items = true;
        block.update = true;
        block.solid = true;
        block.group = BlockGroup::Transportation;
        block.configurable = true;
        block.save_config = true;
        block.no_update_disabled = true;
        block.env_enabled = env::ANY;
        block.clear_on_double_tap = true;
        block.draw_cached = true;
        block.draw_dynamic = false;
    }

    /// Appended after the canonical Block.setStats invocation.
    pub fn set_stats(&self, stats: &mut Stats) {
        stats.add_number(
            Stat::OUTPUT,
            self.items_per_second as f32,
            StatUnit::ITEMS_SECOND,
        );
    }

    pub fn icons<'a>(&self, block: &'a Block) -> [&'a str; 2] {
        ["source-bottom", block.name.as_str()]
    }

    pub fn outputs_items(&self) -> bool {
        true
    }
}

#[derive(Clone, Debug, Default)]
pub struct ItemSourceBuild {
    pub counter: f32,
    pub output_item: Option<crate::ctype::ContentRef>,
}

impl ItemSourceBuild {
    pub const VERSION: u8 = 0;

    /// Original underlay; the caller then runs Building.draw exactly once.
    pub fn draw_underlay(
        &self,
        building: &Building,
        items: &crate::type_::ItemStore,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
    ) {
        if let Some(item) = &self.output_item {
            draw.color = items.resolve(item).color;
            let radius = TILE_SIZE / 2.0 - 0.00001;
            draw.rect(
                building.x - radius,
                building.y - radius,
                radius * 2.0,
                radius * 2.0,
            );
            draw.color = Color::WHITE;
        } else {
            let region = regions.region("cross-full");
            draw.sprite(
                &region.name,
                building.x,
                building.y,
                region.width * region.scale,
                region.height * region.scale,
                0.0,
            );
        }
    }

    pub fn draw_item_selection(
        &self,
        block: &Block,
        building: &Building,
        items: &crate::type_::ItemStore,
        draw: &mut DrawList,
    ) {
        if let Some(item) = &self.output_item {
            let icon = items.resolve(item).unlockable.full_icon.as_ref().unwrap();
            let half_size = block.size as f32 * TILE_SIZE / 2.0;
            let x = building.x - half_size;
            let y = building.y + half_size;
            let height = 24.0 / 4.0;
            let width = height * icon.width / icon.height;
            draw.mix = Color::DARK_GRAY;
            draw.sprite(&icon.name, x, y - 1.0, width, height, 0.0);
            draw.reset();
            draw.sprite(&icon.name, x, y, width, height, 0.0);
        }
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.output_item.as_ref().map_or(-1, crate::ctype::ContentRef::id).to_be_bytes())
    }

    pub fn read(&mut self, input: &mut impl Read, map_item: &mut dyn FnMut(ContentId) -> Option<crate::ctype::ContentRef>) -> io::Result<()> {
        let mut bytes = [0; 2];
        input.read_exact(&mut bytes)?;
        let id = i16::from_be_bytes(bytes);
        self.output_item = if id == -1 { None } else { map_item(id) };
        Ok(())
    }
}
