// Source: core/src/mindustry/world/blocks/defense/BaseShield.java
// Source: core/src/mindustry/world/blocks/defense/ShockMine.java
// Source: core/src/mindustry/world/blocks/defense/ShockwaveTower.java
// Source: core/src/mindustry/world/blocks/defense/Radar.java
// Source: core/src/mindustry/world/blocks/defense/RegenProjector.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::{
    base_shield::{BaseShieldContext, BaseShieldUnit},
    block_unit_world::BlockUnitWorldContext,
    force_projector::ShieldBulletSnapshot,
    radar::RadarContext,
    regen_projector::{RegenContext, RegenTarget},
    shock_mine::ShockMineContext,
    shockwave_tower::{ShockwaveBullet, ShockwaveContext},
    target_dummy::TargetDummyContext,
};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rect},
    },
    entities::{
        BulletSpawn, Unit, UnitCombatAccess, combat_world::CombatEvent, entity_pool::EntityHandle,
        unit_ref::UnitRef,
    },
    game::{Team, event_type::Trigger},
    world::{Building, BuildingRef, consumers::ConsumerContext},
};

/// All references point at the application's authoritative stores. The active Building is
/// explicitly supplied by each leaf operation, so self-healing never requires a copied body.
pub struct LeafRuntimeContext<'a, 'b, 'frame, 'services> {
    pub core: &'a mut BlockUnitWorldContext<'b, 'frame, 'services>,
    pub detached_unit: Option<&'a mut Unit>,
    pub delta: f32,
}

/// UnitComp.update's unitOn callback keeps its actual updating Unit detached.
pub struct ShockMineOwnerContext<'a, 'units, 'frame, 'services> {
    pub world: &'a mut crate::core::World,
    pub combat: &'a mut crate::entities::CombatWorld,
    pub units: &'a mut UnitCombatAccess<'units>,
    pub frame: &'a mut crate::core::runtime_context::UnitFrameContext<'frame, 'services>,
    pub owner: &'a mut Unit,
}
impl ShockMineContext for ShockMineOwnerContext<'_, '_, '_, '_> {
    fn time(&self) -> f32 {
        self.world.time
    }
    fn random(&mut self, maximum: f32) -> f32 {
        self.world.rng.random_max(maximum)
    }
    fn ground_lightning(
        &mut self,
        building: &mut Building,
        color: Color,
        damage: f32,
        rotation: f32,
        length: i32,
    ) -> std::io::Result<()> {
        let bullet_type = self.combat.special_bullets.unwrap().damage_lightning_ground;
        self.combat.create_lightning_type_with_detached(
            self.world,
            self.units,
            bullet_type,
            building.team,
            color,
            damage,
            building.x,
            building.y,
            rotation,
            length,
            Some(self.owner),
            Some(building),
            self.frame,
        )
    }
    fn create_bullet(
        &mut self,
        building: &mut Building,
        bullet: ContentId,
        rotation: f32,
    ) -> std::io::Result<()> {
        let mut spawn = BulletSpawn::new(bullet, building.team, building.x, building.y, rotation);
        spawn.owner = Some(building.id);
        spawn.owner_building = Some(building.object_ref());
        spawn.damage_multiplier = self.frame.state.rules.block_damage(building.team);
        self.combat.create_with_detached(
            self.world,
            spawn,
            self.units,
            Some(self.owner),
            Some(building),
            self.frame,
        )?;
        Ok(())
    }
    fn damage_building(&mut self, building: &mut Building, damage: f32) -> std::io::Result<()> {
        let reference = building.object_ref();
        super::block_unit_world::damage_building_direct_ref(
            self.world,
            self.combat,
            self.units,
            self.frame,
            &reference,
            damage,
            Some(self.owner),
            Some(building),
        )
    }
}

