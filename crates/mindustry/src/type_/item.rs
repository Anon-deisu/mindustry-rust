// Source: core/src/mindustry/type/Item.java
use crate::graphics::draw::{RegionSource, TextureRegion};
use crate::world::meta::{Stat, Stats};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::{ContentType, UnlockableContent},
};

#[derive(Clone, Debug)]
pub struct Item {
    pub unlockable: UnlockableContent,
    pub color: Color,
    pub explosiveness: f32,
    pub flammability: f32,
    pub radioactivity: f32,
    pub charge: f32,
    pub hardness: i32,
    pub cost: f32,
    pub health_scaling: f32,
    pub low_priority: bool,
    pub frames: i32,
    pub transition_frames: i32,
    pub frame_time: f32,
    pub buildable: bool,
    pub hidden: bool,
    animated_regions: Vec<TextureRegion>,
}
impl Item {
    pub fn new(id: ContentId, name: impl Into<String>, color: Color) -> Self {
        Self {
            unlockable: UnlockableContent::new(id, ContentType::Item, name),
            color,
            explosiveness: 0.0,
            flammability: 0.0,
            radioactivity: 0.0,
            charge: 0.0,
            hardness: 0,
            cost: 1.0,
            health_scaling: 0.0,
            low_priority: false,
            frames: 0,
            transition_frames: 0,
            frame_time: 5.0,
            buildable: true,
            hidden: false,
            animated_regions: Vec::new(),
        }
    }
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }
    pub fn is_on_planet(&self, planet: Option<ContentId>, sun: ContentId) -> bool {
        self.unlockable.is_on_planet(planet, sun) && !self.hidden
    }
    pub fn animation_regions(&self) -> Vec<String> {
        let mut regions = Vec::new();
        for frame in 0..self.frames {
            regions.push(format!("{}{}", self.name, frame + 1));
            for transition in 1..=self.transition_frames {
                let index = frame * (self.transition_frames + 1) + transition;
                regions.push(format!("{}-t{}", self.name, index));
            }
        }
        regions
    }
    pub fn animation_frame(&self, global_time: f32) -> usize {
        // Item.loadIcon captures the actual frame array, not the mutable frame count.
        ((global_time / self.frame_time) as i32 % self.animated_regions.len() as i32) as usize
    }
    pub fn load_icon(&mut self, atlas: &impl RegionSource) {
        self.unlockable.load_icon(atlas);
        self.animated_regions = self
            .animation_regions()
            .iter()
            .map(|name| atlas.region(name))
            .collect();
    }
    pub fn update_icon(&mut self, global_time: f32) {
        if !self.animated_regions.is_empty() {
            let region = self.animated_regions[self.animation_frame(global_time)].clone();
            self.full_icon = Some(region.clone());
            self.ui_icon = Some(region);
        }
    }
    /// Source and target frame indexes with the exact generated interpolation factor.
    pub fn transition_frames(&self) -> Vec<(String, usize, usize, f32)> {
        let mut result = Vec::new();
        for i in 0..self.frames {
            for j in 1..=self.transition_frames {
                result.push((
                    format!("{}-t{}", self.name, i * (self.transition_frames + 1) + j),
                    i as usize,
                    ((i + 1) % self.frames) as usize,
                    j as f32 / (self.transition_frames + 1) as f32,
                ));
            }
        }
        result
    }
    pub fn percent_stats(&self) -> [(&'static str, f32); 4] {
        [
            ("explosiveness", self.explosiveness),
            ("flammability", self.flammability),
            ("radioactivity", self.radioactivity),
            ("charge", self.charge),
        ]
    }
    pub fn set_stats(&mut self) {
        let values = [
            (Stat::EXPLOSIVENESS, self.explosiveness),
            (Stat::FLAMMABILITY, self.flammability),
            (Stat::RADIOACTIVITY, self.radioactivity),
            (Stat::CHARGE, self.charge),
        ];
        for (stat, value) in values {
            self.stats.add_percent(stat, value);
        }
    }
    pub fn compute_stats(&mut self) -> &Stats {
        self.stats = Stats::default();
        self.set_stats();
        &self.stats
    }
    pub fn sense_color(&self) -> f64 {
        self.color.to_double_bits()
    }
    pub fn sense_name(&self) -> &str {
        &self.name
    }
    /// Returns ore drops in the active block registration order.
    pub fn get_all_ores<'a>(items: &'a [Item], blocks: &crate::world::BlockStore) -> Vec<&'a Item> {
        blocks
            .iter()
            .filter(|block| block.kind == crate::world::BlockKind::OreBlock)
            .filter_map(|block| block.item_drop.map(|item| &items[item as usize]))
            .collect()
    }
}
impl std::ops::Deref for Item {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for Item {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}
impl std::fmt::Display for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.localized_name)
    }
}
impl crate::logic::Senseable for Item {
    fn sense(&self, sensor: crate::logic::LAccess, globals: &crate::logic::GlobalVars) -> f64 {
        match sensor {
            crate::logic::LAccess::Color => self.color.to_double_bits(),
            crate::logic::LAccess::Id => {
                globals.lookup_logic_id(ContentType::Item as u8, self.id) as f64
            }
            _ => f32::NAN as f64,
        }
    }
    fn sense_object(&self, sensor: crate::logic::LAccess) -> crate::logic::senseable::SensedObject {
        if sensor == crate::logic::LAccess::Name {
            crate::logic::senseable::SensedObject::Object(Some(crate::logic::LogicObject::string(
                &self.name,
            )))
        } else {
            crate::logic::senseable::SensedObject::NoSensed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Block, BlockClass, BlockKind, BlockStore};

    #[test]
    fn all_ores_preserves_ore_block_order() {
        let mut blocks = BlockStore::new();
        let mut first = Block::new(0, "ore-first");
        first.kind = BlockKind::OreBlock;
        first.item_drop = Some(4);
        blocks.declare(first, BlockClass::OreBlock);
        blocks.declare(Block::new(1, "not-ore"), BlockClass::Block);
        let mut second = Block::new(2, "ore-second");
        second.kind = BlockKind::OreBlock;
        second.item_drop = Some(7);
        blocks.declare(second, BlockClass::OreBlock);

        let items = (0..8)
            .map(|id| Item::new(id, format!("item-{id}"), Color::WHITE))
            .collect::<Vec<_>>();
        assert_eq!(
            Item::get_all_ores(&items, &blocks)
                .iter()
                .map(|item| item.id)
                .collect::<Vec<_>>(),
            [4, 7]
        );
    }
}
