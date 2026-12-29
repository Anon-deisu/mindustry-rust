// Source: core/src/mindustry/world/blocks/production/Drill.java
use super::{
    BuildingLease, ProductionBlock, ProductionContext, ProductionEffect, approach, read_f32,
};
use crate::{
    ContentId,
    arc::math::Mathf,
    core::World,
    world::{Block, Building, Definition, Tile},
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
};

/// A tile's mineable drop and the content properties used in ore selection.
#[derive(Clone, Copy, Debug)]
pub struct OreSample {
    pub item: ContentId,
    pub hardness: i32,
    pub low_priority: bool,
    pub static_block: bool,
}

impl OreSample {
    pub(super) fn from_tile(world: &World, tile: &Tile) -> Option<Self> {
        // Tile.drop() ignores the air overlay even when a patch assigns it a drop.
        let item = if tile.overlay == world.block_ref(crate::content::Blocks::AIR) {
            world.resolve_block(&tile.floor).item_drop
        } else {
            world
                .resolve_block(&tile.overlay)
                .item_drop
                .or_else(|| world.resolve_block(&tile.floor).item_drop)
        }?;
        let content = &world.items[item as usize];
        Some(Self {
            item,
            hardness: content.hardness,
            low_priority: content.low_priority,
            static_block: world.resolve_block(&tile.block).is_static(),
        })
    }
}

pub struct Drill {
    pub hardness_drill_multiplier: f32,
    pub tier: i32,
    pub drill_time: f32,
    pub liquid_boost_intensity: f32,
    pub warmup_speed: f32,
    pub blocked_item: Option<ContentId>,
    /// An explicitly empty blockedItems list suppresses the singular blockedItem.
    pub blocked_items: Option<Vec<ContentId>>,
    pub drill_multipliers: BTreeMap<ContentId, f32>,
    pub drill_effect_rnd: f32,
    pub drill_effect: String,
    pub update_effect: String,
    pub drill_effect_chance: f32,
    pub update_effect_chance: f32,
    pub rotate_speed: f32,
    pub draw_mine_item: bool,
    pub draw_rim: bool,
    pub draw_spin_sprite: bool,
    pub heat_color: crate::arc::graphics::Color,
}

impl Drill {
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        block.group = crate::world::meta::BlockGroup::Drills;
        block.has_items = true;
        block.has_liquids = true;
        block.ambient_sound = "loopDrill".into();
        block.ambient_sound_volume = 0.019;
        block.env_enabled |= crate::world::meta::env::SPACE;
        block.flags = vec![crate::world::meta::BlockFlag::Drill];
        Self {
            hardness_drill_multiplier: 50.0,
            tier: 0,
            drill_time: 300.0,
            liquid_boost_intensity: 1.6,
            warmup_speed: 0.015,
            blocked_item: None,
            blocked_items: None,
            drill_multipliers: BTreeMap::new(),
            drill_effect_rnd: -1.0,
            drill_effect: "mine".into(),
            update_effect: "pulverizeSmall".into(),
            drill_effect_chance: 0.02,
            update_effect_chance: 0.02,
            rotate_speed: 2.0,
            draw_mine_item: true,
            draw_rim: false,
            draw_spin_sprite: true,
            heat_color: crate::arc::graphics::Color::rgba8888(0xff5512ff),
        }
    }
    pub fn init(&mut self, block: &Block) {
        init_blocked_items(self.blocked_item, &mut self.blocked_items);
        if self.drill_effect_rnd < 0.0 {
            self.drill_effect_rnd = block.size as f32;
        }
    }
    pub fn get_drill_time(&self, item: ContentId, hardness: i32) -> f32 {
        let multiplier = match self.drill_multipliers.get(&item) {
            Some(value) => *value,
            None => 1.0,
        };
        (self.drill_time + self.hardness_drill_multiplier * hardness as f32) / multiplier
    }
    pub fn can_mine(&self, ore: OreSample) -> bool {
        !ore.static_block && self.can_mine_drop(ore)
    }
    pub(super) fn can_mine_drop(&self, ore: OreSample) -> bool {
        ore.hardness <= self.tier
            && self
                .blocked_items
                .as_ref()
                .is_none_or(|blocked| !blocked.contains(&ore.item))
    }
    pub fn count_ore(
        &self,
        tiles: impl IntoIterator<Item = OreSample>,
    ) -> Option<(OreSample, i32)> {
        let mut counts = BTreeMap::<ContentId, (OreSample, i32)>::new();
        for ore in tiles {
            if self.can_mine(ore) {
                counts.entry(ore.item).or_insert((ore, 0)).1 += 1;
            }
        }
        counts
            .into_values()
            .max_by_key(|(ore, count)| (!ore.low_priority, *count, ore.item))
    }
}

pub(super) fn init_blocked_items(item: Option<ContentId>, items: &mut Option<Vec<ContentId>>) {
    if items.is_none() {
        *items = item.map(|item| vec![item]);
    }
}

