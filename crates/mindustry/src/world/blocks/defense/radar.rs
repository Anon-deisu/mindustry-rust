// Source: core/src/mindustry/world/blocks/defense/Radar.java
use super::{lerp_delta, read_f32};
use crate::{
    ContentId,
    arc::{graphics::Color, math::Mathf},
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::{Block, Building, meta::BlockFlag},
};
use std::io::{Read, Write};

#[derive(Debug)]
struct RadarRegions {
    base: TextureRegion,
    region: TextureRegion,
    glow: TextureRegion,
}

#[derive(Debug)]
pub struct Radar {
    pub(crate) declared_regions: Vec<String>,
    regions: Option<RadarRegions>,
    pub discovery_time: f32,
    pub rotate_speed: f32,
    pub glow_color: Color,
    pub glow_scl: f32,
    pub glow_mag: f32,
}
impl Radar {
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        block.flags = vec![BlockFlag::HasFogRadius];
        block.outline_icon = true;
        block.fog_radius = 10;
        Self {
            declared_regions: Vec::new(),
            regions: None,
            discovery_time: 600.0,
            rotate_speed: 2.0,
            glow_color: Pal::TURRET_HEAT,
            glow_scl: 5.0,
            glow_mag: 0.6,
        }
    }

    pub(super) fn load_regions(&mut self, block: &Block, atlas: &dyn RegionSource) {
        // Radar draws Block.region, which Block.load replaces with the first variant.
        let region = if block.variants == 0 {
            atlas.region(&block.name)
        } else {
            atlas.region(&format!("{}1", block.name))
        };
        self.regions = Some(RadarRegions {
            base: atlas.region(&format!("{}-base", block.name)),
            region,
            glow: atlas.region(&format!("{}-glow", block.name)),
        });
    }

    pub(super) fn icons(&self) -> Vec<TextureRegion> {
        let regions = self.regions.as_ref().unwrap();
        vec![regions.base.clone(), regions.region.clone()]
    }
}
pub trait RadarContext {
    fn block_fog_radius(&self, building: &Building) -> i32;
    fn force_fog_update(&mut self, building: &Building, radius: f32);
}
#[derive(Clone, Debug)]
pub struct RadarBuild {
    pub progress: f32,
    pub last_radius: f32,
    pub smooth_efficiency: f32,
    pub total_progress: f32,
}
impl Default for RadarBuild {
    fn default() -> Self {
        Self {
            progress: 0.0,
            last_radius: 0.0,
            smooth_efficiency: 1.0,
            total_progress: 0.0,
        }
    }
}
impl RadarBuild {
    pub fn fog_radius(&self, block: &Block) -> f32 {
        block.fog_radius as f32 * self.progress * self.smooth_efficiency
    }
    pub fn can_pickup(&self) -> bool {
        false
    }
    pub fn draw_select(&self, building: &Building, block: &Block, draw: &mut DrawList) {
        Drawf::dash_circle(
            draw,
            building.x,
            building.y,
            self.fog_radius(block) * 8.0,
            Pal::ACCENT,
        );
    }
    pub fn update_tile(
        &mut self,
        building: &Building,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
        context: &mut impl RadarContext,
    ) {
        self.smooth_efficiency =
            lerp_delta(self.smooth_efficiency, building.efficiency, 0.05, delta);
        let radius = context.block_fog_radius(building) as f32 * self.progress * self.smooth_efficiency;
        if (radius - self.last_radius).abs() >= 0.5 {
            context.force_fog_update(building, radius);
            self.last_radius = radius;
        }
        self.progress =
            (self.progress + building.edelta(delta) / definition.with_radar(|config| config.discovery_time)).clamp(0.0, 1.0);
        self.total_progress += building.efficiency * building.edelta(delta);
    }
    pub(super) fn draw_loaded(
        &self, building: &Building, block: &Radar, time: f32, draw: &mut DrawList,
    ) {
        let RadarRegions { base, region, glow } = block.regions.as_ref().unwrap();
        self.draw(building, block, base, region, glow, time, draw);
    }

    pub fn draw(
        &self,
        building: &Building,
        block: &Radar,
        base: &TextureRegion,
        region: &TextureRegion,
        glow: &TextureRegion,
        time: f32,
        draw: &mut DrawList,
    ) {
        draw.sprite(
            &base.name,
            building.x,
            building.y,
            base.width * base.scale,
            base.height * base.scale,
            0.0,
        );
        let rotation = block.rotate_speed * self.total_progress;
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            rotation,
        );
        Drawf::additive(
            draw,
            glow,
            block.glow_color,
            block.glow_color.a
                * (1.0 - block.glow_mag + Mathf::absin(time, block.glow_scl, block.glow_mag)),
            building.x,
            building.y,
            rotation,
            Layer::BLOCK_ADDITIVE,
        );
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        crate::io::data::Writes::new(write).write_f32(self.progress)
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        self.progress = read_f32(read)?;
        Ok(())
    }
}
