// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
use super::repair_turret::{RepairPointBuild, RepairTurret};
use crate::{
    entities::Unit,
    graphics::{
        DrawList, Drawf, Layer, Lod, Pal,
        draw::{RegionSource, TextureRegion},
    },
    type_::weapons::repair_beam_weapon::{HealBeamTarget, draw_repair_beam},
    world::{Block, Building, TILE_SIZE},
};

impl RepairTurret {
    pub fn load_regions(&mut self, block: &Block, regions: &dyn RegionSource) {
        let base = format!("{}-base", block.name);
        // The generated @Load fallback is part of the original class declaration.
        let base = if regions.has_region(&base) {
            base
        } else {
            format!("block-{}", block.size)
        };
        self.base_region = Some(regions.region(&base));
        self.laser = Some(regions.region("laser-white"));
        self.laser_end = Some(regions.region("laser-white-end"));
        self.laser_top = Some(regions.region("laser-top"));
        self.laser_top_end = Some(regions.region("laser-top-end"));
    }

    pub fn icons(&self, block: &Block, regions: &dyn RegionSource) -> Vec<TextureRegion> {
        vec![
            self.base_region.as_ref().unwrap().clone(),
            regions.region(&block.name),
        ]
    }

    pub fn draw_place(&self, block: &Block, x: i32, y: i32, draw: &mut DrawList) {
        Drawf::dash_circle(
            draw,
            x as f32 * TILE_SIZE + block.offset,
            y as f32 * TILE_SIZE + block.offset,
            self.repair_radius,
            Pal::ACCENT,
        );
    }

    pub fn draw_select(&self, building: &Building, draw: &mut DrawList) {
        Drawf::dash_circle(
            draw,
            building.x,
            building.y,
            self.repair_radius,
            Pal::ACCENT,
        );
    }
}

impl RepairPointBuild {
    pub fn draw(
        &mut self,
        building: &Building,
        block: &Block,
        config: &RepairTurret,
        target: Option<HealBeamTarget>,
        regions: &dyn RegionSource,
        time: f32,
        draw: &mut DrawList,
        lod: &Lod,
    ) {
        crate::world::draw::sprite(
            draw,
            config.base_region.as_ref().unwrap(),
            building.x,
            building.y,
            0.0,
        );
        draw.z = Layer::TURRET;
        let region = regions.region(&block.name);
        Drawf::shadow_region(
            draw,
            &region,
            building.x - block.size as f32 / 2.0,
            building.y - block.size as f32 / 2.0,
            self.rotation - 90.0,
        );
        crate::world::draw::sprite(draw, &region, building.x, building.y, self.rotation - 90.0);
        draw_repair_beam(
            building.x,
            building.y,
            self.rotation,
            config.length,
            building.id,
            target,
            self.strength,
            config.pulse_stroke,
            config.pulse_radius,
            config.beam_width,
            &mut self.last_end,
            &mut self.offset,
            config.laser_color,
            config.laser_top_color,
            config.laser.as_ref().unwrap(),
            config.laser_end.as_ref().unwrap(),
            config.laser_top.as_ref().unwrap(),
            config.laser_top_end.as_ref().unwrap(),
            time,
            draw,
            lod,
        );
    }
}

pub(crate) fn beam_target(unit: &Unit) -> HealBeamTarget {
    HealBeamTarget {
        id: unit.id,
        x: unit.x,
        y: unit.y,
        hit_size: unit.hit_size,
        rotation: unit.rotation,
    }
}
