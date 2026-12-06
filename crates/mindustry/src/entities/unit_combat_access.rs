// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/comp/ShieldComp.java
// Source: core/src/mindustry/entities/comp/StatusComp.java
//! Split mutable access to the canonical store, including during a detached owner's update.
use crate::{
    ContentId, EntityId, TeamId,
    arc::math::{Angles, Rand, Vec2},
    entities::{Unit, UnitWorld, comp::ShieldDamage, units::unit_controller::UnitControllerKind},
    game::Rules,
    type_::UnitType,
};
pub struct UnitCombatAccess<'a> {
    pub world: &'a mut UnitWorld,
}
impl std::ops::Deref for UnitCombatAccess<'_> {
    type Target = UnitWorld;
    fn deref(&self) -> &Self::Target {
        self.world
    }
}
impl std::ops::DerefMut for UnitCombatAccess<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.world
    }
}
impl<'a> UnitCombatAccess<'a> {
    pub fn new(world: &'a mut UnitWorld) -> Self {
        Self { world }
    }
    pub fn reborrow(&mut self) -> UnitCombatAccess<'_> {
        UnitCombatAccess {
            world: &mut *self.world,
        }
    }
    pub fn units_in_rect(
        &self,
        world: &crate::core::World,
        team: Option<TeamId>,
        rectangle: crate::arc::math::geom::Rect,
        detached: Option<&Unit>,
    ) -> Vec<super::unit_ref::UnitRef> {
        self.world
            .units_in_rect_with(world, team, rectangle, detached)
    }
    pub fn resolve_ref<'b>(
        &'b self,
        world: &'b crate::core::World,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&'b Unit>,
    ) -> &'b Unit {
        super::unit_ref::resolve_parts(
            &self.world.units,
            &self.world.block_units,
            &self.world.retired_units,
            &world.payloads.states,
            &world.retired_buildings,
            reference,
            detached,
        )
    }
    pub fn resolve_ref_mut<'b>(
        &'b mut self,
        world: &'b mut crate::core::World,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&'b mut Unit>,
    ) -> &'b mut Unit {
        super::unit_ref::resolve_parts_mut(
            &mut self.world.units,
            &mut self.world.block_units,
            &mut self.world.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            detached,
        )
    }
    pub fn damage_ref(
        &mut self,
        world: &mut crate::core::World,
        reference: &super::unit_ref::UnitRef,
        amount: f32,
        rules: &Rules,
        detached: Option<&mut Unit>,
    ) -> ShieldDamage {
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.world.units,
            &mut self.world.block_units,
            &mut self.world.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            detached,
        );
        unit.damage(amount, self.world.unit_types.resolve(unit.type_ref()), rules)
    }
    /// HealthComp.damage(float, boolean), including BlockUnitComp's replacement.
    /// Pierce and armor-multiplier overloads retain ShieldComp's separate dispatch.
    pub fn damage_ref_with_effect_frame(
        &mut self,
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        amount: f32,
        with_effect: bool,
        detached: Option<&mut Unit>,
    ) -> std::io::Result<()> {
        if self.resolve_ref(world, reference, detached.as_deref()).entity_kind
            == crate::type_::UnitEntityKind::Block
        {
            let building = self.unit_block_building(reference).unwrap();
            return crate::world::blocks::defense::block_unit_world::damage_building_with_effect_ref(
                world, combat, self, frame, &building, amount, with_effect, detached, None,
            );
        }
        self.damage_ref_frame(
            world, combat, frame, reference, amount, Some(1.0), with_effect, detached,
        )
    }
    /// ShieldComp damage -> virtual rawDamage -> synchronous kill RPC. None
    /// armor multiplier is damagePierce; Some(multiplier) applies the source armor path.
    /// This source-void operation consumes the damage outcome here: callers
    /// receive only a failure from synchronous kill/event dispatch, not a second
    /// outcome to process after those effects have already run.
    pub fn damage_ref_frame(
        &mut self,
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        amount: f32,
        armor_multiplier: Option<f32>,
        with_effect: bool,
        mut detached: Option<&mut Unit>,
    ) -> std::io::Result<()> {
        use crate::entities::comp::HealthEvent;
        let unit = self.resolve_ref(world, reference, detached.as_deref());
        let killable = self.world.resolve_unit_type(unit.type_ref()).killable;
        let previous_hit_time = unit.hit_time;
        let armor = if unit.armor_override >= 0.0 {
            unit.armor_override
        } else {
            unit.shield_comp.armor
        };
        let scaled = armor_multiplier.map_or(amount, |mult| {
            super::damage::apply_armor(amount, armor * mult)
        }) / unit.health_multiplier
            / frame.state.rules.unit_health(unit.team);
        if unit.entity_kind == crate::type_::UnitEntityKind::TargetDummy {
            if let Some(building) = unit.target_dummy_building.clone() {
                crate::world::building_ref::with_building_ref_detached(
                    world,
                    self.world,
                    &building,
                    detached.as_deref_mut(),
                    |target, world, _, _| {
                        use crate::world::{
                            blocks::defense::runtime::{DefenseBlock, DefenseState},
                            building_ref::BuildingRefTarget,
                        };
                        let (block, state) = match target {
                            BuildingRefTarget::Live(id) => (
                                world.buildings[&id].block.clone(),
                                world.defense.states.get_mut(&id),
                            ),
                            BuildingRefTarget::Payload(payload) => (
                                payload.build.block.clone(),
                                payload
                                    .defense
                                    .as_mut()
                                    .and_then(|state| state.defense.as_mut()),
                            ),
                        };
                        if world
                            .defense
                            .blocks
                            .get(&block.object_id())
                            .is_some_and(|definition| {
                                matches!(&*definition.borrow(), DefenseBlock::TargetDummy(_))
                            })
                        {
                            let DefenseState::TargetDummy(dummy) =
                                state.expect("TargetDummy building retains its subclass state")
                            else {
                                unreachable!("TargetDummy type and subclass state agree");
                            };
                            dummy.dummy_hit(scaled)
                        }
                    },
                );
            }
            return Ok(());
        }
        let had_shields = unit.shield_comp.shield > 0.0001;
        let remainder = if scaled.is_nan() || unit.shield_comp.shield.is_nan() {
            f32::NAN
        } else {
            scaled - unit.shield_comp.shield.max(0.0).min(scaled)
        };
        let unit = self.resolve_ref_mut(world, reference, detached.as_deref_mut());
        let mut result =
            unit.shield_comp
                .raw_damage(&mut unit.health_comp, scaled, killable);
        if result.health_event == HealthEvent::Killed {
            self.kill_ref(world, combat, frame, reference, detached.as_deref_mut())?;
        }
        let unit = self.resolve_ref(world, reference, detached.as_deref());
        result.shield_broken = remainder > 0.0
            && killable
            && had_shields
            && unit.shield_comp.shield <= 0.0001;
        if result.shield_broken {
            let unit = self.resolve_ref(world, reference, detached.as_deref());
            let color = self.world.resolve_unit_type(unit.type_ref()).shield_color
                .unwrap_or(crate::game::Team::get(unit.team.into()).color);
            let data: crate::entities::effect::EffectData =
                std::rc::Rc::new(reference.clone());
            frame.emit_effect_data_with_parent(
                &world.timers,
                "unitShieldBreak",
                unit.x,
                unit.y,
                0.0,
                color,
                Some(data.clone()),
                Some(unit.id),
                |_| crate::entities::effect::strong_position_parent(
                    &data, world, self.world, detached.as_deref(),
                ),
            );
        }
        if !with_effect {
            self.resolve_ref_mut(world, reference, detached.as_deref_mut()).hit_time = previous_hit_time;
        }
        Ok(())
    }
    pub fn controller_hit_ref(
        &mut self,
        world: &mut crate::core::World,
        reference: &super::unit_ref::UnitRef,
        bullet: &crate::entities::comp::Bullet,
        frame: &crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached: Option<&Unit>,
        detached_controller: Option<&mut crate::ai::types::ControllerState>,
    ) {
        use crate::ai::types::{ControllerState, command_target::CommandTarget};
        let unit = self.resolve_ref(world, reference, detached);
        if !matches!(unit.controller, UnitControllerKind::Command) {
            return;
        }
        let unit_team = unit.team;
        let definition = self.world.resolve_unit_type(unit.type_ref());
        let (owner, team, check_target) = if let Some(reference) = &bullet.owner_unit {
            let owner = self.resolve_ref(world, reference, detached);
            (
                CommandTarget::Unit(reference.clone()),
                owner.team,
                owner.check_target(definition.target_air, definition.target_ground),
            )
        } else if let Some(reference) = &bullet.owner_building {
            let owner = world.resolve_building_ref_with_detached(
                self.world,
                reference,
                &[],
                detached.as_slice(),
                &[],
            );
            (CommandTarget::Building(reference.clone()), owner.team, true)
        } else {
            return;
        };
        let time = world.time;
        let controller = match detached_controller {
            Some(controller) => controller,
            None => self
                .world
                .controller_ref_mut(world, reference, detached)
                .expect("Command unit has its canonical controller"),
        };
        let ControllerState::Command(command) = controller else {
            unreachable!("Command unit controller kind and body agree");
        };
        command.hit_owner_fields(
            owner,
            team,
            check_target,
            unit_team,
            &frame.state.rules,
            frame.state.is_campaign(),
            time,
        );
    }
    pub fn damage_ref_pierce(
        &mut self,
        world: &mut crate::core::World,
        reference: &super::unit_ref::UnitRef,
        amount: f32,
        with_effect: bool,
        rules: &Rules,
        detached: Option<&mut Unit>,
    ) -> ShieldDamage {
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.world.units,
            &mut self.world.block_units,
            &mut self.world.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            detached,
        );
        unit.damage_pierce(
            amount,
            with_effect,
            self.world.unit_types.resolve(unit.type_ref()),
            rules,
        )
    }
    pub fn damage_ref_armor_mult(
        &mut self,
        world: &mut crate::core::World,
        reference: &super::unit_ref::UnitRef,
        amount: f32,
        mult: f32,
        with_effect: bool,
        rules: &Rules,
        detached: Option<&mut Unit>,
    ) -> ShieldDamage {
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.world.units,
            &mut self.world.block_units,
            &mut self.world.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            detached,
        );
        unit.damage_armor_mult(
            amount,
            mult,
            with_effect,
            self.world.unit_types.resolve(unit.type_ref()),
            rules,
        )
    }
    pub fn apply_status_ref(
        &mut self,
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        reference: &super::unit_ref::UnitRef,
        effect: ContentId,
        duration: f32,
        wave_team: TeamId,
        detached: Option<&mut Unit>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        self.world.apply_status_ref(world, combat, reference, effect, duration, wave_team, detached, frame)
    }
    pub fn enemy_units_in_rect(
        &self,
        world: &crate::core::World,
        team: TeamId,
        rectangle: crate::arc::math::geom::Rect,
        detached: Option<&Unit>,
    ) -> Vec<super::unit_ref::UnitRef> {
        self.world
            .unit_index
            .present
            .iter()
            .copied()
            .filter(|&other| other != team)
            .flat_map(|other| self.units_in_rect(world, Some(other), rectangle, detached))
            .collect()
    }
    /// BulletType.spawnUnit is create + add, not UnitType's segmented spawn.
    pub fn spawn_projectile(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        angle: f32,
        shooter: Option<EntityId>,
        context: &mut super::unit_creation::UnitCreateContext<'_, '_, '_>,
    ) -> std::io::Result<EntityId> {
        let shooter = shooter.map(|id| self.unit(id).unwrap().unit_ref());
        let type_ref = self.world.unit_type_ref(type_id);
        self.spawn_projectile_ref(
            &type_ref, team, x, y, angle, shooter.as_ref(), None, None, None, context,
        ).map(|reference| reference.id())
    }
    /// BulletType.create keeps the original shooter until the created controller is inspected.
    pub fn spawn_projectile_ref(
        &mut self,
        type_ref: &crate::ctype::ContentRef,
        team: TeamId,
        x: f32,
        y: f32,
        angle: f32,
        shooter_unit: Option<&super::unit_ref::UnitRef>,
        shooter_building: Option<&crate::world::BuildingRef>,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut crate::world::Building>,
        context: &mut super::unit_creation::UnitCreateContext<'_, '_, '_>,
    ) -> std::io::Result<super::UnitRef> {
        let mut detached =
            self.world
                .create_detached_ref(type_ref, team, &context.frame.state.rules, context.world)?;
        detached.unit.x = x;
        detached.unit.y = y;
        detached.unit.rotation = angle;
        let definition = self.world.resolve_unit_type(type_ref);
        if definition.missile_accel_time <= 0.0 {
            detached.unit.vel = Vec2::new(
                Angles::trnsx(angle, definition.speed),
                Angles::trnsy(angle, definition.speed),
            );
        }
        if let UnitControllerKind::Missile { shooter: owner } = &mut detached.unit.controller {
            if let Some(reference) = shooter_unit {
                *owner = Some(reference.clone());
            }
            if let Some(reference) = shooter_building {
                if let Some(unit) = crate::core::runtime_context::RuntimePlayerUnitResolver::new()
                    .control_block_unit_ref(
                        context.world, self.world, reference, &context.frame.state.rules,
                        detached_unit, detached_building,
                    )?
                {
                    *owner = Some(unit);
                }
            }
        }
        let reference = detached.unit.unit_ref();
        self.world.add_detached(detached, context)?;
        Ok(reference)
    }
    pub fn unit_type(&self, id: ContentId) -> &UnitType {
        &self.world.unit_types[&id]
    }
    /// UnitComp.kill dispatches the real unitDeath RPC synchronously, not a kill flag.
    pub fn kill_ref(
        &mut self,
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
        detached: Option<&mut Unit>,
    ) -> std::io::Result<()> {
        let unit = self
            .world
            .resolve_ref(world, reference, detached.as_deref());
        if unit.dead || frame.services.net.client() || !self.world.resolve_unit_type(unit.type_ref()).killable
        {
            return Ok(());
        }
        let id = unit.id;
        crate::net::call::unit_death_parts(world, self.world, combat, frame, id, detached)
    }
    pub fn unit_block_building(
        &self,
        reference: &super::unit_ref::UnitRef,
    ) -> Option<crate::world::BuildingRef> {
        self.world
            .block_units
            .values()
            .find(|proxy| &proxy.unit.reference == reference)
            .and_then(|proxy| proxy.tile.clone())
    }
    pub fn unit(&self, id: EntityId) -> Option<&Unit> {
        self.world
            .units
            .get(&id)
            .or_else(|| self.world.block_units.get(&id).map(|proxy| &proxy.unit))
    }
    pub fn unit_mut(&mut self, id: EntityId) -> Option<&mut Unit> {
        self.world.units.get_mut(&id).or_else(|| {
            self.world
                .block_units
                .get_mut(&id)
                .map(|proxy| &mut proxy.unit)
        })
    }
    pub fn damage_unit(&mut self, id: EntityId, amount: f32, rules: &Rules) -> ShieldDamage {
        let unit = self.world.units.get_mut(&id).unwrap();
        unit.damage(amount, self.world.unit_types.resolve(unit.type_ref()), rules)
    }
    pub fn damage_unit_pierce(
        &mut self,
        id: EntityId,
        amount: f32,
        with_effect: bool,
        rules: &Rules,
    ) -> ShieldDamage {
        let unit = self.world.units.get_mut(&id).unwrap();
        unit.damage_pierce(
            amount,
            with_effect,
            self.world.unit_types.resolve(unit.type_ref()),
            rules,
        )
    }
    pub fn damage_unit_armor_mult(
        &mut self,
        id: EntityId,
        amount: f32,
        mult: f32,
        with_effect: bool,
        rules: &Rules,
    ) -> ShieldDamage {
        let unit = self.world.units.get_mut(&id).unwrap();
        unit.damage_armor_mult(
            amount,
            mult,
            with_effect,
            self.world.unit_types.resolve(unit.type_ref()),
            rules,
        )
    }
    pub fn apply_status(
        &mut self, world: &mut crate::core::World, combat: &mut crate::entities::CombatWorld,
        id: EntityId, effect: ContentId, duration: f32,
        wave_team: TeamId, frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let reference = self.world.units[&id].unit_ref();
        self.apply_status_ref(world, combat, &reference, effect, duration, wave_team, None, frame)
    }
    pub fn kill_unit(&mut self, id: EntityId) {
        let unit = self.world.units.get_mut(&id).unwrap();
        unit.kill(self.world.unit_types.resolve(unit.type_ref()));
    }
}
