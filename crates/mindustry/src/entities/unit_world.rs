// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/type/UnitType.java
//! Canonical entity ownership and dispatch of the upstream unit components.
use crate::arc::math::geom::{QuadTree, Rect};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand, Vec2},
    },
    core::World,
    entities::{
        CombatWorld,
        comp::{
            ShieldDamage,
            unit_comp::{Unit, UnitEvent},
        },
        units::{
            unit_controller::assign_kind,
            weapon_mount::{WeaponEvent, WeaponTarget, WeaponTargetId},
        },
    },
    game::Rules,
    type_::{StatusEffect, UnitEntityKind, UnitType},
};
use std::collections::BTreeMap;

/// The source group tree and TeamData trees have different rebuild algorithms.
/// Both store identities into the one canonical unit store.
pub struct UnitSpatialIndex {
    pub group: QuadTree<EntityId>,
    pub teams: BTreeMap<TeamId, QuadTree<EntityId>>,
    pub present: Vec<TeamId>,
}
impl Default for UnitSpatialIndex {
    fn default() -> Self {
        Self {
            group: QuadTree::new(Rect::new(0.0, 0.0, 0.0, 0.0)),
            teams: BTreeMap::new(),
            present: Vec::new(),
        }
    }
}
impl UnitSpatialIndex {
    fn resize(&mut self, bounds: Rect) {
        let current = self.group.bounds;
        if (current.x, current.y, current.width, current.height)
            != (bounds.x, bounds.y, bounds.width, bounds.height)
        {
            self.group = QuadTree::new(bounds);
            self.teams.clear();
        }
    }
    /// Resolve live hitboxes at query time, including a unit detached for its update.
    /// A removed identity has no live hitbox; its stale tree entry expires on rebuild.
    pub fn intersect_with(
        &self,
        team: Option<TeamId>,
        rectangle: Rect,
        mut hitbox: impl FnMut(EntityId) -> Option<Rect>,
    ) -> Vec<EntityId> {
        let tree = match team {
            Some(team) => match self.teams.get(&team) {
                Some(tree) => tree,
                None => return Vec::new(),
            },
            None => &self.group,
        };
        let mut result = Vec::new();
        tree.intersect_candidates(rectangle, &mut |id| {
            if hitbox(id).is_some_and(|bounds| bounds.overlaps(rectangle)) {
                result.push(id);
            }
        });
        result
    }
}

pub struct UnitTransferFailure {
    pub unit: EntityId,
    pub controller: Box<crate::ai::types::ControllerState>,
    pub error: crate::world::blocks::payloads::PayloadRuntimeError,
}

