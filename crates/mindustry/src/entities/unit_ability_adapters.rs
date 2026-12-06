// Source: core/src/mindustry/entities/abilities/EnergyFieldAbility.java
use crate::ai::block_indexer::BuildingIndexContext;
// Source: core/src/mindustry/entities/abilities/ShieldArcAbility.java
// Source: core/src/mindustry/entities/abilities/MoveLightningAbility.java
// Source: core/src/mindustry/entities/abilities/SuppressionFieldAbility.java
// Source: core/src/mindustry/entities/abilities/UnitSpawnAbility.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2, geom::Rect},
    },
    core::World,
    entities::{
        Unit, UnitCombatAccess, UnitRef, abilities::*, combat_world::BulletSpawn,
        unit_abilities::UnitAbilityContext,
    },
    type_::UnitEntityKind,
    world::Building,
};

fn unit_target(unit: &Unit) -> EnergyTarget {
    EnergyTarget {
        reference: AbilityHealthRef::Unit(unit.unit_ref()),
        team: unit.team,
        x: unit.x,
        y: unit.y,
        health: unit.health,
        max_health: unit.max_health,
        unit_type: Some(unit.type_ref().clone()),
        block: None,
    }
}
fn building_target(building: &Building) -> EnergyTarget {
    EnergyTarget {
        reference: AbilityHealthRef::Building(building.object_ref()),
        team: building.team,
        x: building.x,
        y: building.y,
        health: building.health,
        max_health: building.max_health,
        unit_type: None,
        block: Some(building.block.clone()),
    }
}
impl EnergyFieldWorld for UnitAbilityContext<'_, '_, '_> {
    fn energy_targets(
        &self,
        owner: &Unit,
        x: f32,
        y: f32,
        range: f32,
        hit_units: bool,
        hit_buildings: bool,
        target_air: bool,
        target_ground: bool,
    ) -> Vec<EnergyTarget> {
        let mut targets = Vec::new();
        if hit_units {
            let rect = Rect::new(x - range, y - range, range * 2.0, range * 2.0);
            for &team in &self.units.unit_index.present {
                for reference in
                    self.units
                        .units_in_rect_with(self.world, Some(team), rect, Some(owner))
                {
                    let unit = self.units.resolve_ref(self.world, &reference, Some(owner));
                    if reference != owner.unit_ref()
                        && unit.within(x, y, range + unit.hit_size / 2.0)
                        && unit.check_target(target_air, target_ground)
                        && unit.targetable(self.units.resolve_unit_type(unit.type_ref()), owner.team)
                        && (unit.team != owner.team || unit.health < unit.max_health - 0.001)
                    {
                        targets.push(unit_target(unit));
                    }
                }
            }
        }
        if hit_buildings && target_ground {
            for id in self
                .world
                .block_indexer
                .all_buildings(self.world, &BuildingIndexContext::new(self.world, self.units)
                    .with_detached(&[], &[owner], &[]), x, y, range)
            {
                let building = &self.world.buildings[&id];
                let block = self.world.resolve_block(&building.block);
                if (building.team != crate::game::team::DERELICT
                    || self.frame.state.rules.core_capture)
                    && ((building.team != owner.team && block.targetable) || building.damaged())
                    && !block.privileged
                {
                    targets.push(building_target(building));
                }
            }
        }
        targets
    }
    fn energy_target(&self, owner: &Unit, target: &AbilityHealthRef) -> EnergyTarget {
        match target {
            AbilityHealthRef::Unit(reference) => {
                unit_target(self.units.resolve_ref(self.world, reference, Some(owner)))
            }
            AbilityHealthRef::Building(reference) => {
                building_target(self.world.resolve_building_ref_with_detached(
                    self.units,
                    reference,
                    &[],
                    &[owner],
                    &[],
                ))
            }
        }
    }
    fn energy_absorber(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        target_x: f32,
        target_y: f32,
    ) -> Option<AbilityHealthRef> {
        let mut absorber = None;
        World::raycast(
            World::to_tile(x),
            World::to_tile(y),
            World::to_tile(target_x),
            World::to_tile(target_y),
            |tx, ty| {
                if let Some(building) = self.world.build(tx, ty) {
                    if building.team != team && self.world.resolve_block(&building.block).absorb_lasers {
                        absorber = Some(AbilityHealthRef::Building(building.object_ref()));
                        return true;
                    }
                }
                false
            },
        );
        absorber
    }
    fn energy_heal(
        &mut self,
        owner: &mut Unit,
        target: &AbilityHealthRef,
        amount: f32,
    ) -> std::io::Result<()> {
        match target {
            AbilityHealthRef::Unit(reference) => {
                self.units
                    .resolve_ref_mut(self.world, reference, Some(owner))
                    .heal(amount);
                Ok(())
            }
            AbilityHealthRef::Building(reference) => {
                crate::world::blocks::defense::block_unit_world::heal_building_ref(
                    self.world,
                    self.combat,
                    &mut UnitCombatAccess::new(self.units),
                    self.frame,
                    reference,
                    amount,
                    Some(owner),
                    None,
                )
            }
        }
    }
    fn energy_damage(
        &mut self,
        owner: &mut Unit,
        target: &AbilityHealthRef,
        amount: f32,
    ) -> std::io::Result<()> {
        match target {
            AbilityHealthRef::Unit(reference) => {
                UnitCombatAccess::new(self.units).damage_ref_frame(
                    self.world,
                    self.combat,
                    self.frame,
                    reference,
                    amount,
                    Some(1.0),
                    true,
                    Some(owner),
                )
            }
            AbilityHealthRef::Building(reference) => {
                let team = owner.team;
                crate::world::blocks::defense::block_unit_world::damage_building_ref(
                    self.world,
                    self.combat,
                    &mut UnitCombatAccess::new(self.units),
                    self.frame,
                    reference,
                    Some(team),
                    None,
                    amount,
                    Some(owner),
                    None,
                    None,
                )
            }
        }
    }
    fn unit_damage_multiplier(&self, team: TeamId) -> f32 {
        self.frame.state.rules.unit_damage(team)
    }
}

