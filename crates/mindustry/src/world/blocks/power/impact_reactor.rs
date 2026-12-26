// Source: core/src/mindustry/world/blocks/power/ImpactReactor.java
use super::power_generator::{GeneratorBuild, PowerGenerator};
use crate::{
    arc::{math::Mathf, util::strings},
    graphics::Pal,
    logic::LAccess,
    ui::{Bundle, bar::Bar},
    world::{
        Block, Building,
        consumers::ConsumerContext,
        draw::{DrawPlasma, Drawer},
        meta::{BlockFlag, Stat, StatUnit, StatValue, env},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct ImpactReactor {
    pub generator: PowerGenerator,
    pub timer_use: usize,
    pub warmup_speed: f32,
    pub item_duration: f32,
}

impl Default for ImpactReactor {
    fn default() -> Self {
        Self {
            generator: PowerGenerator {
                drawer: Drawer::multi(vec![
                    Drawer::region("-bottom"),
                    DrawPlasma::default().into(),
                    Drawer::default(),
                ]),
                explosion_shake: 6.0,
                explosion_shake_duration: 16.0,
                explosion_damage: 1900 * 4,
                explosion_min_warmup: 0.3,
                explode_effect: "impactReactorExplosion".into(),
                explode_sound: "explosionReactor2".into(),
                ..PowerGenerator::default()
            },
            timer_use: 0,
            warmup_speed: 0.001,
            item_duration: 60.0,
        }
    }
}

impl ImpactReactor {
    pub fn apply(&self, block: &mut Block) {
        self.generator.apply(block);
        block.has_power = true;
        block.has_liquids = true;
        block.liquid_capacity = 30.0;
        block.has_items = true;
        block.outputs_power = true;
        block.consumes_power = true;
        block.flags = vec![BlockFlag::Reactor, BlockFlag::Generator];
        block.light_radius = 115.0;
        block.emit_light = true;
        block.env_enabled = env::ANY;
    }

    pub fn init(&mut self, block: &mut Block) {
        self.timer_use = block.timers as usize;
        block.timers += 1;
    }

    /// `progress` is the fraction of warmup remaining.
    pub fn stat_warmup(&self, progress: f32) -> f32 {
        -(progress as f64).ln() as f32 / self.warmup_speed / 60.0
    }

    pub fn set_stats(&self, block: &mut Block, content: ConsumerContext<'_>, bundle: &Bundle) {
        block.stats.time_period = self.item_duration;
        block.set_stats(|key| bundle.get(key).unwrap().into(), content);
        block.stats.add_number(
            Stat::BASE_POWER_GENERATION,
            self.generator.power_production * 60.0,
            StatUnit::POWER_SECOND,
        );
        if block.has_items {
            block.stats.add_number(
                Stat::PRODUCTION_TIME,
                self.item_duration / 60.0,
                StatUnit::SECONDS,
            );
        }
        if let Some(power) = &block.cons_power {
            let maximum = self.stat_warmup(0.001);
            let equal = self.stat_warmup(
                1.0 - Mathf::pow(
                    power.power().usage / self.generator.power_production,
                    1.0 / 5.0,
                ),
            );
            let seconds = StatUnit::SECONDS.localized(|key| bundle.get(key).unwrap().into());
            block.stats.add(
                Stat::WARMUP_TIME,
                StatValue::Text(format!(
                    "{} {} ~ {} {} {}",
                    strings::auto_fixed(maximum, 2),
                    seconds,
                    strings::auto_fixed(equal, 2),
                    seconds,
                    StatUnit::POWER_EQUILIBRIUM.localized(|key| bundle.get(key).unwrap().into()),
                )),
            );
        }
    }

    pub fn warmup_tooltip(&self, bundle: &Bundle) -> String {
        bundle.format(
            "bar.lerpwarmuptime",
            &[
                &strings::auto_fixed(self.stat_warmup(0.1), 2),
                &strings::auto_fixed(self.stat_warmup(0.01), 2),
            ],
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct ImpactReactorBuild {
    pub generator: GeneratorBuild,
    pub warmup: f32,
    pub total_progress: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ImpactReactorUpdate {
    pub active: bool,
    pub impact_power: bool,
}

impl ImpactReactorBuild {
    pub const VERSION: u8 = GeneratorBuild::VERSION;

    /// The first phase ends at the source's synchronous impactPower callback.
    /// Both phase methods mutate the canonical state before their caller fires
    /// listeners; the second phase resolves that same object again afterwards.
    pub fn begin_update(
        &mut self,
        config: &ImpactReactor,
        building: &Building,
        block: &Block,
        delta: f32,
    ) -> ImpactReactorUpdate {
        let active =
            building.efficiency >= 0.9999 && building.power.as_ref().unwrap().status >= 0.99;
        let mut impact_power = false;
        if active {
            let previous_output = block.cons_power.as_ref().is_some_and(|power| {
                self.generator
                    .power_production(&config.generator, building.enabled)
                    <= power.power().requested_power(building, building.enabled)
            });
            self.warmup = Mathf::lerp_delta(
                self.warmup,
                1.0,
                config.warmup_speed * building.time_scale,
                delta,
            );
            if Mathf::equal_tolerance(self.warmup, 1.0, 0.001) {
                self.warmup = 1.0;
            }
            if !previous_output {
                if let Some(power) = &block.cons_power {
                    if self
                        .generator
                        .power_production(&config.generator, building.enabled)
                        > power.power().requested_power(building, building.enabled)
                    {
                        impact_power = true;
                    }
                }
            }
        } else {
            self.warmup = Mathf::lerp_delta(self.warmup, 0.0, 0.01, delta);
        }
        ImpactReactorUpdate {
            active,
            impact_power,
        }
    }

    pub fn finish_update(
        &mut self,
        config: &ImpactReactor,
        building: &mut Building,
        block: &Block,
        content: ConsumerContext<'_>,
        time: f32,
        delta: f32,
        active: bool,
    ) {
        if active
            && building.timer(
                config.timer_use,
                config.item_duration / building.time_scale,
                time,
            )
        {
            building.consume(block, content);
        }
        self.total_progress += self.warmup * delta;
        self.generator.production_efficiency = Mathf::pow(self.warmup, 5.0);
    }

    pub fn warmup(&self) -> f32 {
        self.warmup
    }

    pub fn total_progress(&self) -> f32 {
        self.total_progress
    }

    pub fn ambient_volume(&self) -> f32 {
        self.warmup
    }

    pub fn sense(&self, sensor: LAccess) -> Option<f64> {
        (sensor == LAccess::Heat).then_some(self.warmup as f64)
    }

    /// GeneratorBuild.shouldExplode calls this subclass's warmup override,
    /// including while disabled; it does not test warmup^5.
    pub fn should_explode(&self, config: &ImpactReactor, _building: &Building) -> bool {
        self.warmup >= config.generator.explosion_min_warmup
    }

    pub fn power_output_per_second(
        &self,
        config: &ImpactReactor,
        building: &Building,
        block: &Block,
    ) -> f32 {
        let usage = match &block.cons_power {
            Some(power) => power.power().usage,
            None => 0.0,
        };
        Mathf::max(
            self.generator
                .power_production(&config.generator, building.enabled)
                - usage,
            0.0,
        ) * 60.0
            * building.time_scale
    }

    pub fn power_bar(
        &self,
        config: &ImpactReactor,
        building: &Building,
        block: &Block,
        bundle: &Bundle,
    ) -> Bar {
        Bar::new(
            bundle.format(
                "bar.poweroutput",
                &[&strings::fixed(
                    self.power_output_per_second(config, building, block),
                    1,
                )],
            ),
            Pal::POWER_BAR,
            self.generator.production_efficiency,
        )
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        self.generator.write(output)?;
        output.write_all(&self.warmup.to_be_bytes())
    }

    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        self.generator.read(input, revision)?;
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        self.warmup = f32::from_be_bytes(bytes);
        Ok(())
    }
}
