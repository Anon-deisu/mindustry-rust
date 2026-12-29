// Source: core/src/mindustry/input/InputHandler.java
// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/input/MobileInput.java
// Source: core/src/mindustry/entities/Units.java
use crate::{
    ContentId,
    arc::math::{Rect, Vec2, geom::Geometry},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitRef, UnitWorld, entity_pool::EntityHandle},
    game::Teams,
    io::player_serialization,
    net::{payload_calls, rpc::RpcPacket, rpc_schema::RpcId},
    world::{
        BuildingRef,
        blocks::payloads::Payload,
        build::{Build, BuildEnvironment},
        meta::{BuildVisibility, VisibilityContext},
    },
};
use std::io;

#[derive(Clone, Debug)]
pub enum PayloadTarget {
    Unit(UnitRef),
    Building(BuildingRef),
    Position(Vec2),
}

/// Both native input paths query and submit against the same live carrier.
pub(super) struct PayloadInput<'a, 'frame, 'services> {
    pub player: &'a EntityHandle,
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut CombatWorld,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
}

impl PayloadInput<'_, '_, '_> {
    pub fn try_pickup(&mut self, reference: &UnitRef) -> io::Result<()> {
        let carrier = self.units.resolve_ref(self.world, reference, None);
        let definition = self.units.unit_type(carrier.type_id);
        let range = definition.hit_size * 2.0;
        let nearby = self.units.units_in_rect(
            self.world,
            Some(self.frame.players.resolve_handle(self.player).team),
            Rect::new(
                carrier.x - range,
                carrier.y - range,
                range * 2.0,
                range * 2.0,
            ),
        );
        let target = Geometry::find_closest(
            carrier.x,
            carrier.y,
            nearby
                .iter()
                .map(|other| self.units.resolve_ref(self.world, other, None)),
            |other| Vec2::new(other.x, other.y),
            |other| {
                other.within(carrier.x, carrier.y, range + other.hit_size / 2.0)
                    && other.is_valid()
                    && other.is_ai()
                    && other.is_grounded()
                    && self
                        .units
                        .can_pickup_unit_payload(self.world, carrier, definition, other)
                    && other.within(carrier.x, carrier.y, other.hit_size + carrier.hit_size)
            },
        );
        if let Some(target) = target {
            return self.request(PayloadTarget::Unit(target.unit_ref()));
        }
        let Some(build) = self.world.build_world(carrier.x, carrier.y) else {
            return Ok(());
        };
        let current = self
            .world
            .building_payload(build.id)
            .map_err(io::Error::other)?;
        if Teams::can_interact(carrier.team, build.team)
            && (current
                .is_some_and(|payload| carrier.can_pickup_payload(definition, payload, self.world))
                || (!matches!(
                    self.world.resolve_block(&build.block).build_visibility,
                    BuildVisibility::Hidden
                ) && carrier
                    .can_pickup_building(definition, self.world, build.id)
                    .map_err(io::Error::other)?))
        {
            self.request(PayloadTarget::Building(build.object_ref()))?;
        }
        Ok(())
    }

    pub fn try_drop(&mut self, reference: &UnitRef, movement_scratch: Vec2) -> io::Result<()> {
        let unit = self.units.resolve_ref(self.world, reference, None);
        if !unit.has_payload() {
            return Ok(());
        }
        let receiver = self
            .world
            .build_world(unit.x, unit.y)
            .filter(|build| build.team == unit.team)
            .map(|build| build.object_ref());
        let accepted = if let Some(receiver) = receiver {
            self.accepts(reference, &receiver)?
        } else {
            false
        };
        if !accepted {
            let unit = self.units.resolve_ref(self.world, reference, None);
            let can_drop = match unit.payloads.last().unwrap() {
                Payload::Build(payload) => {
                    let build = &payload.build;
                    let offset = self.world.resolve_block(&build.block).offset;
                    let x = World::to_tile(unit.x - offset);
                    let y = World::to_tile(unit.y - offset);
                    self.world.tile(x, y).is_some()
                        && Build::valid_place(
                            &BuildEnvironment {
                                state: self.frame.state,
                                fog: self.frame.fog,
                                visibility: self.visibility,
                                advanced_launch_pad_unlocked: self.advanced_launch_pad_unlocked,
                                sun_id: self.sun_id,
                            }
                            .context(self.world, self.units),
                            &build.block,
                            build.team,
                            x,
                            y,
                            build.rotation,
                            false,
                            true,
                        )
                }
                Payload::Unit(payload) => {
                    let other = &payload.unit;
                    // PayloadComp reads Tmp.v1 from the camera phase; only the
                    // actual drop, not this query, samples a random offset.
                    other.can_pass(
                        World::to_tile(unit.x + movement_scratch.x),
                        World::to_tile(unit.y + movement_scratch.y),
                        self.units.unit_type(other.type_id),
                        self.world,
                    ) && self.units.count_units_in_square(
                        self.world,
                        unit.x,
                        unit.y,
                        other.physic_size(),
                        &[],
                        |nearby| nearby.is_grounded() && nearby.hit_size > 14.0,
                    ) <= 1
                }
            };
            if !can_drop {
                return Ok(());
            }
        }
        let player = self.frame.players.resolve_handle(self.player);
        let point = Vec2::new(player.x, player.y);
        self.request(PayloadTarget::Position(point))
    }

    pub fn accepts(&mut self, reference: &UnitRef, build: &BuildingRef) -> io::Result<bool> {
        let (mut carrier, occupied) = self.units.take_group_unit(reference);
        let index = carrier.payloads.len() - 1;
        // Building.acceptPayload may display a rejection on the actual payload or
        // fire cannotUpgrade, even when the subsequent drop request is suppressed.
        let result = self.world.accept_carrier_payload_ref(
            build,
            build,
            &mut carrier,
            index,
            self.units,
            self.frame,
        );
        self.units.restore_updated_unit(carrier, occupied);
        result.map_err(io::Error::other)
    }

    /// Generated Call order: the server runs the original request body first.
    /// Client-originated requests omit the Player field.
    pub fn request(&mut self, request: PayloadTarget) -> io::Result<()> {
        let id = match request {
            PayloadTarget::Unit(_) => RpcId::RequestUnitPayload,
            PayloadTarget::Building(_) => RpcId::RequestBuildPayload,
            PayloadTarget::Position(_) => RpcId::RequestDropPayload,
        };
        if self.frame.services.net.invokes_locally(id) {
            let player = self.player.id();
            match &request {
                PayloadTarget::Unit(unit) => payload_calls::request_unit_payload(
                    self.frame,
                    self.world,
                    self.units,
                    self.combat,
                    player,
                    Some(unit.clone()),
                ),
                PayloadTarget::Building(build) => payload_calls::request_build_payload(
                    self.frame,
                    self.world,
                    self.units,
                    self.combat,
                    player,
                    Some(build.clone()),
                ),
                PayloadTarget::Position(point) => payload_calls::request_drop_payload(
                    self.frame,
                    self.world,
                    self.units,
                    self.combat,
                    player,
                    point.x,
                    point.y,
                ),
            }?;
        }
        if self.frame.services.net.transmits(id) {
            let packet = RpcPacket::new(id, |out| {
                if self.frame.services.net.server() {
                    out.write_i32(self.player.id())?;
                }
                match &request {
                    PayloadTarget::Unit(unit) => player_serialization::write_unit_reference(
                        out,
                        Some(unit),
                        self.world,
                        self.units,
                        self.frame.services.player_units,
                    ),
                    PayloadTarget::Building(build) => out.write_i32(
                        self.world
                            .resolve_building_ref(self.units, build, None)
                            .pos(),
                    ),
                    PayloadTarget::Position(point) => {
                        out.write_f32(point.x)?;
                        out.write_f32(point.y)
                    }
                }
            })?;
            self.frame.services.net.send_rpc(&packet)?;
        }
        Ok(())
    }
}
