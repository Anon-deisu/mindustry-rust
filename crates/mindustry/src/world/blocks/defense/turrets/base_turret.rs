// Source: core/src/mindustry/world/blocks/defense/turrets/BaseTurret.java
use crate::{
    entities::target_priority,
    type_::Liquid,
    world::{
        Building,
        consumers::{ConsumeCoolant, ConsumeLiquid, ConsumeLiquidFilter},
        meta::{BlockFlag, BlockGroup},
    },
};

#[derive(Clone, Debug)]
pub enum TurretCoolant {
    Coolant(ConsumeCoolant),
    Liquid(ConsumeLiquid),
    Filter(ConsumeLiquidFilter),
}
impl TurretCoolant {
    pub fn consumes(&self, liquid: &Liquid) -> bool {
        match self {
            Self::Coolant(c) => c.consumes(liquid),
            Self::Liquid(c) => c.consumes(liquid.id),
            Self::Filter(c) => c.consumes(liquid),
        }
    }
    pub fn prepare(&mut self) {
        let base = match self {
            Self::Coolant(c) => &mut c.base,
            Self::Liquid(c) => &mut c.base,
            Self::Filter(c) => &mut c.base,
        };
        base.update = false;
        base.booster = true;
        base.optional = true;
    }
    pub fn amount(&self) -> f32 {
        match self {
            Self::Coolant(c) => c.amount,
            Self::Liquid(c) => c.amount,
            Self::Filter(c) => c.amount,
        }
    }
    pub fn efficiency(&self, building: &Building, delta: f32, liquids: &[Liquid]) -> f32 {
        match self {
            Self::Coolant(c) => c.efficiency(building, delta, liquids),
            Self::Liquid(c) => c.efficiency(building, delta, 1.0),
            Self::Filter(c) => c.efficiency(building, delta, liquids),
        }
    }
    pub fn update(&self, building: &mut Building, delta: f32, liquids: &[Liquid]) {
        match self {
            Self::Coolant(c) => c.update(building, delta, liquids),
            Self::Liquid(c) => c.update(building, delta),
            Self::Filter(c) => c.update(building, delta, liquids),
        }
    }
    pub fn heat_capacity(&self, building: &Building, liquids: &[Liquid]) -> f32 {
        match self {
            Self::Coolant(c) => {
                liquids[c.get_consumed(building, liquids).unwrap() as usize].heat_capacity
            }
            Self::Filter(c) => {
                liquids[c.get_consumed(building, liquids).unwrap() as usize].heat_capacity
            }
            Self::Liquid(c) => {
                let current = building.liquids.as_ref().unwrap().current();
                if c.consumes(current) {
                    liquids[current as usize].heat_capacity
                } else {
                    0.4
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct BaseTurret {
    pub range: f32,
    pub place_overlap_margin: f32,
    pub rotate_speed: f32,
    pub fog_radius_multiplier: f32,
    pub disable_overlap_check: bool,
    pub activation_time: f32,
    pub cool_effect: String,
    pub coolant_multiplier: f32,
    pub coolant: Option<TurretCoolant>,
}
impl BaseTurret {
    pub fn new(block: &mut crate::world::Block) -> Self {
        block.update = true;
        block.solid = true;
        block.outline_icon = true;
        block.attacks = true;
        block.priority = target_priority::TURRET;
        block.group = BlockGroup::Turrets;
        block.flags = vec![BlockFlag::Turret];
        Self {
            range: 80.0,
            place_overlap_margin: 56.0,
            rotate_speed: 5.0,
            fog_radius_multiplier: 1.0,
            disable_overlap_check: false,
            activation_time: 0.0,
            cool_effect: "fuelburn".into(),
            coolant_multiplier: 5.0,
            coolant: None,
        }
    }
    pub fn init(&mut self, block: &mut crate::world::Block) {
        for consumer in &mut block.consumers {
            if let crate::world::consumers::Consumer::Coolant(value) = consumer {
                value.base.update = false;
                value.base.booster = true;
                value.base.optional = true;
                if self.coolant.is_none() {
                    self.coolant = Some(TurretCoolant::Coolant(value.clone()));
                }
            }
        }
        if let Some(coolant) = &mut self.coolant {
            coolant.prepare();
            block.has_liquids = true;
        }
        if !self.disable_overlap_check {
            block.place_overlap_range = block
                .place_overlap_range
                .max(self.range + self.place_overlap_margin);
        }
        block.fog_radius = block
            .fog_radius
            .max((self.range / 8.0 * self.fog_radius_multiplier + 0.5).floor() as i32);
    }
}

/// Source subclass fields; the inherited Building stays in the canonical World store.
#[derive(Clone, Debug)]
pub struct BaseTurretBuild {
    pub rotation: f32,
    pub activation_timer: f32,
}
impl Default for BaseTurretBuild {
    fn default() -> Self {
        Self {
            rotation: 90.0,
            activation_timer: 0.0,
        }
    }
}
impl BaseTurretBuild {
    pub fn placed(&mut self, config: &BaseTurret) {
        self.activation_timer = config.activation_time;
    }
    pub fn build_rotation(&self) -> f32 {
        self.rotation
    }
    pub fn range(&self, config: &BaseTurret) -> f32 {
        config.range
    }
}
