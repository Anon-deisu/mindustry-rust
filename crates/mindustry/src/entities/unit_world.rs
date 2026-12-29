// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/comp/SegmentComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/type/UnitType.java
//! Canonical entity ownership and dispatch of the upstream unit components.
use crate::arc::math::geom::{QuadTree, Rect};
use crate::core::runtime_context::UnitFrameContext;
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Vec2},
    },
    core::World,
    entities::{
        CombatWorld,
        comp::{
            ShieldDamage,
            unit_comp::{Unit, UnitEvent},
        },
        units::{UnitControllerKind, weapon_mount::WeaponEvent},
    },
    game::Rules,
    type_::{StatusEffect, UnitEntityKind, UnitType},
};
use std::collections::BTreeMap;
use std::io;

/// The source group tree and TeamData trees have different rebuild algorithms.
/// Both store identities into the one canonical unit store.
pub struct UnitSpatialIndex {
    pub group: QuadTree<super::unit_ref::UnitRef>,
    pub teams: BTreeMap<TeamId, QuadTree<super::unit_ref::UnitRef>>,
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
    /// Trees retain the same Unit object until their source rebuild, even after removal.
    pub fn intersect_with(
        &self,
        team: Option<TeamId>,
        rectangle: Rect,
        mut hitbox: impl FnMut(&super::unit_ref::UnitRef) -> Rect,
    ) -> Vec<super::unit_ref::UnitRef> {
        let mut result = Vec::new();
        self.intersect_with_into(team, rectangle, &mut result, |reference| hitbox(reference));
        result
    }

    /// Appends query results directly to an existing buffer.  EntityGroup's
    /// team query is often repeated once per enemy team (for example during
    /// bullet collision); keeping the caller's buffer avoids an intermediate
    /// allocation for every team while preserving the tree traversal order.
    pub fn intersect_with_into(
        &self,
        team: Option<TeamId>,
        rectangle: Rect,
        result: &mut Vec<super::unit_ref::UnitRef>,
        mut hitbox: impl FnMut(&super::unit_ref::UnitRef) -> Rect,
    ) {
        let tree = match team {
            Some(team) => match self.teams.get(&team) {
                Some(tree) => tree,
                None => return,
            },
            None => &self.group,
        };
        tree.intersect_candidates(rectangle, &mut |reference| {
            if hitbox(&reference).overlaps(rectangle) {
                result.push(reference);
            }
        });
    }
}

