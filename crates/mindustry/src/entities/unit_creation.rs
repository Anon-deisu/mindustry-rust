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
    ctype::ContentRef,
    ai::types::{AiRuntime, ControllerState},
    arc::{
        graphics::Color,
        math::{Angles, Vec2},
    },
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
        let reference = self.unit_type_ref(type_id);
        self.create_detached_ref(&reference, team, rules, world)
    }

    /// Executes create on the original definition, including after loader replacement.
    pub fn create_detached_ref(
        &self,
        type_ref: &ContentRef,
        team: TeamId,
        rules: &Rules,
        world: &mut World,
    ) -> io::Result<DetachedUnit> {
        let definition = self.resolve_unit_type(type_ref);
        let mut unit = Unit::new(super::entity_group::next_id(), definition, team, &world.processors.registry.item_builtin_reference(crate::content::Items::COPPER));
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
        unit.rule_health_multiplier = rules.unit_health(team);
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

    /// Installs an original Unit body without performing generated add hooks.
    /// Replacing an ID lookup retains the previous object and its controller.
    fn install_add_owner(&mut self, unit: Unit, controller: Option<Box<ControllerState>>) {
        let id = unit.id;
        if let Some(previous) = self.units.remove(&id) {
            self.retain_removed(previous);
        }
        if let Some(controller) = controller {
            if let Some(previous) = self.ai.controllers.insert(id, *controller) {
                let object = previous
                    .bound_unit_object()
                    .expect("An installed controller is bound to its original Unit");
                self.retired_controllers.insert(object, Box::new(previous));
            }
        }
        self.store_group_unit(unit);
    }

    /// By-value construction and reference re-add share the same generated add body.
    pub fn add(
        &mut self,
        unit: Unit,
        controller: Option<Box<ControllerState>>,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<EntityId> {
        let reference = unit.unit_ref();
        self.install_add_owner(unit, controller);
        self.add_ref(&reference, context, None)
    }

    /// Generated Unit.add on the original object, including an object temporarily
    /// borrowed by its owner during a payload callback. Group membership changes
    /// independently from ownership; a matching detached body is never moved.
    pub fn add_ref(
        &mut self,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
        mut detached: Option<&mut Unit>,
    ) -> io::Result<EntityId> {
        let unit = self.resolve_ref(context.world, reference, detached.as_deref());
        let id = unit.id;
        if unit.added {
            return Ok(id);
        }
        let detached_receiver = detached.as_deref()
            .is_some_and(|unit| unit.reference == *reference);
        if !detached_receiver {
            let live_key = self.units.iter().find_map(|(&key, unit)| {
                (unit.reference == *reference).then_some(key)
            });
            if live_key != Some(id) {
                let unit = if let Some(key) = live_key {
                    self.units.remove(&key).unwrap()
                } else {
                    self.retired_units.remove(&reference.object_id()).unwrap()
                };
                let controller = self.retired_controllers.remove(&reference.object_id())
                    .or_else(|| {
                        let key = self.ai.controllers.iter().find_map(|(&key, controller)| {
                            (controller.bound_unit_object() == Some(reference.object_id())).then_some(key)
                        });
                        key.map(|key| Box::new(self.ai.controllers.remove(&key).unwrap()))
                    });
                self.install_add_owner(unit, controller);
            }
        }
        self.unit_group.add(reference.clone());
        self.sync_entities
            .add(super::sync_group::SyncEntity::Unit(reference.clone()));
        self.draw_entities
            .add(super::draw_group::DrawEntity::Unit(reference.clone()));
        {
            let unit = self.resolve_ref_mut(context.world, reference, detached.as_deref_mut());
            if let Some(crawl) = &mut unit.crawl {
                crawl.add(unit.rotation);
            }
            unit.added = true;
            unit.hitbox.update_last_position(unit.x, unit.y);
            unit.delta_x = unit.hitbox.delta_x;
            unit.delta_y = unit.hitbox.delta_y;
        }
        if self.resolve_ref(context.world, reference, detached.as_deref()).legs.is_some() {
            let type_ref = self.resolve_ref(context.world, reference, detached.as_deref())
                .type_ref().clone();
            let definition = self.unit_types.resolve(&type_ref);
            let unit = super::unit_ref::resolve_parts_mut(
                &mut self.units,
                &mut self.block_units,
                &mut self.retired_units,
                &mut context.world.payloads.states,
                &mut context.world.retired_buildings,
                reference,
                detached.as_deref_mut(),
            );
            unit.legs.as_mut().unwrap().reset(
                unit.x,
                unit.y,
                unit.rotation,
                definition,
                definition.leg_length,
                &mut context.world.rng,
            );
        }
        let unit = self.resolve_ref(context.world, reference, detached.as_deref());
        let (team, type_ref) = (unit.team, unit.type_ref().clone());
        let type_id = type_ref.id();
        self.update_count(team, type_id, 1);
        let unit = self.resolve_ref(context.world, reference, detached.as_deref());
        if self.resolve_unit_type(&type_ref).use_unit_cap
            && self.count_type(team, type_id)
                > self.unit_payload_cap(context.frame.state, team) as usize
            && !unit.spawned_by_core
            && !unit.dead
            && !context.frame.state.rules.borrow().editor
        {
            self.call_unit_cap_death_with_detached(reference, context, detached.as_deref_mut())?;
            let unit = self.resolve_ref(context.world, reference, detached.as_deref());
            self.update_count(unit.team, unit.type_id(), -1);
        }
        context.frame.unit_physics.add(
            reference.clone(),
            &mut UnitPhysicsContext {
                units: self,
                world: context.world,
                detached: detached.as_deref_mut(),
                local_player: context.frame.services.local_player_id
                    .map(|id| &context.frame.players.player(id).reference),
                network_client: context.frame.services.net.client(),
            },
        );
        if let Some(water_move) = &mut self
            .resolve_ref_mut(context.world, reference, detached.as_deref_mut())
            .water_move
        {
            water_move.add();
        }
        Ok(id)
    }

    /// Promote the exact object retained by a network reader, with its decoded controller.
    pub fn add_retained(
        &mut self,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<EntityId> {
        self.add_ref(reference, context, None)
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
        self.call_unit_cap_death_with_detached(reference, context, None)
    }

    /// Call.unitCapDeath resolves and serializes the same temporarily detached Unit.
    pub fn call_unit_cap_death_with_detached(
        &mut self,
        reference: &UnitRef,
        context: &mut UnitCreateContext<'_, '_, '_>,
        mut detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        if context
            .frame
            .services
            .net
            .invokes_locally(RpcId::UnitCapDeath)
        {
            self.unit_cap_death_ref(
                context.world, context.frame, reference, detached.as_deref_mut(),
            );
        }
        if context.frame.services.net.transmits(RpcId::UnitCapDeath) {
            let packet = RpcPacket::new(RpcId::UnitCapDeath, |out| {
                crate::io::player_serialization::write_unit_reference_with_detached(
                    out,
                    Some(reference),
                    context.world,
                    self,
                    context.frame.services.player_units,
                    detached.as_deref(),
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
        let type_ref = self.unit_type_ref(type_id);
        self.spawn_internal(&type_ref, team, x, y, rotation, context, None)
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
        let type_ref = self.unit_type_ref(type_id);
        self.spawn_ref_type(&type_ref, team, x, y, rotation, context)
    }

    pub fn spawn_ref_type(
        &mut self,
        type_ref: &ContentRef,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        context: &mut UnitCreateContext<'_, '_, '_>,
    ) -> io::Result<UnitRef> {
        self.spawn_internal(type_ref, team, x, y, rotation, context, None)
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
        let type_ref = self.unit_type_ref(type_id);
        self.spawn_with_type_ref(&type_ref, team, x, y, rotation, context, consumer)
    }

    pub fn spawn_with_type_ref(
        &mut self,
        type_ref: &ContentRef,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        context: &mut UnitCreateContext<'_, '_, '_>,
        consumer: &mut SpawnConsumer<'_>,
    ) -> io::Result<EntityId> {
        self.spawn_internal(type_ref, team, x, y, rotation, context, Some(consumer))
            .map(|(id, _)| id)
    }

    fn spawn_internal(
        &mut self,
        type_ref: &ContentRef,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        context: &mut UnitCreateContext<'_, '_, '_>,
        mut consumer: Option<&mut SpawnConsumer<'_>>,
    ) -> io::Result<(EntityId, UnitRef)> {
        let definition = self.resolve_unit_type(type_ref);
        let segmented =
            definition.segment_units > 1 && definition.constructor == UnitEntityKind::Segment;
        let offset_length = definition.segment_spacing * definition.segment_units as f32 / 2.0;
        let offset = if segmented {
            Vec2::new(
                Angles::trnsx(rotation, offset_length),
                Angles::trnsy(rotation, offset_length),
            )
        } else {
            Vec2::ZERO
        };
        let mut detached =
            self.create_detached_ref(type_ref, team, &context.frame.state.rules.borrow(), context.world)?;
        detached.unit.rotation = rotation;
        detached.unit.x = x + offset.x;
        detached.unit.y = y + offset.y;
        let reference = detached.unit.unit_ref();
        let id = self.add_detached(detached, context)?;
        if let Some(consumer) = &mut consumer {
            consumer(self, &reference, context)?;
        }
        // The method receiver is still the same UnitType after add and the consumer.
        // Source rereads its fields here and at each loop condition.
        if self.resolve_unit_type(type_ref).segment_units > 1
            && self.resolve_ref(context.world, &reference, None).entity_kind == UnitEntityKind::Segment
        {
            let mut last = id;
            let segment_type = self.resolve_unit_type(type_ref).segment_unit.clone()
                .unwrap_or_else(|| type_ref.clone());
            let mut index = 0;
            while index < self.resolve_unit_type(type_ref).segment_units {
                let definition = self.resolve_unit_type(type_ref);
                let next_type = if index == definition.segment_units - 1 {
                    definition.segment_end_unit.clone().unwrap_or_else(|| segment_type.clone())
                } else {
                    segment_type.clone()
                };
                let mut next = self.create_detached_ref(
                    &next_type,
                    team,
                    &context.frame.state.rules.borrow(),
                    context.world,
                )?;
                let spacing = self.resolve_unit_type(type_ref).segment_spacing;
                next.unit.x = x - Angles::trnsx(rotation, spacing * (index + 1) as f32) + offset.x;
                next.unit.y = y - Angles::trnsy(rotation, spacing * (index + 1) as f32) + offset.y;
                next.unit.rotation = rotation;
                let next_reference = next.unit.unit_ref();
                let next_id = self.add_detached(next, context)?;
                if let Some(child) = self.units[&last].child_segment {
                    self.units.get_mut(&child).unwrap().parent_segment = None;
                }
                if self.units[&next_id].entity_kind == UnitEntityKind::Segment {
                    if let Some(parent) = self.units[&next_id].parent_segment {
                        self.units.get_mut(&parent).unwrap().child_segment = None;
                    }
                    self.units.get_mut(&last).unwrap().child_segment = Some(next_id);
                    self.units.get_mut(&next_id).unwrap().parent_segment = Some(last);
                }
                if let Some(consumer) = &mut consumer {
                    consumer(self, &next_reference, context)?;
                }
                last = next_id;
                index += 1;
            }
        }
        Ok((id, reference))
    }
}
