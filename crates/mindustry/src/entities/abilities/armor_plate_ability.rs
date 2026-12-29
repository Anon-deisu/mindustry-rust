// Source: core/src/mindustry/entities/abilities/ArmorPlateAbility.java
use super::{AbilityData, StatusFieldUnit};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    modding::content_parser::ContentParser,
};

pub trait ArmorPlateUnit: StatusFieldUnit {
    fn add_health_multiplier(&mut self, multiplier: f32);
}
pub trait ArmorPlateDraw {
    fn armor_shine(
        &mut self,
        draw: &mut DrawList,
        region: &TextureRegion,
        x: f32,
        y: f32,
        rotation: f32,
        progress: f32,
        time: f32,
        color: Color,
    );
}
#[derive(Clone, Debug)]
pub struct ArmorPlateAbility {
    pub base: AbilityData,
    pub plate_region: Option<TextureRegion>,
    pub shine_region: Option<TextureRegion>,
    pub plate_region_name: Option<String>,
    pub shine_region_name: Option<String>,
    pub plate_suffix: String,
    pub shine_suffix: String,
    pub color: Option<Color>,
    pub shine_speed: f32,
    pub z: f32,
    pub draw_plate: bool,
    pub draw_shine: bool,
    pub health_multiplier: f32,
    pub warmup: f32,
}
impl Default for ArmorPlateAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            plate_region: None,
            shine_region: None,
            plate_region_name: None,
            shine_region_name: None,
            plate_suffix: "-armor".into(),
            shine_suffix: "-shine".into(),
            color: None,
            shine_speed: 1.0,
            z: -1.0,
            draw_plate: true,
            draw_shine: true,
            health_multiplier: 0.2,
            warmup: 0.0,
        }
    }
}
impl ArmorPlateAbility {
    pub fn update(&mut self, unit: &mut impl ArmorPlateUnit, delta: f32) {
        self.warmup = Mathf::lerp_delta(
            self.warmup,
            if unit.is_shooting() { 1.0 } else { 0.0 },
            0.1,
            delta,
        );
        unit.add_health_multiplier(self.warmup * self.health_multiplier);
    }
    pub fn draw(
        &mut self,
        unit: &impl ArmorPlateUnit,
        draw: &mut DrawList,
        renderer: &mut impl ArmorPlateDraw,
        regions: &impl RegionSource,
        unit_name: &str,
        unit_region: &TextureRegion,
        team_color: Color,
        time: f32,
        ui_scale: f32,
    ) {
        if !self.draw_plate && !self.draw_shine {
            return;
        }
        if self.warmup > 0.001 {
            if self.plate_region.is_none() {
                let explicit = |name: &str| ContentParser::texture_region(name, regions, ui_scale);
                self.plate_region = self.plate_region_name.as_deref().map(explicit);
                self.shine_region = self.shine_region_name.as_deref().map(explicit);
            }
            // ArmorPlateAbility.draw initializes both suffixes only if the
            // declaration did not set plateRegion.
            if self.plate_region.is_none() {
                let name = format!("{}{}", unit_name, self.plate_suffix);
                let plate = if regions.has_region(&name) {
                    regions.region(&name)
                } else {
                    unit_region.clone()
                };
                let name = format!("{}{}", unit_name, self.shine_suffix);
                self.shine_region = Some(if regions.has_region(&name) {
                    regions.region(&name)
                } else {
                    plate.clone()
                });
                self.plate_region = Some(plate);
            }
            let z = draw.z;
            if self.z > 0.0 {
                draw.z = self.z;
            }
            let (x, y) = unit.position();
            if self.draw_plate {
                let region = self.plate_region.as_ref().unwrap();
                draw.color.a = self.warmup;
                draw.sprite(
                    &region.name,
                    x,
                    y,
                    region.width * region.scale,
                    region.height * region.scale,
                    unit.rotation() - 90.0,
                );
                draw.color.a = 1.0;
            }
            if self.draw_shine {
                renderer.armor_shine(
                    draw,
                    self.shine_region.as_ref().unwrap(),
                    x,
                    y,
                    unit.rotation() - 90.0,
                    self.warmup,
                    -time / 20.0 * self.shine_speed,
                    self.color.unwrap_or(team_color),
                );
                draw.reset();
            }
            draw.z = z;
        }
    }
}
