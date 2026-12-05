// Source: core/src/mindustry/world/blocks/defense projector runtime contexts
use super::{
    force_projector::{ForceContext, ShieldBulletSnapshot},
    mend_projector::MendContext,
    overdrive_projector::OverdriveContext,
    runtime::{DefenseBlock, DefenseEvent},
};
use crate::{
    EntityId, TeamId,
    arc::{graphics::Color, math::Mathf},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld},
    world::{Building, Definition, consumers::{ConsumerContext, ConsumptionState}},
};
pub(super) struct ForceRuntimeContext<'a, 'b, 'frame, 'services> {
    pub(super) common: &'a mut RuntimeContext<'b, 'frame, 'services>,
    pub(super) combat: &'a mut CombatWorld,
    pub(super) units: &'a mut UnitWorld,
    pub(super) config: &'a Definition<DefenseBlock>,
    pub(super) delta: f32,
}
impl ForceContext for ForceRuntimeContext<'_, '_, '_, '_> {
    fn phase_valid(&self, building: &Building) -> bool {
        self.config.with_force(|config| config.item_consumer.as_ref().is_some_and(|consumer| {
            consumer.efficiency(
                building,
                self.delta,
                ConsumptionState::base(building),
                ConsumerContext {
                    items: &self.common.world.items,
                    liquids: &self.common.world.liquids,
                },
            ) > 0.0
        }))
    }
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool {
        building.timer(timer as usize, interval, self.common.world.time)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.common.world.resolve_block(&building.block),
            ConsumerContext {
                items: &self.common.world.items,
                liquids: &self.common.world.liquids,
            },
        );
    }
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.common.world.rng, chance, delta)
    }
    fn reactor_smoke(&mut self, building: &Building) {
        let x = building.x + self.common.world.rng.range(4.0);
        let y = building.y + self.common.world.rng.range(4.0);
        self.common.events.push(DefenseEvent::ReactorSmoke { x, y });
    }
    fn update_coolant(&mut self, building: &mut Building) -> Option<f32> {
        self.config.with_force(|config| {
            let coolant = config.coolant_consumer.as_ref()?;
            if coolant.efficiency(building, self.delta, &self.common.world.liquids) <= 0.0 {
                return None;
            }
            coolant.update(building, self.delta, &self.common.world.liquids);
            let liquid = building.liquids.as_ref().unwrap().current();
            Some(self.common.world.liquids[liquid as usize].heat_capacity)
        })
    }
    fn shield_break(&mut self, building: &Building, radius: f32) {
        self.common.events.push(DefenseEvent::ShieldBreak {
            x: building.x,
            y: building.y,
            radius,
            team: building.team,
            block: building.block.clone(),
        });
        self.common.events.push(DefenseEvent::Sound {
            name: "shieldBreak".into(),
            x: building.x,
            y: building.y,
            pitch: 1.0,
            volume: 1.0,
        });
    }
    fn force_projector_break_trigger(&mut self) {
        self.common.events.push(DefenseEvent::ForceProjectorBreak);
    }
    fn default_team(&self) -> TeamId {
        self.common.world.default_team
    }
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityId> {
        self.combat
            .intersect_bullets(crate::arc::math::Rect::new(x, y, width, height))
    }
    fn bullet(&self, id: EntityId) -> ShieldBulletSnapshot {
        let bullet = self.combat.bullet_ref(id);
        let definition = &self.combat.bullet_types[bullet.type_id as usize];
        ShieldBulletSnapshot {
            x: bullet.x,
            y: bullet.y,
            team: bullet.team,
            absorbable: definition.absorbable,
            absorbed: bullet.absorbed,
            shield_damage: definition.shield_damage(bullet),
        }
    }
    fn absorb_bullet(&mut self, id: EntityId) -> std::io::Result<ShieldBulletSnapshot> {
        self.combat.absorb_with_units(
            id,
            self.common.world,
            &mut crate::entities::UnitCombatAccess::new(self.units),
            self.common.frame,
        )?;
        Ok(self.bullet(id))
    }
    fn absorbed_bullet(&mut self, bullet: ShieldBulletSnapshot, hit_sound_volume: f32) {
        self.common.events.push(DefenseEvent::Sound {
            name: "shieldHit".into(),
            x: bullet.x,
            y: bullet.y,
            pitch: 1.0 + self.common.world.rng.range(0.1),
            volume: hit_sound_volume,
        });
        self.common.events.push(DefenseEvent::Absorb {
            name: self.config.with_force(|config| config.absorb_effect.clone()),
            x: bullet.x,
            y: bullet.y,
        });
    }
    fn absorb_explosion_effect(&mut self, x: f32, y: f32) {
        self.common.events.push(DefenseEvent::Absorb {
            name: self.config.with_force(|config| config.absorb_effect.clone()),
            x,
            y,
        });
    }
    fn force_shrink(&mut self, building: &Building, radius: f32) {
        self.common.events.push(DefenseEvent::ForceShrink {
            name: self.config.with_force(|config| config.force_shrink_effect.clone()),
            x: building.x,
            y: building.y,
            radius,
            team: building.team,
        });
    }
}

