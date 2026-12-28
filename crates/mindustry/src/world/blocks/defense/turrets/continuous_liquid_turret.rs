// Source: core/src/mindustry/world/blocks/defense/turrets/ContinuousLiquidTurret.java
use super::continuous_turret::{ContinuousState, ContinuousTurret};
use crate::{
    ContentId,
    entities::{CombatWorld, bullet::BulletDefinition},
    world::Building,
};
use crate::world::consumers::{
    TurretLiquidAmmo,
    consume_turret_ammo::{AmmoMultipliers, ammo_multipliers},
};

#[derive(Debug)]
pub struct ContinuousLiquidTurret {
    pub continuous: ContinuousTurret,
    pub ammo_types: Vec<(ContentId, ContentId)>,
    pub ammo_multipliers: AmmoMultipliers,
    pub liquid_consumed: f32,
}
impl std::ops::Deref for ContinuousLiquidTurret {
    type Target = ContinuousTurret;
    fn deref(&self) -> &ContinuousTurret {
        &self.continuous
    }
}
impl std::ops::DerefMut for ContinuousLiquidTurret {
    fn deref_mut(&mut self) -> &mut ContinuousTurret {
        &mut self.continuous
    }
}
impl ContinuousLiquidTurret {
    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut continuous = ContinuousTurret::new(block);
        block.has_liquids = true;
        continuous.loop_sound = "loopMineBeam".into();
        continuous.shoot_sound = "none".into();
        continuous.smoke_effect = Some("none".into());
        continuous.shoot_effect = Some("none".into());
        Self {
            continuous,
            ammo_types: Vec::new(),
            ammo_multipliers: AmmoMultipliers::default(),
            liquid_consumed: 1.0 / 60.0,
        }
    }
    pub fn ammo(&mut self, ammo: impl IntoIterator<Item = (ContentId, ContentId)>) {
        self.ammo_types = ammo.into_iter().collect();
    }
    pub fn bullet(&self, liquid: ContentId) -> Option<ContentId> {
        self.ammo_types
            .iter()
            .find(|entry| entry.0 == liquid)
            .map(|entry| entry.1)
    }
    pub fn init(&mut self, block: &mut crate::world::Block, bullets: &[BulletDefinition]) {
        self.ammo_multipliers = ammo_multipliers(&self.ammo_types, bullets);
        TurretLiquidAmmo::install(block, &self.ammo_multipliers, Some(self.liquid_consumed));
        for &(_, bullet) in &self.ammo_types {
            if self.target_ground {
                block.place_overlap_range = block.place_overlap_range.max(
                    self.range + bullets[bullet as usize].range_change + self.place_overlap_margin,
                );
            }
        }
        self.continuous.init(block, bullets);
    }
    pub fn accept_liquid(&self, building: &Building, liquid: ContentId) -> bool {
        let module = building.liquids.as_ref().unwrap();
        let current = module.current();
        self.bullet(liquid).is_some()
            && (current == liquid
                || self
                    .ammo_multipliers
                    .get(&current)
                    .is_none_or(|multiplier| module.get(current) <= 1.0 / multiplier + 0.001))
    }
    pub fn ammo_fraction(&self, block: &crate::world::Block, building: &Building) -> f32 {
        building.liquids.as_ref().unwrap().current_amount() / block.liquid_capacity
    }
}

#[derive(Clone, Debug)]
pub struct ContinuousLiquidState {
    pub continuous: ContinuousState,
    pub activated: bool,
}
impl ContinuousLiquidState {
    pub fn new(block: &crate::world::Block) -> Self {
        Self {
            continuous: ContinuousState::new(block),
            activated: false,
        }
    }
    pub fn update_activation(&mut self, config: &ContinuousLiquidTurret, building: &Building) {
        let amount = building.liquids.as_ref().unwrap().current_amount();
        if amount >= config.liquid_consumed * 4.0 {
            self.activated = true;
        } else if amount < config.liquid_consumed {
            self.activated = false;
        }
    }
    pub fn has_correct_ammo(
        &self,
        config: &ContinuousLiquidTurret,
        building: &Building,
        combat: &CombatWorld,
    ) -> bool {
        self.continuous.bullets.first().is_none_or(|entry| {
            Some(combat.captured_bullet_ref(&entry.bullet).type_id)
                == config.bullet(building.liquids.as_ref().unwrap().current())
        })
    }
    pub fn has_ammo(
        &self,
        config: &ContinuousLiquidTurret,
        building: &Building,
        combat: &CombatWorld,
    ) -> bool {
        self.has_correct_ammo(config, building, combat)
            && config
                .bullet(building.liquids.as_ref().unwrap().current())
                .is_some()
            && building.liquids.as_ref().unwrap().current_amount() > 0.0
            && self.activated
    }
    pub fn should_consume(&self, is_shooting: bool) -> bool {
        is_shooting && self.activated
    }
    pub fn should_active_sound(&self, was_shooting: bool, building: &Building) -> bool {
        was_shooting && building.enabled
    }
}