impl TargetDummyContext for LeafRuntimeContext<'_, '_, '_, '_> {
    fn client(&self) -> bool {
        self.core.frame.services.net.client()
    }
    fn time(&self) -> f32 {
        self.core.world.time
    }
    fn unit(&self, reference: &UnitRef) -> &Unit {
        self.core
            .units
            .resolve_ref(self.core.world, reference, None)
    }
    fn unit_mut(&mut self, reference: &UnitRef) -> &mut Unit {
        self.core
            .units
            .resolve_ref_mut(self.core.world, reference, None)
    }
    fn unit_by_id(&self, id: EntityId) -> Option<UnitRef> {
        self.core.units.unit_ref(id)
    }
    fn spawn_unit(
        &mut self,
        unit_type: ContentId,
        building: &Building,
    ) -> std::io::Result<UnitRef> {
        let mut detached = self.core.units.create_detached(
            unit_type,
            building.team,
            &self.core.frame.state.rules,
            self.core.world,
        )?;
        let unit = &mut detached.unit;
        if unit.entity_kind == crate::type_::UnitEntityKind::TargetDummy {
            unit.target_dummy_building = Some(building.object_ref());
        }
        unit.x = building.x;
        unit.y = building.y;
        unit.rotation = 90.0;
        let reference = unit.unit_ref();
        self.core.units.add_detached(
            detached,
            &mut crate::entities::unit_creation::UnitCreateContext {
                world: self.core.world,
                frame: self.core.frame,
            },
        )?;
        Ok(reference)
    }
    fn unit_tether_spawned(&mut self, building: &Building, unit: EntityId) -> std::io::Result<()> {
        crate::world::blocks::units::CargoRuntime::call_unit_tether_block_spawned_with_detached(
            self.core.world,
            self.core.frame,
            Some(building.tile),
            unit,
            Some(building),
        )
    }
    fn update_boosting(&mut self, reference: &UnitRef, boosting: bool) {
        self.core.units.update_boosting_ref(
            self.core.world,
            reference,
            boosting,
            false,
            self.delta,
        );
    }
    fn move_unit(&mut self, reference: &UnitRef, dx: f32, dy: f32) {
        let definition = self.core.units.unit_type_ref(
            self.core
                .units
                .resolve_ref(self.core.world, reference, None)
                .type_id,
        );
        self.core
            .units
            .with_unit_ref_mut(self.core.world, reference, |unit, world| {
                unit.move_by(&definition, world, dx, dy)
            });
    }
    fn look_at(&mut self, reference: &UnitRef, angle: f32) {
        let definition = self.core.units.unit_type_ref(
            self.core
                .units
                .resolve_ref(self.core.world, reference, None)
                .type_id,
        );
        self.core
            .units
            .resolve_ref_mut(self.core.world, reference, None)
            .look_at(angle, &definition, self.delta);
    }
    fn spawn_effect(&mut self, building: &Building) {
        self.core.frame.emit_position_effect(
            self.core.world,
            "spawn",
            building.x,
            building.y,
            0.0,
            Color::WHITE,
        );
    }
}

impl LeafRuntimeContext<'_, '_, '_, '_> {
    fn visual_effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, color: Color) {
        self.core
            .frame
            .emit_plain_effect(&self.core.world.timers, name, x, y, rotation, color);
    }
    pub fn check_suppression(&mut self, building: &Building) -> bool {
        check_suppression(self.core.world, self.core.frame, building, self.delta)
    }
}

pub(super) fn check_suppression(
    world: &mut crate::core::World,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    building: &Building,
    delta: f32,
) -> bool {
    let block = world.resolve_block(&building.block);
    if !building.is_heal_suppressed(block.suppressable, world.time) {
        return false;
    }
    let margin = block.size as f32 * 4.0 - 1.0;
    if Mathf::chance_delta(&mut world.rng, 0.03, delta) {
        let x = building.x + world.rng.range(margin);
        let y = building.y + world.rng.range(margin);
        frame.emit_plain_effect(
            &world.timers,
            "regenSuppressParticle",
            x,
            y,
            0.0,
            building.suppress_color,
        );
    }
    true
}