pub struct UnitWorld {
    pub units: BTreeMap<EntityId, Unit>,
    pub block_units: BTreeMap<EntityId, super::comp::block_unit_comp::BlockUnitComp>,
    pub retired_units: BTreeMap<u64, Unit>,
    pub retired_controllers: BTreeMap<u64, Box<crate::ai::types::ControllerState>>,
    pub unit_group: super::unit_group::UnitGroup,
    pub sync_entities: super::sync_group::SyncGroup,
    pub draw_entities: super::draw_group::DrawGroup,
    pub unit_counts: crate::game::team_unit_count::TeamUnitCounts,
    pub content_unit_count: usize,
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
    /// Reused source sequence for the per-tick unit quadtree rebuild.
    physics_references: Vec<super::unit_ref::UnitRef>,
}
impl UnitWorld {
    pub fn new(
        sync_entities: super::sync_group::SyncGroup,
        draw_entities: super::draw_group::DrawGroup,
        unit_counts: crate::game::team_unit_count::TeamUnitCounts,
        content_unit_count: usize,
    ) -> Self {
        Self {
            units: BTreeMap::new(),
            block_units: BTreeMap::new(),
            retired_units: BTreeMap::new(),
            retired_controllers: BTreeMap::new(),
            unit_group: super::unit_group::UnitGroup::new(),
            sync_entities,
            draw_entities,
            unit_counts,
            content_unit_count,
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
            physics_references: Vec::new(),
        }
    }
}
impl UnitWorld {
    /// Groups.unit.getByID reads the group's independent source IntMap.
    pub fn unit_ref(&self, id: EntityId) -> Option<super::unit_ref::UnitRef> {
        self.unit_group.get_by_id(id)
    }
    pub fn group_unit(&self, reference: &super::unit_ref::UnitRef) -> &Unit {
        super::unit_group::resolve_group_unit(&self.units, &self.retired_units, reference)
    }
    pub fn group_unit_mut(&mut self, reference: &super::unit_ref::UnitRef) -> &mut Unit {
        super::unit_group::resolve_group_unit_mut(
            &mut self.units,
            &mut self.retired_units,
            reference,
        )
    }
    /// Explicit insertion changes the owning lookup, not existing group slots.
    pub(crate) fn store_group_unit(&mut self, unit: Unit) {
        if let Some(previous) = self.units.remove(&unit.id) {
            self.retain_removed(previous);
        }
        self.units.insert(unit.id, unit);
    }
    pub(crate) fn take_group_unit(&mut self, reference: &super::unit_ref::UnitRef) -> (Unit, bool) {
        if self
            .units
            .get(&reference.id())
            .is_some_and(|unit| unit.reference == *reference)
        {
            (self.units.remove(&reference.id()).unwrap(), true)
        } else {
            (
                self.retired_units.remove(&reference.object_id()).unwrap(),
                false,
            )
        }
    }
    pub fn update_boosting_ref(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        boost: bool,
        event: bool,
        delta: f32,
    ) {
        let unit = self.resolve_ref(world, reference, None);
        let definition = self.unit_type_ref(unit.type_id);
        if !definition.can_boost || unit.dead {
            return;
        }
        let should_boost = boost
            || unit.on_solid(&definition, world)
            || (unit.is_flying() && !unit.can_land(&definition, world, self));
        self.resolve_ref_mut(world, reference, None)
            .update_boosting_state(should_boost, event, &definition, delta);
    }
    pub fn unit_block_building(
        &self,
        reference: &super::unit_ref::UnitRef,
    ) -> Option<crate::world::BuildingRef> {
        self.block_units
            .values()
            .find(|proxy| &proxy.unit.reference == reference)
            .and_then(|proxy| proxy.tile.clone())
    }
    pub fn damage_ref(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        amount: f32,
        rules: &Rules,
        detached: Option<&mut Unit>,
    ) -> ShieldDamage {
        super::unit_combat_access::UnitCombatAccess::new(self)
            .damage_ref(world, reference, amount, rules, detached)
    }
    pub fn apply_status_ref(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        effect: ContentId,
        duration: f32,
        wave_team: TeamId,
        detached: Option<&mut Unit>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            detached,
        );
        unit.apply_status(
            effect,
            duration,
            &self.unit_types[&unit.type_id],
            &self.status_effects,
            wave_team,
            &mut world.rng,
            &world.timers,
            frame,
        );
    }
    pub fn set_duration_ref(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        effect: ContentId,
        duration: f32,
        wave_team: TeamId,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            None,
        );
        unit.set_duration(
            effect,
            duration,
            &self.unit_types[&unit.type_id],
            &self.status_effects,
            wave_team,
            &mut world.rng,
            &world.timers,
            frame,
        );
    }
    pub fn set_team_ref(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        team: TeamId,
    ) -> Option<EntityId> {
        let (old_team, type_id, player, added) = {
            let unit = self.resolve_ref_mut(world, reference, None);
            let player = match &unit.controller {
                crate::entities::units::unit_controller::UnitControllerKind::Player(player) => {
                    Some(*player)
                }
                _ => None,
            };
            if unit.team == team {
                return player;
            }
            let old_team = unit.team;
            let type_id = unit.type_id;
            let added = unit.added;
            unit.team = team;
            (old_team, type_id, player, added)
        };
        if added {
            self.update_count(old_team, type_id, -1);
            self.update_count(team, type_id, 1);
        }
        player
    }
    pub fn status_speed_ref(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        speed: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let type_id = self.resolve_ref(world, reference, None).type_id;
        let definition = self.unit_types[&type_id].clone();
        let timers = world.timers.clone();
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            None,
        );
        unit.status_speed(speed, &definition, &self.status_effects, &timers, frame);
    }
    pub fn status_armor_ref(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        armor: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let type_id = self.resolve_ref(world, reference, None).type_id;
        let definition = self.unit_types[&type_id].clone();
        let timers = world.timers.clone();
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            None,
        );
        unit.status_armor(armor, &definition, &self.status_effects, &timers, frame);
    }
    pub fn resolve_ref<'a>(
        &'a self,
        world: &'a World,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&'a Unit>,
    ) -> &'a Unit {
        super::unit_ref::resolve_parts(
            &self.units,
            &self.block_units,
            &self.retired_units,
            &world.payloads.states,
            &world.retired_buildings,
            reference,
            detached,
        )
    }
    pub fn resolve_ref_with_detached<'a>(
        &'a self,
        world: &'a World,
        reference: &super::unit_ref::UnitRef,
        detached: &[&'a Unit],
    ) -> &'a Unit {
        super::unit_ref::resolve_parts_with_detached(
            &self.units,
            &self.block_units,
            &self.retired_units,
            &world.payloads.states,
            &world.retired_buildings,
            reference,
            detached,
        )
    }
    pub fn resolve_ref_mut<'a>(
        &'a mut self,
        world: &'a mut World,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&'a mut Unit>,
    ) -> &'a mut Unit {
        super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            detached,
        )
    }
    pub fn retain_removed(&mut self, unit: Unit) {
        let controller = self
            .ai
            .controllers
            .get(&unit.id)
            .is_some_and(|controller| controller.bound_unit_object() == Some(unit.object_id))
            .then(|| Box::new(self.ai.controllers.remove(&unit.id).unwrap()));
        self.retain_removed_with_controller(unit, controller);
    }
    pub fn retain_removed_with_controller(
        &mut self,
        unit: Unit,
        controller: Option<Box<crate::ai::types::ControllerState>>,
    ) {
        if let Some(controller) = controller {
            self.retired_controllers.insert(unit.object_id, controller);
        }
        self.retired_units.insert(unit.object_id, unit);
    }
    pub fn retire_payload(
        &mut self,
        world: &mut World,
        payload: crate::world::blocks::payloads::Payload,
    ) {
        use crate::world::blocks::payloads::Payload;
        match payload {
            Payload::Unit(payload) => {
                self.retain_removed_with_controller(*payload.unit, payload.controller_state)
            }
            Payload::Build(payload) => world.retain_removed_building(payload),
        }
    }
    /// Unit updates borrow AiRuntime outside UnitWorld; restore removed controllers
    /// to the same retired object before AiRuntime's source frame cleanup.
    pub fn retain_removed_controllers(
        &mut self,
        controllers: &mut BTreeMap<EntityId, crate::ai::types::ControllerState>,
    ) {
        let retained: Vec<_> = controllers
            .iter()
            .filter_map(|(&id, controller)| {
                controller
                    .bound_unit_object()
                    .filter(|object| self.retired_units.contains_key(object))
                    .map(|object| (id, object))
            })
            .collect();
        for (id, object) in retained {
            self.retired_controllers
                .insert(object, Box::new(controllers.remove(&id).unwrap()));
        }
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
        let units = &self.units;
        let retired = &self.retired_units;
        let group = self.unit_group.clone();
        let mut index = 0;
        while index < group.size() {
            let reference = group.index(index);
            index += 1;
            let unit = super::unit_group::resolve_group_unit(units, retired, &reference);
            let tree = self
                .unit_index
                .teams
                .entry(unit.team)
                .or_insert_with(|| QuadTree::new(bounds));
            tree.insert(reference, &mut |other| {
                let unit = super::unit_group::resolve_group_unit(units, retired, &other);
                unit.hitbox.hitbox(unit.x, unit.y)
            });
        }
    }
    /// EntityCollisions.updatePhysics: fill first, then updateLastPosition.
    pub fn update_physics(&mut self, bounds: Rect) {
        self.unit_index.resize(bounds);
        let group = self.unit_group.clone();
        group.copy_into(&mut self.physics_references);
        let units = &self.units;
        let retired = &self.retired_units;
        self.unit_index
            .group
            .fill(&self.physics_references, &mut |reference| {
                let unit = super::unit_group::resolve_group_unit(units, retired, &reference);
                unit.hitbox.hitbox(unit.x, unit.y)
            });
        group.each(|reference| {
            let unit = self.group_unit_mut(&reference);
            unit.hitbox.update_last_position(unit.x, unit.y);
            unit.delta_x = unit.hitbox.delta_x;
            unit.delta_y = unit.hitbox.delta_y;
        });
    }

    /// SegmentComp.updateSegment: keep every child of a segmented unit behind
    /// its parent using the child's rotation limits and spacing. Segment units
    /// are regular Unit objects in the group, but their movement is owned by
    /// the head's update and must not be left to their zero velocity.
    fn update_segment_chain(&mut self, head: &mut Unit, world: &World, delta: f32) {
        let head_delta = head.hitbox.delta_len();
        let mut parent_x = head.x;
        let mut parent_y = head.y;
        let mut parent_rotation = head.rotation;
        let mut child_id = head.child_segment;
        let mut index = 1;

        while let Some(id) = child_id {
            let (type_id, next_id, valid) = match self.units.get(&id) {
                Some(child) => (child.type_id, child.child_segment, child.is_valid()),
                None => break,
            };
            if !valid {
                head.child_segment = None;
                break;
            }
            let definition = self.unit_type_ref(type_id);
            let child = self.units.get_mut(&id).unwrap();

            child.segment_index = index;
            child.head_segment = Some(head.id);
            child.rotation = crate::arc::math::Angles::clamp_range(
                child.rotation,
                parent_rotation,
                definition.segment_rotation_range,
            );
            if head_delta > 0.001 && delta > 0.0 && definition.speed > 0.0 {
                let ratio = (head_delta / definition.speed / delta).clamp(0.0, 1.0);
                child.rotation = Mathf::slerp_delta(
                    child.rotation,
                    parent_rotation,
                    definition.base_rotate_speed * ratio,
                    delta,
                );
            }

            let mut move_vec = Vec2::new(
                crate::arc::math::Angles::trnsx(child.rotation + 180.0, definition.segment_spacing),
                crate::arc::math::Angles::trnsy(child.rotation + 180.0, definition.segment_spacing),
            );
            move_vec.add_xy(parent_x - child.x, parent_y - child.y);
            move_vec.limit(definition.speed * delta * 9999.0);
            child.move_by(&definition, world, move_vec.x, move_vec.y);

            parent_x = child.x;
            parent_y = child.y;
            parent_rotation = child.rotation;
            child_id = next_id;
            index += 1;
        }
    }
    pub fn units_in_rect(
        &self,
        world: &World,
        team: Option<TeamId>,
        rectangle: Rect,
    ) -> Vec<super::unit_ref::UnitRef> {
        self.units_in_rect_with(world, team, rectangle, None)
    }
    pub fn enemy_units_in_rect(
        &self,
        world: &World,
        team: TeamId,
        rectangle: Rect,
        detached: Option<&Unit>,
    ) -> Vec<super::unit_ref::UnitRef> {
        let mut result = Vec::new();
        for other in self.unit_index.present.iter().copied() {
            if other != team {
                self.units_in_rect_with_detached_into(
                    world,
                    Some(other),
                    rectangle,
                    detached.as_slice(),
                    &mut result,
                );
            }
        }
        result
    }
    pub fn units_in_rect_with(
        &self,
        world: &World,
        team: Option<TeamId>,
        rectangle: Rect,
        detached: Option<&Unit>,
    ) -> Vec<super::unit_ref::UnitRef> {
        self.units_in_rect_with_detached(world, team, rectangle, detached.as_slice())
    }
    pub fn units_in_rect_with_detached(
        &self,
        world: &World,
        team: Option<TeamId>,
        rectangle: Rect,
        detached: &[&Unit],
    ) -> Vec<super::unit_ref::UnitRef> {
        let mut result = Vec::new();
        self.units_in_rect_with_detached_into(world, team, rectangle, detached, &mut result);
        result
    }

    fn units_in_rect_with_detached_into(
        &self,
        world: &World,
        team: Option<TeamId>,
        rectangle: Rect,
        detached: &[&Unit],
        result: &mut Vec<super::unit_ref::UnitRef>,
    ) {
        // EntityGroup.intersect skips its cached tree when the group is empty.
        // TeamData trees have their own rebuild lifetime and no group guard.
        if team.is_none() && self.unit_group.is_empty() {
            return;
        }
        self.unit_index
            .intersect_with_into(team, rectangle, result, |reference| {
                let unit = self.resolve_ref_with_detached(world, reference, detached);
                unit.hitbox.hitbox(unit.x, unit.y)
            });
    }
    pub fn unit_type(&self, id: ContentId) -> &UnitType {
        &self.unit_types[&id]
    }

    /// Borrow the canonical unit definition for mutation.
    ///
    /// `UnitWorld.unit_types` is the sole mutable owner of a definition.  A
    /// a retained `Arc<UnitType>` cannot enter a mutation pass: using
    /// `Arc::make_mut` here would silently allocate a second definition and
    /// leave the retained reference observing stale content.
    pub(crate) fn canonical_unit_type_mut(
        &mut self,
        id: ContentId,
    ) -> Result<&mut UnitType, String> {
        let unit = self
            .unit_types
            .get_mut(&id)
            .ok_or_else(|| format!("Missing UnitType {id}"))?;
        std::sync::Arc::get_mut(unit).ok_or_else(|| format!("UnitType {id} has retained owners"))
    }
    pub fn unit_type_ref(&self, id: ContentId) -> std::sync::Arc<UnitType> {
        self.unit_types[&id].clone()
    }
    pub fn count(&self, team: TeamId) -> usize {
        self.unit_counts[team as usize].borrow().unit_count as usize
    }
    pub fn count_type(&self, team: TeamId, type_id: ContentId) -> usize {
        self.unit_counts[team as usize].borrow().count_type(type_id) as usize
    }
    pub fn bind_unit_counts(
        &mut self,
        unit_counts: crate::game::team_unit_count::TeamUnitCounts,
        content_unit_count: usize,
    ) {
        self.unit_counts = unit_counts;
        self.content_unit_count = content_unit_count;
    }
    pub fn update_count(&self, team: TeamId, type_id: ContentId, amount: i32) {
        self.unit_counts[team as usize].borrow_mut().update_count(
            Some(type_id),
            amount,
            self.content_unit_count,
        );
    }
    pub fn enemy_count(&self, team: TeamId) -> usize {
        let group = self.unit_group.clone();
        let mut index = 0;
        let mut count = 0;
        while index < group.size() {
            let reference = group.index(index);
            let unit = self.group_unit(&reference);
            if unit.team == team && self.unit_type(unit.type_id).is_enemy {
                count += 1;
            }
            index += 1;
        }
        count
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
        timers: &crate::arc::util::time::DelayQueue<super::simulation_timers::SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let unit = self.units.get_mut(&id).unwrap();
        unit.apply_status(
            effect,
            duration,
            &self.unit_types[&unit.type_id],
            &self.status_effects,
            wave_team,
            random,
            timers,
            frame,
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
        let reference = self.unit_ref(id)?;
        Some(self.remove_group_unit(&reference))
    }
    pub(crate) fn remove_group_unit(&mut self, reference: &super::unit_ref::UnitRef) -> Unit {
        let (mut unit, _) = self.take_group_unit(reference);
        if !unit.added {
            return unit;
        }
        self.unit_group.remove(reference);
        self.sync_entities
            .remove(&super::sync_group::SyncEntity::Unit(unit.unit_ref()));
        self.draw_entities
            .remove(&super::draw_group::DrawEntity::Unit(unit.unit_ref()));
        unit.added = false;
        self.update_count(unit.team, unit.type_id, -1);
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
        self.events.push(UnitEvent::Removed(unit.id));
        unit
    }
    fn remove_body(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: Option<&mut UnitFrameContext<'_, '_>>,
        unit: &mut Unit,
    ) {
        self.unit_group.remove(&unit.unit_ref());
        self.sync_entities
            .remove(&super::sync_group::SyncEntity::Unit(unit.unit_ref()));
        self.draw_entities
            .remove(&super::draw_group::DrawEntity::Unit(unit.unit_ref()));
        unit.added = false;
        self.remove_carried_payloads(world, unit);
        self.update_count(unit.team, unit.type_id, -1);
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
        if let Some(controller) = self.retired_controllers.get_mut(&unit.object_id) {
            controller.removed();
        } else if let Some(controller) = self
            .ai
            .controllers
            .get_mut(&unit.id)
            .filter(|controller| controller.bound_unit_object() == Some(unit.object_id))
        {
            controller.removed();
        }
        let definition = self.unit_type_ref(unit.type_id);
        if let Some(frame) = frame {
            if frame.services.net.client() {
                frame.services.net_client.as_deref_mut().unwrap().add_removed_entity(unit.id);
            }
            if let Some(trail) = unit.trail.as_ref().filter(|trail| trail.size() > 0) {
                frame.emit_effect_data(
                    &world.timers,
                    "trailFade",
                    unit.x,
                    unit.y,
                    trail.width(),
                    definition
                        .trail_color
                        .unwrap_or_else(|| crate::game::Team::get(unit.team.into()).color),
                    Some(std::rc::Rc::new(std::cell::RefCell::new(trail.copy()))),
                    None,
                    None,
                );
            }
        }
        let owner = unit.unit_ref();
        for mount in &mut unit.mounts {
            self.weapon_events.append(&mut mount.events);
            if definition.weapons[mount.weapon_index].continuous {
                if let Some(handle) = &mount.bullet {
                    let bullet = combat.captured_bullet_mut(handle);
                    if bullet.owner_unit.as_ref() == Some(&owner) {
                        bullet.time = bullet.lifetime - 10.0;
                        mount.bullet = None;
                    }
                }
            }
            if mount.sound_started || mount.sound.is_some() {
                self.events.push(UnitEvent::WeaponSoundStop {
                    unit: unit.id,
                    mount: mount.weapon_index,
                });
                mount.sound_started = false;
            }
        }
        self.events.append(&mut unit.events);
        self.events.push(UnitEvent::Removed(unit.id));
    }
    pub fn remove_ref(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
    ) {
        // Groups.clear tears down the world outside of a running simulation.
        self.remove_ref_inner(world, combat, None, reference, detached);
    }
    pub fn remove_ref_with_frame(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
    ) {
        self.remove_ref_inner(world, combat, Some(frame), reference, detached);
    }
    fn remove_ref_inner(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: Option<&mut UnitFrameContext<'_, '_>>,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
    ) {
        if !self
            .resolve_ref(world, reference, detached.as_deref())
            .added
        {
            return;
        }
        if let Some(unit) = detached {
            if &unit.unit_ref() == reference {
                self.remove_body(world, combat, frame, unit);
                return;
            }
        }
        let live_key = self
            .units
            .iter()
            .find_map(|(&key, unit)| (unit.unit_ref() == *reference).then_some(key));
        if let Some(key) = live_key {
            let mut unit = self.units.remove(&key).unwrap();
            self.remove_body(world, combat, frame, &mut unit);
            self.retain_removed(unit);
        } else {
            // Another allocation can replace this ID's map entry while the
            // original draw/sync memberships still retain this Unit object.
            let mut unit = self.retired_units.remove(&reference.object_id()).unwrap();
            self.remove_body(world, combat, frame, &mut unit);
            self.retain_removed_with_controller(unit, None);
        }
    }
    /// Local body of Units.unitDespawn. The remote nullable argument is resolved by its caller.
    pub fn unit_despawn_ref(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
    ) {
        let unit = self.resolve_ref(world, reference, detached.as_deref());
        let (x, y) = (unit.x, unit.y);
        frame.emit_effect_data_with_parent(
            &world.timers,
            "unitDespawn",
            x,
            y,
            0.0,
            Color::WHITE,
            Some(std::rc::Rc::new(
                crate::entities::abilities::ShieldEffectData::Unit(reference.clone()),
            )),
            Some(unit.id),
            |_| {
                Some(super::comp::ParentTransform {
                    position: Vec2::new(unit.x, unit.y),
                    rotation: Some(unit.rotation),
                })
            },
        );
        self.remove_ref_with_frame(world, combat, frame, reference, detached);
    }
    /// Units.unitSafeDeath removes without killed(), destroy(), crash damage or ability death.
    pub fn unit_safe_death_ref(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
    ) {
        let unit = self.resolve_ref(world, reference, detached.as_deref());
        let definition = self.unit_type_ref(unit.type_id);
        let (id, x, y, hit_size) = (unit.id, unit.x, unit.y, unit.hit_size);
        frame.emit_plain_effect(
            &world.timers,
            &definition.death_explosion_effect,
            x,
            y,
            hit_size / 8.0,
            Color::WHITE,
        );
        let shake = if definition.death_shake < 0.0 {
            hit_size / 3.0
        } else {
            definition.death_shake
        };
        self.weapon_events.push(WeaponEvent::Shake {
            x,
            y,
            intensity: shake,
            duration: shake,
        });
        self.events.push(UnitEvent::Sound {
            unit: id,
            name: definition.death_sound.clone(),
            x,
            y,
            volume: definition.death_sound_volume,
        });
        self.remove_ref_with_frame(world, combat, frame, reference, detached);
    }
    fn apply_leg_step(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        step: super::comp::legs_comp::LegStep,
    ) -> io::Result<()> {
        let air = world.block_ref(crate::content::Blocks::AIR);
        let tile_ref = world
            .tile_world(step.x, step.y)
            .map(|tile| tile.object_ref());
        let tile = tile_ref.as_ref().map(|tile| world.resolve_tile(tile));
        let floor_ref = tile.map_or_else(|| air.clone(), |tile| tile.floor.clone());
        let liquid = world.floor(&floor_ref).unwrap().is_liquid
            && tile.is_some_and(|tile| tile.block == air);
        if !self.headless && !unit.hidden_in_fog {
            let color = tile.map_or(Color::CLEAR, |tile| {
                crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor)
            });
            {
                let effect = if liquid {
                    &world.floor(&floor_ref).unwrap().walk_effect
                } else {
                    "unitLandSmall"
                };
                frame.emit_plain_effect(
                    &world.timers,
                    effect,
                    step.x,
                    step.y,
                    definition.ripple_scale,
                    color,
                );
            }
            self.weapon_events.push(WeaponEvent::Sound {
                name: if liquid {
                    world.floor(&floor_ref).unwrap().walk_sound.clone()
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
                    world.floor(&floor_ref).unwrap().walk_sound_volume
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
            let damage = definition.leg_splash_damage * frame.state.rules.unit_damage(unit.team);
            combat.damage_area_with(
                world,
                &mut super::unit_combat_access::UnitCombatAccess::new(self),
                Some(unit.team),
                step.x,
                step.y,
                radius,
                damage,
                false,
                false,
                true,
                frame,
            )?;
            if let Some(tile_ref) = tile_ref {
                let tile = world.resolve_tile(&tile_ref);
                if world.resolve_block(&tile.block).unit_move_breakable {
                    let block = tile.block.clone();
                    let builder = unit.unit_ref();
                    crate::net::construction_calls::deconstruct_finish(
                        world,
                        &mut super::unit_combat_access::UnitCombatAccess::new(self),
                        combat,
                        frame,
                        Some(&tile_ref),
                        Some(block),
                        Some(&builder),
                        Some(unit),
                    )?;
                }
            }
        }
        Ok(())
    }
    fn update_floor_effects(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        floor_ref: &crate::ctype::ContentRef,
        tile_ref: Option<&crate::world::TileRef>,
    ) {
        let flying = unit.is_flying();
        if !flying
            && unit.was_flying
            && let Some(tile) = tile_ref
        {
            let tile = world.resolve_tile(tile);
            let size = if world.floor(floor_ref).unwrap().is_liquid {
                1.0
            } else {
                0.5
            };
            let color = crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor);
            frame.emit_position_effect(world, "unitLand", unit.x, unit.y, size, color);
        }
        unit.was_flying = flying;
        if !definition.hovering && unit.is_grounded() && definition.emit_walk_effect {
            unit.splash_timer += Vec2::new(unit.delta_x, unit.delta_y).len();
            if unit.splash_timer >= 7.0 + unit.hit_size / 8.0 {
                let color = if let Some(tile) = tile_ref {
                    let tile = world.resolve_tile(tile);
                    crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor)
                } else {
                    world.resolve_block(floor_ref).map_color
                };
                let floor = world.environment.floor(floor_ref).unwrap();
                frame.emit_position_effect(
                    world,
                    &floor.walk_effect,
                    unit.x,
                    unit.y,
                    unit.hit_size / 8.0,
                    color,
                );
                unit.splash_timer = 0.0;
                if definition.emit_walk_sound {
                    let pitch = world
                        .rng
                        .random(floor.walk_sound_pitch_min, floor.walk_sound_pitch_max);
                    if !self.headless && floor.walk_sound != "none" {
                        self.weapon_events.push(WeaponEvent::Sound {
                            name: floor.walk_sound.clone(),
                            x: unit.x,
                            y: unit.y,
                            pitch,
                            volume: floor.walk_sound_volume,
                        });
                    }
                }
            }
        }
    }
    pub(crate) fn restore_updated_unit(&mut self, unit: Unit, occupied_lookup: bool) {
        // The update does not add the object again. If a callback has inserted
        // a different unit at this ID, retain this original in its own store.
        if unit.added && occupied_lookup && !self.units.contains_key(&unit.id) {
            self.units.insert(unit.id, unit);
        } else {
            self.retain_removed(unit);
        }
    }
    pub fn update_with_hooks<'frame, 'services>(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'frame, 'services>,
        delta: f32,
        mut builder_hook: impl FnMut(
            &mut Unit,
            &mut Self,
            &mut World,
            &mut CombatWorld,
            &mut UnitFrameContext<'frame, 'services>,
            f32,
        ) -> io::Result<()>,
        mut ai_hook: impl FnMut(
            &mut Unit,
            &mut Self,
            &mut World,
            &mut CombatWorld,
            &mut UnitFrameContext<'frame, 'services>,
            f32,
        ) -> io::Result<crate::ai::types::AiUpdate>,
    ) -> io::Result<()> {
        self.last_delta = delta;
        let group = self.unit_group.clone();
        group.begin_update();
        while let Some(reference) = group.next_update() {
            let (mut unit, mut occupied_lookup) = self.take_group_unit(&reference);
            unit.movement_delta = delta;
            if frame.state.rules.editor && !unit.is_player() && !unit.spawned_by_core {
                self.restore_updated_unit(unit, occupied_lookup);
                continue;
            }
            let def_ref = self.unit_type_ref(unit.type_id);
            let def = &*def_ref;
            unit.local = matches!(unit.controller, UnitControllerKind::Player(player)
                if frame.services.local_player_id == Some(player));
            unit.rule_health_multiplier = frame.state.rules.unit_health(unit.team);
            // SegmentComp owns child movement; a child has no independent
            // velocity update in the source implementation.
            if (unit.parent_segment.is_none()) && (!self.network_client || unit.local) {
                unit.update_velocity(def, world, delta);
            }
            if let Err(error) = builder_hook(&mut unit, self, world, combat, frame, delta) {
                self.restore_updated_unit(unit, occupied_lookup);
                return Err(error);
            }
            self.builder_events.append(&mut unit.builder_events);
            if unit.entity_kind == UnitEntityKind::BuildingTetherPayload {
                let result = unit.update_building_tether(world, self, combat, frame);
                if let Err(error) = result {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if !unit.added {
                self.retain_removed(unit);
                continue;
            }
            if unit.child_segment.is_some() && unit.parent_segment.is_none() {
                unit.head_segment = Some(unit.id);
                self.update_segment_chain(&mut unit, world, delta);
            }
            if unit.crawl.is_some() {
                if let Err(error) = super::comp::crawl_comp::CrawlComp::update(
                    &mut unit, def, world, self, combat, frame, delta,
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            unit.health_comp.update(delta);
            unit.stack.amount = unit.stack.amount.clamp(0, def.item_capacity);
            unit.item_time = Mathf::lerp_delta(
                unit.item_time,
                if unit.has_item() { 1.0 } else { 0.0 },
                0.05,
                delta,
            );
            if unit.legs.is_some() {
                if let Err(error) = super::comp::legs_comp::LegsComp::update(
                    &mut unit,
                    def,
                    world,
                    delta,
                    |unit, world, step| self.apply_leg_step(unit, def, world, combat, frame, step),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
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
                    frame,
                ));
            }
            let mining_result = mining.update_unit(
                &mut unit,
                world,
                def,
                combat,
                &mut super::unit_combat_access::UnitCombatAccess::new(self),
                frame,
                delta,
            );
            self.mining = mining;
            if let Err(error) = mining_result {
                self.restore_updated_unit(unit, occupied_lookup);
                return Err(error);
            }
            match unit.update_carried_payloads(world, self, combat, frame, delta) {
                Ok(removed) => {
                    for payload in removed {
                        self.retire_payload(world, payload);
                    }
                }
                Err(error) => {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(io::Error::other(error));
                }
            }
            unit.shield_comp.update(delta);
            let air = world.block_ref(crate::content::Blocks::AIR);
            let status_floor = world
                .tile_world(unit.x, unit.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone());
            if unit.is_grounded() && !def.hovering {
                let (effect, duration) = {
                    let floor = world.floor(&status_floor).unwrap();
                    (floor.status, floor.status_duration)
                };
                if let Some(effect) = effect {
                    unit.apply_status(
                        effect,
                        duration,
                        def,
                        &self.status_effects,
                        frame.state.rules.wave_team,
                        &mut world.rng,
                        &world.timers,
                        frame,
                    );
                }
            }
            unit.update_statuses(
                def,
                &self.status_effects,
                delta,
                self.headless,
                &mut world.rng,
                &world.timers,
                frame,
            );
            if (frame.services.net.client() && !unit.local) || unit.is_remote() {
                let class = match unit.generated_class {
                    Some(class) => Ok(class),
                    None => crate::io::entity_save::unit_class(def),
                };
                let result = class.and_then(|class| {
                    crate::io::entity_sync::interpolate_unit(
                        &mut unit,
                        class,
                        crate::arc::util::Time::millis(),
                    )
                });
                if let Err(error) = result {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if unit.entity_kind == UnitEntityKind::Tank {
                if let Err(error) = unit.update_tank_state(def, world, self, combat, frame, delta) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if unit.entity_kind == UnitEntityKind::TargetDummy {
                if let Err(error) = unit.update_target_dummy(world, self, combat, frame) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if unit.x.is_nan() || unit.y.is_nan() {
                self.remove_body(world, combat, Some(frame), &mut unit);
                self.retain_removed(unit);
                continue;
            }
            if def.bounded
                && update_bounds(
                    &mut unit,
                    world,
                    &frame.state.rules,
                    frame.services.net.client(),
                    delta,
                )
            {
                let reference = unit.unit_ref();
                if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self).kill_ref(
                    world,
                    combat,
                    frame,
                    &reference,
                    Some(&mut unit),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if unit.health.is_nan() {
                unit.health = 0.0;
                let reference = unit.unit_ref();
                if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self).kill_ref(
                    world,
                    combat,
                    frame,
                    &reference,
                    Some(&mut unit),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            let air = world.block_ref(crate::content::Blocks::AIR);
            let tile = world.tile_world(unit.x, unit.y);
            let floor_ref = tile
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone());
            let tile_ref = tile.map(|tile| tile.object_ref());
            self.update_floor_effects(&mut unit, def, world, frame, &floor_ref, tile_ref.as_ref());
            let drown_floor = if unit.entity_kind == UnitEntityKind::Tank {
                unit.tank_last_deep_floor.clone()
            } else if let Some(crawl) = &unit.crawl {
                crawl.last_deep_floor.clone()
            } else if let Some(legs) = &unit.legs {
                legs.last_deep_floor.clone()
            } else if unit.entity_kind == UnitEntityKind::Mech {
                unit.mech_drown_floor(def, world)
            } else {
                Some(floor_ref.clone())
            };
            let mut drowned = false;
            let mut drown_effect = None;
            if let Some(reference) = drown_floor {
                let floor = world.floor(&reference).unwrap();
                if floor.is_liquid && floor.drown_time > 0.0 && unit.is_grounded() && def.can_drown
                {
                    unit.last_drown_floor = Some(reference.clone());
                    unit.drown_time += delta
                        / (unit.hit_size / 8.0 * def.drown_time_multiplier * floor.drown_time);
                    drown_effect = Some((
                        floor.drown_update_effect.clone(),
                        world.resolve_block(&reference).map_color,
                    ));
                    drowned = unit.drown_time >= 0.999 && !frame.services.net.client();
                } else {
                    unit.drown_time -= delta / 50.0;
                }
            } else {
                unit.drown_time -= delta / 50.0;
            }
            if let Some((effect, color)) = drown_effect {
                if Mathf::chance_delta(&mut world.rng, 0.05, delta) {
                    frame.emit_position_effect(
                        world,
                        &effect,
                        unit.x,
                        unit.y,
                        unit.hit_size,
                        color,
                    );
                }
            }
            if drowned {
                let reference = unit.unit_ref();
                if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self).kill_ref(
                    world,
                    combat,
                    frame,
                    &reference,
                    Some(&mut unit),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
                if let Err(error) = frame.fire_event(
                    world,
                    self,
                    &mut crate::game::event_type::UnitDrownEvent::new(reference),
                    Some(&mut unit),
                    None,
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            unit.drown_time = unit.drown_time.clamp(0.0, 1.0);
            if unit.was_healed && unit.heal_time <= -1.0 {
                unit.heal_time = 1.0;
            }
            unit.heal_time -= delta / 20.0;
            unit.was_healed = false;
            if let Some(key) = frame.state.rules.sector
                && crate::game::Team::get(unit.team.into()).is_only_ai(
                    &frame.state.rules,
                    true,
                    frame.state.teams.get_mut(unit.team).players.len(),
                )
                && frame.services.planets[key.planet as usize].sectors[key.id as usize]
                    .is_captured(frame.state, frame.services.net.client())
            {
                if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self).kill_ref(
                    world,
                    combat,
                    frame,
                    &reference,
                    Some(&mut unit),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if !self.headless {
                unit.update_loop_sounds(def);
            }
            if !def.supports_env(frame.state.rules.env) && !unit.dead {
                let reference = unit.unit_ref();
                if let Err(error) =
                    self.call_unit_env_death(world, frame, &reference, Some(&mut unit))
                {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
                self.update_count(unit.team, unit.type_id, -1);
            }
            if let Err(error) = super::unit_abilities::update_abilities(
                &mut unit, self, world, combat, frame, delta,
            ) {
                self.restore_updated_unit(unit, occupied_lookup);
                return Err(error);
            }
            if !unit.added {
                self.retain_removed(unit);
                continue;
            }
            if let Some(trail) = &mut unit.trail {
                trail.length = def.trail_length;
                let scale = if def.use_engine_elevation {
                    unit.elevation
                } else {
                    1.0
                };
                let offset = def.engine_offset / 2.0 + def.engine_offset / 2.0 * scale;
                trail.update(
                    unit.x + crate::arc::math::Angles::trnsx(unit.rotation + 180.0, offset),
                    unit.y + crate::arc::math::Angles::trnsy(unit.rotation + 180.0, offset),
                    delta,
                );
            }
            let floor_drag = if unit.is_grounded() {
                let air = world.block_ref(crate::content::Blocks::AIR);
                let floor_ref = world
                    .tile_world(unit.x, unit.y)
                    .filter(|tile| tile.block == air)
                    .map_or_else(|| air.clone(), |tile| tile.floor.clone());
                world.floor(&floor_ref).unwrap().drag_multiplier
            } else {
                1.0
            };
            unit.drag =
                def.drag * floor_drag * unit.drag_multiplier * frame.state.rules.drag_multiplier;
            if unit.team != frame.state.rules.wave_team
                && frame.state.has_spawns()
                && (!frame.services.net.client() || unit.local)
                && unit.hittable(def)
            {
                let radius = frame.state.rules.drop_zone_radius + unit.hit_size / 2.0 + 1.0;
                for &position in frame.spawner.get_spawns() {
                    let spawn = world.tile_at(position).unwrap();
                    if unit.within(spawn.worldx(), spawn.worldy(), radius) {
                        // dst(Tile) uses the block's draw offset, unlike the push direction.
                        let block = world.resolve_block(&spawn.block);
                        let distance =
                            Mathf::dst(unit.x, unit.y, spawn.drawx(block), spawn.drawy(block));
                        let mut push = Vec2::new(unit.x - spawn.worldx(), unit.y - spawn.worldy());
                        push.set_length(1.1 - distance / radius).scl(0.45 * delta);
                        unit.vel_add_net(push);
                    }
                }
            }
            if unit.dead || unit.health <= 0.0 {
                unit.drag = 0.01;
                if Mathf::chance_delta(&mut world.rng, 0.1, delta) {
                    let distance = world.rng.range(unit.hit_size);
                    let mut offset = Vec2::ZERO;
                    offset.rnd(&mut world.rng, distance);
                    frame.emit_position_effect(
                        world,
                        &def.fall_effect,
                        unit.x + offset.x,
                        unit.y + offset.y,
                        0.0,
                        Color::WHITE,
                    );
                }
                if Mathf::chance_delta(&mut world.rng, 0.2, delta) {
                    let offset = def.engine_offset / 2.0 + def.engine_offset / 2.0 * unit.elevation;
                    let range = world.rng.range(def.engine_size);
                    let x = unit.x
                        + crate::arc::math::Angles::trnsx(unit.rotation + 180.0, offset)
                        + world.rng.range(range);
                    let y = unit.y
                        + crate::arc::math::Angles::trnsy(unit.rotation + 180.0, offset)
                        + world.rng.range(range);
                    let rotation = world.rng.next_float();
                    frame.emit_position_effect(
                        world,
                        &def.fall_engine_effect,
                        x,
                        y,
                        rotation,
                        Color::WHITE,
                    );
                }
                unit.elevation -= def.fall_speed * delta;
                if unit.is_grounded()
                    || unit.health <= -unit.max_health * def.wreck_health_multiplier
                {
                    let unit_id = unit.id;
                    if let Err(error) = crate::net::call::unit_destroy_parts(
                        world,
                        self,
                        combat,
                        frame,
                        unit_id,
                        Some(&mut unit),
                    ) {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                }
            }
            if let Some(tile) = &tile_ref
                && unit.is_grounded()
                && !def.hovering
            {
                let building = world.resolve_tile(tile).build.clone();
                if let Some(building) = building {
                    if let Err(error) =
                        crate::world::blocks::defense::runtime::DefenseRuntime::unit_on(
                            world,
                            combat,
                            &mut super::unit_combat_access::UnitCombatAccess::new(self),
                            frame,
                            &building,
                            &mut unit,
                        )
                    {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                    crate::world::blocks::distribution::runtime::LogisticsRuntime::unit_on(
                        world,
                        &mut super::unit_combat_access::UnitCombatAccess::new(self),
                        &building,
                        &mut unit,
                        delta,
                    );
                    crate::world::blocks::payloads::runtime::PayloadRuntime::unit_on(
                        world, self, &building, &mut unit, def,
                    );
                }
                let floor_damage = world.floor(&floor_ref).unwrap().damage_taken;
                if floor_damage > 0.0 {
                    let reference = unit.unit_ref();
                    if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self)
                        .damage_ref_frame(
                            world,
                            combat,
                            frame,
                            &reference,
                            floor_damage * delta,
                            Some(1.0),
                            false,
                            Some(&mut unit),
                        )
                    {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                }
            }
            if tile_ref.is_some() && !unit.can_pass(unit.tile_x(), unit.tile_y(), def, world) {
                if def.can_boost {
                    unit.elevation = 1.0;
                } else if !frame.services.net.client() && !(!self.headless && unit.is_remote()) {
                    let reference = unit.unit_ref();
                    if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self)
                        .kill_ref(world, combat, frame, &reference, Some(&mut unit))
                    {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                }
            }
            if !self.network_client && !unit.dead && unit.parent_segment.is_none() {
                let outcome = match ai_hook(&mut unit, self, world, combat, frame, delta) {
                    Ok(outcome) => outcome,
                    Err(error) => {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                };
                if let crate::ai::types::AiUpdate::EnterPayload {
                    building,
                    controller,
                } = outcome
                {
                    self.events.append(&mut unit.events);
                    let reference = unit.unit_ref();
                    self.restore_updated_unit(unit, occupied_lookup);
                    self.put_controller_ref(world, &reference, controller);
                    crate::net::payload_calls::unit_entered_payload(
                        world, self, combat, frame, &reference, &building,
                    )?;
                    continue;
                }
            }
            // PlayerComp is the only controller whose validity depends on group membership.
            if let UnitControllerKind::Player(player) = unit.controller
                && frame
                    .players
                    .players
                    .get(&player)
                    .is_none_or(|player| !player.is_valid_controller())
            {
                self.restore_updated_unit(unit, occupied_lookup);
                self.reset_controller_ref(world, &reference, &frame.state.rules)
                    .map_err(io::Error::other)?;
                (unit, occupied_lookup) = self.take_group_unit(&reference);
                unit.local = false;
            }
            if unit.spawned_by_core && !unit.is_player() && !unit.dead {
                if let Err(error) = crate::net::call::unit_despawn_parts(
                    world,
                    self,
                    combat,
                    frame,
                    Some(&reference),
                    Some(&mut unit),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if let Some(mut water) = unit.water_move.take() {
                water.update(&unit, def, world, delta);
                unit.water_move = Some(water);
            }
            for index in 0..def.weapons.len() {
                let result = def.weapons[index].update(
                    &mut unit,
                    index,
                    def,
                    world,
                    combat,
                    frame,
                    delta,
                    &mut super::unit_combat_access::UnitCombatAccess::new(self),
                );
                if let Err(error) = result {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            for mount in &mut unit.mounts {
                self.weapon_events.append(&mut mount.events);
            }
            if unit.entity_kind == UnitEntityKind::TimedKill {
                unit.time = (unit.time + delta).min(unit.lifetime);
                if unit.time >= unit.lifetime {
                    let reference = unit.unit_ref();
                    if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self)
                        .kill_ref(world, combat, frame, &reference, Some(&mut unit))
                    {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                }
            }
            self.events.append(&mut unit.events);
            self.restore_updated_unit(unit, occupied_lookup);
            self.flush_deaths(world, combat, frame)?;
        }
        self.flush_deaths(world, combat, frame)?;
        Ok(())
    }
    /// Local body of Units.unitEnvDeath; destroy runs in the next application-task phase.
    pub fn unit_env_death_ref(
        &mut self,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
    ) {
        let unit = self.resolve_ref_mut(world, reference, detached);
        unit.dead = true;
        let (x, y) = (unit.x, unit.y);
        frame.emit_position_effect(world, "unitEnvKill", x, y, 0.0, Color::WHITE);
        world
            .app_tasks
            .post(super::application_tasks::ApplicationTask::UnitDestroy(
                reference.clone(),
            ));
    }

    pub fn call_unit_env_death(
        &mut self,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        mut detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};
        if frame.services.net.invokes_locally(RpcId::UnitEnvDeath) {
            self.unit_env_death_ref(world, frame, reference, detached.as_deref_mut());
        }
        if frame.services.net.transmits(RpcId::UnitEnvDeath) {
            let packet = RpcPacket::new(RpcId::UnitEnvDeath, |out| {
                crate::io::player_serialization::write_unit_reference_with_detached(
                    out,
                    Some(reference),
                    world,
                    self,
                    frame.services.player_units,
                    detached.as_deref(),
                )
            })?;
            frame.services.net.send_rpc(&packet)?;
        }
        Ok(())
    }

    /// Local body of Units.unitDeath; network removed-ID bookkeeping belongs to the caller.
    pub fn unit_death(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        let Some(reference) = self.unit_ref(id) else {
            return Ok(());
        };
        if let Some(unit) = detached {
            if unit.unit_ref() == reference {
                let definition = self.unit_type_ref(unit.type_id);
                unit.killed(&definition);
                if unit.pending_destroy {
                    self.destroy_detached(world, combat, frame, unit)?;
                }
                return Ok(());
            }
        }
        // A source IntMap entry can outlive group membership after id(int).
        // killed() still updates that same carried object's state; destroy()
        // itself has the original !isAdded gate.
        let definition = self.unit_type_ref(self.resolve_ref(world, &reference, None).type_id);
        let unit = self.resolve_ref_mut(world, &reference, None);
        unit.killed(&definition);
        if !unit.pending_destroy || !unit.added {
            return Ok(());
        }
        let (mut unit, occupied_lookup) = self.take_group_unit(&reference);
        let result = self.destroy_detached(world, combat, frame, &mut unit);
        self.restore_updated_unit(unit, occupied_lookup);
        result
    }
    /// Local body of Units.unitDestroy, without routing through kill/killed.
    pub fn unit_destroy(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        let Some(reference) = self.unit_ref(id) else {
            return Ok(());
        };
        if let Some(unit) = detached {
            if unit.unit_ref() == reference {
                if !unit.added {
                    return Ok(());
                }
                self.destroy_detached(world, combat, frame, unit)?;
                return Ok(());
            }
        }
        if !self.resolve_ref(world, &reference, None).added {
            return Ok(());
        }
        let (mut unit, occupied_lookup) = self.take_group_unit(&reference);
        let result = self.destroy_detached(world, combat, frame, &mut unit);
        self.restore_updated_unit(unit, occupied_lookup);
        result
    }
    /// Complete queued local component deaths after damage dispatch.
    pub fn flush_deaths(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let references: Vec<_> = self
            .unit_group
            .copy()
            .into_iter()
            .filter(|reference| self.group_unit(reference).pending_destroy)
            .collect();
        for reference in references {
            // UnitComp.destroy reads the current added flag at each invocation.
            if !self.resolve_ref(world, &reference, None).added {
                continue;
            }
            let (mut unit, occupied_lookup) = self.take_group_unit(&reference);
            let result = self.destroy_detached(world, combat, frame, &mut unit);
            self.restore_updated_unit(unit, occupied_lookup);
            result?;
        }
        Ok(())
    }
    fn destroy_detached(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        unit: &mut Unit,
    ) -> io::Result<()> {
        let id = unit.id;
        let def_ref = self.unit_type_ref(unit.type_id);
        let def = &*def_ref;
        if let Some(legs) = &unit.legs {
            legs.destroy(unit, def, world, combat, frame);
        }
        self.destroy_carried_payloads(world, combat, frame, unit)?;
        if !unit.added || !def.killable {
            return Ok(());
        }
        let item = &world.items[unit.stack.item as usize];
        let explosiveness = 2.0 + item.explosiveness * unit.stack.amount as f32 * 1.53;
        let flammability = item.flammability * unit.stack.amount as f32 / 1.9;
        let power = item.charge * (unit.stack.amount as f32).powf(1.11) * 160.0;
        let fire = item.flammability > 1.0;
        if !unit.spawned_by_core {
            combat.dynamic_explosion(
                world,
                unit.x,
                unit.y,
                flammability,
                explosiveness,
                power,
                (unit.bounds() + def.leg_length / 1.7) / 2.0,
                frame.state.rules.damage_explosions
                    && frame.state.rules.unit_crash_damage(unit.team) > 0.0,
                fire,
                Some(unit.team),
                &def.death_explosion_effect,
                0.0,
                frame,
            );
        } else {
            frame.emit_plain_effect(
                &world.timers,
                &def.death_explosion_effect,
                unit.x,
                unit.y,
                unit.bounds() / 16.0,
                Color::WHITE,
            );
        }
        let shake = if def.death_shake < 0.0 {
            3.0 + unit.hit_size / 3.0
        } else {
            def.death_shake
        };
        if def.create_scorch && !frame.services.headless {
            super::effect::Effect::scorch(
                world,
                frame.services.regions.unwrap(),
                frame.services.headless,
                unit.x,
                unit.y,
                (unit.hit_size / 5.0) as i32,
            );
        }
        self.weapon_events.push(WeaponEvent::Shake {
            intensity: shake,
            duration: shake,
            x: unit.x,
            y: unit.y,
        });
        self.events.push(UnitEvent::Sound {
            unit: id,
            name: def.death_sound.clone(),
            x: unit.x,
            y: unit.y,
            volume: def.death_sound_volume,
        });
        // UnitComp.destroy fires before shootOnDeath, abilities and remove().
        // Listeners must see the detached unit itself, including its controller.
        frame.fire_combat_event(
            world,
            self,
            combat,
            &mut crate::game::event_type::UnitDestroyEvent::new(unit.unit_ref()),
            Some(unit),
            None,
            None,
        )?;
        self.events.push(UnitEvent::Destroyed(id));
        self.events.push(UnitEvent::StatisticsDestroyed {
            unit: unit.unit_ref(),
            team: unit.team,
            type_id: unit.type_id,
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
                        frame.emit_plain_effect(
                            &world.timers,
                            effect,
                            unit.x,
                            unit.y,
                            unit.rotation,
                            Color::WHITE,
                        );
                    }
                }
                unit.mounts[index].reload = 0.0;
                unit.mounts[index].shoot = true;
                weapon.update(
                    unit,
                    index,
                    def,
                    world,
                    combat,
                    frame,
                    self.last_delta,
                    &mut super::unit_combat_access::UnitCombatAccess::new(self),
                )?;
            }
        }
        if def.flying
            && !unit.spawned_by_core
            && def.create_wreck
            && frame.state.rules.unit_crash_damage(unit.team) > 0.0
        {
            let radius = unit.hit_size.powf(0.94) * 1.25;
            let damage = unit.hit_size.powf(0.75)
                * def.crash_damage_multiplier
                * 2.5
                * frame.state.rules.unit_crash_damage(unit.team);
            let shields = world.block_indexer.enemy_flagged_parts(
                unit.team,
                crate::world::meta::BlockFlag::Shield,
                &self.unit_index.present,
                frame.state.rules.core_capture,
            );
            let absorbed =
                crate::world::blocks::defense::runtime::DefenseRuntime::absorb_explosion_candidates(
                    world, &shields, unit.x, unit.y, damage, frame,
                );
            if !absorbed {
                combat.damage_area_with(
                    world,
                    &mut super::unit_combat_access::UnitCombatAccess::new(self),
                    Some(unit.team),
                    unit.x,
                    unit.y,
                    radius,
                    damage,
                    true,
                    false,
                    true,
                    frame,
                )?;
            }
        }
        if !frame.services.headless && def.create_scorch {
            let regions = frame.services.regions.unwrap();
            for region in &def.wreck_regions {
                if regions.is_found(region) {
                    let mut offset = Vec2::ZERO;
                    offset.rnd(&mut world.rng, def.hit_size / 4.0);
                    super::effect::Effect::decal(
                        world,
                        regions,
                        frame.services.headless,
                        Some(region.clone()),
                        unit.x + offset.x,
                        unit.y + offset.y,
                        unit.rotation - 90.0,
                    );
                }
            }
        }
        super::unit_abilities::death_abilities(unit, self, world, combat, frame)?;
        self.remove_body(world, combat, Some(frame), unit);
        Ok(())
    }
}
fn update_bounds(
    unit: &mut Unit,
    world: &World,
    rules: &Rules,
    network_client: bool,
    delta: f32,
) -> bool {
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
    if !network_client || unit.local {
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
        unit.vel_add_net(Vec2::new(
            (dx * delta).clamp(-max, max),
            (dy * delta).clamp(-max, max),
        ));
        unit.x = unit.x.clamp(left - 8.0, right);
        unit.y = unit.y.clamp(bottom - 8.0, top);
    }
    if unit.is_grounded() {
        unit.x = unit.x.clamp(left, right - 8.0);
        unit.y = unit.y.clamp(bottom, top - 8.0);
    }
    unit.x < left - 250.0
        || unit.y < bottom - 250.0
        || unit.x >= right + 250.0
        || unit.y >= top + 250.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        core::{
            Logic,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
        },
        game::{Universe, team::SHARDED},
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::{ControllerFactory, ControllerSelection},
        world::{
            Block, BlockClass, BlockStore, Definition,
            blocks::environment::{AirBlock, EnvironmentBlock},
        },
    };

    #[test]
    fn unit_update_releases_stale_players_and_despawns_only_abandoned_core_units() -> io::Result<()>
    {
        let mut blocks = BlockStore::new();
        let mut block = Block::new(0, "air");
        let floor = AirBlock::new(&mut block);
        let air = blocks.declare(block, BlockClass::AirBlock);
        let spawn = blocks.declare(Block::new(1, "spawn"), BlockClass::SpawnBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 1);
        let world = &mut logic.world;
        world.environment.definitions.insert(
            air.object_id(),
            Definition::new(air, EnvironmentBlock::Air(floor)),
        );
        world.resize(4, 1);
        world.tiles.getn_mut(0, 0).overlay = spawn.clone();
        logic.spawner.reset(world, &spawn);
        logic.state.rules.waves = true;
        logic.state.rules.spawns.push(Default::default());
        logic.state.rules.drop_zone_radius = 12.0;
        let player = logic.players.create();
        logic.players.add(player);
        let departed = logic.players.create();
        let units = &mut logic.units;
        units.headless = true;
        let mut definition = UnitType::new(0, "test");
        definition.item_capacity = 0;
        definition.controller = ControllerSelection::Always(ControllerFactory::Ground);
        units.unit_types.insert(0, definition.into());
        for (id, owner, core) in [(3, departed, false), (4, departed, true), (5, player, true)] {
            let mut unit = Unit::new(id, units.unit_type(0), SHARDED);
            unit.x = 8.0;
            unit.added = true;
            unit.controller = UnitControllerKind::Player(owner);
            unit.spawned_by_core = core;
            units.unit_group.add(unit.unit_ref());
            units.update_count(SHARDED, 0, 1);
            units.units.insert(id, unit);
        }
        let abandoned = units.unit_ref(4).unwrap();
        let mut settings = Settings::new();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut Net::default(),
            net_server: &mut NetServer::new(Administration::load(&settings)?, true),
            net_client: None,
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &Default::default(),
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };
        units.update_with_hooks(
            world,
            &mut logic.combat,
            &mut frame,
            1.0,
            |_, _, _, _, _, _| Ok(()),
            crate::ai::types::AiRuntime::update_one,
        )?;
        let released = &units.units[&3];
        assert_eq!(released.controller, UnitControllerKind::Ground);
        assert_eq!(
            units.ai.controllers[&3].bound_unit_object(),
            Some(released.object_id)
        );
        // VelComp.velAddNet adds the displacement immediately for remote players.
        let push = (1.1 - 8.0 / 16.0) * 0.45;
        assert!(Mathf::equal(released.vel.x, push));
        assert!(Mathf::equal(released.x, 8.0 + push));
        assert!(units.unit_ref(4).is_none());
        assert!(!units.resolve_ref(world, &abandoned, None).added);
        assert_eq!(
            units.units[&5].controller,
            UnitControllerKind::Player(player)
        );
        assert_eq!(units.count_type(SHARDED, 0), 2);
        Ok(())
    }
}
