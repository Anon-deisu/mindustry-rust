// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawItemSelection)
use crate::{
    ContentId,
    graphics::draw::{DrawList, RegionSource},
    type_::Item,
    world::{Block, Building, meta::BlockFlag},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct UnitCargoUnloadPoint {
    pub stale_time_duration: f32,
    pub top_region: String,
}
impl UnitCargoUnloadPoint {
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        block.has_items = true;
        block.configurable = true;
        block.save_config = true;
        block.clear_on_double_tap = true;
        block.flags = vec![BlockFlag::UnitCargoUnloadPoint];
        Self {
            top_region: format!("{}-top", block.name),
            stale_time_duration: 60.0 * 6.0,
        }
    }
    pub fn accept_stack(&self, base: &Block, building: &Building, amount: i32) -> i32 {
        (base.item_capacity - building.items.as_ref().unwrap().total()).min(amount)
    }
}

#[derive(Clone, Debug, Default)]
pub struct UnitCargoUnloadPointBuild {
    pub item: Option<ContentId>,
    pub stale_timer: f32,
    pub stale: bool,
}
impl UnitCargoUnloadPointBuild {
    pub fn configure(&mut self, item: Option<ContentId>) {
        self.item = item;
    }
    pub fn before_dump(&mut self, base: &Block, building: &Building) {
        if building.items.as_ref().unwrap().total() < base.item_capacity {
            self.stale_timer = 0.0;
            self.stale = false;
        }
    }
    pub fn after_dump(
        &mut self,
        config: &UnitCargoUnloadPoint,
        base: &Block,
        building: &Building,
        dumped: bool,
        delta: f32,
    ) {
        if dumped {
            self.stale_timer = 0.0;
            self.stale = false;
        } else if building.items.as_ref().unwrap().total() >= base.item_capacity {
            self.stale_timer += delta;
            if self.stale_timer >= config.stale_time_duration {
                self.stale = true;
            }
        }
    }
    pub fn draw_top(
        &self,
        config: &UnitCargoUnloadPoint,
        building: &Building,
        items: &[Item],
        regions: &dyn RegionSource,
        draw: &mut DrawList,
    ) {
        if let Some(item) = self.item {
            draw.color = items[item as usize].color;
            let region = regions.region(&config.top_region);
            draw.sprite(
                &region.name,
                building.x,
                building.y,
                region.width * region.scale,
                region.height * region.scale,
                0.0,
            );
            draw.reset();
        }
    }
    pub fn draw_item_selection(
        &self,
        _config: &UnitCargoUnloadPoint,
        base: &Block,
        building: &Building,
        items: &[Item],
        draw: &mut DrawList,
    ) {
        building.draw_item_selection(
            base,
            self.item.map(|id| &items[id as usize].unlockable),
            draw,
        );
    }
    pub fn write(&self, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&self.item.map_or(-1, |item| item as i16).to_be_bytes())?;
        output.write_all(&[u8::from(self.stale)])
    }
    pub fn read(
        &mut self,
        input: &mut dyn Read,
        map_item: &mut dyn FnMut(ContentId) -> Option<ContentId>,
    ) -> io::Result<()> {
        let mut item = [0; 2];
        input.read_exact(&mut item)?;
        let item = i16::from_be_bytes(item);
        self.item = if item == -1 {
            None
        } else {
            map_item(item as ContentId)
        };
        let mut stale = [0];
        input.read_exact(&mut stale)?;
        self.stale = stale[0] != 0;
        Ok(())
    }
}