impl BaseShieldContext for LeafRuntimeContext<'_, '_, '_, '_> {
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityId> {
        self.core
            .combat
            .intersect_bullets(Rect::new(x, y, width, height))
    }
    fn bullet(&self, id: EntityId) -> ShieldBulletSnapshot {
        let bullet = self.core.combat.bullet_ref(id);
        let definition = &self.core.combat.bullet_types[bullet.type_id as usize];
        ShieldBulletSnapshot {
            x: bullet.x,
            y: bullet.y,
            team: bullet.team,
            absorbable: definition.absorbable,
            absorbed: bullet.absorbed,
        }
    }
    fn absorb_bullet(&mut self, id: EntityId) -> std::io::Result<()> {
        let mut access = UnitCombatAccess::new(self.core.units);
        if let Some(holder) = self.detached_unit.as_deref_mut() {
            self.core.combat.absorb_with_owner(
                id, self.core.world, &mut access, holder, self.core.frame,
            )
        } else {
            self.core.combat.absorb_with_units(
                id, self.core.world, &mut access, self.core.frame,
            )
        }
    }
    fn nearby_enemies(&self, team: TeamId, x: f32, y: f32, range: f32) -> Vec<UnitRef> {
        self.core.units.enemy_units_in_rect(
            self.core.world,
            team,
            Rect::new(x - range, y - range, range * 2.0, range * 2.0),
            self.detached_unit.as_deref(),
        )
    }
    fn unit(&self, reference: &UnitRef) -> BaseShieldUnit {
        let unit = self
            .core
            .units
            .resolve_ref(self.core.world, reference, self.detached_unit.as_deref());
        BaseShieldUnit {
            x: unit.x,
            y: unit.y,
            hit_size: unit.hit_size,
        }
    }
    fn kill_unit(&mut self, reference: &UnitRef) -> std::io::Result<()> {
        UnitCombatAccess::new(self.core.units).kill_ref(
            self.core.world,
            self.core.combat,
            self.core.frame,
            reference,
            self.detached_unit.as_deref_mut(),
        )
    }
    fn repel_unit(&mut self, reference: &UnitRef, dx: f32, dy: f32) {
        let definition = self.core.units.unit_type_ref(
            self.core
                .units
                .resolve_ref(self.core.world, reference, self.detached_unit.as_deref())
                .type_id,
        );
        let repel = |unit: &mut Unit, world: &mut crate::core::World| {
            unit.vel.set_zero();
            unit.move_by(&definition, world, dx, dy);
        };
        if let Some(holder) = self.detached_unit.as_deref_mut().filter(|u| u.reference == *reference) {
            repel(holder, self.core.world);
        } else {
            self.core.units.with_unit_ref_mut(self.core.world, reference, repel);
        }
    }
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.core.world.rng, chance, delta)
    }
    fn circle_spark(&mut self, reference: &UnitRef, team: TeamId) {
        let unit = self
            .core
            .units
            .resolve_ref(self.core.world, reference, self.detached_unit.as_deref());
        let (x, y) = (unit.x, unit.y);
        self.visual_effect("circleColorSpark", x, y, 0.0, Team::get(team as i32).color);
    }
}

impl ShockMineContext for LeafRuntimeContext<'_, '_, '_, '_> {
    fn time(&self) -> f32 {
        self.core.world.time
    }
    fn random(&mut self, maximum: f32) -> f32 {
        self.core.world.rng.random_max(maximum)
    }
    fn ground_lightning(
        &mut self,
        building: &mut Building,
        color: Color,
        damage: f32,
        rotation: f32,
        length: i32,
    ) -> std::io::Result<()> {
        let bullet_type = self
            .core
            .combat
            .special_bullets
            .unwrap()
            .damage_lightning_ground;
        self.core.combat.create_lightning_type_with_detached(
            self.core.world,
            &mut UnitCombatAccess::new(self.core.units),
            bullet_type,
            building.team,
            color,
            damage,
            building.x,
            building.y,
            rotation,
            length,
            None,
            Some(building),
            self.core.frame,
        )
    }
    fn create_bullet(
        &mut self,
        building: &mut Building,
        bullet: ContentId,
        rotation: f32,
    ) -> std::io::Result<()> {
        let mut spawn = BulletSpawn::new(bullet, building.team, building.x, building.y, rotation);
        spawn.owner = Some(building.id);
        spawn.owner_building = Some(building.object_ref());
        spawn.damage_multiplier = self.core.frame.state.rules.block_damage(building.team);
        self.core.combat.create_with_building(
            self.core.world,
            spawn,
            &mut UnitCombatAccess::new(self.core.units),
            building,
            self.core.frame,
        )?;
        Ok(())
    }
    fn damage_building(&mut self, building: &mut Building, damage: f32) -> std::io::Result<()> {
        self.core.damage_detached_building(building, damage)
    }
}

