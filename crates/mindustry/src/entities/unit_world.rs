// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/EntityComp.java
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
        units::weapon_mount::WeaponEvent,
    },
    game::{Rules, RulesRef},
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
        let tree = match team {
            Some(team) => match self.teams.get(&team) {
                Some(tree) => tree,
                None => return Vec::new(),
            },
            None => &self.group,
        };
        let mut result = Vec::new();
        tree.intersect_candidates(rectangle, &mut |reference| {
            if hitbox(&reference).overlaps(rectangle) {
                result.push(reference);
            }
        });
        result
    }
}

pub struct UnitWorld {
    pub units: BTreeMap<EntityId, Unit>,
    pub block_units: BTreeMap<EntityId, super::comp::block_unit_comp::BlockUnitComp>,
    // BlockUnit.tile remains addressable by TypeIO while BuilderComp owns the unit.
    detached_build_turrets: Vec<(super::UnitRef, crate::world::BuildingRef)>,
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
    pub unit_types: super::unit_type_store::UnitTypeStore,
    pub status_effects: crate::type_::StatusEffectStore,
    pub boss_status: crate::type_::StatusEffectRef,
    pub none_status: crate::type_::StatusEffectRef,
    pub rules: RulesRef,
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
impl UnitWorld {
    pub fn new(
        sync_entities: super::sync_group::SyncGroup,
        draw_entities: super::draw_group::DrawGroup,
        unit_counts: crate::game::team_unit_count::TeamUnitCounts,
        content_unit_count: usize,
        registry: &crate::content::ContentRegistry,
    ) -> Self {
        Self {
            units: BTreeMap::new(),
            block_units: BTreeMap::new(),
            detached_build_turrets: Vec::new(),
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
            unit_types: super::unit_type_store::UnitTypeStore::new(),
            status_effects: crate::type_::StatusEffectStore::default(),
            boss_status: registry.status_builtin_reference(crate::content::StatusEffects::BOSS),
            none_status: registry.status_builtin_reference(crate::content::StatusEffects::NONE),
            rules: RulesRef::new(Rules::default()),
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
    pub fn status_none(&self) -> &crate::type_::StatusEffectRef { &self.none_status }
    /// Groups.unit.getByID reads the group's independent source IntMap.
    pub fn unit_ref(&self, id: EntityId) -> Option<super::unit_ref::UnitRef> {
        self.unit_group.get_by_id(id)
    }
    pub fn group_unit(&self, reference: &super::unit_ref::UnitRef) -> &Unit {
        super::unit_group::resolve_group_unit(&self.units, &self.retired_units, reference)
    }
    pub fn group_unit_mut(&mut self, reference: &super::unit_ref::UnitRef) -> &mut Unit {
        super::unit_group::resolve_group_unit_mut(&mut self.units, &mut self.retired_units, reference)
    }
    /// Explicit insertion changes the owning lookup, not existing group slots.
    pub(crate) fn store_group_unit(&mut self, unit: Unit) {
        if let Some(previous) = self.units.remove(&unit.id) {
            self.retain_removed(previous);
        }
        self.units.insert(unit.id, unit);
    }
    pub(crate) fn take_group_unit(&mut self, reference: &super::unit_ref::UnitRef) -> (Unit, bool) {
        if self.units.get(&reference.id()).is_some_and(|unit| unit.reference == *reference) {
            (self.units.remove(&reference.id()).unwrap(), true)
        } else {
            (self.retired_units.remove(&reference.object_id()).unwrap(), false)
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
        let definition = self.unit_types.resolve(unit.type_ref());
        if !definition.can_boost || unit.dead {
            return;
        }
        let should_boost = boost
            || unit.on_solid(&definition, world)
            || (unit.is_flying() && !unit.can_land(&definition, world, self));
        self.with_unit_type_mut(world, reference, None, |unit, definition| {
            unit.update_boosting_state(should_boost, event, definition, delta);
        });
    }
    pub(crate) fn update_build_turret_unit(
        &mut self,
        reference: &super::UnitRef,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        let mut proxy = self.block_units.remove(&reference.id()).unwrap();
        self.detached_build_turrets.push((reference.clone(), proxy.tile.take().unwrap()));
        let headless = frame.services.headless;
        let client = frame.services.net.client();
        let result = proxy.unit.update_build_logic(
            world, self, combat, frame, delta, headless, client,
        );
        proxy.tile = Some(self.detached_build_turrets.pop().unwrap().1);
        self.block_units.insert(reference.id(), proxy);
        result
    }

    pub fn unit_block_building(
        &self,
        reference: &super::unit_ref::UnitRef,
    ) -> Option<crate::world::BuildingRef> {
        if let Some((_, building)) = self.detached_build_turrets.iter().rev()
            .find(|(unit, _)| unit == reference)
        {
            return Some(building.clone());
        }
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
        combat: &mut CombatWorld,
        reference: &super::unit_ref::UnitRef,
        effect: &crate::type_::StatusEffectRef,
        duration: f32,
        wave_team: TeamId,
        detached: Option<&mut Unit>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.apply_status_frame(world, combat, reference, effect, duration, wave_team, detached, frame)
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
    /// Pure component operations borrow the original Unit and its current type
    /// from disjoint owners. Reentrant operations use UnitFrameContext instead.
    pub(crate) fn with_unit_type_mut<R>(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
        operation: impl FnOnce(&mut Unit, &UnitType) -> R,
    ) -> R {
        let type_ref = self.resolve_ref(world, reference, detached.as_deref()).type_ref().clone();
        let definition = self.unit_types.resolve(&type_ref);
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            detached,
        );
        operation(unit, definition)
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
        let controller = self.ai.controllers.get(&unit.id)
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
    /// Unit updates borrow AiRuntime outside UnitWorld; restore removed controllers
    /// to the same retired object before AiRuntime's source frame cleanup.
    pub fn retain_removed_controllers(
        &mut self,
        controllers: &mut BTreeMap<EntityId, crate::ai::types::ControllerState>,
    ) {
        let retained: Vec<_> = controllers.iter().filter_map(|(&id, controller)| {
            controller.bound_unit_object()
                .filter(|object| self.retired_units.contains_key(object))
                .map(|object| (id, object))
        }).collect();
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
        let type_ref = self.unit_type_ref(type_id);
        self.estimate_dps_ref(&type_ref, bullets)
    }
    pub fn estimate_dps_ref(
        &self,
        type_ref: &crate::ctype::ContentRef,
        bullets: &[super::bullet::BulletDefinition],
    ) -> f32 {
        self.resolve_unit_type(type_ref)
            .estimate_dps(bullets, &|other| self.estimate_dps_ref(other, bullets))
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
        let references = group.copy();
        let units = &self.units;
        let retired = &self.retired_units;
        self.unit_index.group.fill(&references, &mut |reference| {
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
        self.unit_index
            .present
            .iter()
            .copied()
            .filter(|&other| other != team)
            .flat_map(|other| self.units_in_rect_with(world, Some(other), rectangle, detached))
            .collect()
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
        // EntityGroup.intersect skips its cached tree when the group is empty.
        // TeamData trees have their own rebuild lifetime and no group guard.
        if team.is_none() && self.unit_group.is_empty() {
            return Vec::new();
        }
        self.unit_index
            .intersect_with(team, rectangle, |reference| {
                let unit = self.resolve_ref_with_detached(world, reference, detached);
                unit.hitbox.hitbox(unit.x, unit.y)
            })
    }
    pub fn unit_type(&self, id: ContentId) -> &UnitType {
        &self.unit_types[&id]
    }
    pub fn unit_type_ref(&self, id: ContentId) -> crate::ctype::ContentRef {
        self.unit_types.current_ref(id)
    }
    pub fn builtin_unit_type_ref(&self, id: ContentId) -> crate::ctype::ContentRef {
        self.unit_types.builtin_ref(id).clone()
    }
    pub fn resolve_unit_type(&self, reference: &crate::ctype::ContentRef) -> &UnitType {
        self.unit_types.resolve(reference)
    }
    pub fn resolve_unit_type_mut(&mut self, reference: &crate::ctype::ContentRef) -> &mut UnitType {
        self.unit_types.resolve_mut(reference)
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
            if unit.team == team && self.resolve_unit_type(unit.type_ref()).is_enemy {
                count += 1;
            }
            index += 1;
        }
        count
    }
    pub fn is_boss(&self, id: EntityId) -> bool {
        self.units[&id].is_boss(&self.boss_status)
    }
    pub fn unloaded(&mut self, id: EntityId, random: &mut Rand) {
        let unit = self.units.get_mut(&id).unwrap();
        unit.unloaded(self.unit_types.resolve(unit.type_ref()), random);
    }
    pub fn apply_status(
        &mut self, world: &mut World, combat: &mut CombatWorld,
        id: EntityId, effect: &crate::type_::StatusEffectRef, duration: f32,
        wave_team: TeamId, frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let reference = self.units[&id].unit_ref();
        self.apply_status_ref(world, combat, &reference, effect, duration, wave_team, None, frame)
    }
    pub fn damage_unit(&mut self, id: EntityId, amount: f32, rules: &Rules) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage(amount, self.unit_types.resolve(unit.type_ref()), rules)
    }
    pub fn damage_unit_pierce(
        &mut self,
        id: EntityId,
        amount: f32,
        with_effect: bool,
        rules: &Rules,
    ) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage_pierce(amount, with_effect, self.unit_types.resolve(unit.type_ref()), rules)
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
            self.unit_types.resolve(unit.type_ref()),
            rules,
        )
    }
    pub fn remove(
        &mut self,
        world: &mut World,
        id: EntityId,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) -> Option<Unit> {
        let reference = self.unit_ref(id)?;
        Some(self.remove_group_unit(world, &reference, services))
    }
    pub(crate) fn remove_group_unit(
        &mut self,
        world: &mut World,
        reference: &super::unit_ref::UnitRef,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) -> Unit {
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
        self.remove_carried_payloads(world, &mut unit);
        if services.net.client() {
            services.net_client.as_deref_mut().unwrap().add_removed_entity(unit.id);
        }
        self.update_count(unit.team, unit.type_id(), -1);
        self.events.append(&mut unit.events);
        self.events.push(UnitEvent::Removed(unit.id));
        unit
    }
    fn remove_body(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
        unit: &mut Unit,
    ) {
        self.unit_group.remove(&unit.unit_ref());
        self.sync_entities
            .remove(&super::sync_group::SyncEntity::Unit(unit.unit_ref()));
        self.draw_entities
            .remove(&super::draw_group::DrawEntity::Unit(unit.unit_ref()));
        unit.added = false;
        self.remove_carried_payloads(world, unit);
        if services.net.client() {
            services.net_client.as_deref_mut().unwrap().add_removed_entity(unit.id);
        }
        self.update_count(unit.team, unit.type_id(), -1);
        if let Some(controller) = self.retired_controllers.get_mut(&unit.object_id) {
            controller.removed();
        } else if let Some(controller) = self.ai.controllers.get_mut(&unit.id)
            .filter(|controller| controller.bound_unit_object() == Some(unit.object_id))
        {
            controller.removed();
        }
        unit.remove_weapons(combat, &mut self.weapon_events);
        self.events.append(&mut unit.events);
        self.events.push(UnitEvent::Removed(unit.id));
    }
    pub fn remove_ref(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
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
                self.remove_body(world, combat, services, unit);
                return;
            }
        }
        let live_key = self.units.iter().find_map(|(&key, unit)| {
            (unit.unit_ref() == *reference).then_some(key)
        });
        if let Some(key) = live_key {
            let mut unit = self.units.remove(&key).unwrap();
            self.remove_body(world, combat, services, &mut unit);
            self.retain_removed(unit);
        } else {
            // Another allocation can replace this ID's map entry while the
            // original draw/sync memberships still retain this Unit object.
            let mut unit = self.retired_units.remove(&reference.object_id()).unwrap();
            self.remove_body(world, combat, services, &mut unit);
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
            Some(std::rc::Rc::new(crate::entities::abilities::ShieldEffectData::Unit(
                reference.clone(),
            ))),
            Some(unit.id),
            |_| Some(super::comp::ParentTransform {
                position: Vec2::new(unit.x, unit.y),
                rotation: Some(unit.rotation),
            }),
        );
        self.remove_ref(world, combat, frame.services, reference, detached);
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
        let definition = self.unit_types.resolve(unit.type_ref());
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
        frame.services.sound_at(
            &mut world.rng, &definition.death_sound, x, y, 1.0, definition.death_sound_volume,
        );
        self.remove_ref(world, combat, frame.services, reference, detached);
    }
    fn apply_leg_step(
        &mut self,
        unit: &mut Unit,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        step: super::comp::legs_comp::LegStep,
    ) -> io::Result<()> {
        let definition = self.unit_types.resolve(unit.type_ref());
        let air = world.block_ref(crate::content::Blocks::AIR);
        let tile_ref = world.tile_world(step.x, step.y).map(|tile| tile.object_ref());
        let tile = tile_ref.as_ref().map(|tile| world.resolve_tile(tile));
        let floor_ref = tile.map_or_else(|| air.clone(), |tile| tile.floor.clone());
        let liquid = world.floor(&floor_ref).unwrap().is_liquid
            && tile.is_some_and(|tile| tile.block == air);
        if !self.headless && !unit.in_fog_to_player(frame) {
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
            let sound = if liquid {
                world.floor(&floor_ref).unwrap().walk_sound.clone()
            } else {
                definition.step_sound.clone()
            };
            let (x, y) = if liquid { (unit.x, unit.y) } else { (step.x, step.y) };
            let pitch = if liquid {
                1.0
            } else {
                definition.step_sound_pitch + world.rng.range(definition.step_sound_pitch_range)
            };
            let volume = if liquid {
                world.floor(&floor_ref).unwrap().walk_sound_volume
            } else {
                definition.step_sound_volume
            };
            frame.services.sound_at(&mut world.rng, &sound, x, y, pitch, volume);
            if definition.step_shake > 0.0 {
                frame.services.shake_at(
                    definition.step_shake, definition.step_shake, step.x, step.y,
                );
            }
        }
        if definition.leg_splash_damage > 0.0 && !unit.disarmed {
            let radius = definition.leg_splash_range;
            let damage = definition.leg_splash_damage * frame.state.rules.borrow().unit_damage(unit.team);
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
            let (mut unit, occupied_lookup) = self.take_group_unit(&reference);
            if frame.state.rules.borrow().editor && !unit.is_player() && !unit.spawned_by_core {
                self.restore_updated_unit(unit, occupied_lookup);
                continue;
            }
            let def = self.unit_types.resolve(unit.type_ref());
            unit.local = matches!(&unit.controller, crate::entities::units::unit_controller::UnitControllerKind::Player(player)
                if frame.services.local_player_id.is_some_and(|id| frame.players.player(id).reference.ptr_eq(player)));
            unit.rule_health_multiplier = frame.state.rules.borrow().unit_health(unit.team);
            if !self.network_client || unit.local {
                unit.update_velocity(def, world, delta);
            }
            if let Err(error) = builder_hook(&mut unit, self, world, combat, frame, delta) {
                self.restore_updated_unit(unit, occupied_lookup);
                return Err(error);
            }
            self.builder_events.append(&mut unit.builder_events);
            if unit.entity_kind == UnitEntityKind::BuildingTetherPayload {
                let result = unit.update_building_tether(
                    world,
                    self,
                    combat,
                    frame,
                );
                if let Err(error) = result {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if !unit.added {
                self.retain_removed(unit);
                continue;
            }
            if unit.crawl.is_some() {
                if let Err(error) = super::comp::crawl_comp::CrawlComp::update(
                    &mut unit, world, self, combat, frame, delta,
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            let def = self.unit_types.resolve(unit.type_ref());
            unit.health_comp.update(delta);
            { let mut stack = unit.stack.borrow_mut(); stack.amount = stack.amount.clamp(0, def.item_capacity); }
            unit.item_time = Mathf::lerp_delta(
                unit.item_time,
                if unit.has_item() { 1.0 } else { 0.0 },
                0.05,
                delta,
            );
            if unit.legs.is_some() {
                if let Err(error) = super::comp::legs_comp::LegsComp::update(
                    &mut unit,
                    self,
                    world,
                    delta,
                    |unit, units, world, step| units.apply_leg_step(unit, world, combat, frame, step),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            let mut mining = std::mem::take(&mut self.mining);
            let def = self.unit_types.resolve(unit.type_ref());
            if unit.entity_kind == UnitEntityKind::Mech {
                unit.update_mech(
                    def,
                    world,
                    self.network_client,
                    self.headless,
                    delta,
                    frame,
                );
            }
            let mining_result = mining.update_unit(
                &mut unit,
                world,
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
            if let Err(error) = unit.update_carried_payloads(world, self, combat, frame, delta) {
                self.restore_updated_unit(unit, occupied_lookup);
                return Err(io::Error::other(error));
            }
            if unit.entity_kind == UnitEntityKind::Segment {
                super::comp::segment_comp::SegmentComp::update(&mut unit, self, world, delta);
            }
            let def = self.unit_types.resolve(unit.type_ref());
            unit.shield_comp.update(delta);
            let air = world.block_ref(crate::content::Blocks::AIR);
            let status_floor = world
                .tile_world(unit.x, unit.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone());
            if unit.is_grounded() && !def.hovering {
                let (effect, duration) = {
                    let floor = world.floor(&status_floor).unwrap();
                    (floor.status.clone(), floor.status_duration)
                };
                if let Some(effect) = effect {
                    let wave_team = frame.state.rules.borrow().wave_team;
                    let result = self.apply_status_ref(
                        world, combat, &reference, &effect, duration,
                        wave_team, Some(&mut unit), frame,
                    );
                    if let Err(error) = result {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                }
            }
            let result = self.update_statuses_ref(
                world, combat, &reference, delta, self.headless, Some(&mut unit), frame,
            );
            if let Err(error) = result {
                self.restore_updated_unit(unit, occupied_lookup);
                return Err(error);
            }
            let def = self.unit_types.resolve(unit.type_ref());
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
                if let Err(error) = unit.update_tank(world, self, combat, frame, delta) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if unit.entity_kind == UnitEntityKind::TargetDummy {
                if let Err(error) = unit.update_target_dummy(
                    world,
                    self,
                    combat,
                    frame,
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            if unit.x.is_nan() || unit.y.is_nan() {
                self.remove_body(world, combat, frame.services, &mut unit);
                self.retain_removed(unit);
                continue;
            }
            let def = self.unit_types.resolve(unit.type_ref());
            if def.bounded
                && update_bounds(
                    &mut unit,
                    world,
                    &frame.state.rules.borrow(),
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
            let floor_ref = world
                .tile_world(unit.x, unit.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone());
            let def = self.unit_types.resolve(unit.type_ref());
            if unit.is_flying() != unit.was_flying {
                if unit.was_flying {
                    if let Some(tile) = world.tile_world(unit.x, unit.y) {
                        let color = crate::graphics::minimap_renderer::block_color(
                            world, tile, &tile.floor,
                        );
                        let scale = if world.floor(&floor_ref).unwrap().is_liquid { 1.0 } else { 0.5 };
                        frame.emit_position_effect(world, "unitLand", unit.x, unit.y, scale, color);
                    }
                }
                unit.was_flying = unit.is_flying();
            }
            if !def.hovering && unit.is_grounded() && def.emit_walk_effect {
                unit.splash_timer += Mathf::len(unit.delta_x, unit.delta_y);
                if unit.splash_timer >= 7.0 + unit.hit_size / 8.0 {
                    let floor = world.floor(&floor_ref).unwrap();
                    let color = world.tile_world(unit.x, unit.y).map_or_else(
                        || world.resolve_block(&floor_ref).map_color,
                        |tile| crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor),
                    );
                    frame.emit_position_effect(
                        world, &floor.walk_effect, unit.x, unit.y, unit.hit_size / 8.0, color,
                    );
                    unit.splash_timer = 0.0;
                    if def.emit_walk_sound {
                        let sound = floor.walk_sound.clone();
                        let (min, max, volume) = (
                            floor.walk_sound_pitch_min, floor.walk_sound_pitch_max, floor.walk_sound_volume,
                        );
                        drop(floor);
                        let pitch = world.rng.random(min, max);
                        frame.services.sound_at(&mut world.rng, &sound, unit.x, unit.y, pitch, volume);
                    }
                }
            }
            let drown_floor = if let Some(crawl) = &unit.crawl {
                crawl.last_deep_floor.clone()
            } else if let Some(legs) = &unit.legs {
                legs.last_deep_floor.clone()
            } else if unit.entity_kind == UnitEntityKind::Mech {
                unit.mech_drown_floor(def, world)
            } else if unit.entity_kind == UnitEntityKind::Tank {
                unit.tank_drown_floor(def)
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
                    drown_effect = Some((floor.drown_update_effect.clone(), world.resolve_block(&reference).map_color));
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
                    combat,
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
            if crate::game::Team::get(unit.team.into()).is_ai(&frame.state.rules.borrow(), frame.state.is_campaign())
                && frame.state.teams.get_mut(unit.team).players.is_empty()
                && frame.state.is_campaign()
            {
                let sector = frame.state.get_sector().unwrap();
                if frame.services.planets[sector.planet as usize].sectors[sector.id as usize].borrow()
                    .is_captured(frame.state, frame.services.net.client())
                {
                    let reference = unit.unit_ref();
                    if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self)
                        .kill_ref(world, combat, frame, &reference, Some(&mut unit))
                    {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                }
            }
            let def = self.unit_types.resolve(unit.type_ref());
            if !frame.services.headless {
                frame.services.sound_loop_at(&def.loop_sound, unit.x, unit.y, def.loop_sound_volume, 1.0);
                if def.move_sound != "none" {
                    let progress = Mathf::clamp(unit.vel.len() / def.speed);
                    let pitch = Mathf::lerp(def.move_sound_pitch_min, def.move_sound_pitch_max, progress);
                    frame.services.sound_loop_at(
                        &def.move_sound, unit.x, unit.y, def.move_sound_volume * progress, pitch,
                    );
                }
            }
            let def = self.unit_types.resolve(unit.type_ref());
            if !def.supports_env(frame.state.rules.borrow().env) && !unit.dead {
                let reference = unit.unit_ref();
                if let Err(error) =
                    self.call_unit_env_death(world, frame, &reference, Some(&mut unit))
                {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
                self.update_count(unit.team, unit.type_id(), -1);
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
            let def = self.unit_types.resolve(unit.type_ref());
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
            unit.drag = def.drag
                * floor_drag
                * unit.drag_multiplier
                * frame.state.rules.borrow().drag_multiplier;
            if unit.team != frame.state.rules.borrow().wave_team
                && frame.state.has_spawns()
                && (!frame.services.net.client() || unit.local)
                && unit.hittable(def)
            {
                let relative_size = frame.state.rules.borrow().drop_zone_radius + unit.hit_size / 2.0 + 1.0;
                for reference in frame.spawner.get_spawns() {
                    let spawn = world.resolve_tile(reference);
                    let (x, y) = (spawn.worldx(), spawn.worldy());
                    if unit.within(x, y, relative_size) {
                        let mut velocity = Vec2::new(unit.x - x, unit.y - y);
                        velocity
                            .set_length(0.1 + 1.0 - Mathf::dst(unit.x, unit.y, x, y) / relative_size)
                            .scl(0.45 * delta);
                        unit.vel.x += velocity.x;
                        unit.vel.y += velocity.y;
                        if unit.is_remote() {
                            unit.x += velocity.x;
                            unit.y += velocity.y;
                        }
                    }
                }
            }
            if unit.dead || unit.health <= 0.0 {
                unit.drag = 0.01;
                if Mathf::chance_delta(&mut world.rng, 0.1, delta) {
                    let length = world.rng.range(unit.hit_size);
                    let mut offset = Vec2::ZERO;
                    offset.rnd(&mut world.rng, length);
                    frame.emit_position_effect(
                        world, &def.fall_effect, unit.x + offset.x, unit.y + offset.y, 0.0, Color::WHITE,
                    );
                }
                if Mathf::chance_delta(&mut world.rng, 0.2, delta) {
                    let offset = def.engine_offset / 2.0 + def.engine_offset / 2.0 * unit.elevation;
                    let range = world.rng.range(def.engine_size);
                    let x = unit.x + crate::arc::math::Angles::trnsx(unit.rotation + 180.0, offset)
                        + world.rng.range(range);
                    let y = unit.y + crate::arc::math::Angles::trnsy(unit.rotation + 180.0, offset)
                        + world.rng.range(range);
                    let rotation = world.rng.next_float();
                    frame.emit_position_effect(world, &def.fall_engine_effect, x, y, rotation, Color::WHITE);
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
            let def = self.unit_types.resolve(unit.type_ref());
            if unit.is_grounded() && !def.hovering {
                let building = world
                    .tile_world(unit.x, unit.y)
                    .and_then(|tile| tile.build.clone());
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
                        world,
                        self,
                        &building,
                        &mut unit,
                    );
                }
                let floor_damage = world.floor(&floor_ref).unwrap().damage_taken;
                if floor_damage > 0.0 {
                    let reference = unit.unit_ref();
                    let with_effect = unit.hit_time
                        <= -10.0 + super::comp::HealthComp::HIT_DURATION;
                    if let Err(error) = super::unit_combat_access::UnitCombatAccess::new(self)
                        .damage_ref_with_effect_frame(
                            world,
                            combat,
                            frame,
                            &reference,
                            floor_damage * delta,
                            with_effect,
                            Some(&mut unit),
                        )
                    {
                        self.restore_updated_unit(unit, occupied_lookup);
                        return Err(error);
                    }
                }
            }
            let def = self.unit_types.resolve(unit.type_ref());
            if world.tile_world(unit.x, unit.y).is_some()
                && !unit.can_pass(unit.tile_x(), unit.tile_y(), def, world)
            {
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
                    // Return the two objects held by this AI update before the
                    // shared RPC body removes the unit and retains its controller.
                    let reference = unit.unit_ref();
                    self.restore_updated_unit(unit, occupied_lookup);
                    self.put_controller_ref(world, &reference, controller);
                    crate::input::remote_payload::call(
                        frame, world, self, combat,
                        crate::input::remote_payload::PayloadCall::Entered {
                            unit: Some(reference), build: Some(building),
                        },
                    )?;
                    continue;
                }
            }
            if unit.spawned_by_core && !unit.is_player() && !unit.dead {
                let reference = unit.unit_ref();
                if let Err(error) = crate::net::call::unit_despawn_parts(
                    world, self, combat, frame, Some(&reference), Some(&mut unit),
                ) {
                    self.restore_updated_unit(unit, occupied_lookup);
                    return Err(error);
                }
            }
            let def = self.unit_types.resolve(unit.type_ref());
            if let Some(mut water) = unit.water_move.take() {
                water.update(&unit, def, world, delta);
                unit.water_move = Some(water);
            }
            // Java's enhanced-for keeps the original mount array even when a
            // callback replaces unit.mounts; each mount retains its own Weapon.
            let mounts = unit.mounts.clone();
            for mount in mounts.iter() {
                let weapon = mount.borrow().weapon.clone();
                let result = weapon.update(
                    &mut unit,
                    &mount,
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
            for mount in unit.mounts.iter() {
                self.weapon_events.append(&mut mount.borrow_mut().events);
            }
            if unit.entity_kind == UnitEntityKind::TimedKill {
                unit.time = Mathf::min(unit.time + delta, unit.lifetime);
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
        mut detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        let Some(reference) = self.unit_ref(id) else {
            return Ok(());
        };
        let type_ref = self.resolve_ref(world, &reference, detached.as_deref()).type_ref().clone();
        let definition = self.unit_types.resolve(&type_ref);
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            &reference,
            detached.as_deref_mut(),
        );
        unit.killed_frame(definition, &mut world.rng, frame.services);
        if unit.pending_destroy {
            self.destroy_components_ref(world, combat, frame, &reference, detached)?;
        }
        Ok(())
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
        self.destroy_components_ref(world, combat, frame, &reference, detached)
    }
    /// Complete queued local component deaths after damage dispatch.
    pub fn flush_deaths(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let references: Vec<_> = self.unit_group.copy().into_iter()
            .filter(|reference| self.group_unit(reference).pending_destroy)
            .collect();
        for reference in references {
            // A previous synchronous death can consume a later queued group entry.
            let queued = self.resolve_ref(world, &reference, None);
            if !queued.added || !queued.pending_destroy {
                continue;
            }
            self.destroy_components_ref(world, combat, frame, &reference, None)?;
        }
        Ok(())
    }
    /// Generated order: LegsComp(-1), PayloadComp(0), then UnitComp(0).
    /// Each component's source return exits that body, not the generated method.
    fn destroy_components_ref(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        mut detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        // Consume only this synthetic request before callbacks can schedule another.
        self.resolve_ref_mut(world, reference, detached.as_deref_mut()).pending_destroy = false;
        super::comp::legs_comp::destroy(world, self, combat, frame, reference, detached.as_deref());
        super::comp::payload_destroy::destroy(
            world, combat, &mut super::UnitCombatAccess::new(self), frame,
            reference, detached.as_deref_mut(),
        )?;
        let unit = self.resolve_ref(world, reference, detached.as_deref());
        if !unit.added || !self.unit_types.resolve(unit.type_ref()).killable {
            return Ok(());
        }
        if let Some(unit) = detached {
            if unit.unit_ref() == *reference {
                return self.destroy_detached(world, combat, frame, unit);
            }
        }
        let (mut unit, occupied_lookup) = self.take_group_unit(reference);
        let result = self.destroy_detached(world, combat, frame, &mut unit);
        self.restore_updated_unit(unit, occupied_lookup);
        result
    }
    fn destroy_detached(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        unit: &mut Unit,
    ) -> io::Result<()> {
        let id = unit.id;
        let def = self.unit_types.resolve(unit.type_ref());
        if !unit.added || !def.killable {
            return Ok(());
        }
        let item_ref = unit.stack.borrow().item.as_ref().unwrap().clone();
        let item = world.items.resolve(&item_ref);
        let explosiveness = 2.0 + item.explosiveness * unit.stack.borrow().amount as f32 * 1.53;
        let flammability = item.flammability * unit.stack.borrow().amount as f32 / 1.9;
        let power = item.charge * (unit.stack.borrow().amount as f32).powf(1.11) * 160.0;
        let fire = item.flammability > 1.0;
        if !unit.spawned_by_core {
            let damage_explosions = frame.state.rules.borrow().damage_explosions
                && frame.state.rules.borrow().unit_crash_damage(unit.team) > 0.0;
            combat.dynamic_explosion(
                world,
                unit.x,
                unit.y,
                flammability,
                explosiveness,
                power,
                (unit.bounds() + def.leg_length / 1.7) / 2.0,
                damage_explosions,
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
        frame.services.sound_at(
            &mut world.rng, &def.death_sound, unit.x, unit.y, 1.0, def.death_sound_volume,
        );
        self.events.push(UnitEvent::Destroyed(id));
        self.events.push(UnitEvent::StatisticsDestroyed {
            unit: id,
            team: unit.team,
            type_id: unit.type_id(),
        });
        if explosiveness > 7.0 && (unit.local || unit.was_player) {
            self.events.push(UnitEvent::Trigger("suicideBomb".into()));
        }
        let mounts = unit.mounts.clone();
        for mount in mounts.iter() {
            let weapon = mount.borrow().weapon.clone();
            let shoot_on_death = weapon.borrow().shoot_on_death;
            if shoot_on_death {
                let bullet = weapon.borrow().bullet;
                if combat.bullet_types[bullet as usize].kill_shooter
                    && mount.borrow().total_shots > 0
                {
                    continue;
                }
                let effect = weapon.borrow().shoot_on_death_effect.clone();
                if let Some(effect) = effect {
                    if !unit.has_target {
                        mount.borrow_mut().allow_shoot_effects = false;
                        frame.emit_plain_effect(
                            &world.timers,
                            &effect,
                            unit.x,
                            unit.y,
                            unit.rotation,
                            Color::WHITE,
                        );
                    }
                }
                {
                    let mut state = mount.borrow_mut();
                    state.reload = 0.0;
                    state.shoot = true;
                }
                let weapon = mount.borrow().weapon.clone();
                weapon.update(
                    unit,
                    &mount,
                    world,
                    combat,
                    frame,
                    self.last_delta,
                    &mut super::unit_combat_access::UnitCombatAccess::new(self),
                )?;
            }
        }
        let def = self.unit_types.resolve(unit.type_ref());
        if def.flying
            && !unit.spawned_by_core
            && def.create_wreck
            && frame.state.rules.borrow().unit_crash_damage(unit.team) > 0.0
        {
            let radius = unit.hit_size.powf(0.94) * 1.25;
            let damage = unit.hit_size.powf(0.75)
                * def.crash_damage_multiplier
                * 2.5
                * frame.state.rules.borrow().unit_crash_damage(unit.team);
            let shields = world.block_indexer.enemy_flagged_parts(
                unit.team,
                crate::world::meta::BlockFlag::Shield,
                &self.unit_index.present,
                frame.state.rules.borrow().core_capture,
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
        let def = self.unit_types.resolve(unit.type_ref());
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
        self.remove_body(world, combat, frame.services, unit);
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
    let (mut left, mut bottom, mut right, mut top) = (
        0.0,
        0.0,
        world.width().wrapping_mul(8) as f32,
        world.height().wrapping_mul(8) as f32,
    );
    if rules.limit_map_area
        && !crate::game::Team::get(unit.team as i32).is_ai(rules, rules.sector.is_some())
    {
        bottom = rules.limit_y.wrapping_mul(8) as f32;
        left = rules.limit_x.wrapping_mul(8) as f32;
        top = rules.limit_height.wrapping_mul(8) as f32 + bottom;
        right = rules.limit_width.wrapping_mul(8) as f32 + left;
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
        let max = 10.0 / Mathf::max(delta, 1.0);
        let velocity_x = Mathf::clamp_range(dx * delta, -max, max);
        let velocity_y = Mathf::clamp_range(dy * delta, -max, max);
        unit.vel.x += velocity_x;
        unit.vel.y += velocity_y;
        if unit.is_remote() {
            unit.x += velocity_x;
            unit.y += velocity_y;
        }
        unit.x = Mathf::clamp_range(unit.x, left - 8.0, right - 8.0 + 8.0);
        unit.y = Mathf::clamp_range(unit.y, bottom - 8.0, top - 8.0 + 8.0);
    }
    if unit.is_grounded() {
        unit.x = Mathf::clamp_range(unit.x, left, right - 8.0);
        unit.y = Mathf::clamp_range(unit.y, bottom, top - 8.0);
    }
    unit.x < left - 250.0
        || unit.y < bottom - 250.0
        || unit.x >= right + 250.0
        || unit.y >= top + 250.0
}
