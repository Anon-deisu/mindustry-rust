// Source: core/src/mindustry/world/blocks/defense/OverdriveProjector.java
use super::{lerp_delta, read_f32};
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::draw::{DrawList, Primitive, TextureRegion},
    world::{
        Block, Building,
        meta::{BlockGroup, env},
    },
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct OverdriveProjector {
    pub(crate) declared_regions: Vec<String>,
    pub(super) top_region: Option<TextureRegion>,
    pub reload: f32,
    pub range: f32,
    pub speed_boost: f32,
    pub speed_boost_phase: f32,
    pub use_time: f32,
    pub phase_range_boost: f32,
    pub has_boost: bool,
    pub base_color: Color,
    pub phase_color: Color,
}
impl OverdriveProjector {
    pub fn new(block: &mut Block) -> Self {
        block.solid = true;
        block.update = true;
        block.group = BlockGroup::Projectors;
        block.has_power = true;
        block.has_items = true;
        block.can_overdrive = false;
        block.emit_light = true;
        block.light_radius = 50.0;
        block.env_enabled |= env::SPACE;
        block.ambient_sound = "loopCircuit".into();
        block.ambient_sound_volume = 0.13;
        Self {
            declared_regions: Vec::new(),
            top_region: None,
            reload: 60.0,
            range: 80.0,
            speed_boost: 1.5,
            speed_boost_phase: 0.75,
            use_time: 400.0,
            phase_range_boost: 20.0,
            has_boost: true,
            base_color: Color::rgba8888(0xfeb380ff),
            phase_color: Color::rgba8888(0xffd59eff),
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
}

pub trait OverdriveContext {
    fn nearby_overdrivable_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId>;
    fn apply_boost(&mut self, id: EntityId, intensity: f32, duration: f32);
    fn consume(&mut self, building: &mut Building);
}

pub struct OverdriveBuild {
    pub base: Building,
    pub heat: f32,
    pub charge: f32,
    pub phase_heat: f32,
    pub smooth_efficiency: f32,
    pub use_progress: f32,
}
impl OverdriveBuild {
    pub fn new(base: Building, block: &OverdriveProjector, random: &mut Rand) -> Self {
        Self {
            base,
            heat: 0.0,
            charge: random.random_max(block.reload),
            phase_heat: 0.0,
            smooth_efficiency: 0.0,
            use_progress: 0.0,
        }
    }
    pub fn range(&self, block: &OverdriveProjector) -> f32 {
        block.range
    }
    pub fn real_range(&self, block: &OverdriveProjector) -> f32 {
        block.range + self.phase_heat * block.phase_range_boost
    }
    pub fn real_boost(&self, block: &OverdriveProjector) -> f32 {
        (block.speed_boost + self.phase_heat * block.speed_boost_phase) * self.base.efficiency
    }
    pub fn update_tile(
        &mut self,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
        context: &mut impl OverdriveContext,
    ) {
        self.smooth_efficiency =
            lerp_delta(self.smooth_efficiency, self.base.efficiency, 0.08, delta);
        self.heat = lerp_delta(
            self.heat,
            if self.base.efficiency > 0.0 { 1.0 } else { 0.0 },
            0.08,
            delta,
        );
        self.charge += self.heat * delta;
        if definition.with_overdrive(|config| config.has_boost) {
            self.phase_heat =
                lerp_delta(self.phase_heat, self.base.optional_efficiency, 0.1, delta);
        }
        if self.charge >= definition.with_overdrive(|config| config.reload) {
            let range = definition.with_overdrive(|config| self.real_range(config));
            self.charge = 0.0;
            for id in context.nearby_overdrivable_buildings(&self.base, range) {
                let (boost, duration) = definition
                    .with_overdrive(|config| (self.real_boost(config), config.reload + 1.0));
                if id == self.base.id {
                    self.base.apply_boost(boost, duration, true);
                } else {
                    context.apply_boost(id, boost, duration);
                }
            }
        }
        if self.base.efficiency > 0.0 {
            self.use_progress += self.base.delta(delta);
        }
        if self.use_progress >= definition.with_overdrive(|config| config.use_time) {
            context.consume(&mut self.base);
            self.use_progress %= definition.with_overdrive(|config| config.use_time);
        }
    }
    pub fn draw(
        &self,
        block: &OverdriveProjector,
        base: &Block,
        top: &TextureRegion,
        time: f32,
        lod_alpha: f32,
        lod_enabled: bool,
        draw: &mut DrawList,
    ) {
        Self::draw_fields(
            &self.base,
            block,
            base,
            self.heat,
            self.phase_heat,
            top,
            time,
            lod_alpha,
            lod_enabled,
            draw,
        );
    }
    pub fn draw_fields(
        building: &Building,
        block: &OverdriveProjector,
        base: &Block,
        heat: f32,
        phase_heat: f32,
        top: &TextureRegion,
        time: f32,
        lod_alpha: f32,
        lod_enabled: bool,
        draw: &mut DrawList,
    ) {
        if !lod_enabled {
            return;
        }
        let f = 1.0 - (time / 100.0) % 1.0;
        let mut color = block.base_color;
        color.lerp(block.phase_color, phase_heat);
        draw.color = color;
        draw.color.a =
            heat * Mathf::absin(time, 50.0 / std::f32::consts::TAU, 1.0) * 0.5 * lod_alpha;
        draw.sprite(
            &top.name,
            building.x,
            building.y,
            top.width * top.scale,
            top.height * top.scale,
            0.0,
        );
        draw.color.a = lod_alpha;
        let size = base.size as f32 * 8.0;
        let r = ((2.0 - f * 2.0).clamp(0.0, 1.0) * size / 2.0 - f - 0.2).max(0.0);
        let w = (0.5 - f).clamp(0.0, 1.0) * size;
        let mut points = Vec::with_capacity(8);
        for [dx, dy] in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]] {
            points.push([building.x + dx * r + dy * w, building.y + dy * r - dx * w]);
            if f < 0.5 {
                points.push([building.x + dx * r - dy * w, building.y + dy * r + dx * w]);
            }
        }
        draw.push(Primitive::Polyline {
            points,
            stroke: (2.0 * f + 0.1) * heat,
            closed: true,
        });
        draw.reset();
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.heat.to_be_bytes())?;
        write.write_all(&self.phase_heat.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        self.heat = read_f32(read)?;
        self.phase_heat = read_f32(read)?;
        Ok(())
    }
}
