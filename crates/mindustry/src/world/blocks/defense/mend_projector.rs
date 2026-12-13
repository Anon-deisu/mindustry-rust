// Source: core/src/mindustry/world/blocks/defense/MendProjector.java
use super::{lerp_delta, read_f32};
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::draw::{DrawList, Primitive, RegionSource, TextureRegion},
    world::{
        Block, Building,
        meta::{BlockFlag, BlockGroup, env},
    },
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct MendProjector {
    pub timer_use: i32,
    pub base_color: Color,
    pub phase_color: Color,
    pub(crate) declared_top_regions: Vec<String>,
    pub reload: f32,
    pub range: f32,
    pub heal_percent: f32,
    pub phase_boost: f32,
    pub phase_range_boost: f32,
    pub use_time: f32,
    pub mend_sound: String,
    pub mend_sound_volume: f32,
}
impl MendProjector {
    pub fn new(block: &mut Block) -> Self {
        let timer_use = block.timers;
        block.timers += 1;
        block.solid = true;
        block.update = true;
        block.group = BlockGroup::Projectors;
        block.has_power = true;
        block.has_items = true;
        block.emit_light = true;
        block.light_radius = 50.0;
        block.suppressable = true;
        block.env_enabled |= env::SPACE;
        block.flags = vec![BlockFlag::BlockRepair];
        block.draw_cached = true;
        let base_color = Color::rgba8888(0x84f491ff);
        Self {
            timer_use,
            base_color,
            phase_color: base_color,
            declared_top_regions: Vec::new(),
            reload: 250.0,
            range: 60.0,
            heal_percent: 12.0,
            phase_boost: 12.0,
            phase_range_boost: 50.0,
            use_time: 400.0,
            mend_sound: "healWave".into(),
            mend_sound_volume: 0.5,
        }
    }
    pub(super) fn load_regions(&mut self, atlas: &dyn RegionSource) {
        // The draw paths already resolve @Load("@-top") against the live atlas.
        for name in self.declared_top_regions.drain(..) {
            if !atlas.is_found(&atlas.region(&name)) {
                eprintln!("Sprite not found: '{name}'");
            }
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn repair_time_seconds(&self) -> i32 {
        (100.0 / self.heal_percent * self.reload / 60.0) as i32
    }
}

pub trait MendContext {
    fn check_suppression(&mut self, building: &Building, delta: f32) -> bool;
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool;
    fn time(&self) -> f32;
    fn consume(&mut self, building: &mut Building);
    fn nearby_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId>;
    fn building(&self, id: EntityId) -> &Building;
    fn is_heal_suppressed(&self, id: EntityId) -> bool;
    fn heal(&mut self, id: EntityId, amount: f32);
    fn health_changed(&mut self, building: &Building);
    fn recently_healed(&mut self, id: EntityId);
    fn heal_effect(&mut self, owner: &Building, id: EntityId, color: Color);
    fn mend_sound(&mut self, building: &Building, sound: &str, volume: f32);
}

pub struct MendBuild {
    pub base: Building,
    pub heat: f32,
    pub charge: f32,
    pub phase_heat: f32,
    pub smooth_efficiency: f32,
}
impl MendBuild {
    pub fn new(base: Building, block: &MendProjector, random: &mut Rand) -> Self {
        Self {
            base,
            heat: 0.0,
            charge: random.random_max(block.reload),
            phase_heat: 0.0,
            smooth_efficiency: 0.0,
        }
    }
    pub fn range(&self, block: &MendProjector) -> f32 {
        block.range
    }
    pub fn real_range(&self, block: &MendProjector) -> f32 {
        block.range + self.phase_heat * block.phase_range_boost
    }
    pub fn progress(&self, block: &MendProjector) -> f32 {
        (self.charge / block.reload).clamp(0.0, 1.0)
    }
    pub fn update_tile(
        &mut self,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
        context: &mut impl MendContext,
    ) {
        let can_heal = !context.check_suppression(&self.base, delta);
        self.smooth_efficiency =
            lerp_delta(self.smooth_efficiency, self.base.efficiency, 0.08, delta);
        self.heat = lerp_delta(
            self.heat,
            if self.base.efficiency > 0.0 && can_heal {
                1.0
            } else {
                0.0
            },
            0.08,
            delta,
        );
        self.charge += self.heat * self.base.delta(delta);
        self.phase_heat = lerp_delta(self.phase_heat, self.base.optional_efficiency, 0.1, delta);
        if self.base.optional_efficiency > 0.0
            && {
                let (timer, interval) =
                    definition.with_mend(|config| (config.timer_use, config.use_time));
                let interval = interval / self.base.time_scale;
                context.timer(&mut self.base, timer, interval)
            }
            && can_heal
        {
            context.consume(&mut self.base);
        }
        if self.charge >= definition.with_mend(|config| config.reload) && can_heal {
            let range = definition.with_mend(|config| self.real_range(config));
            self.charge = 0.0;
            let mut any = false;
            for id in context.nearby_buildings(&self.base, range) {
                if id == self.base.id {
                    if self.base.damaged() && can_heal {
                        let (heal_percent, phase_boost) = definition
                            .with_mend(|config| (config.heal_percent, config.phase_boost));
                        let amount = self.base.max_health
                            * (heal_percent + self.phase_heat * phase_boost)
                            / 100.0
                            * self.base.efficiency;
                        self.base.heal(amount);
                        context.health_changed(&self.base);
                        self.base.last_heal_time = context.time();
                        context.heal_effect(&self.base, id, definition.with_mend(|config| config.base_color));
                        any = true;
                    }
                    continue;
                }
                let other = context.building(id);
                if other.health < other.max_health && !context.is_heal_suppressed(id) {
                    let (heal_percent, phase_boost) = definition
                        .with_mend(|config| (config.heal_percent, config.phase_boost));
                    let amount = other.max_health
                        * (heal_percent + self.phase_heat * phase_boost)
                        / 100.0
                        * self.base.efficiency;
                    context.heal(id, amount);
                    context.recently_healed(id);
                    context.heal_effect(&self.base, id, definition.with_mend(|config| config.base_color));
                    any = true;
                }
            }
            if any {
                let (sound, volume) = definition
                    .with_mend(|config| (config.mend_sound.clone(), config.mend_sound_volume));
                context.mend_sound(&self.base, &sound, volume);
            }
        }
    }
    pub fn draw(
        &self,
        block: &MendProjector,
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
        block: &MendProjector,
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
        let radius =
            (1.0 + (1.0 - f) * base.size as f32 * 4.0).min(base.size as f32 * 4.0);
        let (x, y) = (building.x, building.y);
        draw.push(Primitive::Polyline {
            points: vec![
                [x - radius, y - radius],
                [x + radius, y - radius],
                [x + radius, y + radius],
                [x - radius, y + radius],
            ],
            stroke: (2.0 * f + 0.2) * heat,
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
