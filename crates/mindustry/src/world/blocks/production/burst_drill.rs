// Source: core/src/mindustry/world/blocks/production/BurstDrill.java
use super::{Drill, DrillBuild, ProductionBlock, ProductionContext, approach, lerp_delta};
use crate::{
    ContentId,
    arc::math::Mathf,
    world::{Block, Definition},
};

pub struct BurstDrill {
    pub drill: Drill,
    pub shake: f32,
    pub speed_curve: fn(f32) -> f32,
    pub inverted_time: f32,
    pub arrow_spacing: f32,
    pub arrow_offset: f32,
    pub arrows: i32,
    pub drill_sound_volume: f32,
    pub drill_sound: String,
    pub drill_sound_pitch_rand: f32,
    pub arrow_color: crate::arc::graphics::Color,
    pub base_arrow_color: crate::arc::graphics::Color,
    pub glow_color: crate::arc::graphics::Color,
}
impl BurstDrill {
    pub fn new(block: &mut Block) -> Self {
        let mut drill = Drill::new(block);
        drill.hardness_drill_multiplier = 0.0;
        drill.drill_effect_rnd = 0.0;
        drill.drill_effect = "shockwave".into();
        block.ambient_sound = "drillCharge".into();
        block.ambient_sound_volume = 0.18;
        Self {
            drill,
            shake: 2.0,
            speed_curve: |value| value * value,
            inverted_time: 200.0,
            arrow_spacing: 4.0,
            arrow_offset: 0.0,
            arrows: 3,
            drill_sound_volume: 0.6,
            drill_sound: "drillImpact".into(),
            drill_sound_pitch_rand: 0.1,
            arrow_color: crate::arc::graphics::Color::rgba8888(0xfeb380ff),
            base_arrow_color: crate::arc::graphics::Color::rgba8888(0x6e7080ff),
            glow_color: crate::arc::graphics::Color::rgba8888(0xfeb380ff),
        }
    }
    pub fn get_drill_time(&self, item: ContentId) -> f32 {
        self.drill.drill_time
            / self
                .drill
                .drill_multipliers
                .get(&item)
                .copied()
                .unwrap_or(1.0)
    }
    pub(super) fn progress(&self, dominant_item: Option<ContentId>, progress: f32) -> f32 {
        dominant_item.map_or(0.0, |item| {
            Mathf::clamp(progress / self.get_drill_time(item))
        })
    }
}
pub struct BurstDrillBuild {
    pub drill: DrillBuild,
    pub smooth_progress: f32,
    pub invert_time: f32,
}
impl BurstDrillBuild {
    pub fn new(drill: DrillBuild) -> Self {
        Self {
            drill,
            smooth_progress: 0.0,
            invert_time: 0.0,
        }
    }
    pub fn should_consume(&self, block: &Block) -> bool {
        self.drill.base.items.as_ref().unwrap().total()
            <= block.item_capacity - self.drill.dominant_items
            && self.drill.base.enabled
    }
    pub fn ambient_volume(&self, block: &BurstDrill, base: &Block) -> f32 {
        self.drill.ambient_volume(base)
            * Mathf::pow(
                block.progress(self.drill.dominant_item, self.drill.progress),
                4.0,
            )
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        let Some(item) = self.drill.dominant_item else {
            return Ok(());
        };
        if self.invert_time > 0.0 {
            let original = definition.borrow();
            let ProductionBlock::BurstDrill(block) = &*original else {
                unreachable!()
            };
            self.invert_time -= self.drill.base.delta(delta) / block.inverted_time;
        }
        let dump_interval =
            context.block(definition.content_ref()).dump_time as f32 / self.drill.base.time_scale;
        if context.dump_timer(&mut self.drill.base, dump_interval) {
            let item = if self.drill.base.items.as_ref().unwrap().get(item) > 0 {
                Some(item)
            } else {
                None
            };
            context.dump(&mut self.drill.base, item)?;
        }
        // The source computes this local after dump; a callback may have patched
        // the same original definition while no borrow guard was held.
        let drill_time = {
            let original = definition.borrow();
            let ProductionBlock::BurstDrill(block) = &*original else {
                unreachable!()
            };
            block.get_drill_time(item)
        };
        self.smooth_progress = lerp_delta(
            self.smooth_progress,
            self.drill.progress / (drill_time - 20.0),
            0.1,
            delta,
        );
        if self.drill.base.items.as_ref().unwrap().total()
            <= context.block(definition.content_ref()).item_capacity - self.drill.dominant_items
            && self.drill.dominant_items > 0
            && self.drill.base.efficiency > 0.0
        {
            self.drill.warmup = approach(
                self.drill.warmup,
                self.drill.progress / drill_time,
                0.01 * delta,
            );
            let original = definition.borrow();
            let ProductionBlock::BurstDrill(block) = &*original else {
                unreachable!()
            };
            let speed = (1.0
                + (block.drill.liquid_boost_intensity - 1.0) * self.drill.base.optional_efficiency)
                * self.drill.base.efficiency;
            self.drill.time_drilled +=
                (block.speed_curve)(self.drill.progress / drill_time) * speed;
            self.drill.last_drill_speed =
                1.0 / drill_time * speed * self.drill.dominant_items as f32;
            self.drill.progress += self.drill.base.delta(delta) * speed;
        } else {
            self.drill.warmup = approach(self.drill.warmup, 0.0, 0.01 * delta);
            self.drill.last_drill_speed = 0.0;
            return Ok(());
        }
        if self.drill.dominant_items > 0
            && self.drill.progress >= drill_time
            && self.drill.base.items.as_ref().unwrap().total()
                < context.block(definition.content_ref()).item_capacity
        {
            for _ in 0..self.drill.dominant_items {
                context.offload(&mut self.drill.base, item)?;
            }
            self.invert_time = 1.0;
            self.drill.progress %= drill_time;
            if context.was_visible(&self.drill.base) {
                let (shake, pitch_range, volume, spread) = {
                    let original = definition.borrow();
                    let ProductionBlock::BurstDrill(block) = &*original else {
                        unreachable!()
                    };
                    (
                        block.shake,
                        block.drill_sound_pitch_rand,
                        block.drill_sound_volume,
                        block.drill.drill_effect_rnd,
                    )
                };
                context.burst_drill_effect(
                    &self.drill.base,
                    shake,
                    pitch_range,
                    volume,
                    spread,
                    item,
                );
            }
        }
        Ok(())
    }
}
