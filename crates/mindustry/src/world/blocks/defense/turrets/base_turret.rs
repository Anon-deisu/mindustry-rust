// Source: core/src/mindustry/world/blocks/defense/turrets/BaseTurret.java
use crate::{
    arc::math::Mathf,
    entities::target_priority,
    type_::Liquid,
    world::{
        Building,
        consumers::{Consumer, ConsumerContext, ConsumerRef, ConsumptionState},
        meta::{BlockFlag, BlockGroup},
    },
};

/// The same original ConsumeLiquidBase object held by Block's consumer lists.
#[derive(Clone, Debug)]
pub struct TurretCoolant(ConsumerRef);
impl TurretCoolant {
    pub fn from_consumer(consumer: ConsumerRef) -> Self {
        Self(consumer)
    }
    pub fn consumer(&self) -> &ConsumerRef {
        &self.0
    }
    pub fn is_liquid_base(consumer: &Consumer) -> bool {
        matches!(
            consumer,
            Consumer::Coolant(_)
                | Consumer::Liquid(_)
                | Consumer::LandingPadLiquid(_)
                | Consumer::LiquidFilter(_)
                | Consumer::TurretLiquidAmmo(_)
                | Consumer::LiquidFlammable(_)
        )
    }
    pub fn consumes(&self, liquid: &Liquid) -> bool {
        // A custom filter is a callback. Release the original consumer borrow
        // before invoking it, so its legitimate mutations address that object.
        let filter = {
            let consumer = self.0.borrow();
            match &*consumer {
                Consumer::Coolant(c) => return c.consumes(liquid),
                Consumer::Liquid(c) => return c.consumes(liquid.id),
                Consumer::LandingPadLiquid(c) => return c.liquid.consumes(liquid.id),
                Consumer::LiquidFlammable(c) => return c.consumes(liquid),
                Consumer::LiquidFilter(c) => c.filter,
                Consumer::TurretLiquidAmmo(c) => return c.consumes(liquid),
                _ => unreachable!("Turret coolant is ConsumeLiquidBase"),
            }
        };
        filter(liquid)
    }
    pub fn prepare(&self) {
        let mut base = self.0.base_mut();
        base.update = false;
        base.booster = true;
        base.optional = true;
    }
    pub fn amount(&self) -> f32 {
        match &*self.0.borrow() {
            Consumer::Coolant(c) => c.amount,
            Consumer::Liquid(c) => c.amount,
            Consumer::LandingPadLiquid(c) => c.liquid.amount,
            Consumer::LiquidFilter(c) => c.amount,
            Consumer::TurretLiquidAmmo(c) => c.amount,
            Consumer::LiquidFlammable(c) => c.amount,
            _ => unreachable!("Turret coolant is ConsumeLiquidBase"),
        }
    }
    pub fn efficiency(&self, building: &Building, delta: f32, liquids: &[Liquid]) -> f32 {
        self.0.efficiency(
            building,
            delta,
            ConsumptionState::base(building),
            ConsumerContext {
                items: &[],
                liquids,
            },
        )
    }
    pub fn update(&self, building: &mut Building, delta: f32, liquids: &[Liquid]) {
        self.0.update(
            building,
            delta,
            ConsumerContext {
                items: &[],
                liquids,
            },
        );
    }
    pub fn heat_capacity(&self, building: &Building, liquids: &[Liquid]) -> f32 {
        let is_filter = self.0.is_liquid_filter();
        if is_filter {
            let liquid = crate::world::consumers::consume_liquid_filter::get_consumed(
                building,
                liquids,
                |liquid| self.consumes(liquid),
            )
            .unwrap();
            liquids[liquid as usize].heat_capacity
        } else {
            let current = building.liquids.as_ref().unwrap().current();
            if self.consumes(&liquids[current as usize]) {
                liquids[current as usize].heat_capacity
            } else {
                0.4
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
        if self.coolant.is_none() {
            self.coolant = block
                .find_consumer(|consumer| matches!(consumer, Consumer::Coolant(_)))
                .map(TurretCoolant::from_consumer);
        }
        self.check_init_coolant(block);
        if !self.disable_overlap_check {
            block.place_overlap_range =
                Mathf::max(block.place_overlap_range, self.range + self.place_overlap_margin);
        }
        block.fog_radius = block
            .fog_radius
            .max(Mathf::round(self.range / 8.0 * self.fog_radius_multiplier));
    }
    /// Source checkInitCoolant; also called before reinitializeConsumers.
    pub fn check_init_coolant(&self, block: &mut crate::world::Block) {
        if let Some(coolant) = &self.coolant {
            coolant.prepare();
            if !block.has_consumer(coolant.consumer()) {
                block.add_consumer_ref(coolant.consumer().clone());
            }
        }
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

impl crate::world::blocks::rot_block::RotBlock for BaseTurretBuild {
    fn build_rotation(&self, _building: &Building) -> f32 {
        self.build_rotation()
    }
}
