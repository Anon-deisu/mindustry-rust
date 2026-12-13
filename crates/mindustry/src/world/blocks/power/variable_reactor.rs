// Source: core/src/mindustry/world/blocks/power/VariableReactor.java
use super::{GeneratorBuild, PowerGenerator};
use crate::{
    arc::{graphics::Color, math::Mathf},
    content::Liquids,
    world::{Block, Building},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct VariableReactor {
    pub generator: PowerGenerator,
    pub max_heat: f32,
    pub unstable_speed: f32,
    pub warmup_speed: f32,
    pub effect: String,
    pub effect_chance: f32,
    pub effect_color: Color,
    pub flash_threshold: f32,
    pub flash_alpha: f32,
    pub flash_speed: f32,
    pub flash_color1: Color,
    pub flash_color2: Color,
    pub lights_region: String,
    pub(crate) declared_lights_regions: Vec<String>,
}
impl VariableReactor {
    pub fn new(registry: &crate::content::ContentRegistry) -> Self {
        Self {
            generator: PowerGenerator {
                power_production: 20.0,
                explosion_radius: 16,
                explosion_damage: 1500,
                explode_effect: "variableReactorExplosion".into(),
                explode_sound: "explosionReactor2".into(),
                explosion_puddles: 70,
                explosion_puddle_range: 48.0,
                explosion_puddle_liquid: Some(registry.liquid_builtin_reference(Liquids::SLAG)),
                explosion_puddle_amount: 100.0,
                ..PowerGenerator::default()
            },
            max_heat: 100.0,
            unstable_speed: 1.0 / 60.0 / 3.0,
            warmup_speed: 0.1,
            effect: "fluxVapor".into(),
            effect_chance: 0.05,
            effect_color: Color::value_of("ffdf9d").unwrap(),
            flash_threshold: 0.01,
            flash_alpha: 0.4,
            flash_speed: 7.0,
            flash_color1: Color::new(1.0, 0.0, 0.0, 1.0),
            flash_color2: Color::value_of("89e8b6").unwrap(),
            lights_region: "-lights".into(),
            declared_lights_regions: Vec::new(),
        }
    }
}
impl VariableReactor {
    pub fn register_effect(system: &mut crate::entities::effect::EffectSystem) {
        let shock = system.find("bigShockwave").unwrap().id;
        let smoke = system.find("titanSmoke").unwrap().id;
        let wrapped = system.register_wrap(
            "variableReactorSmoke",
            smoke,
            Color::value_of("e3ae6f").unwrap(),
            0.0,
        );
        system.register_multi("variableReactorExplosion", vec![shock, wrapped]);
    }
    pub fn apply(&self, block: &mut Block) {
        self.generator.apply(block);
        block.rebuildable = false;
    }
}
#[derive(Clone, Debug, Default)]
pub struct VariableReactorBuild {
    pub base: GeneratorBuild,
    pub side_heat: [f32; 4],
    pub heat: f32,
    pub instability: f32,
    pub total_progress: f32,
    pub warmup: f32,
    pub flash: f32,
}
impl VariableReactorBuild {
    pub const VERSION: u8 = GeneratorBuild::VERSION;
    pub fn update_efficiency_multiplier(
        &mut self,
        config: &VariableReactor,
        building: &mut Building,
        delta: f32,
    ) {
        let target = Mathf::clamp(self.heat / config.max_heat);
        let efficiency_met = Mathf::clamp(if Mathf::zero(target) {
            1.0
        } else {
            building.efficiency / target
        });
        let met = efficiency_met >= 0.99999;
        self.instability = Mathf::approach_delta(
            self.instability,
            if met { 0.0 } else { 1.0 },
            if met {
                0.5
            } else {
                config.unstable_speed * (1.0 - efficiency_met)
            },
            delta,
        );
        building.efficiency *= target;
    }
    pub fn should_explode(&self) -> bool {
        self.heat > 0.0
    }
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        self.base.write(out)?;
        for v in [self.heat, self.instability, self.warmup] {
            out.write_all(&v.to_be_bytes())?;
        }
        Ok(())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        self.base.read(input, revision)?;
        for v in [&mut self.heat, &mut self.instability, &mut self.warmup] {
            let mut b = [0; 4];
            input.read_exact(&mut b)?;
            *v = f32::from_be_bytes(b);
        }
        Ok(())
    }
}
