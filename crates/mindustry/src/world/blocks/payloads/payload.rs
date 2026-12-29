// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (updatePayload)
use super::{BuildPayload, UnitPayload};
use crate::{
    ContentId,
    type_::{ItemStack, unit_requirements::UnitRequirementSource},
    world::{BlockStore, TILE_SIZE},
};
/// Both payload kinds borrow the authoritative requirements: block arrays and
/// the UnitType's lazily computed, source-ordered production requirements.
pub enum PayloadRequirements<'a> {
    Build(&'a [ItemStack]),
    Unit(std::cell::Ref<'a, [ItemStack]>),
}
impl std::ops::Deref for PayloadRequirements<'_> {
    type Target = [ItemStack];
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Build(items) => items,
            Self::Unit(items) => items,
        }
    }
}
pub enum Payload {
    Unit(UnitPayload),
    Build(BuildPayload),
}
enum SharedTileUpdate {
    Transport,
    Processor,
    TileableDisplay,
}
impl Payload {
    pub fn requirements<'a>(
        &self,
        world: &'a crate::core::World,
        source: &'a dyn UnitRequirementSource,
    ) -> PayloadRequirements<'a> {
        match self {
            Self::Build(payload) => {
                PayloadRequirements::Build(&world.resolve_block(&payload.build.block).requirements)
            }
            Self::Unit(payload) => PayloadRequirements::Unit(
                source
                    .unit_type(payload.unit.type_id)
                    .get_total_requirements(source),
            ),
        }
    }
    pub fn build_time(
        &self,
        world: &crate::core::World,
        source: &dyn UnitRequirementSource,
    ) -> f32 {
        match self {
            Self::Build(payload) => world.resolve_block(&payload.build.block).build_time,
            Self::Unit(payload) => source
                .unit_type(payload.unit.type_id)
                .get_build_time(source),
        }
    }
    pub fn remove(&mut self, world: &mut crate::core::World) {
        if let Self::Build(payload) = self {
            payload.remove(world);
        }
    }
    pub fn update(
        self,
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
        unit_holder: Option<crate::EntityId>,
        _building_holder: Option<crate::EntityId>,
        delta: f32,
    ) -> Result<Self, (super::runtime::PayloadRuntimeError, Self)> {
        // Holder-owned generators normally dispatch by reference before the
        // payload is borrowed. Direct callers own the same full subclass state.
        if let Some(receiver) = super::reference_update::needs_reference_update(&self, world) {
            let Self::Build(payload) = self else {
                unreachable!()
            };
            let object = payload.build.object_id;
            world.retired_buildings.insert(object, payload);
            let result = super::reference_update::update_power_payload_ref(
                world,
                combat,
                &mut crate::entities::UnitCombatAccess::new(units),
                frame,
                &receiver,
                delta,
                unit_holder.is_some(),
                detached_unit,
            );
            let payload = world.retired_buildings.remove(&object).unwrap();
            return match result {
                Ok(()) => Ok(Self::Build(payload)),
                Err(error) => Err((
                    super::runtime::PayloadRuntimeError::Event {
                        block: payload.build.block.id(),
                        error: error.to_string(),
                    },
                    Self::Build(payload),
                )),
            };
        }
        let rules = &frame.state.rules;
        match self {
            Self::Unit(payload) => Ok(Self::Unit(payload)), // UnitType.updatePayload has no built-in overrides.
            Self::Build(mut payload) => {
                let block = world.resolve_block(&payload.build.block);
                if unit_holder.is_some()
                    && (!block.update_in_units
                        || (!rules.unit_payload_update && !block.always_update_in_units))
                {
                    return Ok(Self::Build(payload));
                }
                payload.build.bind_tile_ref(world.empty_tile_ref());
                if world
                    .production
                    .blocks
                    .contains_key(&payload.build.block.object_id())
                {
                    let (building, state, result) = crate::world::blocks::production::runtime::ProductionRuntime::update_payload(
                        world, combat, &mut crate::entities::UnitCombatAccess::new(units), frame,
                        payload.build, payload.production.map(|state| *state), delta, detached_unit);
                    payload.build = building;
                    payload.production = Some(Box::new(state));
                    match result {
                        Ok(()) => Ok(Self::Build(payload)),
                        Err(error) => Err((
                            super::runtime::PayloadRuntimeError::Event {
                                block: payload.build.block.id(),
                                error: error.to_string(),
                            },
                            Self::Build(payload),
                        )),
                    }
                } else if payload.is_defense(world) {
                    let (building, result) =
                        crate::world::blocks::defense::runtime::DefenseRuntime::update_payload(
                            world,
                            combat,
                            units,
                            frame,
                            payload.build,
                            payload.defense.as_deref_mut().unwrap(),
                            delta,
                            detached_unit,
                        );
                    payload.build = building;
                    match result {
                        Ok(()) => Ok(Self::Build(payload)),
                        Err(error) => Err((
                            super::runtime::PayloadRuntimeError::Event {
                                block: payload.build.block.id(),
                                error: error.to_string(),
                            },
                            Self::Build(payload),
                        )),
                    }
                } else if world
                    .cargo
                    .definitions
                    .contains_key(&payload.build.block.object_id())
                {
                    let result = crate::world::blocks::units::CargoRuntime::update_payload(
                        world,
                        units,
                        combat,
                        frame,
                        &mut payload.build,
                        payload.cargo.as_ref().unwrap(),
                        delta,
                        detached_unit,
                    );
                    match result {
                        Ok(()) => Ok(Self::Build(payload)),
                        Err(error) => Err((
                            super::runtime::PayloadRuntimeError::Event {
                                block: payload.build.block.id(),
                                error: error.to_string(),
                            },
                            Self::Build(payload),
                        )),
                    }
                } else if payload.payloads.is_some() {
                    // BuildPayload.update dispatches to Building.updatePayload.
                    // A carried payload block therefore runs its own payload
                    // state update while the outer holder owns it.
                    let result = crate::world::blocks::payloads::runtime::PayloadRuntime::update_carried_payload(
                        world,
                        units,
                        combat,
                        frame,
                        payload,
                        delta,
                        detached_unit,
                    );
                    match result {
                        Ok(payload) => Ok(Self::Build(payload)),
                        Err((error, payload)) => Err((error, Self::Build(payload))),
                    }
                } else {
                    match Self::update_inherited(
                        world,
                        units,
                        combat,
                        frame,
                        &mut payload,
                        delta,
                        detached_unit,
                    ) {
                        Ok(None) => Ok(Self::Build(payload)),
                        Ok(Some(update)) => {
                            use crate::world::blocks::logic::runtime::LogicRuntime;
                            // Resolve the same building and subtype state through
                            // BuildingRef throughout synchronous tile callbacks.
                            let receiver = payload.build.object_ref();
                            let object = payload.build.object_id;
                            world.retired_buildings.insert(object, payload);
                            let result = match update {
                                SharedTileUpdate::Transport => world
                                    .update_logistics_tile_ref(
                                        receiver,
                                        delta,
                                        combat,
                                        &mut crate::entities::UnitCombatAccess::new(units),
                                        frame,
                                    )
                                    .map_err(|error| error.to_string()),
                                SharedTileUpdate::Processor => {
                                    LogicRuntime::update_processor_payload(
                                        world, units, combat, frame, &receiver, delta,
                                    )
                                    .map_err(|error| error.to_string())
                                }
                                SharedTileUpdate::TileableDisplay => {
                                    LogicRuntime::update_tileable_payload(world, units, &receiver);
                                    Ok(())
                                }
                            };
                            let payload = world.retired_buildings.remove(&object).unwrap();
                            match result {
                                Ok(()) => Ok(Self::Build(payload)),
                                Err(error) => Err((
                                    super::runtime::PayloadRuntimeError::Event {
                                        block: payload.build.block.id(),
                                        error,
                                    },
                                    Self::Build(payload),
                                )),
                            }
                        }
                        Err(error) => Err((error, Self::Build(payload))),
                    }
                }
            }
        }
    }

    /// Building.updatePayload for subclasses that inherit the ordinary
    /// efficiency calculation. These receivers are leased by their holder.
    fn update_inherited(
        world: &mut crate::core::World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        payload: &mut BuildPayload,
        delta: f32,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> Result<Option<SharedTileUpdate>, super::runtime::PayloadRuntimeError> {
        use super::runtime::PayloadRuntimeError;
        use crate::world::{
            BlockClass,
            blocks::{
                distribution::runtime::{LogisticsBlock, LogisticsState},
                liquid::transfer_refs::{dump_liquid_ref, move_liquid_forward_ref},
                logic::runtime::LogicState,
            },
            consumers::{ConsumerContext, ConsumptionState},
        };
        let shared = match (payload.logistics.as_deref(), payload.logic.as_deref()) {
            (
                Some(
                    LogisticsState::Conveyor(_)
                    | LogisticsState::StackConveyor(_)
                    | LogisticsState::StackRouter(_)
                    | LogisticsState::Router(_)
                    | LogisticsState::Junction(_)
                    | LogisticsState::Duct(_)
                    | LogisticsState::DuctJunction(_)
                    | LogisticsState::DuctRouter(_)
                    | LogisticsState::OverflowDuct(_)
                    | LogisticsState::DuctBridge(_)
                    | LogisticsState::ItemBridge(_)
                    | LogisticsState::BufferedItemBridge(_)
                    | LogisticsState::LiquidBridge(_)
                    | LogisticsState::DirectionLiquidBridge(_)
                    | LogisticsState::Unloader(_)
                    | LogisticsState::DirectionalUnloader(_)
                    | LogisticsState::MassDriver(_)
                    | LogisticsState::LaunchPad(_)
                    | LogisticsState::LandingPad(_)
                    | LogisticsState::Accelerator(_),
                ),
                _,
            ) => Some(SharedTileUpdate::Transport),
            (_, Some(LogicState::Processor(_))) => Some(SharedTileUpdate::Processor),
            (_, Some(LogicState::TileableDisplay(_))) => Some(SharedTileUpdate::TileableDisplay),
            _ => None,
        };
        let mut consumption = ConsumptionState::base(&payload.build);
        if payload.logistics.is_some() {
            consumption.should_consume =
                crate::world::blocks::power::demand::logistics_should_consume(
                    world, &payload.build, payload.logistics.as_deref(),
                );
        }
        let build = &mut payload.build;
        if let Some(LogisticsState::LandingPad(_)) = payload.logistics.as_deref() {
            let definition = world.logistics.definition(&build.block).unwrap();
            let LogisticsBlock::LandingPad(config) = &*definition else {
                unreachable!()
            };
            config.prepare_consumption(world.blocks.resolve_mut(&build.block));
        }
        let block = world.resolve_block(&build.block);
        let supported = shared.is_some()
            || payload.construction.is_some()
            || matches!(
                payload.logistics.as_deref(),
                Some(
                    LogisticsState::BeamNode(_)
                        | LogisticsState::ItemSource(_)
                        | LogisticsState::ItemVoid(_)
                        | LogisticsState::LiquidSource(_)
                        | LogisticsState::LiquidVoid
                        | LogisticsState::LiquidBlock
                        | LogisticsState::LiquidRouter
                        | LogisticsState::LiquidJunction
                        | LogisticsState::Conduit(_)
                        | LogisticsState::DirectionBridge(_)
                        | LogisticsState::OverflowGate
                        | LogisticsState::Sorter(_)
                        | LogisticsState::Storage { .. }
                        | LogisticsState::PowerNode
                        | LogisticsState::PowerVoid
                        | LogisticsState::Battery
                )
            )
            || matches!(
                payload.logic.as_deref(),
                Some(
                    LogicState::Memory(_)
                        | LogicState::Message(_)
                        | LogicState::Display(_)
                        | LogicState::Canvas(_)
                        | LogicState::Light(_)
                )
            )
            || block.switch.is_some()
            || block.legacy.is_some()
            || world.blocks.class(&build.block) == BlockClass::Block;
        if !supported {
            return Err(PayloadRuntimeError::RuntimeUnavailable(build.block.id()));
        }
        let id = build.block.id();
        let event = |error: std::io::Error| PayloadRuntimeError::Event {
            block: id,
            error: error.to_string(),
        };
        let mut access = crate::entities::UnitCombatAccess::new(units);
        build.update_time_scale(delta);
        consumption.cheating = frame.state.rules.teams.get(build.team).cheat;
        if let Some(pass) = build.update_consumption(
            block,
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        ) {
            pass.finish(
                world,
                combat,
                &mut access,
                frame,
                detached_unit.as_deref_mut(),
                Some(build),
            )
            .map_err(event)?;
        }
        if !build.enabled && world.resolve_block(&build.block).no_update_disabled {
            return Ok(None);
        }
        if shared.is_some() {
            return Ok(shared);
        }
        if payload.construction.is_some() {
            payload.update_construct_tile(world, delta);
            return Ok(None);
        }
        match payload.logistics.as_deref_mut() {
            Some(LogisticsState::LiquidRouter) => {
                let reference = build.object_ref();
                let liquid = build.liquids.as_ref().unwrap().current();
                dump_liquid_ref(
                    world,
                    combat,
                    &mut access,
                    frame,
                    &reference,
                    liquid,
                    2.0,
                    -1,
                    detached_unit,
                    Some(build),
                )
                .map_err(event)?;
            }
            Some(LogisticsState::Conduit(state)) => {
                let (leaks, timer) = match &*world.logistics.definition(&build.block).unwrap() {
                    LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
                        (config.leaks, config.timer_flow as usize)
                    }
                    _ => unreachable!(),
                };
                let liquids = build.liquids.as_ref().unwrap();
                let (amount, liquid) = (liquids.current_amount(), liquids.current());
                state.smooth_liquid = crate::arc::math::Mathf::lerp_delta(
                    state.smooth_liquid,
                    amount / world.resolve_block(&build.block).liquid_capacity,
                    0.05,
                    delta,
                );
                if amount > 0.0001 && build.timer(timer, 1.0, world.time) {
                    let reference = build.object_ref();
                    move_liquid_forward_ref(
                        world,
                        combat,
                        &mut access,
                        frame,
                        &reference,
                        leaks,
                        liquid,
                        delta,
                        detached_unit,
                        Some(build),
                    )
                    .map_err(event)?;
                    build.no_sleep();
                } else {
                    build.sleep(delta);
                }
            }
            Some(LogisticsState::BeamNode(state)) => {
                crate::world::blocks::power::beam_node::update_payload(
                    world,
                    &mut access,
                    build,
                    state,
                    detached_unit,
                );
            }
            Some(LogisticsState::ItemSource(state)) => {
                crate::world::blocks::sandbox::item_runtime::update_payload(
                    world,
                    combat,
                    &mut access,
                    frame,
                    build,
                    state,
                    delta,
                    detached_unit,
                )
                .map_err(event)?;
            }
            Some(LogisticsState::LiquidSource(state)) => {
                let reference = build.object_ref();
                crate::world::blocks::sandbox::LiquidSource::update(
                    world,
                    combat,
                    &mut access,
                    frame,
                    &reference,
                    state.source,
                    detached_unit,
                    Some(build),
                )
                .map_err(event)?;
            }
            None => {
                if let Some(LogicState::Light(state)) = payload.logic.as_deref_mut() {
                    state.update(build, delta);
                }
            }
            // The remaining supported classes inherit the empty updateTile.
            _ => {}
        }
        Ok(None)
    }
    /// Resolve the actual parent field without taking it. UnitUnloadEvent and
    /// the spawn serializer must still see its unit through both object paths.
    pub(crate) fn dump(
        world: &mut crate::core::World,
        units: &mut crate::entities::unit_world::UnitWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        receiver: &crate::world::BuildingRef,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        use crate::world::building_ref::{find_in_unit, with_detached_payload_registered};
        let state = super::update::payload_state(world, units, receiver, detached.as_deref());
        let Self::Unit(payload) = state.payload().unwrap() else {
            return Ok(false);
        };
        if !units.check_unit_payload_dump(world, frame.state, payload, detached.as_deref()) {
            return Ok(false);
        }
        if frame.services.net.client() {
            return Ok(true);
        }
        let reference = payload.unit.unit_ref();
        if detached.as_deref().is_some_and(|unit| find_in_unit(unit, receiver).is_some()) {
            with_detached_payload_registered(world, detached, receiver, |world| {
                units.add_dumped_unit(world, frame, &reference, None)
            })?;
        } else {
            units.add_dumped_unit(world, frame, &reference, detached)?;
        }
        Ok(true)
    }
    pub const PAYLOAD_UNIT: u8 = 0;
    pub const PAYLOAD_BLOCK: u8 = 1;
    pub fn set(&mut self, x: f32, y: f32, rotation: f32) {
        match self {
            Self::Unit(p) => p.set(x, y, rotation),
            Self::Build(p) => p.set(x, y),
        }
    }
    pub fn x(&self) -> f32 {
        match self {
            Self::Unit(p) => p.unit.x,
            Self::Build(p) => p.build.x,
        }
    }
    pub fn y(&self) -> f32 {
        match self {
            Self::Unit(p) => p.unit.y,
            Self::Build(p) => p.build.y,
        }
    }
    pub fn rotation(&self) -> f32 {
        match self {
            Self::Unit(p) => p.unit.rotation,
            Self::Build(_) => 0.0,
        }
    }
    pub fn size(&self, blocks: &BlockStore) -> f32 {
        match self {
            Self::Unit(p) => p.unit.hit_size,
            Self::Build(p) => blocks.resolve(&p.build.block).size as f32 * TILE_SIZE,
        }
    }
    pub fn fits(&self, size: f32, blocks: &BlockStore) -> bool {
        self.size(blocks) / TILE_SIZE <= size
    }
    pub fn is_dead(&self) -> bool {
        match self {
            Self::Unit(_) => false,
            Self::Build(p) => p.build.dead,
        }
    }
    pub fn content_id(&self) -> ContentId {
        match self {
            Self::Unit(p) => p.unit.type_id,
            Self::Build(p) => p.build.block.id(),
        }
    }
    pub fn content_equals(&self, other: &Self) -> bool {
        matches!((self,other),(Self::Unit(a),Self::Unit(b))if a.content_equals(b))
            || matches!((self,other),(Self::Build(a),Self::Build(b))if a.build.block==b.build.block)
    }
}
