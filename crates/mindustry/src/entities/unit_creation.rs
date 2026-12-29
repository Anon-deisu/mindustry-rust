// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/comp/HitboxComp.java
// Source: core/src/mindustry/entities/comp/LegsComp.java
// Source: core/src/mindustry/entities/comp/CrawlComp.java
// Source: core/src/mindustry/entities/comp/WaterMoveComp.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/entities/Units.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: annotations/src/main/java/mindustry/annotations/BaseProcessor.java
//! UnitType creation and generated Unit.add use the application's canonical services.
use super::{Unit, UnitRef, UnitWorld};
use crate::{
    ContentId, EntityId, TeamId,
    ai::types::{AiRuntime, ControllerState},
    arc::{graphics::Color, math::Vec2},
    asyncs::UnitPhysicsContext,
    core::{World, runtime_context::UnitFrameContext},
    game::Rules,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    type_::UnitEntityKind,
};
use std::io;

/// An ungrouped UnitType.create result owns its initialized controller with the unit.
/// Moving it into a payload or the live group transfers both objects, without afterRead.
pub struct DetachedUnit {
    pub unit: Unit,
    pub controller: ControllerState,
}

/// The same world, state, network and physics process used by the running application.
pub struct UnitCreateContext<'operation, 'frame, 'services> {
    pub world: &'operation mut World,
    pub frame: &'operation mut UnitFrameContext<'frame, 'services>,
}

