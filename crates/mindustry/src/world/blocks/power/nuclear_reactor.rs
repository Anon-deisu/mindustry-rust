// Source: core/src/mindustry/world/blocks/power/NuclearReactor.java
use super::power_generator::{GeneratorBuild, PowerGenerator};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
        util::strings,
    },
    content::Items,
    graphics::{DrawList, Drawf, Pal, draw::RegionSource},
    logic::LAccess,
    type_::Liquid,
    ui::{Bundle, bar::Bar},
    world::{
        Block, Building, TILE_SIZE,
        blocks::heat::HeatBlock,
        consumers::ConsumerContext,
        meta::{BlockFlag, Stat, StatUnit, StatValue, env},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct NuclearReactor {
    pub generator: PowerGenerator,
    pub timer_fuel: usize,
    pub light_color: Color,
    pub cool_color: Color,
    pub hot_color: Color,
    pub item_duration: f32,
    pub heating: f32,
    pub heat_output: f32,
    pub heat_warmup_rate: f32,
    pub heat_consume_rate: f32,
    pub ambient_cooldown_time: f32,
    pub smoke_threshold: f32,
    pub flash_threshold: f32,
    pub coolant_power: f32,
    pub fuel_item: ContentId,
}

impl Default for NuclearReactor {
    fn default() -> Self {
        Self {
            generator: PowerGenerator {
                explosion_shake: 6.0,
                explosion_shake_duration: 16.0,
                explosion_radius: 19,
                explosion_damage: 1250 * 4,
                explode_effect: "reactorExplosion".into(),
                explode_sound: "explosionReactor".into(),
                ..PowerGenerator::default()
            },
            timer_fuel: 0,
            light_color: Color::rgba8888(0x7f19eaff),
            cool_color: Color::new(1.0, 1.0, 1.0, 0.0),
            hot_color: Color::rgba8888(0xff9575a3),
            item_duration: 120.0,
            heating: 0.01,
            heat_output: 8.0,
            heat_warmup_rate: 1.0,
            heat_consume_rate: 10.0,
            ambient_cooldown_time: 60.0 * 20.0,
            smoke_threshold: 0.3,
            flash_threshold: 0.46,
            coolant_power: 0.5,
            fuel_item: Items::THORIUM,
        }
    }
}

impl NuclearReactor {
    pub fn apply(&self, block: &mut Block) {
        self.generator.apply(block);
        block.item_capacity = 30;
        block.liquid_capacity = 30.0;
        block.has_items = true;
        block.has_liquids = true;
        block.rebuildable = false;
        block.emit_light = true;
        block.flags = vec![BlockFlag::Reactor, BlockFlag::Generator];
        block.schematic_priority = -5;
        block.env_enabled = env::ANY;
    }

    pub fn init(&mut self, block: &mut Block) {
        self.timer_fuel = block.timers as usize;
        block.timers += 1;
    }

    /// Seconds until meltdown with a full fuel inventory and no coolant.
    /// `None` is the source's "never melts" branch.
    pub fn meltdown_time(&self, item_capacity: i32) -> Option<f32> {
        let average = (self.item_duration / 60.0) / (1.0 + self.heat_consume_rate / 2.0);
        let value = 30.0 * self.heating * item_capacity as f32 * average;
        if value > 1.0 {
            Some(item_capacity as f32 * average * (1.0 - Mathf::sqrt(1.0 - 1.0 / value)))
        } else {
            None
        }
    }

    /// `show_heat_output` is the source UI's selected/in-game Erekir check.
    pub fn set_stats(
        &self,
        block: &mut Block,
        content: ConsumerContext<'_>,
        bundle: &Bundle,
        show_heat_output: bool,
    ) {
        block.stats.time_period = self.item_duration;
        block.set_stats(|key| bundle.get(key).unwrap().into(), content);
        block.stats.add_number(
            Stat::BASE_POWER_GENERATION,
            self.generator.power_production * 60.0,
            StatUnit::POWER_SECOND,
        );
        let meltdown = match self.meltdown_time(block.item_capacity) {
            Some(time) => format!(
                "{} {} {}",
                strings::auto_fixed(time, 2),
                StatUnit::SECONDS.localized(|key| bundle.get(key).unwrap().into()),
                bundle.format("bar.whenfull", &[]),
            ),
            None => bundle.format("bar.nevermelts", &[]),
        };
        block
            .stats
            .add(Stat::MELTDOWN_TIME, StatValue::Text(meltdown));
        if block.has_items {
            block.stats.add_number(
                Stat::PRODUCTION_TIME,
                self.item_duration / 60.0,
                StatUnit::SECONDS,
            );
        }
        if self.heat_output > 0.0 && show_heat_output {
            let output = format!(
                "[red]{}[] {} {}",
                crate::ui::fonts::icon_code("waves").unwrap(),
                strings::fixed(self.heat_output, 0),
                bundle.get("unit.heatunitsperside").unwrap(),
            );
            block.stats.add(
                Stat::OUTPUT,
                StatValue::Text(bundle.format("bar.upto", &[&output])),
            );
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct NuclearReactorBuild {
    pub generator: GeneratorBuild,
    pub heat: f32,
    pub heat_last_frame: f32,
    pub heat_progress: f32,
    pub flash: f32,
    pub smooth_light: f32,
}

/// The caller emits smoke, then fires thoriumReactorOverheat and kills the
/// building on `overheated`; destruction executes PowerGenerator's explosion.
#[derive(Clone, Copy, Debug, Default)]
pub struct NuclearReactorUpdate {
    pub smoke: Option<[f32; 2]>,
    pub overheated: bool,
}

impl NuclearReactorBuild {
    pub const VERSION: u8 = GeneratorBuild::VERSION;

    pub fn update_tile(
        &mut self,
        config: &NuclearReactor,
        building: &mut Building,
        block: &Block,
        content: ConsumerContext<'_>,
        time: f32,
        delta: f32,
        random: &mut Rand,
    ) -> NuclearReactorUpdate {
        let fuel = building.items.as_ref().unwrap().get(config.fuel_item);
        let fullness = fuel as f32 / block.item_capacity as f32;
        self.generator.production_efficiency = fullness;
        let local_delta = building.delta(delta);

        if fuel > 0 && building.enabled {
            self.heat_last_frame = fullness * config.heating * Mathf::min(local_delta, 4.0);
            self.heat += self.heat_last_frame;
            let interval = config.item_duration
                / (building.time_scale
                    + if self.heat > self.heat_last_frame {
                        self.heat * config.heat_consume_rate
                    } else {
                        0.0
                    });
            if building.timer(config.timer_fuel, interval, time) {
                building.consume(block, content);
            }
        } else {
            self.generator.production_efficiency = 0.0;
            self.heat = Mathf::max(0.0, self.heat - delta / config.ambient_cooldown_time);
        }

        if self.heat > 0.0 {
            let liquids = building.liquids.as_mut().unwrap();
            let max_used = Mathf::min(liquids.current_amount(), self.heat / config.coolant_power);
            self.heat -= max_used * config.coolant_power;
            liquids.remove(liquids.current(), max_used);
        }

        let mut result = NuclearReactorUpdate::default();
        if self.heat > config.smoke_threshold {
            let smoke = 1.0 + (self.heat - config.smoke_threshold) / (1.0 - config.smoke_threshold);
            if Mathf::chance(random, smoke as f64 / 20.0 * local_delta as f64) {
                let range = block.size as f32 * TILE_SIZE / 2.0;
                result.smoke = Some([
                    building.x + random.random(-range, range),
                    building.y + random.random(-range, range),
                ]);
            }
        }

        self.heat = Mathf::clamp(self.heat);
        self.heat_progress = if config.heat_output > 0.0 {
            let active = building.enabled && self.generator.production_efficiency > 0.0;
            Mathf::approach_delta(
                self.heat_progress,
                self.heat * config.heat_output * if active { 1.0 } else { 0.0 },
                config.heat_warmup_rate * local_delta,
                delta,
            )
        } else {
            0.0
        };

        result.overheated = self.heat >= 0.999;
        result
    }

    pub fn heat(&self) -> f32 {
        self.heat_progress
    }

    pub fn heat_frac(&self, config: &NuclearReactor) -> f32 {
        self.heat_progress / config.heat_output
    }

    pub fn heat_block<'a>(&'a self, config: &'a NuclearReactor) -> NuclearReactorHeat<'a> {
        NuclearReactorHeat {
            config,
            state: self,
        }
    }

    pub fn sense(&self, sensor: LAccess) -> Option<f64> {
        (sensor == LAccess::Heat).then_some(self.heat as f64)
    }

    pub fn should_explode(&self, config: &NuclearReactor, building: &Building) -> bool {
        self.generator
            .should_explode(&config.generator, building.enabled)
            && (building.items.as_ref().unwrap().get(config.fuel_item) >= 5 || self.heat >= 0.5)
    }

    pub fn heat_bar(&self, bundle: &Bundle) -> Bar {
        Bar::new(
            bundle.get("bar.heat").unwrap(),
            Pal::LIGHT_ORANGE,
            self.heat,
        )
    }

    /// Drawn after the inherited generator drawer, not during updateTile.
    pub fn draw_overlay(
        &mut self,
        config: &NuclearReactor,
        building: &Building,
        block: &Block,
        liquids: &[Liquid],
        regions: &impl RegionSource,
        draw: &mut DrawList,
        delta: f32,
    ) {
        draw.color = config.cool_color;
        draw.color.lerp(config.hot_color, self.heat);
        let size = block.size as f32 * TILE_SIZE;
        draw.rect(building.x - size / 2.0, building.y - size / 2.0, size, size);

        let module = building.liquids.as_ref().unwrap();
        draw.color = liquids[module.current() as usize].color;
        draw.color.a = module.current_amount() / block.liquid_capacity;
        let top = regions.region(&format!("{}-top", block.name));
        draw.sprite(
            &top.name,
            building.x,
            building.y,
            top.width * top.scale,
            top.height * top.scale,
            0.0,
        );

        if self.heat > config.flash_threshold {
            self.flash += (1.0
                + ((self.heat - config.flash_threshold) / (1.0 - config.flash_threshold)) * 5.4)
                * delta;
            draw.color = Color::RED;
            draw.color
                .lerp(Color::YELLOW, Mathf::absin(self.flash, 9.0, 1.0));
            draw.color.a = 0.3;
            let lights = regions.region(&format!("{}-lights", block.name));
            draw.sprite(
                &lights.name,
                building.x,
                building.y,
                lights.width * lights.scale,
                lights.height * lights.scale,
                0.0,
            );
        }
        draw.reset();
    }

    /// Light smoothing advances only when drawLight runs, as in the source.
    pub fn draw_light(
        &mut self,
        config: &NuclearReactor,
        building: &Building,
        time: f32,
        delta: f32,
        draw: &mut DrawList,
    ) {
        self.smooth_light = Mathf::lerp_delta(
            self.smooth_light,
            self.generator.production_efficiency,
            0.08,
            delta,
        );
        let mut color = config.light_color;
        color.lerp(Color::SCARLET, self.heat);
        Drawf::light_circle(
            draw,
            building.x,
            building.y,
            (90.0 + Mathf::absin(time, 5.0, 5.0)) * self.smooth_light,
            color,
            0.6 * self.smooth_light,
        );
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        self.generator.write(output)?;
        output.write_all(&self.heat.to_be_bytes())
    }

    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        self.generator.read(input, revision)?;
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        self.heat = f32::from_be_bytes(bytes);
        Ok(())
    }
}

/// HeatBlock resolves the live configuration instead of caching heatOutput in
/// the build; patches therefore affect heatFrac immediately.
pub struct NuclearReactorHeat<'a> {
    pub config: &'a NuclearReactor,
    pub state: &'a NuclearReactorBuild,
}

impl HeatBlock for NuclearReactorHeat<'_> {
    fn heat(&self) -> f32 {
        self.state.heat()
    }

    fn heat_frac(&self) -> f32 {
        self.state.heat_frac(self.config)
    }
}
