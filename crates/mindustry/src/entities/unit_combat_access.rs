// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/ShieldComp.java
// Source: core/src/mindustry/entities/comp/StatusComp.java
//! Split mutable access to the canonical store, including during a detached owner's update.
use crate::{
    ContentId, EntityId, TeamId,
    arc::math::{Angles, Rand, Vec2},
    entities::{
        Unit, UnitWorld,
        comp::{ShieldDamage, unit_comp::UnitEvent},
        entity_group::{EntityIdGroup, check_next_id, next_id},
        units::unit_controller::{UnitControllerKind, assign_kind},
    },
    game::Rules,
    type_::{StatusEffect, UnitType},
};
use std::collections::BTreeMap;
pub struct UnitCombatAccess<'a> {
    pub units: &'a mut BTreeMap<EntityId, Unit>,
    pub block_units: &'a mut BTreeMap<EntityId, super::comp::block_unit_comp::BlockUnitComp>,
    pub unit_types: &'a BTreeMap<ContentId, std::sync::Arc<UnitType>>,
    pub status_effects: &'a [StatusEffect],
    pub rules: &'a Rules,
    pub unit_group: EntityIdGroup,
    pub events: &'a mut Vec<UnitEvent>,
    pub unit_index: &'a super::unit_world::UnitSpatialIndex,
}
impl<'a> UnitCombatAccess<'a> {
    pub fn new(world: &'a mut UnitWorld, rules: &'a Rules) -> Self {
        Self {
            units: &mut world.units,
            block_units: &mut world.block_units,
            unit_types: &world.unit_types,
            status_effects: &world.status_effects,
            rules,
            unit_group: world.unit_group.clone(),
            events: &mut world.events,
            unit_index: &world.unit_index,
        }
    }
    pub fn reborrow(&mut self) -> UnitCombatAccess<'_> {
        UnitCombatAccess {
            units: self.units,
            block_units: self.block_units,
            unit_types: self.unit_types,
            status_effects: self.status_effects,
            rules: self.rules,
            unit_group: self.unit_group.clone(),
            events: self.events,
            unit_index: self.unit_index,
        }
    }
    pub fn units_in_rect(
        &self,
        team: Option<TeamId>,
        rectangle: crate::arc::math::geom::Rect,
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
    pub fn enemy_units_in_rect(
        &self,
        team: TeamId,
        rectangle: crate::arc::math::geom::Rect,
        detached: Option<&Unit>,
    ) -> Vec<EntityId> {
        self.unit_index
            .present
            .iter()
            .copied()
            .filter(|&other| other != team)
            .flat_map(|other| self.units_in_rect(Some(other), rectangle, detached))
            .collect()
    }
    /// BulletType.create uses UnitType.create + add, not the segmented spawn path.
    pub fn spawn_projectile(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        angle: f32,
        shooter: Option<EntityId>,
        random: &mut Rand,
    ) -> EntityId {
        let def = &self.unit_types[&type_id];
        let mut unit = self.create_detached(type_id, team, random);
        unit.x = x;
        unit.y = y;
        unit.rotation = angle;
        if def.missile_accel_time <= 0.0 {
            unit.vel = Vec2::new(
                Angles::trnsx(angle, def.speed),
                Angles::trnsy(angle, def.speed),
            );
        }
        if let UnitControllerKind::Missile { shooter: owner } = &mut unit.controller {
            *owner = shooter;
        }
        self.add(unit, random)
    }
    fn create_detached(&self, type_id: ContentId, team: TeamId, random: &mut Rand) -> Unit {
        let def = &self.unit_types[&type_id];
        let mut unit = Unit::new(next_id(), def, team);
        unit.controller = assign_kind(def, team, self.rules);
        unit.rule_health_multiplier = self.rules.unit_health(team);
        unit.initialize_abilities(self.rules.unit_health(team));
        unit.resupply_time = random.random_max(10.0);
        unit
    }
    fn add(&mut self, mut unit: Unit, random: &mut Rand) -> EntityId {
        let def = &self.unit_types[&unit.type_id];
        let id = unit.id;
        check_next_id(id);
        unit.added = true;
        unit.hitbox.last_x = unit.x;
        unit.hitbox.last_y = unit.y;
        if let Some(legs) = &mut unit.legs {
            legs.reset(unit.x, unit.y, unit.rotation, def, def.leg_length, random);
        }
        self.units.insert(id, unit);
        self.unit_group.add(id);
        self.events.push(UnitEvent::Created(id));
        id
    }
    /// UnitType.spawn, including the source's extra child-segment loop.
    pub fn spawn(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        random: &mut Rand,
    ) -> EntityId {
        let def = &self.unit_types[&type_id];
        let segmented =
            def.segment_units > 1 && def.constructor == crate::type_::UnitEntityKind::Segment;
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
        let mut unit = self.create_detached(type_id, team, random);
        unit.x = x + offset.x;
        unit.y = y + offset.y;
        unit.rotation = rotation;
        let id = self.add(unit, random);
        if segmented {
            let mut last = id;
            for index in 0..segments {
                let next_type = if index == segments - 1 {
                    end_type.unwrap_or(segment_type.unwrap_or(type_id))
                } else {
                    segment_type.unwrap_or(type_id)
                };
                let mut next = self.create_detached(next_type, team, random);
                next.x = x - Angles::trnsx(rotation, spacing * (index + 1) as f32) + offset.x;
                next.y = y - Angles::trnsy(rotation, spacing * (index + 1) as f32) + offset.y;
                next.rotation = rotation;
                next.parent_segment = Some(last);
                next.head_segment = Some(id);
                next.segment_index = index + 1;
                let next_id = self.add(next, random);
                self.units.get_mut(&last).unwrap().child_segment = Some(next_id);
                last = next_id;
            }
        }
        id
    }
    pub fn unit_type(&self, id: ContentId) -> &UnitType {
        &self.unit_types[&id]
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
    pub fn damage_unit(&mut self, id: EntityId, amount: f32) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage(amount, &self.unit_types[&unit.type_id], self.rules)
    }
    pub fn damage_unit_pierce(
        &mut self,
        id: EntityId,
        amount: f32,
        with_effect: bool,
    ) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage_pierce(
            amount,
            with_effect,
            &self.unit_types[&unit.type_id],
            self.rules,
        )
    }
    pub fn damage_unit_armor_mult(
        &mut self,
        id: EntityId,
        amount: f32,
        mult: f32,
        with_effect: bool,
    ) -> ShieldDamage {
        let unit = self.units.get_mut(&id).unwrap();
        unit.damage_armor_mult(
            amount,
            mult,
            with_effect,
            &self.unit_types[&unit.type_id],
            self.rules,
        )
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
            self.status_effects,
            wave_team,
            random,
        );
    }
    pub fn kill_unit(&mut self, id: EntityId) {
        let unit = self.units.get_mut(&id).unwrap();
        unit.kill(&self.unit_types[&unit.type_id]);
    }
}