impl ShockwaveContext for LeafRuntimeContext<'_, '_, '_, '_> {
    fn time(&self) -> f32 {
        self.core.world.time
    }
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<ShockwaveBullet> {
        self.core
            .combat
            .intersect_bullets(Rect::new(x, y, width, height))
            .into_iter()
            .map(|id| {
                let bullet = self.core.combat.bullet_ref(id);
                ShockwaveBullet {
                    reference: bullet.identity.clone(),
                    team: bullet.team,
                    x: bullet.x,
                    y: bullet.y,
                    damage: bullet.damage,
                    hittable: self.core.combat.bullet_types[bullet.type_id as usize].hittable,
                }
            })
            .collect()
    }
    fn bullet(&self, reference: &EntityHandle) -> ShockwaveBullet {
        let bullet = self.core.combat.captured_bullet_ref(reference);
        ShockwaveBullet {
            reference: reference.clone(),
            team: bullet.team,
            x: bullet.x,
            y: bullet.y,
            damage: bullet.damage,
            hittable: self.core.combat.bullet_types[bullet.type_id as usize].hittable,
        }
    }
    fn set_bullet_damage(&mut self, reference: &EntityHandle, damage: f32) {
        self.core.combat.captured_bullet_mut(reference).damage = damage;
    }
    fn remove_bullet(
        &mut self,
        reference: &EntityHandle,
        source: &mut Building,
    ) -> std::io::Result<()> {
        self.core.combat.remove_captured_bullet_detached(
            self.core.world,
            reference,
            UnitCombatAccess::new(self.core.units),
            self.core.frame,
            self.detached_unit.as_deref_mut(),
            Some(source),
        )
    }
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, color: Color) {
        self.visual_effect(name, x, y, rotation, color);
    }
    fn random_range(&mut self, range: f32) -> f32 {
        self.core.world.rng.range(range)
    }
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32) {
        self.core.combat.events.push(CombatEvent::Sound {
            name: name.into(),
            x,
            y,
            pitch,
            volume,
        });
    }
    fn shake(&mut self, building: &Building, amount: f32) {
        self.core.combat.events.push(CombatEvent::Shake {
            x: building.x,
            y: building.y,
            intensity: amount,
            duration: amount,
        });
    }
    fn default_team(&self) -> TeamId {
        self.core.frame.state.rules.default_team
    }
    fn use_trigger(&mut self, source: &mut Building) -> std::io::Result<()> {
        self.core.frame.fire_trigger_with_detached(
            self.core.world,
            self.core.units,
            Trigger::ShockwaveTowerUse,
            self.detached_unit.as_deref_mut(),
            Some(source),
        )
    }
}

impl RadarContext for LeafRuntimeContext<'_, '_, '_, '_> {
    fn block_fog_radius(&self, building: &Building) -> i32 {
        self.core.world.resolve_block(&building.block).fog_radius
    }
    fn force_fog_update(&mut self, building: &Building, radius: f32) {
        self.core.frame.force_fog_update(building, radius);
    }
}

impl RegenContext for LeafRuntimeContext<'_, '_, '_, '_> {
    fn tile_changes(&self) -> i32 {
        self.core.world.tile_changes
    }
    fn update_id(&self) -> i64 {
        self.core.frame.state.update_id
    }
    fn targets(&self, building: &Building, side: f32) -> Vec<BuildingRef> {
        self.core
            .world
            .block_indexer
            .each_block_rect_with(
                self.core.world,
                building.team,
                Rect::new(building.x - side / 2.0, building.y - side / 2.0, side, side),
                Some(building),
                |_| true,
            )
            .into_iter()
            .map(|id| {
                if id == building.id {
                    building.object_ref()
                } else {
                    self.core.world.buildings[&id].object_ref()
                }
            })
            .collect()
    }
    fn target(&self, reference: &BuildingRef, source: &Building) -> RegenTarget {
        let building =
            self.core
                .world
                .resolve_building_ref(self.core.units, reference, Some(source));
        let block = self.core.world.resolve_block(&building.block);
        RegenTarget {
            pos: building.pos(),
            x: building.x,
            y: building.y,
            health: building.health,
            max_health: building.max_health,
            block_health: block.health as f32,
            block_size: block.size,
            heal_suppressed: building.is_heal_suppressed(block.suppressable, self.core.world.time),
        }
    }
    fn check_suppression(&mut self, building: &Building) -> bool {
        LeafRuntimeContext::check_suppression(self, building)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.core.world.resolve_block(&building.block),
            ConsumerContext {
                items: &self.core.world.items,
                liquids: &self.core.world.liquids,
            },
        );
    }
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.core.world.rng, chance, delta)
    }
    fn random_range(&mut self, amount: f32) -> f32 {
        self.core.world.rng.range(amount)
    }
    fn effect(&mut self, effect: &str, x: f32, y: f32) {
        self.visual_effect(effect, x, y, 0.0, Color::WHITE);
    }
    fn heal_at(
        &mut self,
        pos: TilePosition,
        amount: f32,
        source: &mut Building,
    ) -> std::io::Result<()> {
        // Source world.build(pos) resolves the actual tile occupant, including an active detached self.
        let Some(reference) = self
            .core
            .world
            .tile_at(pos)
            .and_then(|tile| tile.build.clone())
        else {
            return Ok(());
        };
        super::block_unit_world::heal_building_ref(
            self.core.world,
            self.core.combat,
            &mut UnitCombatAccess::new(self.core.units),
            self.core.frame,
            &reference,
            amount,
            self.detached_unit.as_deref_mut(),
            Some(source),
        )?;
        let time = self.core.world.time;
        self.core
            .world
            .resolve_building_ref_mut(self.core.units, &reference, Some(source))
            .last_heal_time = time;
        Ok(())
    }
}
