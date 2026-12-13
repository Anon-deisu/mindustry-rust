// Source: core/src/mindustry/world/blocks/defense projector runtime contexts
use crate::ai::block_indexer::BuildingIndexContext;
use super::{
    force_projector::{ForceBuild, ForceContext, ShieldBulletSnapshot},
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
    pub(super) config: &'a Definition<DefenseBlock>,
    pub(super) delta: f32,
}
impl ForceContext for ForceRuntimeContext<'_, '_, '_, '_> {
    fn phase_valid(&self, building: &Building) -> bool {
        let consumer = self.config.with_force(|config| config.item_consumer.clone());
        consumer.is_some_and(|consumer| {
            consumer.efficiency(
                building,
                self.delta,
                ConsumptionState::base(building),
                ConsumerContext {
                    items: &self.common.world.items,
                    liquids: &self.common.world.liquids,
                },
            ) > 0.0
        })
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
        self.common.frame.emit_plain_effect(
            &self.common.world.timers, "reactorsmoke", x, y, 0.0, Color::WHITE,
        );
    }
    fn update_coolant(&mut self, building: &mut Building) -> Option<f32> {
        let coolant = self.config.with_force(|config| config.coolant_consumer.clone())?;
        let efficiency = coolant.efficiency(
            building,
            self.delta,
            ConsumptionState::base(building),
            ConsumerContext {
                items: &self.common.world.items,
                liquids: &self.common.world.liquids,
            },
        );
        if efficiency > 0.0 {
            // efficiency may synchronously change the outer coolantConsumer.
            // The source reads that field again for its update call.
            let coolant = self.config.with_force(|config| config.coolant_consumer.clone()).unwrap();
            coolant.update(building, self.delta, ConsumerContext {
                items: &self.common.world.items,
                liquids: &self.common.world.liquids,
            });
            let liquid = building.liquids.as_ref().unwrap().current();
            Some(self.common.world.liquids.resolve(liquid).heat_capacity)
        } else {
            None
        }
    }
    fn shield_break(&mut self, building: &Building, radius: f32) {
        let effect = self.config.with_force(|config| config.shield_break_effect.clone());
        self.common.frame.emit_effect_data(
            &self.common.world.timers,
            &effect,
            building.x,
            building.y,
            radius,
            crate::game::Team::get(building.team as i32).color,
            Some(std::rc::Rc::new(crate::entities::effect::BlockEffectData {
                block: building.block.clone(),
            })),
            None,
            None,
        );
        let sound = self.config.with_force(|config| config.break_sound.clone());
        self.common.frame.services.sound_at(
            &mut self.common.world.rng, &sound, building.x, building.y, 1.0, 1.0,
        );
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
        }
    }
    fn absorb_bullet(&mut self, id: EntityId, force: &mut ForceBuild) -> std::io::Result<crate::entities::entity_pool::EntityHandle> {
        let reference = self.combat.bullet_ref(id).identity.clone();
        self.common.frame.with_force_state(
            force.base.reference.clone(),
            &force.broken,
            &force.phase_heat,
            &force.radscl,
            |frame| self.combat.absorb_with_building(
                id,
                self.common.world,
                &mut crate::entities::UnitCombatAccess::new(self.common.units),
                &mut force.base,
                frame,
            ),
        )?;
        Ok(reference)
    }
    fn absorbed_bullet(&mut self, reference: &crate::entities::entity_pool::EntityHandle, hit_sound_volume: f32) {
        let bullet = self.combat.captured_bullet_ref(reference);
        let (x, y) = (bullet.x, bullet.y);
        let pitch = 1.0 + self.common.world.rng.range(0.1);
        let sound = self.config.with_force(|config| config.hit_sound.clone());
        self.common.frame.services.sound_at(
            &mut self.common.world.rng, &sound, x, y, pitch, hit_sound_volume,
        );
        let effect = self.config.with_force(|config| config.absorb_effect.clone());
        let bullet = self.combat.captured_bullet_ref(reference);
        self.common.frame.emit_plain_effect(
            &self.common.world.timers, &effect, bullet.x, bullet.y, 0.0, Color::WHITE,
        );
    }
    fn absorbed_bullet_damage(&self, reference: &crate::entities::entity_pool::EntityHandle) -> f32 {
        let bullet = self.combat.captured_bullet_ref(reference);
        self.combat.bullet_types[bullet.type_id as usize].shield_damage(bullet)
    }
    fn absorb_explosion_effect(&mut self, x: f32, y: f32) {
        let effect = self.config.with_force(|config| config.absorb_effect.clone());
        self.common.frame.emit_plain_effect(
            &self.common.world.timers, &effect, x, y, 0.0, Color::WHITE,
        );
    }
    fn force_shrink(&mut self, building: &Building, radius: f32) {
        let effect = self.config.with_force(|config| config.force_shrink_effect.clone());
        self.common.frame.emit_plain_effect(
            &self.common.world.timers,
            &effect,
            building.x,
            building.y,
            radius,
            crate::game::Team::get(building.team as i32).color,
        );
    }
}

pub(super) struct RuntimeContext<'a, 'frame, 'services> {
    pub(super) world: &'a mut World,
    pub(super) units: &'a mut UnitWorld,
    pub(super) frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub(super) events: &'a mut Vec<DefenseEvent>,
}
impl MendContext for RuntimeContext<'_, '_, '_> {
    fn time(&self) -> f32 {
        self.world.time
    }
    fn check_suppression(&mut self, building: &Building, delta: f32) -> bool {
        let block = self.world.resolve_block(&building.block);
        if !building.is_heal_suppressed(block.suppressable, self.world.time) {
            return false;
        }
        let margin = block.size as f32 * 8.0 / 2.0 - 1.0;
        if Mathf::chance_delta(&mut self.world.rng, 0.03, delta) {
            let x = building.x + self.world.rng.range(margin);
            let y = building.y + self.world.rng.range(margin);
            self.frame.emit_plain_effect(
                &self.world.timers,
                "regenSuppressParticle",
                x,
                y,
                0.0,
                building.suppress_color,
            );
        }
        true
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
            &BuildingIndexContext::new(self.world, self.units).with_detached(&[building], &[], &[]),
            Some(building.team),
            building.x,
            building.y,
            range,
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
    fn heal_effect(&mut self, owner: &Building, id: EntityId, color: Color) {
        let building = if id == owner.id { owner } else { &self.world.buildings[&id] };
        self.frame.emit_effect_data(
            &self.world.timers,
            "healBlockFull",
            building.x,
            building.y,
            self.world.resolve_block(&building.block).size as f32,
            color,
            Some(std::rc::Rc::new(crate::entities::effect::BlockEffectData {
                block: building.block.clone(),
            })),
            None,
            None,
        );
    }
    fn mend_sound(&mut self, building: &Building, sound: &str, volume: f32) {
        let pitch = 1.0 + self.world.rng.range(0.1);
        self.frame.services.sound_at(
            &mut self.world.rng, sound, building.x, building.y, pitch, volume,
        );
    }
}
impl OverdriveContext for RuntimeContext<'_, '_, '_> {
    fn nearby_overdrivable_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId> {
        self.world.block_indexer.each_block_with(
            self.world,
            &BuildingIndexContext::new(self.world, self.units).with_detached(&[building], &[], &[]),
            Some(building.team),
            building.x,
            building.y,
            range,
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

