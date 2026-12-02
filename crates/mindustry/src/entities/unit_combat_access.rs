// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/ShieldComp.java
// Source: core/src/mindustry/entities/comp/StatusComp.java
//! Split mutable access to the canonical store, including during a detached owner's update.
use crate::{
    ContentId, EntityId, TeamId,
    arc::math::Rand,
    entities::{Unit, UnitWorld, comp::ShieldDamage},
    game::Rules,
    type_::{StatusEffect, UnitType},
};
use std::collections::BTreeMap;
pub struct UnitCombatAccess<'a> {
    pub units: &'a mut BTreeMap<EntityId, Unit>,
    pub unit_types: &'a BTreeMap<ContentId, std::sync::Arc<UnitType>>,
    pub status_effects: &'a [StatusEffect],
    pub rules: &'a Rules,
}
impl<'a> UnitCombatAccess<'a> {
    pub fn new(world: &'a mut UnitWorld, rules: &'a Rules) -> Self {
        Self {
            units: &mut world.units,
            unit_types: &world.unit_types,
            status_effects: &world.status_effects,
            rules,
        }
    }
    pub fn unit_type(&self, id: ContentId) -> &UnitType {
        &self.unit_types[&id]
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
