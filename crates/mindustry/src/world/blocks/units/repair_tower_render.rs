// Source: core/src/mindustry/world/blocks/units/RepairTower.java
use super::repair_tower::{RepairTower, RepairTowerBuild};
use crate::{
    arc::math::Mathf,
    graphics::{DrawList, Drawf, Layer, Pal, draw::TextureRegion},
    world::{
        Block, Building, TILE_SIZE,
        meta::{Stat, StatUnit, Stats},
    },
};

impl RepairTower {
    pub fn append_stats(&self, stats: &mut Stats) {
        stats.add_number(Stat::RANGE, self.range / TILE_SIZE, StatUnit::BLOCKS);
        stats.add_number(
            Stat::REPAIR_SPEED,
            self.heal_amount * 60.0,
            StatUnit::PER_SECOND,
        );
    }

    pub fn draw_place(&self, block: &Block, x: i32, y: i32, draw: &mut DrawList) {
        Drawf::dash_circle(
            draw,
            x as f32 * TILE_SIZE + block.offset,
            y as f32 * TILE_SIZE + block.offset,
            self.range,
            Pal::PLACING,
        );
    }

    pub fn draw_select(&self, building: &Building, draw: &mut DrawList) {
        Drawf::dash_circle(draw, building.x, building.y, self.range, Pal::PLACING);
    }
}

impl RepairTowerBuild {
    /// Subclass drawing after the real Building.draw, using this original state.
    pub fn draw_overlay(
        &self,
        building: &Building,
        config: &RepairTower,
        glow: &TextureRegion,
        time: f32,
        draw: &mut DrawList,
    ) {
        if self.warmup <= 0.001 {
            return;
        }
        draw.z = Layer::EFFECT;
        let progress = self.total_progress % 1.0;
        draw.color = config.circle_color;
        draw.stroke = config.circle_stroke * (1.0 - progress) * self.warmup;
        crate::world::draw::line_circle(draw, building.x, building.y, config.range * progress);
        draw.color = Pal::HEAL;
        let radius = config.square_rad * self.warmup;
        let angle = time / config.square_spin_scl;
        let cosine = Mathf::cos_deg(angle);
        let sine = Mathf::sin_deg(angle);
        // Arc Fill.square delegates to a rotated white-region rectangle.
        draw.quad(
            [
                [-radius, -radius],
                [-radius, radius],
                [radius, radius],
                [radius, -radius],
            ]
            .map(|[x, y]| {
                [
                    building.x + x * cosine - y * sine,
                    building.y + x * sine + y * cosine,
                ]
            }),
        );
        draw.reset();
        Drawf::additive(
            draw,
            glow,
            config.glow_color,
            self.warmup
                * (1.0 - config.glow_mag + Mathf::absin(time, config.glow_scl, config.glow_mag)),
            building.x,
            building.y,
            0.0,
            Layer::BLOCK_ADDITIVE,
        );
    }
}
