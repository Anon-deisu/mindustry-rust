// Sources: ItemTurret.init, LiquidTurret.init, ContinuousLiquidTurret.init.
use super::{Consume, Consumer, consume_item_filter, consume_liquid_filter};
use crate::{
    ContentId,
    entities::bullet::BulletDefinition,
    type_::{Item, Liquid},
    world::{Block, Building},
};
use std::{collections::BTreeMap, rc::Rc};

/// One lookup shared by each turret and its anonymous ammo filter.
pub type AmmoMultipliers = Rc<BTreeMap<ContentId, f32>>;

pub fn ammo_multipliers(
    types: &[(ContentId, ContentId)],
    bullets: &[BulletDefinition],
) -> AmmoMultipliers {
    Rc::new(
        types
            .iter()
            .map(|&(id, bullet)| (id, bullets[bullet as usize].ammo_multiplier))
            .collect(),
    )
}

pub fn refresh_ammo_filter(block: &Block, ammo: &AmmoMultipliers) {
    for reference in &block.consumers {
        match &mut *reference.borrow_mut() {
            Consumer::TurretItemAmmo(filter) => filter.ammo = ammo.clone(),
            Consumer::TurretLiquidAmmo(filter) => filter.ammo = ammo.clone(),
            _ => {}
        }
    }
}

#[derive(Debug)]
pub struct TurretItemAmmo {
    pub base: Consume,
    pub ammo: AmmoMultipliers,
}
impl TurretItemAmmo {
    pub fn install(block: &mut Block, ammo: &AmmoMultipliers) {
        block.remove_consumers(|c| matches!(c, Consumer::TurretItemAmmo(_)));
        block.add_consumer(Consumer::TurretItemAmmo(Self {
            base: Consume::default(),
            ammo: ammo.clone(),
        }));
    }
    pub fn consumes(&self, item: &Item) -> bool {
        self.ammo.contains_key(&item.id)
    }
    pub fn apply(&self, block: &mut Block, items: &[Item]) {
        consume_item_filter::apply_filter(block, items, |item| self.consumes(item));
    }
}

#[derive(Debug)]
pub struct TurretLiquidAmmo {
    pub base: Consume,
    pub ammo: AmmoMultipliers,
    pub amount: f32,
    pub continuous: bool,
}
impl TurretLiquidAmmo {
    pub fn install(block: &mut Block, ammo: &AmmoMultipliers, continuous_rate: Option<f32>) {
        block.remove_consumers(|c| matches!(c, Consumer::TurretLiquidAmmo(_)));
        block.add_consumer(Consumer::TurretLiquidAmmo(Self {
            base: Consume::default(),
            ammo: ammo.clone(),
            amount: continuous_rate.unwrap_or(1.0),
            continuous: continuous_rate.is_some(),
        }));
    }
    pub fn consumes(&self, liquid: &Liquid) -> bool {
        self.ammo.contains_key(&liquid.id)
    }
    pub fn apply(&self, block: &mut Block, liquids: &[Liquid]) {
        consume_liquid_filter::apply_filter(block, liquids, |liquid| self.consumes(liquid));
    }
    pub fn multiplier(&self, build: &Building) -> f32 {
        if self.continuous {
            let current = build.liquids.as_ref().unwrap().current();
            self.ammo.get(&current).map_or(1.0, |mult| 1.0 / mult)
        } else {
            self.base.multiplier.get(build)
        }
    }
    pub fn efficiency(&self, build: &Building, delta: f32, liquids: &[Liquid]) -> f32 {
        consume_liquid_filter::filter_efficiency_with_multiplier(
            self.amount,
            build,
            delta,
            liquids,
            |liquid| self.consumes(liquid),
            self.multiplier(build),
        )
    }
    pub fn update(&self, build: &mut Building, delta: f32, liquids: &[Liquid]) {
        // A normal LiquidTurret spends its ammunition in useAmmo(), not every update.
        if self.continuous {
            let multiplier = self.multiplier(build);
            consume_liquid_filter::update_filter_with_multiplier(
                self.amount,
                build,
                delta,
                liquids,
                |liquid| self.consumes(liquid),
                multiplier,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::graphics::Color,
        entities::bullet::BasicBulletType,
        world::{
            blocks::defense::turrets::{ContinuousLiquidTurret, ItemTurret, LiquidTurret},
            consumers::{ConsumerContext, ConsumptionState},
        },
    };

    fn ammo() -> [BulletDefinition; 1] {
        let mut bullet = BasicBulletType::new(2.0, 3.0);
        bullet.ammo_multiplier = 2.0;
        [bullet.into()]
    }

    #[test]
    fn item_filter_checks_magazine_not_building_inventory_and_can_be_removed() {
        let items = [
            Item::new(0, "copper", Color::WHITE),
            Item::new(1, "lead", Color::WHITE),
        ];
        let mut block = Block::new(1, "item-turret");
        let mut config = ItemTurret::new(&mut block);
        config.ammo_types = vec![(1, 0)];
        config.init(&mut block, &ammo());
        block.init_consumers(&items, &[]);
        assert_eq!(block.item_filter, [false, true]);
        let mut building = Building::new(&block, 1, (2, 0), 0);
        let content = ConsumerContext {
            items: &items,
            liquids: &[],
        };
        let mut state = ConsumptionState::base(&building);
        building.items.as_mut().unwrap().add(1, 1);
        let pass = building.update_consumption(&block, 1.0, state, content);
        assert!(pass.is_none());
        assert_eq!(building.efficiency, 0.0);
        assert!(!building.should_consume_power);
        state.turret_ammo_ready = true;
        building.items.as_mut().unwrap().remove(1, 1);
        let pass = building.update_consumption(&block, 1.0, state, content);
        assert!(pass.is_none());
        assert_eq!(building.efficiency, 1.0);

        block.remove_consumers(Consumer::is_item_filter);
        block.reinitialize_consumers(&items, &[]);
        assert_eq!(block.item_filter, [false, false]);
        state.turret_ammo_ready = false;
        let pass = building.update_consumption(&block, 1.0, state, content);
        assert!(pass.is_none());
        assert_eq!(building.efficiency, 1.0);
    }

    #[test]
    fn liquid_filter_spends_only_continuous_ammo_per_tick_at_the_bullet_rate() {
        let liquids = [
            Liquid::new(0, "water", Color::WHITE),
            Liquid::new(1, "slag", Color::WHITE),
        ];
        let content = ConsumerContext {
            items: &[],
            liquids: &liquids,
        };
        for continuous in [false, true] {
            let mut block = Block::new(1, "liquid-turret");
            if continuous {
                let mut turret = ContinuousLiquidTurret::new(&mut block);
                turret.liquid_consumed = 0.5;
                turret.ammo_types = vec![(1, 0)];
                turret.init(&mut block, &ammo());
            } else {
                let mut turret = LiquidTurret::new(&mut block);
                turret.ammo_types = vec![(1, 0)];
                turret.init(&mut block, &ammo());
            }
            block.init_consumers(&[], &liquids);
            assert_eq!(block.liquid_filter, [false, true]);
            let mut building = Building::new(&block, 1, (0, 2), 0);
            let state = ConsumptionState::base(&building);
            building.liquids.as_mut().unwrap().add(1, 0.5);
            let pass = building.update_consumption(&block, 1.0, state, content);
            assert!(pass.is_none());
            assert_eq!(building.efficiency, if continuous { 1.0 } else { 0.5 });
            assert_eq!(
                building.liquids.as_ref().unwrap().current_amount(),
                if continuous { 0.25 } else { 0.5 }
            );
        }
    }
}