impl ShieldArcWorld for UnitAbilityContext<'_, '_, '_> {
    fn arc_bullets(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<ArcShieldBullet> {
        self.combat
            .intersect_bullets(Rect::new(x, y, width, height))
            .into_iter()
            .map(|id| {
                let bullet = self.combat.bullet_ref(id);
                let definition = &self.combat.bullet_types[bullet.type_id as usize];
                ArcShieldBullet {
                    id,
                    team: bullet.team,
                    x: bullet.x,
                    y: bullet.y,
                    delta_x: bullet.delta_x,
                    delta_y: bullet.delta_y,
                    vel_x: bullet.vel.x,
                    vel_y: bullet.vel.y,
                    absorbable: definition.absorbable,
                    reflectable: definition.reflectable,
                    damage: bullet.damage,
                    shield_damage: definition.shield_damage(bullet),
                    lifetime: bullet.lifetime,
                }
            })
            .collect()
    }
    fn arc_enemies(
        &self,
        owner: &Unit,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> Vec<ArcShieldUnit> {
        self.units
            .enemy_units_in_rect(
                self.world,
                owner.team,
                Rect::new(x, y, width, height),
                Some(owner),
            )
            .into_iter()
            .map(|reference| self.arc_unit(owner, &reference))
            .collect()
    }
    fn arc_unit(&self, owner: &Unit, target: &UnitRef) -> ArcShieldUnit {
        let unit = self.units.resolve_ref(self.world, target, Some(owner));
        ArcShieldUnit {
            reference: target.clone(),
            team: unit.team,
            x: unit.x,
            y: unit.y,
            delta_x: unit.delta_x,
            delta_y: unit.delta_y,
            vel_x: unit.vel.x,
            vel_y: unit.vel.y,
            targetable: unit.targetable(self.units.resolve_unit_type(unit.type_ref()), owner.team),
            missile: unit.entity_kind == UnitEntityKind::TimedKill,
            flying: unit.is_flying(),
            health: unit.health,
        }
    }
    fn reflect_bullet(
        &mut self,
        owner: &Unit,
        id: EntityId,
        x: f32,
        y: f32,
        vel_x: f32,
        vel_y: f32,
        time: f32,
        building_damage: Option<f32>,
    ) {
        let bullet = self.combat.bullet_ref_mut(id);
        bullet.x = x;
        bullet.y = y;
        bullet.vel = Vec2::new(vel_x, vel_y);
        bullet.owner = Some(owner.id);
        bullet.owner_unit = Some(owner.unit_ref());
        bullet.team = owner.team;
        bullet.time = time;
        if let Some(multiplier) = building_damage {
            bullet.building_damage_multiplier = multiplier;
        }
    }
    fn missile_safe_death(&mut self, owner: &mut Unit, target: &UnitRef) -> std::io::Result<()> {
        crate::net::call::unit_safe_death_parts(
            self.world,
            self.units,
            self.combat,
            self.frame,
            Some(target),
            Some(owner),
        )
    }
    fn push_arc_unit(
        &mut self,
        owner: &mut Unit,
        target: &UnitRef,
        x: f32,
        y: f32,
        stop_velocity: bool,
    ) -> (f32, f32) {
        if owner.unit_ref() == *target {
            if stop_velocity {
                owner.vel = Vec2::ZERO;
            }
            owner.move_by(self.units.resolve_unit_type(owner.type_ref()), self.world, x, y);
            (owner.x, owner.y)
        } else {
            self.units
                .with_unit_ref_mut_access(self.world, target, |unit, world, units| {
                    if stop_velocity {
                        unit.vel = Vec2::ZERO;
                    }
                    unit.move_by(units.resolve_unit_type(unit.type_ref()), world, x, y);
                    (unit.x, unit.y)
                })
        }
    }
    fn arc_unit_damage_multiplier(&self, team: TeamId) -> f32 {
        self.frame.state.rules.unit_damage(team)
    }
    fn arc_team_color(&self, team: TeamId) -> Color {
        crate::game::Team::get(team.into()).color
    }
    fn arc_chance(&mut self, chance: f64) -> bool {
        Mathf::chance(&mut self.world.rng, chance)
    }
}

impl MoveLightningWorld for UnitAbilityContext<'_, '_, '_> {
    fn move_lightning_chance(&mut self, chance: f64) -> bool {
        Mathf::chance(&mut self.world.rng, chance)
    }
    fn move_lightning(
        &mut self,
        owner: &mut Unit,
        team: TeamId,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    ) -> std::io::Result<()> {
        self.combat.create_lightning_internal(
            self.world,
            &mut UnitCombatAccess::new(self.units),
            Some(owner),
            team,
            color,
            damage,
            x,
            y,
            rotation,
            length,
            self.frame,
        )
    }
    fn move_lightning_bullet(
        &mut self,
        owner: &mut Unit,
        bullet: ContentId,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> std::io::Result<()> {
        let mut spawn = BulletSpawn::new(bullet, owner.team, x, y, rotation);
        spawn.owner = Some(owner.id);
        spawn.owner_unit = Some(owner.unit_ref());
        spawn.owner_velocity = Some(owner.vel);
        spawn.damage_multiplier =
            owner.damage_multiplier * self.frame.state.rules.unit_damage(owner.team);
        self.combat.create_with_owner(
            self.world,
            spawn,
            &mut UnitCombatAccess::new(self.units),
            owner,
            self.frame,
        )?;
        Ok(())
    }
}

impl SuppressionFieldWorld for UnitAbilityContext<'_, '_, '_> {
    fn apply_suppression(
        &mut self,
        owner: &Unit,
        x: f32,
        y: f32,
        range: f32,
        reload: f32,
        max_delay: f32,
        apply_particle_chance: f32,
        effect_color: Color,
    ) {
        self.combat.apply_suppression(
            self.world,
            &mut UnitCombatAccess::new(self.units),
            owner.team,
            x,
            y,
            range,
            reload,
            max_delay,
            apply_particle_chance,
            super::damage_suppression::SuppressionSource::Unit(owner.unit_ref()),
            effect_color,
            self.frame,
        );
    }
}

