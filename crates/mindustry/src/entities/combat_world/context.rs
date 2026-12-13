// Source: core/src/mindustry/entities/bullet/BulletType.java
use crate::ai::block_indexer::BuildingIndexContext;
// Source: core/src/mindustry/entities/Damage.java
use super::*;

pub(super) struct CombatContext<'a, 'u, 'frame, 'services> {
    pub(super) combat: &'a mut CombatWorld,
    pub(super) world: &'a mut World,
    hit_buildings: std::cell::RefCell<BTreeMap<EntityId, crate::world::BuildingRef>>,
    pub(super) hit_units:
        std::cell::RefCell<BTreeMap<EntityId, crate::entities::unit_ref::UnitRef>>,
    pub(super) units: crate::entities::UnitCombatAccess<'u>,
    pub(super) frame: &'a mut crate::core::runtime_context::UnitFrameContext<'frame, 'services>,
    pub(super) detached: Option<&'u mut crate::entities::Unit>,
    pub(super) detached_building: Option<&'u mut Building>,
}
impl<'a, 'u, 'frame, 'services> CombatContext<'a, 'u, 'frame, 'services> {
    pub(super) fn new(
        combat: &'a mut CombatWorld,
        world: &'a mut World,
        units: crate::entities::UnitCombatAccess<'u>,
        frame: &'a mut crate::core::runtime_context::UnitFrameContext<'frame, 'services>,
    ) -> Self {
        Self {
            combat,
            world,
            hit_buildings: std::cell::RefCell::new(BTreeMap::new()),
            hit_units: std::cell::RefCell::new(BTreeMap::new()),
            units,
            frame,
            detached: None,
            detached_building: None,
        }
    }
    pub(super) fn target_snapshot(building: &Building) -> BulletTarget {
        BulletTarget {
            id: building.id,
            team: Some(building.team),
            position: Vec2::new(building.x, building.y),
            rotation: None,
            health: Some(building.health),
            valid: !building.dead,
            flying: None,
        }
    }
    pub(super) fn captured_building(&self, id: EntityId) -> &Building {
        if let Some(reference) = self.hit_buildings.borrow().get(&id) {
            self.building_reference(reference)
        } else if let Some(building) = self
            .detached_building
            .as_deref()
            .filter(|building| building.id == id)
        {
            building
        } else {
            &self.world.buildings[&id]
        }
    }
    pub(super) fn capture_building(&self, id: EntityId) -> crate::world::BuildingRef {
        if let Some(reference) = self.hit_buildings.borrow().get(&id) {
            return reference.clone();
        }
        let reference = self.captured_building(id).object_ref();
        self.hit_buildings
            .borrow_mut()
            .insert(id, reference.clone());
        reference
    }
    pub(super) fn tile_building_reference(
        &self,
        x: i32,
        y: i32,
    ) -> Option<crate::world::BuildingRef> {
        let reference = self.world.tile(x, y)?.build.clone()?;
        let building = self.building_reference(&reference);
        self.hit_buildings
            .borrow_mut()
            .insert(building.id, reference.clone());
        Some(reference)
    }
    pub(super) fn heal_building_reference(
        &mut self,
        reference: &crate::world::BuildingRef,
        amount: f32,
    ) -> std::io::Result<()> {
        crate::world::blocks::defense::block_unit_world::heal_building_ref(
            self.world,
            self.combat,
            &mut self.units,
            self.frame,
            reference,
            amount,
            self.detached.as_deref_mut(),
            self.detached_building.as_deref_mut(),
        )
    }
    pub(super) fn building_reference(&self, reference: &crate::world::BuildingRef) -> &Building {
        self.world.building_ref_parts(self.units.world).resolve(
            reference,
            self.detached_building.as_deref().as_slice(),
            self.detached.as_deref().as_slice(),
            &[],
        )
    }
    pub(super) fn building_reference_mut(
        &mut self,
        reference: &crate::world::BuildingRef,
    ) -> &mut Building {
        let units = &mut self.units;
        crate::world::building_ref::BuildingRefPartsMut {
            buildings: &mut self.world.buildings,
            retired_buildings: &mut self.world.retired_buildings,
            payloads: &mut self.world.payloads.states,
            units: &mut units.world.units,
            block_units: &mut units.world.block_units,
            retired_units: &mut units.world.retired_units,
        }
        .resolve_with_detached(
            reference,
            self.detached_building.as_deref_mut(),
            self.detached.as_deref_mut(),
            None,
        )
    }
    pub(super) fn create(&mut self, mut spawn: BulletSpawn) -> std::io::Result<Option<EntityId>> {
        {
            let units = &mut self.units;
            let owner = if let Some(reference) = &spawn.owner_unit {
                Some(units.resolve_ref(self.world, reference, self.detached.as_deref()))
            } else if spawn.owner_building.is_none() && spawn.owner_bullet.is_none() {
                spawn.owner.and_then(|id| {
                    self.detached
                        .as_deref()
                        .filter(|owner| owner.id == id)
                        .or_else(|| units.unit(id))
                })
            } else {
                None
            };
            if let Some(owner) = owner {
                spawn.owner_velocity = Some(owner.vel);
                spawn.damage_multiplier =
                    owner.damage_multiplier * self.frame.state.rules.borrow().unit_damage(spawn.team);
            }
            self.combat.create_internal(
                self.world,
                spawn,
                units.reborrow(),
                self.frame,
                self.detached.as_deref_mut(),
                self.detached_building.as_deref_mut(),
            ).map(|bullet| bullet.map(|reference| reference.id()))
        }
    }
    pub(super) fn create_fire(&mut self, x: f32, y: f32) -> std::io::Result<()> {
        let position = self.world.tile_world(x, y).map(|tile| tile.pos());
        self.create_fire_at_tile(position)
    }
    fn create_fire_at_tile(&mut self, position: Option<TilePosition>) -> std::io::Result<()> {
        if crate::entities::Fires::create_for_environment(
            self.world,
            position,
            self.frame.services.net.client(),
            self.frame.state.rules.borrow().fire,
            self.frame.state.rules.borrow().env,
        ) {
            self.frame.fire_combat_trigger(
                self.world, &mut self.units, self.combat, crate::game::event_type::Trigger::FireCreate,
                self.detached.as_deref_mut(), self.detached_building.as_deref_mut(),
            )?;
        }
        Ok(())
    }
    pub(super) fn liquid_hit(
        &mut self,
        bullet: &Bullet,
        definition: &crate::entities::bullet::LiquidBulletType,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        let liquid_ref = definition.liquid.as_ref().unwrap();
        let liquid = self.world.liquids.resolve(liquid_ref);
        let color = liquid.color;
        self.frame
            .emit_plain_effect(&self.world.timers, &definition.hit_effect, x, y, 0.0, color);
        let env = self.combat.environment;
        let context = crate::entities::PuddleContext::from_state(
            self.frame.state,
            env.delta,
            self.frame.services.net.client(),
            self.frame.services.headless,
        );
        if let Some(position) = self.world.tile_world(x, y).map(|tile| tile.pos()) {
            crate::entities::Puddles::deposit_with_detached_ref(
                self.world,
                self.combat,
                &mut self.units,
                self.frame,
                position,
                position,
                liquid_ref,
                definition.puddle_size,
                true,
                false,
                context,
                self.detached.as_deref_mut(),
                self.detached_building.as_deref_mut(),
            )?;
        }
        let liquid = self.world.liquids.resolve(liquid_ref);
        if liquid.temperature <= 0.5 && liquid.flammability < 0.3 {
            let intensity = 400.0 * (liquid.heat_capacity / 0.4) * (definition.puddle_size / 6.0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] {
                let position = self
                    .world
                    .tile_world(x + dx as f32 * 8.0, y + dy as f32 * 8.0)
                    .map(|tile| tile.pos());
                crate::entities::Fires::extinguish(self.world, position, intensity, env.delta, self.frame);
            }
        }
        let _ = bullet; // LiquidBulletType's hit override does not use the bullet state.
        Ok(())
    }
    pub(super) fn lightning(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    ) -> std::io::Result<()> {
        let multiplier = self.damage_multiplier(bullet);
        let branch = crate::entities::lightning::LightningBranch {
            bullet_type: definition.lightning_type.unwrap(),
            owner: bullet.owner,
            owner_unit: bullet.owner_unit.clone(),
            owner_building: bullet.owner_building.clone(),
            owner_bullet: bullet.owner_bullet.clone(),
            team: bullet.team,
            color: definition.lightning_color,
            damage,
            x,
            y,
            rotation,
            length,
            hitter: true,
            damage_multiplier: multiplier,
            collides_air: definition.collides_air,
            collides_ground: definition.collides_ground,
            pierce_cap: definition.pierce_cap,
        };
        crate::entities::lightning::Lightning::create(self, branch)?;
        Ok(())
    }
    pub(super) fn unit_snapshot(unit: &crate::entities::Unit) -> BulletTarget {
        BulletTarget {
            id: unit.id,
            team: Some(unit.team),
            position: Vec2::new(unit.x, unit.y),
            rotation: Some(unit.rotation),
            health: Some(unit.health),
            valid: unit.is_valid(),
            flying: Some(unit.is_flying()),
        }
    }
    pub(super) fn homing_target(
        &self,
        bullet: &Bullet,
        definition: &BulletType,
        aim: Vec2,
    ) -> Option<Vec2> {
        if definition.collides_ground {
            if let Some(reference) = bullet.aim_tile.and_then(|tile| self.aim_building_ref(tile)) {
                let building = self.building_reference(&reference);
                if building.team != bullet.team && !bullet.has_collided(building.id) {
                    return Some(Vec2::new(building.x, building.y));
                }
            }
        }
        // Healing shots pass a null viewer to Units.closestTarget and the firing team as source.
        let viewer = (!definition.heals()).then_some(bullet.team);
        if viewer == Some(0) {
            return None;
        }
        let rules = self.frame.state.rules.borrow();
        let campaign = self.frame.state.is_campaign();
        let mut target = None;
        let mut closest = 0.0;
        let mut priority = -99999.0;
        {
            let units = &self.units;
            let range = definition.homing_range;
            let rect = crate::arc::math::geom::Rect::new(
                aim.x - range,
                aim.y - range,
                range * 2.0,
                range * 2.0,
            );
            for reference in
                units.enemy_units_in_rect(self.world, bullet.team, rect, self.detached.as_deref())
            {
                let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
                let ty = units.resolve_unit_type(unit.type_ref());
                if unit.team == bullet.team
                    || unit.team == 0
                    || unit.dead
                    || !unit.check_target(definition.collides_air, definition.collides_ground)
                    || bullet.has_collided(unit.id)
                    || !unit.targetable(ty, bullet.team)
                    || viewer.is_some_and(|team| {
                        crate::input::command_selection_queries::unit_in_fog(
                            unit, team, self.frame.fog, &rules, campaign,
                        )
                    })
                {
                    continue;
                }
                let distance =
                    Mathf::dst2(unit.x, unit.y, aim.x, aim.y) - unit.hit_size * unit.hit_size;
                if distance < definition.homing_range * definition.homing_range
                    && (target.is_none() || distance < closest || ty.target_priority > priority)
                    && ty.target_priority >= priority
                {
                    target = Some(Vec2::new(unit.x, unit.y));
                    closest = distance;
                    priority = ty.target_priority;
                }
            }
        }
        if target.is_some() || !definition.collides_ground {
            return target;
        }
        let detached_building = self.detached_building.as_deref();
        let detached_unit = self.detached.as_deref();
        let index = BuildingIndexContext::new(self.world, self.units.world).with_detached(
            detached_building.as_slice(), detached_unit.as_slice(), &[],
        );
        let range = definition.homing_range;
        if let Some(team) = viewer {
            let id = self.world.block_indexer.find_enemy_tile(
                self.world,
                &index,
                team,
                aim.x,
                aim.y,
                range,
                rules.core_capture,
                |building| self.world.resolve_block(&building.block).priority,
                |building| !bullet.has_collided(building.id),
                |building| self.frame.fog.building_is_discovered(
                    building, viewer, self.world, &rules, campaign,
                ),
                None,
            )?;
            let building = self.captured_building(id);
            return Some(Vec2::new(building.x, building.y));
        }
        // A null viewer includes damaged allies, even blocks that cannot normally be targeted.
        for id in self.world.block_indexer.all_buildings(self.world, &index, aim.x, aim.y, range) {
            let building = self.captured_building(id);
            let block = self.world.resolve_block(&building.block);
            if (building.team == 0 && !rules.core_capture)
                || (building.team != bullet.team && !block.targetable)
                || (building.team == bullet.team && !building.damaged())
                || bullet.has_collided(building.id)
                || !self.frame.fog.building_is_discovered(
                    building, viewer, self.world, &rules, campaign,
                )
            {
                continue;
            }
            let distance = Mathf::dst(building.x, building.y, aim.x, aim.y)
                - block.size as f32 * 8.0 / 2.0;
            if distance < range
                && (target.is_none()
                    || (distance < closest && block.priority >= priority)
                    || block.priority > priority)
            {
                target = Some(Vec2::new(building.x, building.y));
                closest = distance;
                priority = block.priority;
            }
        }
        target
    }
    pub(super) fn damage_multiplier(&self, bullet: &mut Bullet) -> f32 {
        {
            let units = &self.units;
            let rules = &self.frame.state.rules.borrow();
            if let Some(reference) = &bullet.owner_unit {
                let unit = units.resolve_ref(self.world, reference, self.detached.as_deref());
                bullet.owner_damage_multiplier =
                    unit.damage_multiplier * rules.unit_damage(bullet.team);
                return bullet.owner_damage_multiplier;
            }
            if bullet.owner_building.is_some() {
                bullet.owner_damage_multiplier = rules.block_damage(bullet.team);
                return bullet.owner_damage_multiplier;
            }
            if let Some(owner) = bullet.owner {
                if let Some(unit) = self
                    .detached
                    .as_deref()
                    .filter(|unit| unit.id == owner)
                    .or_else(|| units.unit(owner))
                {
                    bullet.owner_damage_multiplier =
                        unit.damage_multiplier * rules.unit_damage(bullet.team);
                } else if self.world.buildings.contains_key(&owner) {
                    bullet.owner_damage_multiplier = rules.block_damage(bullet.team);
                }
            }
        }
        bullet.owner_damage_multiplier
    }
    pub(super) fn update_bullet_interval(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
    ) -> std::io::Result<()> {
        if let Some(id) = definition.interval_bullet {
            if bullet.time >= definition.interval_delay
                && (self.world.time - bullet.timers[2] >= definition.bullet_interval
                    || self.world.time < bullet.timers[2])
            {
                bullet.timers[2] = self.world.time;
                let rotation = bullet.rotation();
                for i in 0..definition.interval_bullets {
                    let angle = rotation
                        + self.world.rng.range(definition.interval_random_spread)
                        + definition.interval_angle
                        + (i as f32 - (definition.interval_bullets as f32 - 1.0) / 2.0)
                            * definition.interval_spread;
                    self.create(BulletSpawn::child(bullet, id, bullet.x, bullet.y, angle))?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn trail_effect(&mut self, bullet: &Bullet, definition: &BulletType) {
        let mut offset = Vec2::ZERO;
        if definition.trail_spread > 0.0 {
            let length = self.world.rng.random_max(definition.trail_spread);
            offset.rnd(&mut self.world.rng, length);
        }
        self.frame.emit_plain_effect(
            &self.world.timers,
            &definition.trail_effect,
            bullet.x + offset.x,
            bullet.y + offset.y,
            if definition.trail_rotation {
                bullet.rotation()
            } else {
                definition.trail_param
            },
            definition.trail_color,
        );
    }
    fn splash_damage_and_status(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
        damage: f32,
    ) -> std::io::Result<()> {
        let units = &mut self.units;
        let radius = definition.splash_damage_radius;
        let rectangle =
            crate::arc::math::geom::Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0);
        let targets =
            units.enemy_units_in_rect(self.world, bullet.team, rectangle, self.detached.as_deref());
        for reference in targets {
            let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
            if unit.team == bullet.team
                || !unit.check_target(definition.collides_air, definition.collides_ground)
                || !unit.hittable(units.resolve_unit_type(unit.type_ref()))
                || !unit.within(
                    x,
                    y,
                    radius
                        + if definition.scaled_splash_damage {
                            unit.hit_size / 2.0
                        } else {
                            0.0
                        },
                )
            {
                continue;
            }
            let was_dead = unit.dead;
            let distance = Mathf::dst(unit.x, unit.y, x, y);
            let type_hit_size = units.resolve_unit_type(unit.type_ref()).hit_size;
            let id = reference.id();
            let falloff_distance = if definition.scaled_splash_damage {
                (distance - type_hit_size / 2.0).max(0.0)
            } else {
                distance
            };
            let amount = damage::calculate_damage(falloff_distance, radius, damage);
            units.damage_ref_frame(
                self.world,
                self.combat,
                self.frame,
                &reference,
                amount,
                Some(definition.armor_multiplier),
                true,
                self.detached.as_deref_mut(),
            )?;
            let mut damage_event = self.combat.area_damage_event.clone();
            self.frame.fire_combat_event(
                self.world,
                units,
                self.combat,
                damage_event
                    .set(reference.clone(), bullet.identity.clone()),
                self.detached.as_deref_mut(),
                self.detached_building.as_deref_mut(),
                Some(bullet),
            )?;
            units.controller_hit_ref(
                self.world,
                &reference,
                bullet,
                self.frame,
                self.detached.as_deref(),
                None,
            );
            self.combat.events.push(CombatEvent::EntityHit {
                entity: id,
                bullet: bullet.id,
                damage: amount,
                pierce_armor: false,
                armor_multiplier: definition.armor_multiplier,
            });
            if !was_dead
                && units
                    .resolve_ref(self.world, &reference, self.detached.as_deref())
                    .dead
            {
                self.frame.fire_combat_event(
                    self.world,
                    units,
                    self.combat,
                    &mut crate::game::event_type::UnitBulletDestroyEvent::new(
                        Some(reference.clone()),
                        Some(bullet.identity.clone()),
                    ),
                    self.detached.as_deref_mut(),
                    self.detached_building.as_deref_mut(),
                    Some(bullet),
                )?;
                self.combat.events.push(CombatEvent::UnitBulletDestroyed {
                    unit: id,
                    bullet: bullet.id,
                });
            }
            let unit = units.resolve_ref_mut(self.world, &reference, self.detached.as_deref_mut());
            let mut displacement = Vec2::new(unit.x - x, unit.y - y);
            let length = displacement.len();
            displacement.set_length(
                (if radius > 0.0 {
                    1.0 - length / radius
                } else {
                    1.0
                }) * 2.0
                    / unit.mass(),
            );
            unit.vel.add(displacement);
            if definition.splash_damage_pierce && damage >= 9999999.0 && unit.is_player() {
                self.frame.fire_combat_trigger(
                    self.world,
                    units,
                    self.combat,
                    crate::game::event_type::Trigger::ExclusionDeath,
                    self.detached.as_deref_mut(),
                    self.detached_building.as_deref_mut(),
                )?;
            }
        }
        if definition.collides_ground {
            let amount = damage * definition.building_damage_multiplier;
            if definition.splash_damage_pierce {
                damage::complete_damage(self, Some(bullet.team), x, y, radius, amount)?;
            } else {
                self.world.timers.run(
                    0.0,
                    SimulationTask::Combat(CombatTask::TileExplosion {
                        team: Some(bullet.team),
                        source: Some(bullet.identity.clone()),
                        x: World::to_tile(x),
                        y: World::to_tile(y),
                        radius: radius / 8.0,
                        damage: amount,
                    }),
                );
            }
        }
        // BulletType.createSplashDamage calls Damage.status after Damage.damage returns.
        let units = &mut self.units;
        if definition.status.as_ref() != Some(units.status_none()) {
            let targets = units.enemy_units_in_rect(
                self.world,
                bullet.team,
                rectangle,
                self.detached.as_deref(),
            );
            for reference in targets {
                let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
                if unit.team == bullet.team
                    || !unit.check_target(definition.collides_air, definition.collides_ground)
                    || !unit.hittable(units.resolve_unit_type(unit.type_ref()))
                    || !unit.within(x, y, radius)
                {
                    continue;
                }
                if Mathf::chance(&mut self.world.rng, definition.status_chance as f64) {
                    if let Some(status) = definition.status.as_ref() {
                        let wave_team = self.frame.state.rules.borrow().wave_team;
                        units.apply_status_ref(
                            self.world,
                            self.combat,
                            &reference,
                            status,
                            definition.status_duration,
                            wave_team,
                            self.detached.as_deref_mut(),
                            self.frame,
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn frags(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        // Child creation consumes the same RNG between fragment draws, as in the Java callback.
        if let Some(frag_type) = definition.frag_bullet {
            if (definition.frag_on_absorb || !bullet.absorbed)
                && (definition.pierce_frag_cap < 0 || bullet.frags < definition.pierce_frag_cap)
            {
                for i in 0..definition.frag_bullets {
                    let length = self
                        .world
                        .rng
                        .random(definition.frag_offset_min, definition.frag_offset_max);
                    let angle = bullet.rotation()
                        + self.world.rng.range(definition.frag_random_spread / 2.0)
                        + definition.frag_angle
                        + definition.frag_spread * i as f32
                        - (definition.frag_bullets - 1) as f32 * definition.frag_spread / 2.0;
                    let mut spawn = BulletSpawn::child(
                        bullet,
                        frag_type,
                        x + Angles::trnsx(angle, length),
                        y + Angles::trnsy(angle, length),
                        angle,
                    );
                    spawn.velocity_scale = self
                        .world
                        .rng
                        .random(definition.frag_velocity_min, definition.frag_velocity_max);
                    spawn.lifetime_scale = self
                        .world
                        .rng
                        .random(definition.frag_life_min, definition.frag_life_max);
                    self.create(spawn)?;
                }
                bullet.frags += 1;
            }
        }
        Ok(())
    }
    pub(super) fn create_units(
        &mut self,
        bullet: &Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        if !self.frame.services.net.client() {
            if let Some(unit_type) = &definition.despawn_unit {
                if Mathf::chance(&mut self.world.rng, definition.despawn_unit_chance as f64) {
                    for _ in 0..definition.despawn_unit_count {
                        let length = self.world.rng.random_max(definition.despawn_unit_radius);
                        let mut offset = Vec2::ZERO;
                        offset.rnd(&mut self.world.rng, length);
                        let units = &mut self.units;
                        let reference = units.world.spawn_ref_type(
                            unit_type,
                            bullet.team,
                            x + offset.x,
                            y + offset.y,
                            0.0,
                            &mut crate::entities::unit_creation::UnitCreateContext {
                                world: self.world,
                                frame: self.frame,
                            },
                        )?;
                        units.resolve_ref_mut(self.world, &reference, self.detached.as_deref_mut()).rotation = if definition.face_outwards {
                            offset.angle()
                        } else {
                            bullet.rotation()
                        };
                        self.combat.events.push(CombatEvent::UnitSpawned {
                            unit: reference.id(),
                            unit_type: unit_type.clone(),
                            projectile_type: bullet.type_id,
                        });
                        self.combat
                            .notify_unit_spawn(self.world, units, self.frame, &reference)?;
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn hit_effects(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
        create_frags: bool,
    ) -> std::io::Result<()> {
        self.frame.emit_plain_effect(
            &self.world.timers,
            &definition.hit_effect,
            x,
            y,
            bullet.rotation(),
            definition.hit_color,
        );
        let pitch = definition.hit_sound_pitch
            + self.world.rng.range(definition.hit_sound_pitch_range);
        self.frame.services.sound_at(
            &mut self.world.rng, &definition.hit_sound, x, y, pitch, definition.hit_sound_volume,
        );
        self.combat.events.push(CombatEvent::Shake {
            x: bullet.x,
            y: bullet.y,
            intensity: definition.hit_shake,
            duration: definition.hit_shake,
        });
        if create_frags && definition.frag_on_hit {
            if definition.delay_frags
                && definition
                    .frag_bullet
                    .is_some_and(|id| self.combat.bullet_types[id as usize].delay_frags)
            {
                self.world.timers.run(
                    0.0,
                    SimulationTask::Combat(CombatTask::Fragments {
                        bullet: bullet.identity.clone(),
                        bullet_type: bullet.type_id,
                        x,
                        y,
                    }),
                );
            } else {
                self.frags(bullet, definition, x, y)?;
            }
        }
        if let Some(liquid) = &definition.puddle_liquid {
            for _ in 0..definition.puddles {
                let px = x + self.world.rng.range(definition.puddle_range);
                let py = y + self.world.rng.range(definition.puddle_range);
                if let Some(tile) = self.world.tile_world(px, py).map(|tile| tile.pos()) {
                    let env = self.combat.environment;
                    let context = crate::entities::PuddleContext::from_state(
                        self.frame.state,
                        env.delta,
                        self.frame.services.net.client(),
                        self.frame.services.headless,
                    );
                    crate::entities::Puddles::deposit_with_detached_ref(
                        self.world,
                        self.combat,
                        &mut self.units,
                        self.frame,
                        tile,
                        tile,
                        liquid,
                        definition.puddle_amount,
                        true,
                        false,
                        context,
                        self.detached.as_deref_mut(),
                        self.detached_building.as_deref_mut(),
                    )?;
                }
            }
        }
        if definition.incend_chance > 0.0
            && Mathf::chance(&mut self.world.rng, definition.incend_chance as f64)
        {
            for _ in 0..definition.incend_amount {
                let fx = x + self.world.rng.range(definition.incend_spread);
                let fy = y + self.world.rng.range(definition.incend_spread);
                self.create_fire(fx, fy)?;
            }
        }
        self.create_units(bullet, definition, x, y)?;
        if definition.suppression_range > 0.0 {
            crate::entities::damage_suppression::apply_suppression(
                &mut SuppressionRuntime {
                    combat: self.combat,
                    world: self.world,
                    units: self.units.reborrow(),
                    detached: self.detached.as_deref_mut(),
                    detached_building: self.detached_building.as_deref_mut(),
                    frame: self.frame,
                },
                bullet.team,
                bullet.x,
                bullet.y,
                definition.suppression_range,
                definition.suppression_duration,
                0.0,
                definition.suppression_effect_chance,
                crate::entities::damage_suppression::SuppressionSource::Position(Vec2::new(
                    bullet.x, bullet.y,
                )),
                definition.suppress_color,
            );
        }
        if definition.splash_damage_radius > 0.0 && !bullet.absorbed {
            let damage = definition.splash_damage * self.damage_multiplier(bullet);
            self.splash_damage_and_status(bullet, definition, x, y, damage)?;
            if definition.heals() {
                let candidates = self.world.block_indexer.each_block(
                    self.world,
                    &BuildingIndexContext::new(self.world, self.units.world).with_detached(
                        self.detached_building.as_deref().as_slice(), self.detached.as_deref().as_slice(), &[],
                    ),
                    Some(bullet.team),
                    x,
                    y,
                    definition.splash_damage_radius,
                    Building::damaged,
                );
                let buildings: Vec<_> = candidates.into_iter()
                    .map(|id| self.capture_building(id))
                    .collect();
                for reference in buildings {
                    let building = self.building_reference(&reference);
                    let (x, y, block) = (building.x, building.y, building.block.clone());
                    self.frame.emit_effect_data(
                        &self.world.timers,
                        &definition.heal_effect,
                        x,
                        y,
                        0.0,
                        definition.heal_color,
                        Some(std::rc::Rc::new(crate::entities::effect::BlockEffectData { block })),
                        None,
                        None,
                    );
                    let amount = definition.heal_percent / 100.0
                        * self.building_reference(&reference).max_health
                        + definition.heal_amount;
                    self.heal_building_reference(&reference, amount)?;
                }
            }
            if definition.make_fire {
                let candidates = self.world.block_indexer.each_block(
                    self.world,
                    &BuildingIndexContext::new(self.world, self.units.world).with_detached(
                        self.detached_building.as_deref().as_slice(), self.detached.as_deref().as_slice(), &[],
                    ),
                    None,
                    x,
                    y,
                    definition.splash_damage_radius,
                    |building| building.team != bullet.team,
                );
                let buildings: Vec<_> = candidates.into_iter()
                    .map(|id| self.capture_building(id))
                    .collect();
                for reference in buildings {
                    let tile = self.building_reference(&reference).tile;
                    self.create_fire_at_tile(Some(tile))?;
                }
            }
        }
        for _ in 0..definition.lightning {
            let rotation = bullet.rotation()
                + self.world.rng.range(definition.lightning_cone / 2.0)
                + definition.lightning_angle;
            let length = definition.lightning_length
                + self
                    .world
                    .rng
                    .random_int_max(definition.lightning_length_rand);
            let damage = if definition.lightning_damage < 0.0 {
                definition.damage
            } else {
                definition.lightning_damage
            };
            self.lightning(
                bullet, definition, damage, bullet.x, bullet.y, rotation, length,
            )?;
        }
        if let BulletDefinition::Emp(emp) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            emp.hit_after_base(bullet, x, y, self)?;
        }
        if let BulletDefinition::MassDriver(driver) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            driver.hit_after_base(bullet, self)?;
        }
        Ok(())
    }
}
impl BulletContext for CombatContext<'_, '_, '_, '_> {
    fn add_to_groups(&mut self, reference: &crate::entities::entity_pool::EntityHandle) {
        self.combat
            .group
            .add(super::BulletGroupRef(reference.clone()));
        self.world
            .draw_entities
            .add(crate::entities::draw_group::DrawEntity::Bullet(
                reference.clone(),
            ));
    }
    fn remove_from_groups(&mut self, reference: &crate::entities::entity_pool::EntityHandle) {
        self.combat
            .group
            .remove(&super::BulletGroupRef(reference.clone()));
        self.world
            .draw_entities
            .remove(&crate::entities::draw_group::DrawEntity::Bullet(
                reference.clone(),
            ));
    }
    fn queue_free(&mut self, handle: crate::entities::entity_pool::EntityHandle) {
        self.world
            .entity_free_queue
            .queue_free(crate::entities::entity_pool::EntityPoolTask::Bullet(handle));
    }
    fn groups_clearing(&self) -> bool {
        self.combat.clearing
    }
    fn world_size(&self) -> (i32, i32) {
        (self.world.width(), self.world.height())
    }
    fn target(&self, id: EntityId) -> Option<BulletTarget> {
        if let Some(owner) = self.detached.as_deref().filter(|owner| owner.id == id) {
            return Some(Self::unit_snapshot(owner));
        }
        {
            let units = &self.units;
            if let Some(reference) = self.hit_units.borrow().get(&id) {
                return Some(Self::unit_snapshot(units.resolve_ref(
                    self.world,
                    reference,
                    self.detached.as_deref(),
                )));
            }
            if let Some(unit) = units.units.get(&id) {
                return Some(Self::unit_snapshot(unit));
            }
        }
        if let Some(reference) = self.hit_buildings.borrow().get(&id) {
            return Some(Self::target_snapshot(self.building_reference(reference)));
        }
        if let Some(building) = self
            .detached_building
            .as_deref()
            .filter(|building| building.id == id)
        {
            return Some(Self::target_snapshot(building));
        }
        self.world.buildings.get(&id).map(Self::target_snapshot)
    }
    fn capture_target(
        &self,
        id: EntityId,
    ) -> crate::entities::comp::bullet_comp::BulletPositionData {
        use crate::entities::comp::bullet_comp::BulletPositionData;
        if let Some(reference) = self.hit_units.borrow().get(&id) {
            BulletPositionData::Unit(reference.clone())
        } else if let Some(unit) = self.detached.as_deref().filter(|unit| unit.id == id) {
            BulletPositionData::Unit(unit.unit_ref())
        } else if let Some(unit) = self.units.unit(id) {
            BulletPositionData::Unit(unit.unit_ref())
        } else {
            BulletPositionData::Building(self.capture_building(id))
        }
    }
    fn resolve_target(
        &self,
        reference: &crate::entities::comp::bullet_comp::BulletPositionData,
    ) -> BulletTarget {
        use crate::entities::comp::bullet_comp::BulletPositionData;
        match reference {
            BulletPositionData::Unit(reference) => Self::unit_snapshot(self.units.resolve_ref(
                self.world,
                reference,
                self.detached.as_deref(),
            )),
            BulletPositionData::Building(reference) => {
                let building = self.building_reference(reference);
                let mut target = Self::target_snapshot(building);
                target.valid = self.world.building_is_valid(building);
                target
            }
            BulletPositionData::Position(_) => {
                unreachable!("StickyTarget captures Healthc objects, not position values")
            }
        }
    }
    fn building_at(&self, x: i32, y: i32) -> Option<BulletBuilding> {
        let reference = self.tile_building_reference(x, y)?;
        let building = self.building_reference(&reference);
        let block = self.world.resolve_block(&building.block);
        Some(BulletBuilding {
            target: Self::target_snapshot(building),
            tile_position: building.tile,
            under_bullets: block.under_bullets,
            dead: building.dead,
            absorb_lasers: block.absorb_lasers,
        })
    }
    fn building_ref_at(&self, x: i32, y: i32) -> Option<crate::world::BuildingRef> {
        self.world.tile(x, y).and_then(|tile| tile.build.clone())
    }
    fn resolve_building(&self, reference: &crate::world::BuildingRef) -> &Building {
        self.building_reference(reference)
    }
    fn building_under_bullets(&self, reference: &crate::world::BuildingRef) -> bool {
        let building = self.building_reference(reference);
        self.world.resolve_block(&building.block).under_bullets
    }
    fn building_absorb_lasers(&self, reference: &crate::world::BuildingRef) -> bool {
        let building = self.building_reference(reference);
        self.world.resolve_block(&building.block).absorb_lasers
    }
    fn aim_building_ref(&self, tile: TilePosition) -> Option<crate::world::BuildingRef> {
        self.world.tile_at(tile).and_then(|tile| tile.build.clone())
    }
    fn tile_at(&self, x: i32, y: i32) -> Option<BulletTile> {
        let tile = self.world.tile(x, y)?;
        let block = self.world.resolve_block(&tile.block);
        Some(BulletTile {
            has_surface: self
                .world
                .floor(&tile.floor)
                .unwrap()
                .has_surface(self.world.resolve_block(&tile.floor)),
            block_is_air: tile.block == self.world.block_ref(crate::content::Blocks::AIR),
            static_wall: block.is_static() && block.solid,
        })
    }
    fn aim_building(&self, tile: TilePosition) -> Option<EntityId> {
        self.world.tile_at(tile).and_then(|tile| tile.build_id())
    }
    fn building_collides(&mut self, bullet: &Bullet, building: EntityId) -> bool {
        let reference = self.capture_building(building);
        self.building_collides_ref(bullet, &reference)
    }
    fn building_collides_ref(&mut self, _bullet: &Bullet, building: &crate::world::BuildingRef) -> bool {
        let building = self.building_reference(building);
        self.world
            .defense
            .collides(building)
            .or_else(|| {
                self.world
                    .processors
                    .building_collides(self.world.resolve_block(&building.block))
            })
            .unwrap_or(true) // BuildingComp.collide for classes without an override.
    }
    fn type_test_collision(&mut self, bullet: &Bullet, building: EntityId) -> bool {
        let reference = self.capture_building(building);
        self.type_test_collision_ref(bullet, &reference)
    }
    fn type_test_collision_ref(&mut self, bullet: &Bullet, building: &crate::world::BuildingRef) -> bool {
        let target = self.building_reference(building);
        if let BulletDefinition::Rail(rail) = &self.combat.bullet_types[bullet.type_id as usize] {
            return rail.test_collision(bullet.team, target.team);
        }
        self.combat.bullet_types[bullet.type_id as usize].test_collision(
            bullet.team,
            target.team,
            target.healthf(),
        )
    }
    fn building_collision(
        &mut self,
        bullet: &mut Bullet,
        building: EntityId,
    ) -> std::io::Result<bool> {
        let reference = self.capture_building(building);
        self.building_collision_ref(bullet, &reference)
    }
    fn building_collision_ref(
        &mut self,
        bullet: &mut Bullet,
        reference: &crate::world::BuildingRef,
    ) -> std::io::Result<bool> {
        let definition = self.combat.bullet_types[bullet.type_id as usize].clone();
        let target = self.building_reference(&reference);
        let was_dead = target.health <= 0.0;
        let armor = self.world.resolve_block(&target.block).armor;
        let mut amount = definition.building_damage(bullet);
        if !definition.pierce_armor {
            amount = damage::apply_armor(
                amount,
                armor * definition.armor_multiplier * definition.block_armor_multiplier,
            );
        }
        crate::world::blocks::defense::block_unit_world::damage_building_ref(
            self.world,
            self.combat,
            &mut self.units,
            self.frame,
            &reference,
            Some(bullet.team),
            Some(bullet.identity.clone()),
            amount,
            self.detached.as_deref_mut(),
            self.detached_building.as_deref_mut(),
            Some(bullet),
        )?;
        if self.building_reference(&reference).health <= 0.0 && !was_dead {
            self.frame.fire_combat_event(
                self.world,
                &mut self.units,
                self.combat,
                &mut crate::game::event_type::BuildingBulletDestroyEvent::new(Some(reference.clone()), Some(bullet.identity.clone())),
                self.detached.as_deref_mut(),
                self.detached_building.as_deref_mut(),
                Some(bullet),
            )?;
            self.combat
                .events
                .push(CombatEvent::BuildingBulletDestroyed {
                    building: reference.current_id(),
                    bullet: bullet.id,
                });
        }
        let post = crate::world::blocks::defense::runtime::DefenseRuntime::post_wall_collision(
            self.world,
            self.combat,
            &mut self.units,
            self.frame,
            &reference,
            bullet,
            &definition,
            self.detached.as_deref_mut(),
            self.detached_building.as_deref_mut(),
        )?;
        Ok(post.unwrap_or(true))
    }
    fn init_type(&mut self, bullet: &mut Bullet, definition: &BulletType) -> std::io::Result<()> {
        if let BulletDefinition::Laser(laser) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            let length = crate::entities::damage_laser::collide_laser(
                self,
                bullet,
                definition,
                laser.length,
                laser.large_hit,
                definition.laser_absorb,
                definition.pierce_cap,
            )?;
            let rotation = bullet.rotation();
            self.frame.emit_effect_data(
                &self.world.timers,
                &laser.laser_effect,
                bullet.x,
                bullet.y,
                rotation,
                crate::arc::graphics::Color::WHITE,
                Some(std::rc::Rc::new(length * 0.75)),
                None,
                None,
            );
            if laser.lightning_spacing > 0.0 {
                let (mut distance, mut index) = (0.0, 0);
                while distance <= length {
                    let x = bullet.x + Angles::trnsx(rotation, distance);
                    let y = bullet.y + Angles::trnsy(rotation, distance);
                    for sign in [-1.0, 1.0] {
                        self.world.timers.run(
                            index as f32 * laser.lightning_delay,
                            SimulationTask::Combat(CombatTask::LaserLightning {
                                bullet: bullet.identity.clone(),
                                bullet_type: bullet.type_id,
                                x,
                                y,
                                rotation: rotation + 90.0 * sign,
                                angle_random: laser.lightning_angle_rand,
                            }),
                        );
                    }
                    index += 1;
                    distance += laser.lightning_spacing;
                }
            }
            return Ok(()); // LaserBulletType.init(Bullet) deliberately does not call super.init.
        }
        if definition.kill_shooter {
            if bullet.owner.is_some() {
                self.combat.kill_owner(
                    self.world,
                    &mut self.units,
                    self.frame,
                    bullet.owner_unit.as_ref(),
                    bullet.owner_building.as_ref(),
                    self.detached.as_deref_mut(),
                    self.detached_building.as_deref_mut(),
                )?;
            }
        }
        if definition.instant_disappear {
            bullet.time = definition.lifetime + 1.0;
        }
        for id in &definition.spawn_bullets {
            let angle =
                bullet.rotation() + self.world.rng.range(definition.spawn_bullet_random_spread);
            self.create(BulletSpawn::child(bullet, *id, bullet.x, bullet.y, angle))?;
        }
        if let BulletDefinition::Fire(fire) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            fire.init_bullet(bullet, &mut self.world.rng);
        }
        if let BulletDefinition::Shrapnel(shrapnel) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            shrapnel.collide_after_base_init(bullet, self)?;
        }
        let subtype = self.combat.bullet_types[bullet.type_id as usize].clone();
        if let Some(continuous) = subtype.continuous_type() {
            continuous.init_after_base(
                bullet,
                self,
                |bullet| subtype.continuous_state(bullet).unwrap().1,
                |context, bullet| {
                    bullet.owner_building.as_ref().map(|reference| {
                        context.building_reference(reference).time_scale
                    })
                },
            )?;
        }
        if let BulletDefinition::Rail(rail) = &subtype {
            rail.init_after_base(bullet, self)?;
        }
        if let BulletDefinition::Point(point) = &subtype {
            point.init_after_base(bullet, self)?;
        }
        if let BulletDefinition::Sap(sap) = &subtype {
            let length = self
                .world
                .rng
                .random(sap.length, sap.length + sap.length_rand);
            sap.init_after_base(bullet, length, self)?;
        }
        if matches!(
            self.combat.bullet_types[bullet.type_id as usize],
            BulletDefinition::Lightning(_)
        ) {
            let length = definition.lightning_length
                + self
                    .world
                    .rng
                    .random_int_max(definition.lightning_length_rand);
            self.lightning(
                bullet,
                definition,
                definition.damage,
                bullet.x,
                bullet.y,
                bullet.rotation(),
                length,
            )?;
        }
        Ok(())
    }
    fn update_type(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        delta: f32,
    ) -> std::io::Result<()> {
        let subtype = self.combat.bullet_types[bullet.type_id as usize].clone();
        if let BulletDefinition::PointLaser(laser) = &subtype {
            let time = self.world.time;
            let headless = self.combat.headless;
            laser.update(bullet, self, time, delta, headless)?;
            return Ok(());
        }
        if let Some(continuous) = subtype.continuous_type() {
            if continuous.continuous {
                if continuous.damage_due(bullet, self.world.time) {
                    continuous.apply_damage(
                        bullet,
                        self,
                        |bullet| subtype.continuous_state(bullet).unwrap().1,
                        |context, bullet| {
                            bullet.owner_building.as_ref().map(|reference| {
                                context.building_reference(reference).time_scale
                            })
                        },
                    )?;
                }
                if continuous.shake > 0.0 {
                    self.combat.events.push(CombatEvent::Shake {
                        x: bullet.x,
                        y: bullet.y,
                        intensity: continuous.shake,
                        duration: continuous.shake,
                    });
                }
                self.update_bullet_interval(bullet, definition)?;
            }
            return Ok(());
        }
        definition.update_trail(bullet, delta, self.world.time, self.combat.headless);
        if definition.homing_power > 0.0001 && bullet.time >= definition.homing_delay {
            let aim = Vec2::new(
                if bullet.aim_x < 0.0 {
                    bullet.x
                } else {
                    bullet.aim_x
                },
                if bullet.aim_y < 0.0 {
                    bullet.y
                } else {
                    bullet.aim_y
                },
            );
            let target = self.homing_target(bullet, definition, aim);
            if let Some(target) = target {
                let angle = Angles::angle_between(bullet.x, bullet.y, target.x, target.y);
                bullet.vel.set_angle(Angles::move_toward(
                    bullet.rotation(),
                    angle,
                    definition.homing_power * delta * 50.0,
                ));
            }
        }
        if definition.follow_aim_speed > 0.0 {
            if let Some(reference) = &bullet.shooter_unit {
                let shooter =
                    self.units
                        .resolve_ref(self.world, reference, self.detached.as_deref());
                let angle = Angles::angle_between(bullet.x, bullet.y, shooter.aim_x, shooter.aim_y);
                bullet.vel.set_angle(Angles::move_toward(
                    bullet.vel.angle(),
                    angle,
                    definition.follow_aim_speed * delta,
                ));
            }
        }
        definition.update_weaving(bullet, delta, self);
        let can_spawn = definition.trail_min_velocity <= 0.0
            || bullet.vel.len2() >= definition.trail_min_velocity * definition.trail_min_velocity;
        let chance = definition.trail_chance > 0.0
            && can_spawn
            && Mathf::chance_delta(&mut self.world.rng, definition.trail_chance as f64, delta);
        if chance {
            self.trail_effect(bullet, definition);
        }
        if definition.trail_interval > 0.0
            && can_spawn
            && bullet.timer(0, definition.trail_interval, self.world.time)
        {
            self.trail_effect(bullet, definition);
        }
        self.update_bullet_interval(bullet, definition)?;
        let subtype = self.combat.bullet_types[bullet.type_id as usize].clone();
        subtype.update_subclass(bullet, self.world.time, |name, x, y, rotation, color| {
            self.frame
                .emit_plain_effect(&self.world.timers, name, x, y, rotation, color);
        });
        if let BulletDefinition::MassDriver(driver) = &subtype {
            driver.update_after_base(bullet, self)?;
        }
        if let BulletDefinition::Interceptor(interceptor) = &subtype {
            interceptor.update_after_base(bullet, self)?;
        }
        if let BulletDefinition::Flak(flak) = &subtype {
            if bullet.time >= flak.flak_delay
                && bullet.fdata >= 0.0
                && bullet.timer(2, flak.flak_interval, self.world.time)
            {
                let units = &self.units;
                let rect = crate::arc::math::geom::Rect::new(
                    bullet.x - flak.explode_range,
                    bullet.y - flak.explode_range,
                    flak.explode_range * 2.0,
                    flak.explode_range * 2.0,
                );
                for reference in units.enemy_units_in_rect(
                    self.world,
                    bullet.team,
                    rect,
                    self.detached.as_deref(),
                ) {
                    let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
                    if bullet.fdata < 0.0
                        || !unit.check_target(definition.collides_air, definition.collides_ground)
                        || !unit.targetable(units.resolve_unit_type(unit.type_ref()), bullet.team)
                    {
                        continue;
                    }
                    if unit.within(bullet.x, bullet.y, flak.explode_range + unit.hit_size / 2.0) {
                        bullet.fdata = -1.0;
                        self.world.timers.run(
                            flak.explode_delay,
                            SimulationTask::Combat(CombatTask::Flak {
                                bullet: bullet.identity.clone(),
                            }),
                        );
                    }
                }
            }
        }
        if let BulletDefinition::Fire(fire) = &subtype {
            fire.update_subclass(bullet, delta, self)?;
        }
        if let BulletDefinition::Liquid(liquid_type) = subtype {
            let liquid = self.world.liquids.resolve(liquid_type.liquid.as_ref().unwrap());
            if liquid.will_boil(
                self.frame
                    .state
                    .env_attrs
                    .get(crate::world::meta::Attribute::HEAT),
            ) && bullet.time >= Mathf::random_seed_max(bullet.id as i64, liquid_type.boil_time)
            {
                self.frame.emit_plain_effect(
                    &self.world.timers,
                    "vaporSmall",
                    bullet.x,
                    bullet.y,
                    0.0,
                    liquid.gas_color,
                );
                bullet.remove(definition, self)?;
                return Ok(());
            }
            if liquid.can_extinguish() {
                if let Some(tile) = self.world.tile_world(bullet.x, bullet.y) {
                    if crate::entities::Fires::has(self.world, tile.x as i32, tile.y as i32) {
                        let position = tile.pos();
                        crate::entities::Fires::extinguish(
                            self.world,
                            Some(position),
                            100.0,
                            delta,
                            self.frame,
                        );
                        bullet.remove(definition, self)?;
                        self.hit(bullet, definition, bullet.x, bullet.y)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn hit(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        if let BulletDefinition::Liquid(liquid) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            self.liquid_hit(bullet, &liquid, x, y)?;
            return Ok(());
        }
        self.hit_effects(bullet, definition, x, y, true)?;
        Ok(())
    }
    fn hit_entity(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        target: EntityId,
        health: f32,
    ) -> std::io::Result<()> {
        let reference = self.hit_units.borrow()[&target].clone();
        self.hit_entity_ref(bullet, definition, &reference, health)
    }
    fn hit_entity_ref(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        reference: &crate::entities::UnitRef,
        mut health: f32,
    ) -> std::io::Result<()> {
        let units = &mut self.units;
        let target_unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
        let was_dead = target_unit.dead;
        let mut amount = bullet.damage;
        let shield = target_unit.shield_comp.shield.max(0.0);
        if definition.max_damage_fraction > 0.0 {
            let cap = target_unit.max_health * definition.max_damage_fraction + shield;
            amount = amount.min(cap);
            health = health.min(cap);
        } else {
            health += shield;
        }
        let lifesteal = target_unit.health.min(amount).max(0.0) * definition.lifesteal;
        if definition.lifesteal > 0.0 {
            if let Some(reference) = &bullet.owner_unit {
                units
                    .resolve_ref_mut(self.world, reference, self.detached.as_deref_mut())
                    .heal(lifesteal);
            } else if let Some(reference) = &bullet.owner_building {
                crate::world::blocks::defense::block_unit_world::heal_building_ref(
                    self.world,
                    self.combat,
                    units,
                    self.frame,
                    reference,
                    lifesteal,
                    self.detached.as_deref_mut(),
                    self.detached_building.as_deref_mut(),
                )?;
            } else if let Some(owner) = bullet.owner {
                if let Some(owner) = self
                    .detached
                    .as_deref_mut()
                    .filter(|unit| unit.id == owner)
                    .or_else(|| units.unit_mut(owner))
                {
                    owner.heal(lifesteal);
                } else if let Some(owner) = self.world.buildings.get(&owner) {
                    let reference = owner.object_ref();
                    crate::world::blocks::defense::block_unit_world::heal_building_ref(
                        self.world,
                        self.combat,
                        units,
                        self.frame,
                        &reference,
                        lifesteal,
                        self.detached.as_deref_mut(),
                        self.detached_building.as_deref_mut(),
                    )?;
                }
            }
        }
        units.damage_ref_frame(
            self.world,
            self.combat,
            self.frame,
            &reference,
            amount,
            if definition.pierce_armor {
                None
            } else {
                Some(definition.armor_multiplier)
            },
            true,
            self.detached.as_deref_mut(),
        )?;
        let target_type = units
            .resolve_ref(self.world, &reference, self.detached.as_deref())
            .type_ref();
        let knockback_multiplier = units.resolve_unit_type(target_type).knockback_multiplier;
        if knockback_multiplier > 0.0 {
            let unit = units.resolve_ref_mut(self.world, &reference, self.detached.as_deref_mut());
            let mut impulse = Vec2::new(unit.x - bullet.x, unit.y - bullet.y);
            impulse
                .nor()
                .scl(definition.knockback * 80.0 * knockback_multiplier);
            if definition.impact {
                impulse.set_angle(
                    bullet.rotation()
                        + if definition.knockback < 0.0 {
                            180.0
                        } else {
                            0.0
                        },
                );
            }
            unit.impulse(impulse);
        }
        if Mathf::chance(&mut self.world.rng, definition.status_chance as f64) {
            if let Some(status) = definition.status.as_ref() {
                let wave_team = self.frame.state.rules.borrow().wave_team;
                units.apply_status_ref(
                    self.world,
                    self.combat,
                    &reference,
                    status,
                    definition.status_duration,
                    wave_team,
                    self.detached.as_deref_mut(),
                    self.frame,
                )?;
            }
        }
        let mut damage_event = self.combat.bullet_damage_event.clone();
        self.frame.fire_combat_event(
            self.world,
            units,
            self.combat,
            damage_event
                .set(reference.clone(), bullet.identity.clone()),
            self.detached.as_deref_mut(),
            self.detached_building.as_deref_mut(),
            Some(bullet),
        )?;
        self.combat.events.push(CombatEvent::EntityHit {
            entity: reference.id(),
            bullet: bullet.id,
            damage: bullet.damage,
            pierce_armor: definition.pierce_armor,
            armor_multiplier: definition.armor_multiplier,
        });
        if !was_dead
            && units
                .resolve_ref(self.world, &reference, self.detached.as_deref())
                .dead
        {
            self.frame.fire_combat_event(
                self.world,
                units,
                self.combat,
                &mut crate::game::event_type::UnitBulletDestroyEvent::new(
                    Some(reference.clone()),
                    Some(bullet.identity.clone()),
                ),
                self.detached.as_deref_mut(),
                self.detached_building.as_deref_mut(),
                Some(bullet),
            )?;
            self.combat.events.push(CombatEvent::UnitBulletDestroyed {
                unit: reference.id(),
                bullet: bullet.id,
            });
        }
        if let BulletDefinition::Rail(rail) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            let target = units.resolve_ref(self.world, &reference, self.detached.as_deref());
            rail.handle_pierce(bullet, health, target.x, target.y, self);
        } else if definition.handle_pierce(bullet, health) {
            bullet.remove(definition, self)?;
        }
        Ok(())
    }
    fn hit_tile(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        building: EntityId,
        x: f32,
        y: f32,
        initial_health: f32,
        direct: bool,
    ) -> std::io::Result<()> {
        let reference = self.capture_building(building);
        self.hit_tile_ref(bullet, definition, &reference, x, y, initial_health, direct)
    }
    fn hit_tile_ref(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        reference: &crate::world::BuildingRef,
        x: f32,
        y: f32,
        initial_health: f32,
        direct: bool,
    ) -> std::io::Result<()> {
        if let BulletDefinition::Rail(rail) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            rail.hit_tile(bullet, x, y, initial_health, self);
            return Ok(());
        }
        let target = self.building_reference(reference);
        if definition.make_fire && target.team != bullet.team {
            self.create_fire_at_tile(Some(target.tile))?;
        }
        let target = self.building_reference(reference);
        if definition.heals()
            && target.team == bullet.team
            && self.world.resolve_block(&target.block).subclass.as_deref() != Some("ConstructBlock")
        {
            let (tx, ty, block) = (target.x, target.y, target.block.clone());
            self.frame.emit_effect_data(
                &self.world.timers,
                &definition.heal_effect,
                tx,
                ty,
                0.0,
                definition.heal_color,
                Some(std::rc::Rc::new(crate::entities::effect::BlockEffectData { block })),
                None,
                None,
            );
            let amount = definition.heal_percent / 100.0 * self.building_reference(reference).max_health
                + definition.heal_amount;
            self.heal_building_reference(reference, amount)?;
            let target = self.building_reference(reference);
            let (tx, ty) = (target.x, target.y);
            let pitch = 1.0 + self.world.rng.range(0.1);
            self.frame.services.sound_at(
                &mut self.world.rng, &definition.heal_sound, tx, ty, pitch, definition.heal_sound_volume,
            );
            self.hit(bullet, definition, bullet.x, bullet.y)?;
        } else if target.team != bullet.team && direct {
            self.hit(bullet, definition, bullet.x, bullet.y)?;
            if definition.lifesteal > 0.0 {
                if let Some(owner) = bullet.owner {
                    let remaining = self.building_reference(reference).health;
                    let amount = remaining.min(definition.damage).max(0.0) * definition.lifesteal;
                    if let Some(reference) = &bullet.owner_unit {
                        self.units
                            .resolve_ref_mut(self.world, reference, self.detached.as_deref_mut())
                            .heal(amount);
                    } else if let Some(reference) = &bullet.owner_building {
                        self.heal_building_reference(reference, amount)?;
                    } else if let Some(unit) = self
                        .detached
                        .as_deref_mut()
                        .filter(|unit| unit.id == owner)
                        .or_else(|| self.units.unit_mut(owner))
                    {
                        unit.heal(amount);
                    } else if let Some(building) = self.world.buildings.get(&owner) {
                        let reference = building.object_ref();
                        self.heal_building_reference(&reference, amount)?;
                    }
                }
            }
        }
        if definition.handle_pierce(bullet, initial_health) {
            bullet.remove(definition, self)?;
        }
        let _ = (x, y); // the base BulletType uses the bullet coordinate for hit effects.
        Ok(())
    }
    fn despawned(&mut self, bullet: &mut Bullet, definition: &BulletType) -> std::io::Result<()> {
        if definition.despawn_hit {
            if let BulletDefinition::Liquid(liquid) =
                self.combat.bullet_types[bullet.type_id as usize].clone()
            {
                self.liquid_hit(bullet, &liquid, bullet.x, bullet.y)?;
            } else {
                self.hit_effects(bullet, definition, bullet.x, bullet.y, false)?;
            }
        } else {
            self.create_units(bullet, definition, bullet.x, bullet.y)?;
        }
        self.frame.emit_plain_effect(
            &self.world.timers,
            &definition.despawn_effect,
            bullet.x,
            bullet.y,
            bullet.rotation(),
            definition.hit_color,
        );
        let pitch = 1.0 + self.world.rng.range(definition.hit_sound_pitch_range);
        self.frame.services.sound_at(
            &mut self.world.rng, &definition.despawn_sound, bullet.x, bullet.y, pitch, 1.0,
        );
        self.combat.events.push(CombatEvent::Shake {
            x: bullet.x,
            y: bullet.y,
            intensity: definition.despawn_shake,
            duration: definition.despawn_shake,
        });
        if let BulletDefinition::Liquid(liquid_type) =
            &self.combat.bullet_types[bullet.type_id as usize]
        {
            let liquid = self.world.liquids.resolve(liquid_type.liquid.as_ref().unwrap());
            if !liquid.will_boil(
                self.frame
                    .state
                    .env_attrs
                    .get(crate::world::meta::Attribute::HEAT),
            ) {
                self.frame.emit_plain_effect(
                    &self.world.timers,
                    &definition.hit_effect,
                    bullet.x,
                    bullet.y,
                    bullet.rotation(),
                    liquid.color,
                );
            }
        }
        if let BulletDefinition::MassDriver(driver) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            driver.despawned_after_base(bullet, self);
        }
        Ok(())
    }
    fn removed(&mut self, bullet: &mut Bullet, definition: &BulletType) -> std::io::Result<()> {
        self.combat.events.push(CombatEvent::Removed {
            id: bullet.id,
            bullet_type: bullet.type_id,
            x: bullet.x,
            y: bullet.y,
            absorbed: bullet.absorbed,
        });
        if definition.trail_length > 0 {
            if let Some(trail) = &bullet.trail {
                if trail.size() > 0 {
                    self.frame.emit_effect_data(
                        &self.world.timers,
                        "trailFade",
                        bullet.x,
                        bullet.y,
                        definition.trail_width,
                        definition.trail_color,
                        Some(std::rc::Rc::new(std::cell::RefCell::new(trail.copy()))),
                        None,
                        None,
                    );
                }
            }
        }
        if bullet.frags == 0 && definition.frag_on_despawn && definition.frag_bullet.is_some() {
            self.frags(bullet, definition, bullet.x, bullet.y)?;
        }
        Ok(())
    }
}

impl crate::entities::bullet::emp_bullet_type::EmpContext for CombatContext<'_, '_, '_, '_> {
    fn emp_buildings(
        &self,
        x: f32,
        y: f32,
        radius: f32,
    ) -> Vec<crate::entities::bullet::emp_bullet_type::EmpBuilding> {
        self.world
            .block_indexer
            .all_buildings(self.world, &BuildingIndexContext::new(self.world, self.units.world).with_detached(
                        self.detached_building.as_deref().as_slice(), self.detached.as_deref().as_slice(), &[],
                    ), x, y, radius)
            .into_iter()
            .map(|id| {
                self.capture_building(id);
                self.emp_building(id)
            })
            .collect()
    }
    fn emp_building(&self, id: EntityId) -> crate::entities::bullet::emp_bullet_type::EmpBuilding {
        let building = self.captured_building(id);
        let block = self.world.resolve_block(&building.block);
        crate::entities::bullet::emp_bullet_type::EmpBuilding {
            target: Self::target_snapshot(building),
            has_power: block.has_power,
            can_overdrive: block.can_overdrive,
            time_scale: building.time_scale,
            max_health: building.max_health,
            size: block.size,
            block: building.block.clone(),
            power_produced: building
                .power
                .as_ref()
                .map(|power| self.world.power_graph(power.graph).last_power_produced()),
        }
    }
    fn emp_units(&self, team: TeamId, x: f32, y: f32, radius: f32) -> Vec<BulletTarget> {
        let units = &self.units;
        units
            .enemy_units_in_rect(
                self.world,
                team,
                crate::arc::math::geom::Rect::new(
                    x - radius,
                    y - radius,
                    radius * 2.0,
                    radius * 2.0,
                ),
                self.detached.as_deref(),
            )
            .into_iter()
            .filter_map(|reference| {
                let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
                if unit.within(x, y, radius + unit.hit_size / 2.0)
                    && unit.hittable(units.resolve_unit_type(unit.type_ref()))
                {
                    self.hit_units.borrow_mut().insert(unit.id, reference);
                    Some(Self::unit_snapshot(unit))
                } else {
                    None
                }
            })
            .collect()
    }
    fn emp_boost(&mut self, id: EntityId, scale: f32, duration: f32) {
        let reference = self.capture_building(id);
        let can_overdrive = self
            .world
            .resolve_block(&self.building_reference(&reference).block)
            .can_overdrive;
        self.building_reference_mut(&reference)
            .apply_boost(scale, duration, can_overdrive);
    }
    fn emp_slowdown(&mut self, id: EntityId, scale: f32, duration: f32) {
        let reference = self.capture_building(id);
        self.building_reference_mut(&reference)
            .apply_slowdown(scale, duration);
    }
    fn emp_heal(&mut self, id: EntityId, amount: f32) -> std::io::Result<()> {
        let reference = self.capture_building(id);
        self.heal_building_reference(&reference, amount)
    }
    fn emp_damage_building(&mut self, id: EntityId, amount: f32) -> std::io::Result<()> {
        let reference = self.capture_building(id);
        crate::world::blocks::defense::block_unit_world::damage_building_direct_ref(
            self.world,
            self.combat,
            &mut self.units,
            self.frame,
            &reference,
            amount,
            self.detached.as_deref_mut(),
            self.detached_building.as_deref_mut(),
        )
    }
    fn emp_damage_unit(&mut self, id: EntityId, amount: f32) -> std::io::Result<()> {
        let reference = self.hit_units.borrow()[&id].clone();
        self.units.damage_ref_frame(
            self.world,
            self.combat,
            self.frame,
            &reference,
            amount,
            Some(1.0),
            true,
            self.detached.as_deref_mut(),
        )?;
        Ok(())
    }
    fn emp_status(&mut self, id: EntityId, status: &crate::type_::StatusEffectRef, duration: f32) -> std::io::Result<()> {
        let reference = self.hit_units.borrow()[&id].clone();
        let units = &mut self.units;
        let wave_team = self.frame.state.rules.borrow().wave_team;
        units.apply_status_ref(
            self.world,
            self.combat,
            &reference,
            status,
            duration,
            wave_team,
            self.detached.as_deref_mut(),
            self.frame,
        )
    }
    fn emp_chance(&mut self, chance: f32) -> bool {
        Mathf::chance(&mut self.world.rng, chance as f64)
    }
    fn emp_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        data: crate::entities::bullet::emp_bullet_type::EmpEffectData,
    ) {
        use crate::entities::bullet::emp_bullet_type::EmpEffectData;
        if self.frame.services.headless {
            return;
        }
        let (data, parent, parent_transform): (
            Option<crate::entities::effect::EffectData>,
            Option<EntityId>,
            Option<crate::entities::comp::ParentTransform>,
        ) = match data {
            EmpEffectData::None => (None, None, None),
            EmpEffectData::Block(block) => (
                Some(std::rc::Rc::new(crate::entities::effect::BlockEffectData {
                    block,
                })),
                None,
                None,
            ),
            EmpEffectData::Target(id) => {
                let unit_reference = self.hit_units.borrow().get(&id).cloned();
                if let Some(reference) = unit_reference {
                    let unit =
                        self.units
                            .resolve_ref(self.world, &reference, self.detached.as_deref());
                    let transform = crate::entities::comp::ParentTransform {
                        position: Vec2::new(unit.x, unit.y),
                        rotation: Some(unit.rotation),
                    };
                    (Some(std::rc::Rc::new(reference)), Some(id), Some(transform))
                } else {
                    let reference = self.capture_building(id);
                    let building = self.building_reference(&reference);
                    let position = Vec2::new(building.x, building.y);
                    let definition = self.frame.effects.find_or_register(name, self.frame.services.headless).unwrap();
                    let rotation = if definition.follow_parent && definition.rot_with_parent {
                        crate::world::blocks::units::repair_turret_parent::rotation(
                            self.world,
                            self.units.world,
                            &reference,
                            self.detached.as_deref(),
                        )
                    } else {
                        None
                    };
                    let transform = crate::entities::comp::ParentTransform { position, rotation };
                    (Some(std::rc::Rc::new(reference)), Some(id), Some(transform))
                }
            }
        };
        self.frame.emit_effect_data(
            &self.world.timers,
            name,
            x,
            y,
            rotation,
            color,
            data,
            parent,
            parent_transform,
        );
    }
}
impl crate::entities::bullet::sap_bullet_type::SapContext for CombatContext<'_, '_, '_, '_> {
    fn sap_units(
        &self,
        team: TeamId,
        rect: crate::arc::math::geom::Rect,
        air: bool,
        ground: bool,
    ) -> Vec<crate::entities::bullet::sap_bullet_type::SapUnit> {
        let units = &self.units;
        units
            .enemy_units_in_rect(self.world, team, rect, self.detached.as_deref())
            .into_iter()
            .map(|reference| {
                let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
                self.hit_units.borrow_mut().insert(unit.id, reference);
                crate::entities::bullet::sap_bullet_type::SapUnit {
                    target: Self::unit_snapshot(unit),
                    hitbox: unit.hitbox.hitbox(unit.x, unit.y),
                    targetable: unit.targetable(units.resolve_unit_type(unit.type_ref()), team),
                    check_target: unit.check_target(air, ground),
                }
            })
            .collect()
    }
    fn sap_heal_owner(&mut self, bullet: &Bullet, amount: f32) -> std::io::Result<()> {
        if let Some(reference) = &bullet.owner_unit {
            self.units
                .resolve_ref_mut(self.world, reference, self.detached.as_deref_mut())
                .heal(amount);
        } else if let Some(reference) = &bullet.owner_building {
            self.heal_building_reference(reference, amount)?;
        }
        Ok(())
    }
    fn sap_set_target(
        &mut self,
        bullet: &mut Bullet,
        target: Option<BulletTarget>,
        endpoint: Vec2,
    ) {
        use crate::entities::comp::bullet_comp::BulletPositionData;
        bullet.data_position = Some(match target {
            Some(target) => {
                if let Some(reference) = self.hit_units.borrow().get(&target.id) {
                    BulletPositionData::Unit(reference.clone())
                } else {
                    BulletPositionData::Building(self.capture_building(target.id))
                }
            }
            None => BulletPositionData::Position(endpoint),
        });
    }
}
impl crate::entities::bullet::interceptor_bullet_type::InterceptorContext
    for CombatContext<'_, '_, '_, '_>
{
    fn interceptor_target(
        &self,
        bullet: &Bullet,
    ) -> Option<crate::entities::bullet::interceptor_bullet_type::InterceptorTarget> {
        bullet.data_bullet.as_ref().map(|handle| {
            let other = self.combat.captured_bullet_ref(handle);
            crate::entities::bullet::interceptor_bullet_type::InterceptorTarget {
                identity: handle.clone(),
                added: other.added,
                position: Vec2::new(other.x, other.y),
                delta: Vec2::new(other.delta_x, other.delta_y),
                hit_size: other.hit_size,
            }
        })
    }
    fn interceptor_clear_target(&mut self, bullet: &mut Bullet) {
        bullet.data_bullet = None;
    }
    fn interceptor_target_damage(
        &self,
        target: &crate::entities::entity_pool::EntityHandle,
    ) -> f32 {
        self.combat.captured_bullet_ref(target).damage
    }
    fn interceptor_damage_target(
        &mut self,
        target: &crate::entities::entity_pool::EntityHandle,
        amount: f32,
    ) {
        self.combat.captured_bullet_mut(target).damage -= amount;
    }
    fn interceptor_remove_target(
        &mut self,
        target: &crate::entities::entity_pool::EntityHandle,
    ) -> std::io::Result<()> {
        if !self.combat.captured_bullet_ref(target).added {
            return Ok(());
        } // Generated remove guard.
        let mut bullet = self.combat.take_captured_bullet(target);
        let definition = self.combat.bullet_types[bullet.type_id as usize].clone();
        let result = bullet.remove(&definition, self);
        self.combat.store_bullet(bullet);
        result
    }
}
impl crate::entities::bullet::point_bullet_type::PointContext for CombatContext<'_, '_, '_, '_> {
    fn point_units(
        &self,
        team: TeamId,
        rect: crate::arc::math::geom::Rect,
        air: bool,
        ground: bool,
    ) -> Vec<crate::entities::bullet::point_bullet_type::PointUnit> {
        let units = &self.units;
        units
            .enemy_units_in_rect(self.world, team, rect, self.detached.as_deref())
            .into_iter()
            .map(|reference| {
                let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
                self.hit_units.borrow_mut().insert(unit.id, reference);
                crate::entities::bullet::point_bullet_type::PointUnit {
                    target: Self::unit_snapshot(unit),
                    hitbox: unit.hitbox.hitbox(unit.x, unit.y),
                    hit_size: unit.hit_size,
                    dead: unit.dead,
                    hittable: unit.hittable(units.resolve_unit_type(unit.type_ref())),
                    check_target: unit.check_target(air, ground),
                }
            })
            .collect()
    }
    fn point_trail_effect(&mut self, name: &str, x: f32, y: f32, rotation: f32) {
        self.frame.emit_plain_effect(
            &self.world.timers,
            name,
            x,
            y,
            rotation,
            crate::arc::graphics::Color::WHITE,
        );
    }
}
impl crate::entities::bullet::point_laser_bullet_type::PointLaserContext
    for CombatContext<'_, '_, '_, '_>
{
    fn point_laser_building_at(&self, x: i32, y: i32) -> Option<crate::world::BuildingRef> {
        self.world.tile(x, y).and_then(|tile| tile.build.clone())
    }
    fn point_laser_units(&self, team: TeamId, rect: crate::arc::math::geom::Rect) -> Vec<crate::entities::UnitRef> {
        self.units.enemy_units_in_rect(self.world, team, rect, self.detached.as_deref())
    }
    fn point_laser_unit_collides(&self, reference: &crate::entities::UnitRef, air: bool, ground: bool) -> bool {
        let unit = self.units.resolve_ref(self.world, reference, self.detached.as_deref());
        unit.check_target(air, ground) && unit.hittable(self.units.resolve_unit_type(unit.type_ref()))
    }
    fn point_laser_unit_collision(
        &mut self,
        reference: &crate::entities::UnitRef,
        bullet: &mut Bullet,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        self.units.controller_hit_ref(
            self.world,
            reference,
            bullet,
            self.frame,
            self.detached.as_deref(),
            None,
        );
        self.combat.events.push(CombatEvent::UnitCollision {
            unit: reference.id(),
            bullet: bullet.id,
            x,
            y,
        });
        Ok(())
    }
    fn point_laser_chance_delta(&mut self, chance: f32, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.world.rng, chance as f64, delta)
    }
    fn point_laser_random_range(&mut self, range: f32) -> f32 {
        self.world.rng.range(range)
    }
    fn point_laser_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
    ) {
        self.frame
            .emit_plain_effect(&self.world.timers, name, x, y, rotation, color);
    }
    fn point_laser_spawn(
        &mut self,
        bullet: &Bullet,
        bullet_type: ContentId,
        x: f32,
        y: f32,
        angle: f32,
    ) -> std::io::Result<()> {
        self.create(BulletSpawn::child(bullet, bullet_type, x, y, angle))?;
        Ok(())
    }
    fn point_laser_shake(&mut self, x: f32, y: f32, shake: f32) {
        self.combat.events.push(CombatEvent::Shake {
            x,
            y,
            intensity: shake,
            duration: shake,
        });
    }
}
pub(super) struct CombatDrawQuery<'a> {
    pub(super) world: &'a World,
    pub(super) units: &'a crate::entities::UnitWorld,
}
impl crate::entities::damage_laser::LineQueryContext for CombatDrawQuery<'_> {
    fn query_building_at(&self, x: i32, y: i32) -> Option<BulletBuilding> {
        let building = self.world.build(x, y)?;
        let block = self.world.resolve_block(&building.block);
        Some(BulletBuilding {
            target: CombatContext::target_snapshot(building),
            tile_position: building.tile,
            under_bullets: block.under_bullets,
            dead: building.dead,
            absorb_lasers: block.absorb_lasers,
        })
    }
    fn query_building_collides(&mut self, _bullet: &Bullet, building: EntityId) -> bool {
        let building = &self.world.buildings[&building];
        self.world
            .defense
            .collides(building)
            .or_else(|| {
                self.world
                    .processors
                    .building_collides(self.world.resolve_block(&building.block))
            })
            .unwrap_or(true) // BuildingComp.collide for classes without an override.
    }
    fn query_aim_building(&self, tile: TilePosition) -> Option<EntityId> {
        self.world.tile_at(tile).and_then(|tile| tile.build_id())
    }
    fn query_units(
        &self,
        team: TeamId,
        rect: crate::arc::math::geom::Rect,
        air: bool,
        ground: bool,
    ) -> Vec<crate::entities::damage_laser::LineUnit> {
        self.units
            .enemy_units_in_rect(self.world, team, rect, None)
            .into_iter()
            .map(|reference| self.units.resolve_ref(self.world, &reference, None))
            .map(|unit| crate::entities::damage_laser::LineUnit {
                target: CombatContext::unit_snapshot(unit),
                hitbox: unit.hitbox.hitbox(unit.x, unit.y),
                hittable: unit.hittable(self.units.resolve_unit_type(unit.type_ref())),
                check_target: unit.check_target(air, ground),
            })
            .collect()
    }
}
impl crate::entities::damage_laser::LineDamageContext for CombatContext<'_, '_, '_, '_> {
    fn line_units(
        &self,
        team: TeamId,
        rect: crate::arc::math::geom::Rect,
        air: bool,
        ground: bool,
    ) -> Vec<crate::entities::damage_laser::LineUnit> {
        let units = &self.units;
        units
            .enemy_units_in_rect(self.world, team, rect, self.detached.as_deref())
            .into_iter()
            .map(|reference| {
                let unit = units.resolve_ref(self.world, &reference, self.detached.as_deref());
                self.hit_units.borrow_mut().insert(unit.id, reference);
                unit
            })
            .map(|u| crate::entities::damage_laser::LineUnit {
                target: Self::unit_snapshot(u),
                hitbox: u.hitbox.hitbox(u.x, u.y),
                hittable: u.hittable(units.resolve_unit_type(u.type_ref())),
                check_target: u.check_target(air, ground),
            })
            .collect()
    }
    fn line_building_at(
        &self,
        x: i32,
        y: i32,
    ) -> Option<(crate::world::BuildingRef, BulletBuilding)> {
        let reference = self.tile_building_reference(x, y)?;
        let building = self.line_building(&reference);
        Some((reference, building))
    }
    fn line_building(&self, reference: &crate::world::BuildingRef) -> BulletBuilding {
        let building = self.building_reference(reference);
        let block = self.world.resolve_block(&building.block);
        BulletBuilding {
            target: Self::target_snapshot(building),
            tile_position: building.tile,
            under_bullets: block.under_bullets,
            dead: building.dead,
            absorb_lasers: block.absorb_lasers,
        }
    }
    fn unit_collision(
        &mut self,
        unit: EntityId,
        bullet: &mut Bullet,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        let reference = self.hit_units.borrow()[&unit].clone();
        crate::entities::bullet::point_laser_bullet_type::PointLaserContext::point_laser_unit_collision(
            self, &reference, bullet, x, y,
        )
    }
}
impl crate::entities::bullet::rail_bullet_type::RailEffectContext
    for CombatContext<'_, '_, '_, '_>
{
    fn rail_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        endpoint: Option<Vec2>,
    ) {
        let data = endpoint
            .map(|position| std::rc::Rc::new(position) as crate::entities::effect::EffectData);
        self.frame.emit_effect_data(
            &self.world.timers,
            name,
            x,
            y,
            rotation,
            color,
            data,
            None,
            None,
        );
    }
}
pub(super) struct SchedulingContext<'a, 'frame, 'services> {
    pub(super) combat: &'a mut CombatWorld,
    pub(super) world: &'a mut World,
    pub(super) frame: &'a mut UnitFrameContext<'frame, 'services>,
}
pub(super) struct SuppressionRuntime<'a, 'u, 'frame, 'services> {
    pub(super) combat: &'a mut CombatWorld,
    pub(super) world: &'a mut World,
    pub(super) units: crate::entities::UnitCombatAccess<'u>,
    pub(super) detached: Option<&'u mut crate::entities::Unit>,
    pub(super) detached_building: Option<&'u mut Building>,
    pub(super) frame: &'a mut UnitFrameContext<'frame, 'services>,
}
impl SuppressionRuntime<'_, '_, '_, '_> {
    fn building_reference(&self, reference: &crate::world::BuildingRef) -> &Building {
        self.world.building_ref_parts(self.units.world).resolve(
            reference,
            self.detached_building.as_deref().as_slice(),
            self.detached.as_deref().as_slice(),
            &[],
        )
    }
    fn building_reference_mut(&mut self, reference: &crate::world::BuildingRef) -> &mut Building {
        crate::world::building_ref::BuildingRefPartsMut {
            buildings: &mut self.world.buildings,
            retired_buildings: &mut self.world.retired_buildings,
            payloads: &mut self.world.payloads.states,
            units: &mut self.units.world.units,
            block_units: &mut self.units.world.block_units,
            retired_units: &mut self.units.world.retired_units,
        }
        .resolve_with_detached(
            reference,
            self.detached_building.as_deref_mut(),
            self.detached.as_deref_mut(),
            None,
        )
    }
}
impl crate::entities::damage_suppression::SuppressionContext
    for SuppressionRuntime<'_, '_, '_, '_>
{
    type Building = crate::world::BuildingRef;
    type Source = crate::entities::damage_suppression::SuppressionSource;
    fn nearby_enemy_buildings(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
    ) -> Vec<Self::Building> {
        let captured = std::cell::RefCell::new(BTreeMap::new());
        let selected = self.world
            .block_indexer
            .each_block_with(
                self.world,
                &BuildingIndexContext::new(self.world, self.units.world).with_detached(
                    self.detached_building.as_deref().as_slice(),
                    self.detached.as_deref().as_slice(),
                    &[],
                ),
                None,
                x,
                y,
                range,
                |building| {
                    if building.team != team {
                        captured.borrow_mut().insert(building.id, building.object_ref());
                        true
                    } else {
                        false
                    }
                },
            );
        let mut captured = captured.into_inner();
        selected
            .into_iter()
            .map(|id| captured.remove(&id).unwrap())
            .collect()
    }
    fn building(
        &self,
        reference: &Self::Building,
    ) -> crate::entities::damage_suppression::SuppressionBuilding {
        let building = self.building_reference(reference);
        let block = self.world.resolve_block(&building.block);
        crate::entities::damage_suppression::SuppressionBuilding {
            x: building.x,
            y: building.y,
            size: block.size,
            heal_suppression_time: building.heal_suppression_time,
            was_recently_healed: building.was_recently_healed(60.0 * 12.0, self.world.time),
            suppressable: block.suppressable,
        }
    }
    fn time(&self) -> f32 {
        self.world.time
    }
    fn headless(&self) -> bool {
        self.combat.headless
    }
    fn apply_heal_suppression(
        &mut self,
        building: &Self::Building,
        amount: f32,
        color: crate::arc::graphics::Color,
    ) {
        let time = self.world.time;
        self.building_reference_mut(building)
            .apply_heal_suppression_color(amount, time, color);
    }
    fn chance(&mut self, chance: f32) -> bool {
        Mathf::chance(&mut self.world.rng, chance as f64)
    }
    fn random_max(&mut self, max: f32) -> f32 {
        self.world.rng.random_max(max)
    }
    fn random_range(&mut self, range: f32) -> f32 {
        self.world.rng.range(range)
    }
    fn schedule(
        &mut self,
        delay: f32,
        task: crate::entities::damage_suppression::SuppressionTask<Self::Building, Self::Source>,
    ) {
        self.world
            .timers
            .run(delay, SimulationTask::Combat(CombatTask::Suppression(task)));
    }
    fn effect(&mut self, x: f32, y: f32, color: crate::arc::graphics::Color, source: Self::Source) {
        use crate::entities::damage_suppression::SuppressionSource;
        let (data, parent, transform): (
            Option<crate::entities::effect::EffectData>,
            Option<EntityId>,
            Option<crate::entities::comp::ParentTransform>,
        ) = match source {
            SuppressionSource::None => (None, None, None),
            SuppressionSource::Position(position) => (Some(std::rc::Rc::new(position)), None, None),
            SuppressionSource::Unit(reference) => {
                let unit = self
                    .units
                    .resolve_ref(self.world, &reference, self.detached.as_deref());
                let parent = unit.id;
                let transform = crate::entities::comp::ParentTransform {
                    position: Vec2::new(unit.x, unit.y),
                    rotation: Some(unit.rotation),
                };
                (
                    Some(std::rc::Rc::new(reference)),
                    Some(parent),
                    Some(transform),
                )
            }
        };
        self.frame.emit_effect_data(
            &self.world.timers,
            "regenSuppressSeek",
            x,
            y,
            0.0,
            color,
            data,
            parent,
            transform,
        );
    }
}
impl crate::entities::dynamic_explosion::DynamicExplosionContext for SchedulingContext<'_, '_, '_> {
    fn random_max(&mut self, max: f32) -> f32 {
        self.world.rng.random_max(max)
    }
    fn schedule(&mut self, delay: f32, task: crate::entities::dynamic_explosion::ExplosionTask) {
        self.world
            .timers
            .run(delay, SimulationTask::Combat(CombatTask::Explosion(task)));
    }
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32) {
        self.frame.emit_plain_effect(
            &self.world.timers,
            name,
            x,
            y,
            rotation,
            crate::arc::graphics::Color::WHITE,
        );
    }
    fn shake(&mut self, x: f32, y: f32, intensity: f32, duration: f32) {
        self.frame.services.shake_at(intensity, duration, x, y);
    }
}
impl crate::entities::lightning::LightningContext for CombatContext<'_, '_, '_, '_> {
    fn create_damage_bullet(
        &mut self,
        branch: crate::entities::lightning::LightningBranch,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> std::io::Result<()> {
        let mut spawn = BulletSpawn::new(branch.bullet_type, branch.team, x, y, rotation);
        spawn.owner = branch.owner;
        spawn.owner_unit = branch.owner_unit;
        spawn.owner_building = branch.owner_building;
        spawn.owner_bullet = branch.owner_bullet;
        spawn.damage = branch.damage * branch.damage_multiplier;
        spawn.damage_multiplier = branch.damage_multiplier;
        self.create(spawn)?;
        Ok(())
    }
    fn jitter(&mut self, range: f32) -> f32 {
        self.world.rng.range(range)
    }
    fn insulated_enemy(&self, team: TeamId, x: i32, y: i32) -> bool {
        self.tile_building_reference(x, y).is_some_and(|reference| {
            let building = self.building_reference(&reference);
            building.team != team && self.world.resolve_block(&building.block).insulated
        })
    }
    fn nearby_enemy_units(
        &self,
        team: TeamId,
        rect: crate::arc::math::geom::Rect,
    ) -> Vec<crate::entities::lightning::LightningTarget> {
        let units = &self.units;
        units
            .enemy_units_in_rect(self.world, team, rect, self.detached.as_deref())
            .into_iter()
            .map(|reference| units.resolve_ref(self.world, &reference, self.detached.as_deref()))
            .map(|u| crate::entities::lightning::LightningTarget {
                id: u.id,
                position: Vec2::new(u.x, u.y),
                flying: u.is_flying(),
                grounded: u.is_grounded(),
            })
            .collect()
    }
    fn lightning_effect(
        &mut self,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        lines: Vec<Vec2>,
    ) {
        self.frame.emit_effect_data(
            &self.world.timers,
            "lightning",
            x,
            y,
            rotation,
            color,
            Some(std::rc::Rc::new(lines)),
            None,
            None,
        );
    }
}
impl damage::TileDamageWorld for CombatContext<'_, '_, '_, '_> {
    fn width(&self) -> i32 {
        self.world.width()
    }
    fn height(&self) -> i32 {
        self.world.height()
    }
    fn building_at(&self, x: i32, y: i32) -> Option<damage::ExplosionBuilding> {
        let reference = self.tile_building_reference(x, y)?;
        let b = self.building_reference(&reference);
        Some(damage::ExplosionBuilding {
            id: b.id,
            team: b.team,
            health: b.health,
            size: self.world.resolve_block(&b.block).size,
        })
    }
    fn damage_building(
        &mut self,
        id: EntityId,
        source: Option<crate::entities::entity_pool::EntityHandle>,
        team: Option<TeamId>,
        amount: f32,
    ) -> std::io::Result<()> {
        let reference = self.capture_building(id);
        crate::world::blocks::defense::block_unit_world::damage_building_ref(
            self.world,
            self.combat,
            &mut self.units,
            self.frame,
            &reference,
            team,
            source,
            amount,
            self.detached.as_deref_mut(),
            self.detached_building.as_deref_mut(),
            None,
        )
    }
}

// FireBulletType's own update creates Fire before its two effect chances.
impl crate::entities::bullet::fire_bullet_type::FireBulletContext
    for CombatContext<'_, '_, '_, '_>
{
    fn fire_chance_delta(&mut self, chance: f32, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.world.rng, chance as f64, delta)
    }
    fn fire_create(&mut self, x: f32, y: f32) -> std::io::Result<()> {
        self.create_fire(x, y)
    }
    fn fire_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
    ) {
        self.frame
            .emit_plain_effect(&self.world.timers, name, x, y, rotation, color);
    }
}