type SpawnConsumer<'a> =
    dyn FnMut(&mut UnitWorld, &UnitRef, &mut UnitCreateContext<'_, '_, '_>) -> io::Result<()> + 'a;

impl UnitWorld {
    /// UnitType.create: constructor initializers precede controller timers and abilities.created.
    pub fn create_detached(
        &self,
        type_id: ContentId,
        team: TeamId,
        rules: &Rules,
        world: &mut World,
    ) -> io::Result<DetachedUnit> {
        let definition = self.unit_type(type_id);
        let mut unit = Unit::new(super::entity_group::next_id(), definition, team);
        unit.generated_class = Some(crate::io::entity_save::unit_class(definition)?);
        unit.initialize_move_components(world);
        // These constructor fields are assigned by UnitType.create only after created().
        unit.elevation = 0.0;
        unit.health = 0.0;
        unit.lifetime = 0.0;
        unit.resupply_time = world.rng.random_max(10.0);
        let mut controller =
            AiRuntime::loaded_controller(&mut unit, definition, rules, world.time, &mut world.rng)
                .map_err(io::Error::other)?;
        if let ControllerState::Command(command) = &mut controller {
            if let Some(default_command) = definition.default_command {
                command.command = Some(default_command);
            }
        }
        unit.initialize_abilities(rules.unit_health(team));
        unit.elevation = if definition.flying { 1.0 } else { 0.0 };
        unit.health_comp.heal_full();
        if unit.entity_kind == UnitEntityKind::TimedKill {
            unit.lifetime = definition.lifetime;
        }
        Ok(DetachedUnit { unit, controller })
    }

    pub fn retain_detached(&mut self, detached: DetachedUnit) {
        self.retain_removed_with_controller(detached.unit, Some(Box::new(detached.controller)));
    }

    pub fn add_detached(
        &mut self,
        detached: DetachedUnit,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<EntityId> {
        self.add(detached.unit, Some(Box::new(detached.controller)), context)
    }

    /// Generated group insertion precedes component hooks. An RPC error leaves the
    /// already-added object in its live owning slot, exactly at the failing source call.
    pub fn add(
        &mut self,
        unit: Unit,
        controller: Option<Box<ControllerState>>,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<EntityId> {
        let id = unit.id;
        let reference = unit.unit_ref();
        self.install_group_unit(unit, controller);
        self.add_group_ref(&reference, context)?;
        Ok(id)
    }

    /// Transfer ownership without repeating any generated add() hooks. A payload
    /// takes this step only when its parent clears the field after dump().
    pub(crate) fn install_group_unit(
        &mut self,
        unit: Unit,
        controller: Option<Box<ControllerState>>,
    ) {
        let id = unit.id;
        self.store_group_unit(unit);
        if let Some(controller) = controller {
            if let Some(previous) = self.ai.controllers.insert(id, *controller) {
                let object = previous
                    .bound_unit_object()
                    .expect("An installed controller is bound to its original Unit");
                self.retired_controllers.insert(object, Box::new(previous));
            }
        }
    }

    /// Group entries are object references, independent of whether the unit is
    /// owned by the ordinary ID map or still visible through a UnitPayload.
    pub(crate) fn add_group_ref(
        &mut self,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<()> {
        let unit = super::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut context.world.payloads.states,
            &mut context.world.retired_buildings,
            reference,
            None,
        );
        unit.movement_delta = self.last_delta;
        if unit.added {
            return Ok(());
        }
        self.unit_group.add(reference.clone());
        self.sync_entities
            .add(super::sync_group::SyncEntity::Unit(reference.clone()));
        self.draw_entities
            .add(super::draw_group::DrawEntity::Unit(reference.clone()));
        if let Some(crawl) = &mut unit.crawl {
            crawl.add(unit.rotation);
        }
        unit.added = true;
        unit.hitbox.update_last_position(unit.x, unit.y);
        unit.delta_x = unit.hitbox.delta_x;
        unit.delta_y = unit.hitbox.delta_y;
        if let Some(legs) = &mut unit.legs {
            let definition = &self.unit_types[&unit.type_id];
            legs.reset(
                unit.x,
                unit.y,
                unit.rotation,
                definition,
                definition.leg_length,
                &mut context.world.rng,
            );
        }
        let (team, type_id) = (unit.team, unit.type_id);
        let (spawned_by_core, dead) = (unit.spawned_by_core, unit.dead);
        self.update_count(team, type_id, 1);
        if self.unit_type(type_id).use_unit_cap
            && self.count_type(team, type_id)
                > self.unit_payload_cap(context.frame.state, team) as usize
            && !spawned_by_core
            && !dead
            && !context.frame.state.rules.editor
        {
            self.call_unit_cap_death(reference, context)?;
            let unit = self.resolve_ref(context.world, reference, None);
            self.update_count(unit.team, unit.type_id, -1);
        }
        context.frame.unit_physics.add(
            reference.clone(),
            &mut UnitPhysicsContext {
                units: self,
                world: context.world,
                detached: None,
                network_client: context.frame.services.net.client(),
            },
        );
        if let Some(water_move) = &mut self
            .resolve_ref_mut(context.world, reference, None)
            .water_move
        {
            water_move.add();
        }
        Ok(())
    }

    /// Promote the exact object retained by a network reader, with its decoded controller.
    pub fn add_retained(
        &mut self,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<EntityId> {
        let unit = self.resolve_ref(context.world, reference, None);
        if unit.added {
            return Ok(unit.id);
        }
        let unit = self.retired_units.remove(&reference.object_id()).unwrap();
        let controller = self.retired_controllers.remove(&reference.object_id());
        self.add(unit, controller, context)
    }

    /// The local body of Units.unitCapDeath; the application task retains the Unit object.
    pub fn unit_cap_death_ref(
        &mut self,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &UnitRef,
        detached: Option<&mut Unit>,
    ) {
        let unit = self.resolve_ref_mut(world, reference, detached);
        unit.dead = true;
        let (x, y) = (unit.x, unit.y);
        frame.emit_position_effect(world, "unitCapKill", x, y, 0.0, Color::WHITE);
        world
            .app_tasks
            .post(super::application_tasks::ApplicationTask::UnitDestroy(
                reference.clone(),
            ));
    }

    pub fn call_unit_cap_death(
        &mut self,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<()> {
        if context
            .frame
            .services
            .net
            .invokes_locally(RpcId::UnitCapDeath)
        {
            self.unit_cap_death_ref(context.world, context.frame, reference, None);
        }
        if context.frame.services.net.transmits(RpcId::UnitCapDeath) {
            let packet = RpcPacket::new(RpcId::UnitCapDeath, |out| {
                crate::io::player_serialization::write_unit_reference_with_detached(
                    out,
                    Some(reference),
                    context.world,
                    self,
                    context.frame.services.player_units,
                    None,
                )
            })?;
            context.frame.services.net.send_rpc(&packet)?;
        }
        Ok(())
    }

    pub fn create(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<EntityId> {
        self.spawn(type_id, team, 0.0, 0.0, 0.0, context)
    }

    pub fn spawn(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<EntityId> {
        self.spawn_internal(type_id, team, x, y, rotation, context, None)
            .map(|(id, _)| id)
    }

    /// UnitType.spawn returns the constructed object, even when a callback has
    /// changed the numeric lookup membership before returning to its caller.
    pub fn spawn_ref(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<UnitRef> {
        self.spawn_internal(type_id, team, x, y, rotation, context, None)
            .map(|(_, reference)| reference)
    }

    pub fn spawn_with(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        context: &mut UnitCreateContext<'_, '_, '_>,
        consumer: &mut SpawnConsumer<'_>,
    ) -> io::Result<EntityId> {
        self.spawn_internal(type_id, team, x, y, rotation, context, Some(consumer))
            .map(|(id, _)| id)
    }

    fn spawn_internal(
        &mut self,
        type_id: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        context: &mut UnitCreateContext<'_, '_, '_>,
        mut consumer: Option<&mut SpawnConsumer<'_>>,
    ) -> io::Result<(EntityId, UnitRef)> {
        let definition = self.unit_type(type_id);
        let segmented =
            definition.segment_units > 1 && definition.constructor == UnitEntityKind::Segment;
        let (segments, spacing, segment_type, end_type) = (
            definition.segment_units,
            definition.segment_spacing,
            definition.segment_unit,
            definition.segment_end_unit,
        );
        let mut offset = Vec2::ZERO;
        if segmented {
            offset.trns(rotation, spacing * segments as f32 / 2.0);
        }
        let mut detached =
            self.create_detached(type_id, team, &context.frame.state.rules, context.world)?;
        detached.unit.rotation = rotation;
        detached.unit.x = x + offset.x;
        detached.unit.y = y + offset.y;
        let reference = detached.unit.unit_ref();
        let id = self.add_detached(detached, context)?;
        if let Some(consumer) = &mut consumer {
            consumer(self, &reference, context)?;
        }
        if segmented {
            let mut last = reference.clone();
            for index in 0..segments {
                let next_type = if index == segments - 1 {
                    end_type.unwrap_or(segment_type.unwrap_or(type_id))
                } else {
                    segment_type.unwrap_or(type_id)
                };
                let mut next = self.create_detached(
                    next_type,
                    team,
                    &context.frame.state.rules,
                    context.world,
                )?;
                let mut displacement = Vec2::ZERO;
                displacement.trns(rotation, spacing * (index + 1) as f32);
                next.unit.x = x - displacement.x + offset.x;
                next.unit.y = y - displacement.y + offset.y;
                next.unit.rotation = rotation;
                let next_reference = next.unit.unit_ref();
                self.add_detached(next, context)?;
                super::comp::segment_comp::add_child(self, context.world, &last, &next_reference);
                if let Some(consumer) = &mut consumer {
                    consumer(self, &next_reference, context)?;
                }
                last = next_reference;
            }
        }
        Ok((id, reference))
    }
}