impl UnitSpawnWorld for UnitAbilityContext<'_, '_, '_> {
    fn unit_build_speed(&self, team: TeamId) -> f32 {
        self.frame.state.rules.unit_build_speed(team)
    }
    fn can_create_unit(&self, team: TeamId, unit_type: &crate::ctype::ContentRef) -> bool {
        self.units
            .can_create_payload_unit_ref(self.frame.state, team, unit_type)
    }
    fn ability_spawn_unit(
        &mut self,
        owner: &mut Unit,
        unit_type: &crate::ctype::ContentRef,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        let mut newborn = self.units.create_detached_ref(
            unit_type,
            owner.team,
            &self.frame.state.rules,
            self.world,
        )?;
        newborn.unit.x = x;
        newborn.unit.y = y;
        newborn.unit.rotation = owner.rotation;
        if let Err(error) = self.frame.fire_unit_create(
            self.world,
            self.units,
            &mut newborn.unit,
            Some(owner),
            None,
        ) {
            self.units.retain_detached(newborn);
            return Err(error);
        }
        if !self.frame.services.net.client() {
            let reference = newborn.unit.unit_ref();
            self.units.add_detached(
                newborn,
                &mut super::unit_creation::UnitCreateContext {
                    world: self.world,
                    frame: self.frame,
                },
            )?;
            crate::net::call::unit_spawn_parts(
                self.frame.services.net,
                self.world,
                self.units,
                self.frame.state.rules.fog,
                &reference,
                self.frame.services.registry,
            )?;
        } else {
            self.units.retain_detached(newborn);
        }
        Ok(())
    }
}