pub struct UnitWorld {
    pub units: BTreeMap<EntityId, Unit>,
    pub block_units: BTreeMap<EntityId, super::comp::block_unit_comp::BlockUnitComp>,
    pub retired_units: BTreeMap<u64, Unit>,
    pub unit_group: super::entity_group::EntityIdGroup,
    pub unit_index: UnitSpatialIndex,
    pub builder_events: Vec<super::comp::builder_comp::BuilderEvent>,
    pub mining: super::comp::miner_comp::MiningRuntime,
    pub unit_types: BTreeMap<ContentId, std::sync::Arc<UnitType>>,
    pub status_effects: Vec<StatusEffect>,
    pub boss_status: ContentId,
    pub rules: Rules,
    pub headless: bool,
    pub network_client: bool,
    pub environment_heat: f32,
    pub ability_events: Vec<super::unit_abilities::AbilityEvent>,
    pub events: Vec<UnitEvent>,
    pub weapon_events: Vec<WeaponEvent>,
    pub ai: crate::ai::types::AiRuntime,
    pub random: Rand,
    pub last_delta: f32,
}
impl Default for UnitWorld {
    fn default() -> Self {
        Self {
            units: BTreeMap::new(),
            block_units: BTreeMap::new(),
            retired_units: BTreeMap::new(),
            unit_group: super::entity_group::EntityIdGroup::new(),
            unit_index: UnitSpatialIndex::default(),
            builder_events: Vec::new(),
            mining: super::comp::miner_comp::MiningRuntime::default(),
            unit_types: BTreeMap::new(),
            status_effects: Vec::new(),
            boss_status: crate::content::StatusEffects::BOSS,
            rules: Rules::default(),
            headless: false,
            network_client: false,
            environment_heat: 0.0,
            ability_events: Vec::new(),
            events: Vec::new(),
            weapon_events: Vec::new(),
            ai: crate::ai::types::AiRuntime::default(),
            random: Rand::new(0),
            last_delta: 1.0,
        }
    }
}
impl UnitWorld {
    pub fn resolve_ref<'a>(
        &'a self,
        world: &'a World,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&'a Unit>,
    ) -> &'a Unit {
        use super::unit_ref::{find_in_payload, find_in_unit};
        detached
            .and_then(|unit| find_in_unit(unit, reference))
            .or_else(|| {
                self.units
                    .values()
                    .find_map(|unit| find_in_unit(unit, reference))
            })
            .or_else(|| {
                self.block_units
                    .values()
                    .find_map(|proxy| find_in_unit(&proxy.unit, reference))
            })
            .or_else(|| {
                world.payloads.states.values().find_map(|state| {
                    state
                        .payload()
                        .and_then(|payload| find_in_payload(payload, reference))
                })
            })
            .or_else(|| {
                self.retired_units
                    .values()
                    .find_map(|unit| find_in_unit(unit, reference))
            })
            .expect("Referenced Unit object must remain in its canonical owning slot")
    }
    pub fn resolve_ref_mut<'a>(
        &'a mut self,
        world: &'a mut World,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&'a mut Unit>,
    ) -> &'a mut Unit {
        use super::unit_ref::{find_in_payload_mut, find_in_unit_mut};
        if let Some(unit) = detached {
            if let Some(found) = find_in_unit_mut(unit, reference) {
                return found;
            }
        }
        for unit in self.units.values_mut() {
            if let Some(found) = find_in_unit_mut(unit, reference) {
                return found;
            }
        }
        for proxy in self.block_units.values_mut() {
            if let Some(found) = find_in_unit_mut(&mut proxy.unit, reference) {
                return found;
            }
        }
        for state in world.payloads.states.values_mut() {
            if let Some(payload) = state.payload_mut() {
                if let Some(found) = find_in_payload_mut(payload, reference) {
                    return found;
                }
            }
        }
        for unit in self.retired_units.values_mut() {
            if let Some(found) = find_in_unit_mut(unit, reference) {
                return found;
            }
        }
        panic!("Referenced Unit object must remain in its canonical owning slot")
    }
    pub fn retain_removed(&mut self, unit: Unit) {
        self.retired_units.insert(unit.object_id, unit);
    }
    pub fn collect_retired(&mut self) {
        self.retired_units
            .retain(|_, unit| unit.reference.reference_count() > 1);
    }
    pub fn unit(&self, id: EntityId) -> Option<&Unit> {
        self.units
            .get(&id)
            .or_else(|| self.block_units.get(&id).map(|proxy| &proxy.unit))
    }
    pub fn unit_mut(&mut self, id: EntityId) -> Option<&mut Unit> {
        self.units
            .get_mut(&id)
            .or_else(|| self.block_units.get_mut(&id).map(|proxy| &mut proxy.unit))
    }
    pub fn estimate_dps(
        &self,
        type_id: ContentId,
        bullets: &[super::bullet::BulletDefinition],
    ) -> f32 {
        self.unit_type(type_id)
            .estimate_dps(bullets, &|other| self.estimate_dps(other, bullets))
    }
    /// Teams.updateTeamStats uses ordered insert, not EntityCollisions.fill.
    pub fn update_team_index(&mut self, bounds: Rect, present: &[TeamId]) {
        self.unit_index.resize(bounds);
        self.unit_index.present.clear();
        self.unit_index.present.extend_from_slice(present);
        for tree in self.unit_index.teams.values_mut() {
            tree.clear();
        }
        for id in self.unit_group.copy() {
            let unit = &self.units[&id];
            let tree = self
                .unit_index
                .teams
                .entry(unit.team)
                .or_insert_with(|| QuadTree::new(bounds));
            tree.insert(id, &mut |other| {
                let unit = &self.units[&other];
                unit.hitbox.hitbox(unit.x, unit.y)
            });
        }
    }
    /// EntityCollisions.updatePhysics: fill first, then updateLastPosition.
    pub fn update_physics(&mut self, bounds: Rect) {
        self.unit_index.resize(bounds);
        let ids = self.unit_group.copy();
        self.unit_index.group.fill(&ids, &mut |id| {
            let unit = &self.units[&id];
            unit.hitbox.hitbox(unit.x, unit.y)
        });
        for id in ids {
            let unit = self.units.get_mut(&id).unwrap();
            unit.hitbox.update_last_position(unit.x, unit.y);
            unit.delta_x = unit.hitbox.delta_x;
            unit.delta_y = unit.hitbox.delta_y;
        }
    }
    pub fn units_in_rect(&self, team: Option<TeamId>, rectangle: Rect) -> Vec<EntityId> {
        self.units_in_rect_with(team, rectangle, None)
    }
    pub fn enemy_units_in_rect(
        &self,
        team: TeamId,
        rectangle: Rect,
        detached: Option<&Unit>,
    ) -> Vec<EntityId> {
        self.unit_index
            .present
            .iter()
            .copied()
            .filter(|&other| other != team)
            .flat_map(|other| self.units_in_rect_with(Some(other), rectangle, detached))
            .collect()
    }
    pub fn units_in_rect_with(
        &self,
        team: Option<TeamId>,
        rectangle: Rect,
        detached: Option<&Unit>,
    ) -> Vec<EntityId> {
        self.unit_index.intersect_with(team, rectangle, |id| {
            let unit = if detached.is_some_and(|unit| unit.id == id) {
                detached
            } else {
                self.units.get(&id)
            };
            unit.map(|unit| unit.hitbox.hitbox(unit.x, unit.y))
        })
    }
    pub fn unit_type(&self, id: ContentId) -> &UnitType {
        &self.unit_types[&id]
    }
    pub fn unit_type_ref(&self, id: ContentId) -> std::sync::Arc<UnitType> {
        self.unit_types[&id].clone()
    }
    pub fn create_detached(&mut self, type_id: ContentId, team: TeamId) -> Unit {
        let def = self.unit_type(type_id);
        let mut unit = Unit::new(super::entity_group::next_id(), def, team);
        unit.controller = assign_kind(def, team, &self.rules);
        unit.rule_health_multiplier = self.rules.unit_health(team);
        unit.initialize_abilities(self.rules.unit_health(team));
        unit.resupply_time = self.random.random_max(10.0);
        unit
    }
    pub fn create_detached_with_rng(
        &self,
        type_id: ContentId,
        team: TeamId,
        random: &mut Rand,
    ) -> Unit {
        let def = self.unit_type(type_id);
        let mut unit = Unit::new(super::entity_group::next_id(), def, team);
        unit.controller = assign_kind(def, team, &self.rules);
        unit.rule_health_multiplier = self.rules.unit_health(team);
        unit.initialize_abilities(self.rules.unit_health(team));
        unit.resupply_time = random.random_max(10.0);
        unit
    }
    pub fn create(&mut self, type_id: ContentId, team: TeamId) -> EntityId {
        self.spawn(type_id, team, 0.0, 0.0, 0.0)
    }
    pub fn add(&mut self, mut unit: Unit) -> EntityId {
        let id = unit.id;
        super::entity_group::check_next_id(id);
        unit.added = true;
        unit.hitbox.last_x = unit.x;
        unit.hitbox.last_y = unit.y;
        if let Some(legs) = &mut unit.legs {
            let def = &self.unit_types[&unit.type_id];
            legs.reset(
                unit.x,
                unit.y,
                unit.rotation,
                def,
                def.leg_length,
                &mut self.random,
            );
        }
        self.units.insert(id, unit);
        self.unit_group.add(id);
        self.events.push(UnitEvent::Created(id));
        id
    }
    pub fn spawn(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> EntityId {
        self.spawn_with(type_id, team, x, y, rotation, |_, _| {})
    }
    pub fn spawn_with(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        mut cons: impl FnMut(&mut Self, EntityId),
    ) -> EntityId {
        let def = self.unit_type(type_id);
        let segmented = def.segment_units > 1 && def.constructor == UnitEntityKind::Segment;
        let (segments, spacing, segment_type, end_type) = (
            def.segment_units,
            def.segment_spacing,
            def.segment_unit,
            def.segment_end_unit,
        );
        let offset = if segmented {
            Vec2::new(
                Angles::trnsx(rotation, spacing * segments as f32 / 2.0),
                Angles::trnsy(rotation, spacing * segments as f32 / 2.0),
            )
        } else {
            Vec2::ZERO
        };
        let mut unit = self.create_detached(type_id, team);
        unit.x = x + offset.x;
        unit.y = y + offset.y;
        unit.rotation = rotation;
        let id = self.add(unit);
        cons(self, id);
        if segmented {
            let mut last = id;
            for index in 0..segments {
                let next_type = if index == segments - 1 {
                    end_type.unwrap_or(segment_type.unwrap_or(type_id))
                } else {
                    segment_type.unwrap_or(type_id)
                };
                let mut next = self.create_detached(next_type, team);
                next.x = x - Angles::trnsx(rotation, spacing * (index + 1) as f32) + offset.x;
                next.y = y - Angles::trnsy(rotation, spacing * (index + 1) as f32) + offset.y;
                next.rotation = rotation;
                next.parent_segment = Some(last);
                next.head_segment = Some(id);
                next.segment_index = index + 1;
                let next_id = self.add(next);
                self.units.get_mut(&last).unwrap().child_segment = Some(next_id);
                cons(self, next_id);
                last = next_id;
            }
        }
        id
    }
    pub fn add_with_rng(&mut self, mut unit: Unit, random: &mut Rand) -> EntityId {
        let id = unit.id;
        super::entity_group::check_next_id(id);
        unit.added = true;
        unit.hitbox.last_x = unit.x;
        unit.hitbox.last_y = unit.y;
        if let Some(legs) = &mut unit.legs {
            let def = &self.unit_types[&unit.type_id];
            legs.reset(unit.x, unit.y, unit.rotation, def, def.leg_length, random);
        }
        self.units.insert(id, unit);
        self.unit_group.add(id);
        self.events.push(UnitEvent::Created(id));
        id
    }
    pub fn spawn_with_rng(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        random: &mut Rand,
        mut cons: impl FnMut(&mut Self, EntityId, &mut Rand),
    ) -> EntityId {
        let def = self.unit_type(type_id);
        let segmented = def.segment_units > 1 && def.constructor == UnitEntityKind::Segment;
        let (segments, spacing, segment_type, end_type) = (
            def.segment_units,
            def.segment_spacing,
            def.segment_unit,
            def.segment_end_unit,
        );
        let offset = if segmented {
            Vec2::new(
                Angles::trnsx(rotation, spacing * segments as f32 / 2.0),
                Angles::trnsy(rotation, spacing * segments as f32 / 2.0),
            )
        } else {
            Vec2::ZERO
        };
        let mut unit = self.create_detached_with_rng(type_id, team, random);
        unit.x = x + offset.x;
        unit.y = y + offset.y;
        unit.rotation = rotation;
        let id = self.add_with_rng(unit, random);
        cons(self, id, random);
        if segmented {
            let mut last = id;
            for index in 0..segments {
                let next_type = if index == segments - 1 {
                    end_type.unwrap_or(segment_type.unwrap_or(type_id))
                } else {
                    segment_type.unwrap_or(type_id)
                };
                let mut next = self.create_detached_with_rng(next_type, team, random);
                next.x = x - Angles::trnsx(rotation, spacing * (index + 1) as f32) + offset.x;
                next.y = y - Angles::trnsy(rotation, spacing * (index + 1) as f32) + offset.y;
                next.rotation = rotation;
                next.parent_segment = Some(last);
                next.head_segment = Some(id);
                next.segment_index = index + 1;
                let next_id = self.add_with_rng(next, random);
                self.units.get_mut(&last).unwrap().child_segment = Some(next_id);
                cons(self, next_id, random);
                last = next_id;
            }
        }
        id
    }
    pub fn count(&self, team: TeamId) -> usize {
        self.units
            .values()
            .filter(|u| u.team == team && u.added)
            .count()
    }
    pub fn count_type(&self, team: TeamId, type_id: ContentId) -> usize {
        self.units
            .values()
            .filter(|u| u.team == team && u.type_id == type_id && u.added)
            .count()
    }
    pub fn enemy_count(&self, team: TeamId) -> usize {
        self.units
            .values()
            .filter(|u| u.team == team && u.added && self.unit_type(u.type_id).is_enemy)
            .count()
    }
    pub fn is_boss(&self, id: EntityId) -> bool {
        self.units[&id].is_boss(self.boss_status)
    }
    pub fn unloaded(&mut self, id: EntityId, random: &mut Rand) {
        let unit = self.units.get_mut(&id).unwrap();
        unit.unloaded(&self.unit_types[&unit.type_id], random);
    }
    pub fn apply_status(
        &mut self,
        id: EntityId,
        effect: ContentId,
        duration: f32,
        wave_team: TeamId,
        random: &mut Rand,
    ) {
        let unit = self.units.get_mut(&id).unwrap();
        unit.apply_status(
            effect,
            duration,
            &self.unit_types[&unit.type_id],
            &self.status_effects,
            wave_team,
            random,
        );
    }
    pub fn damage_unit(&mut self, id: EntityId, amount: f32, rules: &Rules) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage(amount, &self.unit_types[&unit.type_id], rules)
    }
    pub fn damage_unit_pierce(
        &mut self,
        id: EntityId,
        amount: f32,
        with_effect: bool,
        rules: &Rules,
    ) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage_pierce(amount, with_effect, &self.unit_types[&unit.type_id], rules)
    }
    pub fn damage_unit_armor_mult(
        &mut self,
        id: EntityId,
        amount: f32,
        mult: f32,
        with_effect: bool,
        rules: &Rules,
    ) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage_armor_mult(
            amount,
            mult,
            with_effect,
            &self.unit_types[&unit.type_id],
            rules,
        )
    }
    pub fn remove(&mut self, id: EntityId) -> Option<Unit> {
        let mut unit = self.units.remove(&id)?;
        self.unit_group.remove(id);
        unit.added = false;
        if let Some(parent) = unit.parent_segment {
            if let Some(other) = self.units.get_mut(&parent) {
                other.child_segment = None;
            }
        }
        if let Some(child) = unit.child_segment {
            if let Some(other) = self.units.get_mut(&child) {
                other.parent_segment = None;
            }
        }
        self.events.append(&mut unit.events);
        self.events.push(UnitEvent::Removed(id));
        Some(unit)
    }
    pub fn weapon_targets(&self, world: &World) -> Vec<WeaponTarget> {
        let mut targets = Vec::with_capacity(self.units.len() + world.buildings.len());
        for unit in self.units.values() {
            targets.push(WeaponTarget {
                id: WeaponTargetId::Unit(unit.id),
                team: unit.team,
                position: Vec2::new(unit.x, unit.y),
                delta: Vec2::new(unit.delta_x, unit.delta_y),
                hit_size: unit.hit_size,
                flying: unit.is_flying(),
                under_bullets: false,
                priority: self.unit_type(unit.type_id).target_priority,
                valid: unit.is_valid() && unit.targetable(self.unit_type(unit.type_id), unit.team),
            });
        }
        for build in world.buildings.values() {
            let block = world.block(build.block);
            targets.push(WeaponTarget {
                id: WeaponTargetId::Building(build.id),
                team: build.team,
                position: Vec2::new(build.x, build.y),
                delta: Vec2::ZERO,
                hit_size: block.size as f32 * 8.0,
                flying: false,
                under_bullets: block.under_bullets,
                priority: block.priority,
                valid: !build.dead && block.targetable,
            });
        }
        targets
    }
    fn apply_leg_step(
        &mut self,
        unit: &Unit,
        definition: &UnitType,
        world: &mut World,
        rules: &Rules,
        step: super::comp::legs_comp::LegStep,
    ) {
        let tile = world.tile_world(step.x, step.y);
        let floor = tile.map_or(&world.floors[&0], |tile| &world.floors[&tile.floor]);
        let liquid = floor.is_liquid && tile.is_some_and(|tile| tile.block == 0);
        if !self.headless && !unit.hidden_in_fog {
            let color = tile.map_or(Color::CLEAR, |tile| world.block(tile.floor).map_color);
            self.events.push(UnitEvent::Effect {
                unit: unit.id,
                name: if liquid {
                    floor.walk_effect.clone()
                } else {
                    "unitLandSmall".into()
                },
                x: step.x,
                y: step.y,
                rotation: definition.ripple_scale,
                color,
                parentize: false,
            });
            self.weapon_events.push(WeaponEvent::Sound {
                name: if liquid {
                    floor.walk_sound.clone()
                } else {
                    definition.step_sound.clone()
                },
                x: if liquid { unit.x } else { step.x },
                y: if liquid { unit.y } else { step.y },
                pitch: if liquid {
                    1.0
                } else {
                    definition.step_sound_pitch + world.rng.range(definition.step_sound_pitch_range)
                },
                volume: if liquid {
                    floor.walk_sound_volume
                } else {
                    definition.step_sound_volume
                },
            });
            if definition.step_shake > 0.0 {
                self.weapon_events.push(WeaponEvent::Shake {
                    intensity: definition.step_shake,
                    duration: definition.step_shake,
                    x: step.x,
                    y: step.y,
                });
            }
        }
        if definition.leg_splash_damage > 0.0 && !unit.disarmed {
            let radius = definition.leg_splash_range;
            let damage = definition.leg_splash_damage * rules.unit_damage(unit.team);
            let targets: Vec<_> = self
                .units
                .values()
                .filter(|other| {
                    other.team != unit.team
                        && other.check_target(false, true)
                        && other.hittable(self.unit_type(other.type_id))
                        && other.within(step.x, step.y, radius)
                })
                .map(|other| other.id)
                .collect();
            for id in targets {
                let other = &self.units[&id];
                let distance = Mathf::dst(other.x, other.y, step.x, step.y);
                let _ = self.damage_unit(
                    id,
                    super::damage::calculate_damage(distance, radius, damage),
                    rules,
                );
                let other = self.units.get_mut(&id).unwrap();
                let mut push = Vec2::new(other.x - step.x, other.y - step.y);
                push.set_length(
                    (if radius > 0.0 {
                        1.0 - distance / radius
                    } else {
                        1.0
                    }) * 2.0
                        / other.mass(),
                );
                other.vel.x += push.x;
                other.vel.y += push.y;
            }
            super::damage::tile_damage(
                &mut UnitDamageWorld(world),
                Some(unit.team),
                World::to_tile(step.x),
                World::to_tile(step.y),
                radius / 8.0,
                damage,
                None,
            );
            if let Some(tile) = world.tile_world(step.x, step.y) {
                if world.block(tile.block).unit_move_breakable {
                    crate::world::blocks::construct_block::ConstructRuntime::finish_deconstruct_at(
                        world,
                        tile.pos(),
                        tile.block,
                        Some(unit.id),
                    );
                }
            }
        }
    }
    pub fn update_with_hooks(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        rules: &Rules,
        delta: f32,
        mut builder_hook: impl FnMut(&mut Unit, &mut Self, &mut World, &mut CombatWorld, f32),
        mut ai_hook: impl FnMut(
            &mut Unit,
            &mut Self,
            &mut World,
            &mut CombatWorld,
            f32,
        ) -> crate::ai::types::AiUpdate,
    ) -> Vec<UnitTransferFailure> {
        let mut transfer_failures = Vec::new();
        self.rules = rules.clone();
        self.last_delta = delta;
        let group = self.unit_group.clone();
        group.begin_update();
        while let Some(id) = group.next_update() {
            let mut unit = self.units.remove(&id).unwrap();
            if rules.editor && !unit.is_player() && !unit.spawned_by_core {
                self.units.insert(id, unit);
                continue;
            }
            let def_ref = self.unit_type_ref(unit.type_id);
            let def = &*def_ref;
            unit.rule_health_multiplier = rules.unit_health(unit.team);
            if !self.network_client || unit.local {
                unit.update_velocity(def, world, delta);
            }
            builder_hook(&mut unit, self, world, combat, delta);
            self.builder_events.append(&mut unit.builder_events);
            unit.health_comp.update(delta);
            unit.stack.amount = unit.stack.amount.clamp(0, def.item_capacity);
            unit.item_time = Mathf::lerp_delta(
                unit.item_time,
                if unit.has_item() { 1.0 } else { 0.0 },
                0.05,
                delta,
            );
            if let Some(mut legs) = unit.legs.take() {
                let steps = legs.update(&unit, def, world, delta);
                unit.legs = Some(legs);
                for step in steps {
                    self.apply_leg_step(&unit, def, world, rules, step);
                }
            }
            let mut mining = std::mem::take(&mut self.mining);
            if unit.entity_kind == UnitEntityKind::Mech {
                self.weapon_events.extend(unit.update_mech(
                    def,
                    world,
                    self.network_client,
                    self.headless,
                    delta,
                ));
            }
            mining.update_unit(
                &mut unit,
                world,
                def,
                rules,
                self.network_client,
                self.headless,
                rules.editor,
                delta,
            );
            self.mining = mining;
            for payload in &mut unit.payloads {
                payload.set(unit.x, unit.y, unit.rotation);
            }
            unit.payloads.retain(|payload| !payload.is_dead());
            unit.shield_comp.update(delta);
            let floor = world
                .tile_world(unit.x, unit.y)
                .and_then(|tile| world.floors.get(&tile.floor));
            if unit.is_grounded() && !def.hovering {
                if let Some(floor) = floor {
                    if let Some(effect) = floor.status {
                        unit.apply_status(
                            effect,
                            floor.status_duration,
                            def,
                            &self.status_effects,
                            rules.wave_team,
                            &mut world.rng,
                        );
                    }
                }
            }
            unit.update_statuses(
                def,
                &self.status_effects,
                delta,
                self.headless,
                &mut world.rng,
            );
            if def.bounded {
                update_bounds(&mut unit, def, world, rules, delta);
            }
            if unit.x.is_nan() || unit.y.is_nan() {
                unit.added = false;
                self.unit_group.remove(unit.id);
                self.events.push(UnitEvent::Removed(unit.id));
                self.events.append(&mut unit.events);
                continue;
            }
            if unit.health.is_nan() {
                unit.health = 0.0;
                unit.kill(def);
            }
            if !def.supports_env(rules.env) && !unit.dead {
                unit.kill(def);
            }
            super::unit_abilities::update_abilities(&mut unit, self, world, combat, rules, delta);
            let floor = world
                .tile_world(unit.x, unit.y)
                .and_then(|tile| world.floors.get(&tile.floor));
            unit.drag = def.drag
                * if unit.is_grounded() {
                    floor.map_or(1.0, |f| f.drag_multiplier)
                } else {
                    1.0
                }
                * unit.drag_multiplier
                * rules.drag_multiplier;
            let drown_floor = if let Some(legs) = &unit.legs {
                legs.last_deep_floor.and_then(|id| world.floors.get(&id))
            } else if unit.entity_kind == UnitEntityKind::Mech {
                unit.mech_drown_floor(def, world)
            } else {
                floor
            };
            if let Some(floor) = drown_floor {
                if floor.is_liquid && floor.drown_time > 0.0 && unit.is_grounded() && def.can_drown
                {
                    unit.last_drown_floor = Some(floor.block.id);
                    unit.drown_time += delta
                        / (unit.hit_size / 8.0 * def.drown_time_multiplier * floor.drown_time);
                    if unit.drown_time >= 0.999 {
                        unit.kill(def);
                        unit.events.push(UnitEvent::Drowned(unit.id));
                    }
                } else {
                    unit.drown_time -= delta / 50.0;
                }
            } else {
                unit.drown_time -= delta / 50.0;
            }
            unit.drown_time = unit.drown_time.clamp(0.0, 1.0);
            if unit.is_grounded() && !def.hovering {
                if let Some(floor) = floor {
                    if floor.damage_taken > 0.0 {
                        let _ = unit.damage(floor.damage_taken * delta, def, rules);
                    }
                }
            }
            if unit.was_healed && unit.heal_time <= -1.0 {
                unit.heal_time = 1.0;
            }
            unit.heal_time -= delta / 20.0;
            unit.was_healed = false;
            if unit.dead || unit.health <= 0.0 {
                unit.drag = 0.01;
                unit.elevation -= def.fall_speed * delta;
                if unit.is_grounded()
                    || unit.health <= -unit.max_health * def.wreck_health_multiplier
                {
                    unit.pending_destroy = true;
                }
            }
            if world.tile_world(unit.x, unit.y).is_some()
                && !unit.can_pass(unit.tile_x(), unit.tile_y(), def, world)
            {
                if def.can_boost {
                    unit.elevation = 1.0;
                } else {
                    unit.kill(def);
                }
            }
            if !self.network_client && !unit.dead && unit.parent_segment.is_none() {
                if let crate::ai::types::AiUpdate::EnterPayload {
                    building,
                    controller,
                } = ai_hook(&mut unit, self, world, combat, delta)
                {
                    self.events.append(&mut unit.events);
                    match self.enter_unit_payload(world, unit, building, controller) {
                        Ok(()) => {
                            self.unit_group.remove(id);
                            continue;
                        }
                        Err((error, returned, controller)) => {
                            unit = returned;
                            transfer_failures.push(UnitTransferFailure {
                                unit: id,
                                controller,
                                error,
                            });
                        }
                    }
                }
            }
            let targets = self.weapon_targets(world);
            for index in 0..def.weapons.len() {
                def.weapons[index].update(
                    &mut unit,
                    index,
                    def,
                    world,
                    combat,
                    &targets,
                    rules,
                    &self.status_effects,
                    delta,
                    &mut super::unit_combat_access::UnitCombatAccess {
                        units: &mut self.units,
                        block_units: &mut self.block_units,
                        unit_types: &self.unit_types,
                        status_effects: &self.status_effects,
                        rules,
                        unit_group: self.unit_group.clone(),
                        events: &mut self.events,
                        unit_index: &self.unit_index,
                    },
                );
            }
            for mount in &mut unit.mounts {
                self.weapon_events.append(&mut mount.events);
            }
            if unit.entity_kind == UnitEntityKind::TimedKill {
                unit.time = (unit.time + delta).min(unit.lifetime);
                if unit.time >= unit.lifetime {
                    unit.kill(def);
                }
            }
            self.events.append(&mut unit.events);
            self.units.insert(id, unit);
            self.flush_deaths(world, combat, rules);
        }
        self.flush_deaths(world, combat, rules);
        transfer_failures
    }
    /// Complete deaths after damage/status/weapon dispatch, including flying wreck landing.
    pub fn flush_deaths(&mut self, world: &mut World, combat: &mut CombatWorld, rules: &Rules) {
        let ids: Vec<_> = self
            .units
            .iter()
            .filter_map(|(&id, u)| u.pending_destroy.then_some(id))
            .collect();
        let targets = self.weapon_targets(world);
        for id in ids {
            let mut unit = self.units.remove(&id).unwrap();
            let def_ref = self.unit_type_ref(unit.type_id);
            let def = &*def_ref;
            if !unit.added || !def.killable {
                self.units.insert(id, unit);
                continue;
            }
            let item = &world.items[unit.stack.item as usize];
            let explosiveness = 2.0 + item.explosiveness * unit.stack.amount as f32 * 1.53;
            let flammability = item.flammability * unit.stack.amount as f32 / 1.9;
            let power = item.charge * (unit.stack.amount as f32).powf(1.11) * 160.0;
            let fire = item.flammability > 1.0;
            if !unit.spawned_by_core {
                combat.dynamic_explosion(
                    world, unit.x, unit.y, flammability, explosiveness, power,
                    (unit.bounds() + def.leg_length / 1.7) / 2.0,
                    rules.damage_explosions && rules.unit_crash_damage(unit.team) > 0.0,
                    fire, Some(unit.team), &def.death_explosion_effect, 0.0,
                );
            } else {
                self.events.push(UnitEvent::Effect {
                    unit: id,
                    name: def.death_explosion_effect.clone(),
                    x: unit.x,
                    y: unit.y,
                    rotation: unit.bounds() / 16.0,
                    color: Color::WHITE,
                    parentize: false,
                });
            }
            let shake = if def.death_shake < 0.0 { 3.0 + unit.hit_size / 3.0 } else { def.death_shake };
            self.weapon_events.push(WeaponEvent::Shake {
                intensity: shake, duration: shake, x: unit.x, y: unit.y,
            });
            self.events.push(UnitEvent::Sound {
                unit: id,
                name: def.death_sound.clone(),
                x: unit.x,
                y: unit.y,
                volume: def.death_sound_volume,
            });
            self.events.push(UnitEvent::Destroyed(id));
            self.events.push(UnitEvent::StatisticsDestroyed {
                unit: id, team: unit.team, type_id: unit.type_id,
            });
            if explosiveness > 7.0 && (unit.local || unit.was_player) {
                self.events.push(UnitEvent::Trigger("suicideBomb".into()));
            }
            for index in 0..def.weapons.len() {
                let weapon = &def.weapons[index];
                if weapon.shoot_on_death
                    && !(combat.bullet_types[weapon.bullet as usize].kill_shooter
                        && unit.mounts[index].total_shots > 0)
                {
                    if let Some(effect) = &weapon.shoot_on_death_effect {
                        if !unit.has_target {
                            unit.mounts[index].allow_shoot_effects = false;
                            unit.events.push(UnitEvent::Effect {
                                unit: id,
                                name: effect.clone(),
                                x: unit.x,
                                y: unit.y,
                                rotation: unit.rotation,
                                color: Color::WHITE,
                                parentize: false,
                            });
                        }
                    }
                    unit.mounts[index].reload = 0.0;
                    unit.mounts[index].shoot = true;
                    weapon.update(
                        &mut unit,
                        index,
                        def,
                        world,
                        combat,
                        &targets,
                        rules,
                        &self.status_effects,
                        self.last_delta,
                        &mut super::unit_combat_access::UnitCombatAccess {
                            units: &mut self.units,
                            block_units: &mut self.block_units,
                            unit_types: &self.unit_types,
                            status_effects: &self.status_effects,
                            rules,
                            unit_group: self.unit_group.clone(),
                            events: &mut self.events,
                            unit_index: &self.unit_index,
                        },
                    );
                }
            }
            if def.flying
                && !unit.spawned_by_core
                && def.create_wreck
                && rules.unit_crash_damage(unit.team) > 0.0
            {
                let radius = unit.hit_size.powf(0.94) * 1.25;
                let damage = unit.hit_size.powf(0.75)
                    * def.crash_damage_multiplier
                    * 2.5
                    * rules.unit_crash_damage(unit.team);
                let mut defense = std::mem::take(&mut world.defense);
                let absorbed = defense.absorb_explosion(world, unit.team, unit.x, unit.y, damage);
                world.defense = defense;
                if !absorbed {
                    combat.damage_area_with(
                        world, &mut super::unit_combat_access::UnitCombatAccess::new(self, rules),
                        Some(unit.team), unit.x, unit.y, radius, damage, true, false, true,
                    );
                }
            }
            let def_ref = self.unit_type_ref(unit.type_id);
            let def = &*def_ref;
            super::unit_abilities::death_abilities(&mut unit, self, world, combat, rules);
            unit.added = false;
            self.unit_group.remove(id);
            for mount in &mut unit.mounts {
                self.weapon_events.append(&mut mount.events);
                if def.weapons[mount.weapon_index].continuous {
                    if let Some(handle) = &mount.bullet {
                        let bullet = combat.captured_bullet_mut(handle);
                        if bullet.owner == Some(id) {
                            bullet.time = bullet.lifetime - 10.0;
                            mount.bullet = None;
                        }
                    }
                }
            }
            self.events.append(&mut unit.events);
            self.events.push(UnitEvent::Removed(id));
        }
    }
}
fn update_bounds(unit: &mut Unit, def: &UnitType, world: &World, rules: &Rules, delta: f32) {
    let (mut left, mut bottom, mut right, mut top) =
        (0.0, 0.0, world.unit_width(), world.unit_height());
    if rules.limit_map_area
        && !crate::game::Team::get(unit.team as i32).is_ai(rules, rules.sector.is_some())
    {
        left = rules.limit_x as f32 * 8.0;
        bottom = rules.limit_y as f32 * 8.0;
        right = left + rules.limit_width as f32 * 8.0;
        top = bottom + rules.limit_height as f32 * 8.0;
    }
    let (mut dx, mut dy) = (0.0, 0.0);
    if unit.x < left {
        dx += -(unit.x - left) / 8.0;
    }
    if unit.y < bottom {
        dy += -(unit.y - bottom) / 8.0;
    }
    if unit.x > right - 8.0 {
        dx -= (unit.x - (right - 8.0)) / 8.0;
    }
    if unit.y > top - 8.0 {
        dy -= (unit.y - (top - 8.0)) / 8.0;
    }
    let max = 10.0 / delta.max(1.0);
    unit.vel.x += (dx * delta).clamp(-max, max);
    unit.vel.y += (dy * delta).clamp(-max, max);
    unit.x = unit.x.clamp(left - 8.0, right);
    unit.y = unit.y.clamp(bottom - 8.0, top);
    if unit.is_grounded() {
        unit.x = unit.x.clamp(left, right - 8.0);
        unit.y = unit.y.clamp(bottom, top - 8.0);
    }
    if unit.x < left - 250.0
        || unit.y < bottom - 250.0
        || unit.x >= right + 250.0
        || unit.y >= top + 250.0
    {
        unit.kill(def);
    }
}
struct UnitDamageWorld<'a>(&'a mut World);
impl super::damage::TileDamageWorld for UnitDamageWorld<'_> {
    fn width(&self) -> i32 {
        self.0.width()
    }
    fn height(&self) -> i32 {
        self.0.height()
    }
    fn building_at(&self, x: i32, y: i32) -> Option<super::damage::ExplosionBuilding> {
        self.0
            .build(x, y)
            .map(|b| super::damage::ExplosionBuilding {
                id: b.id,
                team: b.team,
                size: self.0.block(b.block).size,
                health: b.health,
            })
    }
    fn damage_building(
        &mut self,
        id: EntityId,
        _source: Option<EntityId>,
        _team: Option<TeamId>,
        damage: f32,
    ) {
        self.0.damage_building(id, damage);
    }
}