pub struct DrillBuild {
    pub base: BuildingLease,
    pub progress: f32,
    pub warmup: f32,
    pub time_drilled: f32,
    pub last_drill_speed: f32,
    pub dominant_items: i32,
    pub dominant_item: Option<ContentId>,
    pub dominant_hardness: i32,
}

impl DrillBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base: BuildingLease::new(base),
            progress: 0.0,
            warmup: 0.0,
            time_drilled: 0.0,
            last_drill_speed: 0.0,
            dominant_items: 0,
            dominant_item: None,
            dominant_hardness: 0,
        }
    }
    pub fn should_consume(&self, block: &Block) -> bool {
        self.base.items.as_ref().unwrap().total() < block.item_capacity
            && self.base.enabled
            && self.dominant_item.is_some()
    }
    pub fn should_ambient_sound(&self, block: &Block) -> bool {
        self.base.efficiency > 0.01
            && self.base.items.as_ref().unwrap().total() < block.item_capacity
    }
    pub fn ambient_volume(&self, block: &Block) -> f32 {
        self.base.efficiency * (block.size * block.size) as f32 / 4.0
    }
    pub fn picked_up(&mut self) {
        self.dominant_item = None;
    }
    pub fn on_proximity_update(
        &mut self,
        block: &Drill,
        tiles: impl IntoIterator<Item = OreSample>,
    ) {
        match block.count_ore(tiles) {
            Some((ore, count)) => {
                self.dominant_item = Some(ore.item);
                self.dominant_hardness = ore.hardness;
                self.dominant_items = count;
            }
            None => {
                self.dominant_item = None;
                self.dominant_items = 0;
            }
        }
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        optional_efficiency: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        let dump_interval =
            context.block(definition.content_ref()).dump_time as f32 / self.base.time_scale;
        if context.dump_timer(&mut self.base, dump_interval) {
            let item = self
                .dominant_item
                .filter(|&item| self.base.items.as_ref().unwrap().get(item) > 0);
            context.dump(&mut self.base, item)?;
        }
        let Some(item) = self.dominant_item else {
            return Ok(());
        };
        self.time_drilled += self.warmup * self.base.delta(delta);
        let delay = {
            let config = definition.borrow();
            let block = drill_config(&config);
            block.get_drill_time(item, self.dominant_hardness)
        };
        if self.base.items.as_ref().unwrap().total()
            < context.block(definition.content_ref()).item_capacity
            && self.dominant_items > 0
            && self.base.efficiency > 0.0
        {
            let update_chance = {
                let config = definition.borrow();
                let block = drill_config(&config);
                let speed = (1.0 + (block.liquid_boost_intensity - 1.0) * optional_efficiency)
                    * self.base.efficiency;
                self.last_drill_speed = speed * self.dominant_items as f32 * self.warmup / delay;
                self.warmup = approach(self.warmup, speed, block.warmup_speed * delta);
                self.progress +=
                    self.base.delta(delta) * self.dominant_items as f32 * speed * self.warmup;
                (block.update_effect_chance * self.warmup) as f64
            };
            if context.chance_delta(update_chance, delta) {
                let spread = context.block(definition.content_ref()).size as f32 * 2.0;
                context.effect(&self.base, ProductionEffect::Update, spread, None);
            }
        } else {
            self.last_drill_speed = 0.0;
            let config = definition.borrow();
            let block = drill_config(&config);
            self.warmup = approach(self.warmup, 0.0, block.warmup_speed * delta);
            return Ok(());
        }
        if self.dominant_items > 0
            && self.progress >= delay
            && self.base.items.as_ref().unwrap().total()
                < context.block(definition.content_ref()).item_capacity
        {
            let amount = (self.progress / delay) as i32;
            for _ in 0..amount {
                context.offload(&mut self.base, item)?;
            }
            self.progress %= delay;
            if context.was_visible(&self.base) {
                let chance = {
                    let config = definition.borrow();
                    (drill_config(&config).drill_effect_chance * self.warmup) as f64
                };
                if context.chance_delta(chance, delta) {
                    let spread = {
                        let config = definition.borrow();
                        drill_config(&config).drill_effect_rnd
                    };
                    context.effect(&self.base, ProductionEffect::Drill, spread, Some(item));
                }
            }
        }
        Ok(())
    }
    pub fn progress(&self, block: &Drill) -> f32 {
        match self.dominant_item {
            Some(item) => {
                Mathf::clamp(self.progress / block.get_drill_time(item, self.dominant_hardness))
            }
            None => 0.0,
        }
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.progress.to_be_bytes())?;
        write.write_all(&self.warmup.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read, revision: u8) -> std::io::Result<()> {
        if revision >= 1 {
            self.progress = read_f32(read)?;
            self.warmup = read_f32(read)?;
        }
        Ok(())
    }
}

fn drill_config(definition: &ProductionBlock) -> &Drill {
    match definition {
        ProductionBlock::Drill(drill) => drill,
        ProductionBlock::BurstDrill(burst) => &burst.drill,
        _ => unreachable!(),
    }
}
