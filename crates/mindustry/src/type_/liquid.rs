// Source: core/src/mindustry/type/Liquid.java
use crate::world::meta::{Stat, Stats};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::{ContentRef, ContentType, UnlockableContent},
};
use std::collections::HashSet;

#[derive(Debug)]
pub struct Liquid {
    pub unlockable: UnlockableContent,
    pub gas: bool,
    pub color: Color,
    pub gas_color: Color,
    pub bar_color: Option<Color>,
    pub light_color: Color,
    pub flammability: f32,
    pub temperature: f32,
    pub heat_capacity: f32,
    pub viscosity: f32,
    pub explosiveness: f32,
    pub block_reactive: bool,
    pub coolant: bool,
    pub move_through_blocks: bool,
    pub incinerable: bool,
    pub effect: ContentRef,
    /// Symbolic Fx names are resolved by the visual-effect registry, not ContentType IDs.
    pub particle_effect: String,
    pub particle_spacing: f32,
    pub boil_point: f32,
    pub cap_puddles: bool,
    pub vapor_effect: String,
    pub hidden: bool,
    pub can_stay_on: HashSet<ContentRef>,
    pub cell: Option<super::CellLiquid>,
}
impl Liquid {
    pub const ANIMATION_FRAMES: i32 = 50;
    pub const ANIMATION_SCALE_GAS: f32 = 190.0;
    pub const ANIMATION_SCALE_LIQUID: f32 = 230.0;
    pub fn new(id: ContentId, name: impl Into<String>, color: Color, effect_none: ContentRef) -> Self {
        Self {
            unlockable: UnlockableContent::new(id, ContentType::Liquid, name),
            gas: false,
            color,
            gas_color: Color::LIGHT_GRAY,
            bar_color: None,
            light_color: Color::CLEAR,
            flammability: 0.0,
            temperature: 0.5,
            heat_capacity: 0.5,
            viscosity: 0.5,
            explosiveness: 0.0,
            block_reactive: true,
            coolant: true,
            move_through_blocks: false,
            incinerable: true,
            effect: effect_none,
            particle_effect: "none".to_owned(),
            particle_spacing: 60.0,
            boil_point: 2.0,
            cap_puddles: true,
            vapor_effect: "vapor".to_owned(),
            hidden: false,
            can_stay_on: HashSet::new(),
            cell: None,
        }
    }
    pub fn init(&mut self) {
        if self.gas {
            self.boil_point = -1.0;
            self.color.a = 0.6;
            self.gas_color = self.color;
            if self.bar_color.is_none() {
                self.bar_color = Some(Color {
                    a: 1.0,
                    ..self.color
                });
            }
        }
    }
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }
    pub fn animation_frame(&self, time: f32) -> i32 {
        self.animation_frame_scaled(
            time,
            Self::ANIMATION_SCALE_GAS,
            Self::ANIMATION_SCALE_LIQUID,
        )
    }
    pub fn animation_frame_scaled(&self, time: f32, gas_scale: f32, liquid_scale: f32) -> i32 {
        (time / if self.gas { gas_scale } else { liquid_scale } * Self::ANIMATION_FRAMES as f32
            + self.id() as f32 * 5.0) as i32
            % Self::ANIMATION_FRAMES
    }
    pub fn will_boil(&self, environment_heat: f32) -> bool {
        environment_heat >= self.boil_point
    }
    pub fn can_extinguish(&self) -> bool {
        self.flammability < 0.1 && self.temperature <= 0.5
    }
    pub fn bar_color(&self) -> Color {
        self.bar_color.unwrap_or(self.color)
    }
    pub fn percent_stats(&self) -> [(&'static str, f32); 5] {
        [
            ("explosiveness", self.explosiveness),
            ("flammability", self.flammability),
            ("temperature", self.temperature),
            ("heatCapacity", self.heat_capacity),
            ("viscosity", self.viscosity),
        ]
    }
    pub fn set_stats(&mut self) {
        let values = [
            (Stat::EXPLOSIVENESS, self.explosiveness),
            (Stat::FLAMMABILITY, self.flammability),
            (Stat::TEMPERATURE, self.temperature),
            (Stat::HEAT_CAPACITY, self.heat_capacity),
            (Stat::VISCOSITY, self.viscosity),
        ];
        for (stat, value) in values {
            self.stats.add_percent(stat, value);
        }
    }
    pub fn compute_stats(&mut self) -> &Stats {
        self.stats = Stats::default();
        self.set_stats();
        &self.stats
    }
    pub fn sense_color(&self) -> f64 {
        self.color.to_double_bits()
    }
    pub fn sense_name(&self) -> &str {
        &self.name
    }
}
impl std::ops::Deref for Liquid {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for Liquid {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}
impl std::fmt::Display for Liquid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.localized_name)
    }
}
impl crate::logic::Senseable for Liquid {
    fn sense(&self, sensor: crate::logic::LAccess, globals: &crate::logic::GlobalVars) -> f64 {
        match sensor {
            crate::logic::LAccess::Color => self.color.to_double_bits(),
            crate::logic::LAccess::Id => {
                globals.lookup_logic_id(ContentType::Liquid as u8, self.id()) as f64
            }
            _ => f64::NAN,
        }
    }
    fn sense_object(&self, sensor: crate::logic::LAccess) -> crate::logic::senseable::SensedObject {
        if sensor == crate::logic::LAccess::Name {
            crate::logic::senseable::SensedObject::Object(Some(crate::logic::LogicObject::string(
                &self.name,
            )))
        } else {
            crate::logic::senseable::SensedObject::NoSensed
        }
    }
}
