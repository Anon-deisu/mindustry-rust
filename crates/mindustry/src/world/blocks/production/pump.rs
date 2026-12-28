// Source: core/src/mindustry/world/blocks/production/Pump.java
use super::{BuildingLease, ProductionBlock, ProductionContext, approach};
use crate::{
    ContentId,
    arc::math::Mathf,
    world::{Block, Building, Definition},
};

pub struct Pump {
    pub drawer: crate::world::draw::Drawer,
    pub pump_amount: f32,
    pub consume_time: f32,
    pub warmup_speed: f32,
}

impl Pump {
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        block.has_liquids = true;
        block.group = crate::world::meta::BlockGroup::Liquids;
        block.outputs_liquid = true;
        block.floating = true;
        block.env_enabled = crate::world::meta::env::TERRESTRIAL;
        Self {
            drawer: crate::world::draw::Drawer::multi(vec![
                crate::world::draw::Drawer::default(),
                crate::world::draw::DrawPumpLiquid::default().into(),
            ]),
            pump_amount: 0.2,
            consume_time: 300.0,
            warmup_speed: 0.019,
        }
    }

    /// The argument contains the liquid drops of the block's linked floor tiles.
    pub fn can_place_on(&self, floor_liquids: impl IntoIterator<Item = Option<ContentId>>) -> bool {
        let mut last = None;
        for liquid in floor_liquids.into_iter().flatten() {
            if let Some(previous) = last {
                if previous != liquid {
                    return false;
                }
            }
            last = Some(liquid);
        }
        last.is_some()
    }
}

pub struct PumpBuild {
    pub base: BuildingLease,
    pub warmup: f32,
    pub total_progress: f32,
    pub cons_timer: f32,
    pub amount: f32,
    pub liquid_drop: Option<ContentId>,
}

impl PumpBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base: BuildingLease::new(base),
            warmup: 0.0,
            total_progress: 0.0,
            cons_timer: 0.0,
            amount: 0.0,
            liquid_drop: None,
        }
    }
    pub fn picked_up(&mut self) {
        self.amount = 0.0;
    }
    pub fn on_proximity_update(
        &mut self,
        floors: impl IntoIterator<Item = (Option<ContentId>, f32)>,
    ) {
        (self.liquid_drop, self.amount) = Self::scan_floors(floors);
    }
    pub(super) fn scan_floors(
        floors: impl IntoIterator<Item = (Option<ContentId>, f32)>,
    ) -> (Option<ContentId>, f32) {
        let mut amount = 0.0;
        let mut drop = None;
        for (liquid, multiplier) in floors {
            if let Some(liquid) = liquid {
                drop = Some(liquid);
                amount += multiplier;
            }
        }
        (drop, amount)
    }
    pub fn should_consume(&self, definition: &Block) -> bool {
        self.liquid_drop.is_some_and(|liquid| {
            self.base.liquids.as_ref().unwrap().get(liquid) < definition.liquid_capacity - 0.01
                && self.base.enabled
        })
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        if self.base.efficiency > 0.0 && self.liquid_drop.is_some() {
            let liquid = self.liquid_drop.unwrap();
            let (maximum, consume_time) = {
                let config = definition.borrow();
                let ProductionBlock::Pump(block) = &*config else {
                    unreachable!()
                };
                let capacity = context.block(definition.content_ref()).liquid_capacity;
                (
                    Mathf::min(
                        capacity - self.base.liquids.as_ref().unwrap().get(liquid),
                        self.amount * block.pump_amount * self.base.edelta(delta),
                    ),
                    block.consume_time,
                )
            };
            self.base.liquids.as_mut().unwrap().add(liquid, maximum);
            self.cons_timer += self.base.delta(delta);
            if self.cons_timer >= consume_time {
                context.consume(&mut self.base);
                // Pump.java intentionally wraps this timer by one frame rather
                // than consumeTime; preserve that runtime behavior.
                self.cons_timer %= 1.0;
            }
            let speed = {
                let config = definition.borrow();
                let ProductionBlock::Pump(block) = &*config else {
                    unreachable!()
                };
                block.warmup_speed
            };
            self.warmup = approach(
                self.warmup,
                if maximum > 0.001 { 1.0 } else { 0.0 },
                speed * delta,
            );
        } else {
            let speed = {
                let config = definition.borrow();
                let ProductionBlock::Pump(block) = &*config else {
                    unreachable!()
                };
                block.warmup_speed
            };
            self.warmup = approach(self.warmup, 0.0, speed * delta);
        }
        self.total_progress += self.warmup * delta;
        if let Some(liquid) = self.liquid_drop {
            context.dump_liquid(&mut self.base, liquid, 2.0, -1)?;
        }
        Ok(())
    }
    pub fn progress(&self, block: &Pump) -> f32 {
        Mathf::clamp(self.cons_timer / block.consume_time)
    }
    pub fn sensed_efficiency(&self, definition: &Block) -> f64 {
        if self.should_consume(definition) {
            self.base.efficiency as f64
        } else {
            0.0
        }
    }
    pub fn sensed_total_liquids(&self) -> f64 {
        match self.liquid_drop {
            Some(liquid) => self.base.liquids.as_ref().unwrap().get(liquid) as f64,
            None => 0.0,
        }
    }
}
