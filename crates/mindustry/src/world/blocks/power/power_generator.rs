// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java
use crate::{
    ContentId,
    world::{Block, draw::Drawer, meta::BlockFlag},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct PowerGenerator {
    pub power_production: f32,
    pub drawer: Drawer,
    pub explosion_radius: i32,
    pub explosion_damage: i32,
    pub explode_effect: String,
    pub explode_sound: String,
    pub explosion_puddles: i32,
    pub explosion_puddle_range: f32,
    pub explosion_puddle_amount: f32,
    pub explosion_puddle_liquid: Option<ContentId>,
    pub explosion_min_warmup: f32,
    pub explosion_shake: f32,
    pub explosion_shake_duration: f32,
    pub explosion_breaks_props: bool,
    pub explosion_scorch_size: i32,
    pub explosion_ignition_chance: f32,
    pub explosion_scale_ignition_chance: bool,
    pub explosion_speed: f32,
    pub explosion_fireballs: i32,
}
impl Default for PowerGenerator {
    fn default() -> Self {
        Self {
            power_production: 0.0,
            drawer: Drawer::default(),
            explosion_radius: 12,
            explosion_damage: 0,
            explode_effect: "none".into(),
            explode_sound: "none".into(),
            explosion_puddles: 10,
            explosion_puddle_range: 16.0,
            explosion_puddle_amount: 100.0,
            explosion_puddle_liquid: None,
            explosion_min_warmup: 0.0,
            explosion_shake: 0.0,
            explosion_shake_duration: 6.0,
            explosion_breaks_props: true,
            explosion_scorch_size: 0,
            explosion_ignition_chance: 0.0,
            explosion_scale_ignition_chance: true,
            explosion_speed: 0.4,
            explosion_fireballs: 0,
        }
    }
}
impl PowerGenerator {
    pub fn apply(&self, block: &mut Block) {
        super::power_distributor::apply(block);
        block.sync = true;
        block.base_explosiveness = 5.0;
        block.flags = vec![BlockFlag::Generator];
    }

    /// Nominal output used by schematic information and stats.
    pub fn displayed_power_production(&self) -> f32 {
        self.power_production
    }

    /// Generators never export items.
    pub fn outputs_items(&self) -> bool {
        false
    }
}
#[derive(Clone, Debug, Default)]
pub struct GeneratorBuild {
    pub generate_time: f32,
    pub production_efficiency: f32,
}
impl GeneratorBuild {
    pub const VERSION: u8 = 1;
    pub fn warmup(&self, enabled: bool) -> f32 {
        if enabled {
            self.production_efficiency
        } else {
            0.0
        }
    }
    pub fn power_production(&self, block: &PowerGenerator, enabled: bool) -> f32 {
        if enabled {
            block.power_production * self.production_efficiency
        } else {
            0.0
        }
    }
    pub fn ambient_volume(&self) -> f32 {
        self.production_efficiency.clamp(0.0, 1.0)
    }
    pub fn should_explode(&self, block: &PowerGenerator, enabled: bool) -> bool {
        self.warmup(enabled) >= block.explosion_min_warmup
    }
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&self.production_efficiency.to_be_bytes())?;
        out.write_all(&self.generate_time.to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        let mut b = [0; 4];
        input.read_exact(&mut b)?;
        self.production_efficiency = f32::from_be_bytes(b);
        if revision >= 1 {
            input.read_exact(&mut b)?;
            self.generate_time = f32::from_be_bytes(b);
        }
        Ok(())
    }
}