pub(super) struct RuntimeContext<'a, 'frame, 'services> {
    pub(super) world: &'a mut World,
    pub(super) frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub(super) events: &'a mut Vec<DefenseEvent>,
}
impl MendContext for RuntimeContext<'_, '_, '_> {
    fn time(&self) -> f32 {
        self.world.time
    }
    fn check_suppression(&mut self, building: &Building) -> bool {
        building.is_heal_suppressed(
            self.world.resolve_block(&building.block).suppressable,
            self.world.time,
        )
    }
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool {
        building.timer(timer as usize, interval, self.world.time)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.world.resolve_block(&building.block),
            ConsumerContext {
                items: &self.world.items,
                liquids: &self.world.liquids,
            },
        );
    }
    fn nearby_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId> {
        self.world.block_indexer.each_block_with(
            self.world,
            Some(building.team),
            building.x,
            building.y,
            range,
            Some(building),
            |_| true,
        )
    }
    fn building(&self, id: EntityId) -> &Building {
        &self.world.buildings[&id]
    }
    fn is_heal_suppressed(&self, id: EntityId) -> bool {
        let building = &self.world.buildings[&id];
        building.is_heal_suppressed(
            self.world.resolve_block(&building.block).suppressable,
            self.world.time,
        )
    }
    fn heal(&mut self, id: EntityId, amount: f32) {
        let building = self.world.buildings.get_mut(&id).unwrap();
        building.heal(amount);
        self.world.block_indexer.notify_health_changed(building);
    }
    fn health_changed(&mut self, building: &Building) {
        self.world.block_indexer.notify_health_changed(building);
    }
    fn recently_healed(&mut self, id: EntityId) {
        self.world.buildings.get_mut(&id).unwrap().last_heal_time = self.world.time;
    }
    fn heal_effect(&mut self, id: EntityId, color: Color) {
        self.events.push(DefenseEvent::Heal {
            building: id,
            color,
        });
    }
    fn mend_sound(&mut self, building: &Building, volume: f32) {
        self.events.push(DefenseEvent::HealWave {
            x: building.x,
            y: building.y,
            pitch: 1.0 + self.world.rng.range(0.1),
            volume,
        });
    }
}
impl OverdriveContext for RuntimeContext<'_, '_, '_> {
    fn nearby_overdrivable_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId> {
        self.world.block_indexer.each_block_with(
            self.world,
            Some(building.team),
            building.x,
            building.y,
            range,
            Some(building),
            |other| self.world.resolve_block(&other.block).can_overdrive,
        )
    }
    fn apply_boost(&mut self, id: EntityId, intensity: f32, duration: f32) {
        self.world
            .buildings
            .get_mut(&id)
            .unwrap()
            .apply_boost(intensity, duration, true);
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.world.resolve_block(&building.block),
            ConsumerContext {
                items: &self.world.items,
                liquids: &self.world.liquids,
            },
        );
    }
}

