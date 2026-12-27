// Source: core/src/mindustry/world/blocks/payloads/Payload.java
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
                } else if world
                    .defense
                    .blocks
                    .get(&payload.build.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            crate::world::blocks::defense::runtime::DefenseBlock::Wall(_)
                        )
                    })
                {
                    // WallBuild inherits Building.updatePayload and the empty updateTile.
                    use crate::world::consumers::{ConsumerContext, ConsumptionState};
                    payload.build.update_time_scale(delta);
                    let mut consumption = ConsumptionState::base(&payload.build);
                    consumption.cheating = rules.teams.get(payload.build.team).cheat;
                    payload.build.update_consumption(
                        world.resolve_block(&payload.build.block),
                        delta,
                        consumption,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    );
                    Ok(Self::Build(payload))
                } else if world
                    .defense
                    .blocks
                    .get(&payload.build.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(_)
                        )
                    })
                {
                    let crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state) =
                        payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
                    else {
                        unreachable!()
                    };
                    let result = crate::world::blocks::defense::runtime::DefenseRuntime::update_build_turret_payload(
                        world, combat, units, frame, &mut payload.build, state, delta, detached_unit,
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
                } else if world
                    .defense
                    .blocks
                    .get(&payload.build.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(_)
                        )
                    })
                {
                    use crate::world::consumers::{ConsumerContext, ConsumptionState};
                    let crate::world::blocks::defense::runtime::DefenseState::RepairTurret(state) =
                        payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
                    else {
                        unreachable!()
                    };
                    payload.build.update_time_scale(delta);
                    let mut consumption = ConsumptionState::base(&payload.build);
                    consumption.cheating = rules.teams.get(payload.build.team).cheat;
                    consumption.should_consume = state.should_consume(&payload.build);
                    payload.build.update_consumption(
                        world.resolve_block(&payload.build.block),
                        delta,
                        consumption,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    );
                    if payload.build.enabled
                        || !world.resolve_block(&payload.build.block).no_update_disabled
                    {
                        state.update_tile(
                            &mut payload.build,
                            world,
                            &mut crate::entities::UnitCombatAccess::new(units),
                            delta,
                            detached_unit,
                        );
                    }
                    Ok(Self::Build(payload))
                } else if world
                    .defense
                    .blocks
                    .get(&payload.build.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(_)
                        )
                    })
                {
                    use crate::world::consumers::{ConsumerContext, ConsumptionState};
                    let crate::world::blocks::defense::runtime::DefenseState::RepairTower(state) =
                        payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
                    else {
                        unreachable!()
                    };
                    payload.build.update_time_scale(delta);
                    let mut consumption = ConsumptionState::base(&payload.build);
                    consumption.cheating = rules.teams.get(payload.build.team).cheat;
                    consumption.should_consume = state.should_consume();
                    payload.build.update_consumption(
                        world.resolve_block(&payload.build.block),
                        delta,
                        consumption,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    );
                    if payload.build.enabled
                        || !world.resolve_block(&payload.build.block).no_update_disabled
                    {
                        state.update_tile(
                            &payload.build,
                            world,
                            &mut crate::entities::UnitCombatAccess::new(units),
                            frame,
                            delta,
                            detached_unit,
                        );
                    }
                    Ok(Self::Build(payload))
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
                } else if world
                    .logistics
                    .definitions
                    .get(&payload.build.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            crate::world::blocks::distribution::runtime::LogisticsBlock::BeamNode(
                                _
                            )
                        )
                    })
                {
                    use crate::world::consumers::{ConsumerContext, ConsumptionState};
                    payload.build.update_time_scale(delta);
                    let mut consumption = ConsumptionState::base(&payload.build);
                    consumption.cheating = rules.teams.get(payload.build.team).cheat;
                    payload.build.update_consumption(
                        world.resolve_block(&payload.build.block),
                        delta,
                        consumption,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    );
                    if payload.build.enabled
                        || !world.resolve_block(&payload.build.block).no_update_disabled
                    {
                        let crate::world::blocks::distribution::runtime::LogisticsState::BeamNode(
                            state,
                        ) = payload.logistics.as_deref_mut().unwrap()
                        else {
                            unreachable!()
                        };
                        crate::world::blocks::power::beam_node::update_payload(
                            world,
                            &mut crate::entities::UnitCombatAccess::new(units),
                            &mut payload.build,
                            state,
                            detached_unit,
                        );
                    }
                    Ok(Self::Build(payload))
                } else if world
                    .logistics
                    .definitions
                    .contains_key(&payload.build.block.object_id())
                {
                    if matches!(payload.logistics.as_deref(), Some(crate::world::blocks::distribution::runtime::LogisticsState::ItemSource(_) | crate::world::blocks::distribution::runtime::LogisticsState::ItemVoid(_))) {
                        use crate::world::blocks::distribution::runtime::LogisticsState;
                        use crate::world::consumers::{ConsumerContext, ConsumptionState};
                        payload.build.update_time_scale(delta);
                        let mut consumption = ConsumptionState::base(&payload.build);
                        consumption.cheating = rules.teams.get(payload.build.team).cheat;
                        payload.build.update_consumption(world.resolve_block(&payload.build.block), delta, consumption, ConsumerContext { items: &world.items, liquids: &world.liquids });
                        if payload.build.enabled || !world.resolve_block(&payload.build.block).no_update_disabled {
                            if let LogisticsState::ItemSource(state) = payload.logistics.as_deref_mut().unwrap() {
                                let result = crate::world::blocks::sandbox::item_runtime::update_payload(world, combat, &mut crate::entities::UnitCombatAccess::new(units), frame, &mut payload.build, state, delta, detached_unit);
                                if let Err(error) = result { return Err((super::runtime::PayloadRuntimeError::Event { block: payload.build.block.id(), error: error.to_string() }, Self::Build(payload))); }
                            }
                        }
                        return Ok(Self::Build(payload));
                    }
                    if matches!(payload.logistics.as_deref(),Some(crate::world::blocks::distribution::runtime::LogisticsState::LiquidSource(_) | crate::world::blocks::distribution::runtime::LogisticsState::LiquidVoid)) {
                        use crate::world::blocks::distribution::runtime::LogisticsState;
                        use crate::world::consumers::{ConsumerContext,ConsumptionState};
                        payload.build.update_time_scale(delta);
                        let mut consumption=ConsumptionState::base(&payload.build);
                        consumption.cheating=rules.teams.get(payload.build.team).cheat;
                        payload.build.update_consumption(world.resolve_block(&payload.build.block),delta,consumption,ConsumerContext{items:&world.items,liquids:&world.liquids});
                        if payload.build.enabled || !world.resolve_block(&payload.build.block).no_update_disabled {
                            if let LogisticsState::LiquidSource(state)=payload.logistics.as_deref().unwrap() {
                                let reference=payload.build.object_ref();
                                let result=crate::world::blocks::sandbox::LiquidSource::update(world,combat,&mut crate::entities::UnitCombatAccess::new(units),frame,&reference,state.source,detached_unit,Some(&mut payload.build));
                                if let Err(error)=result {return Err((super::runtime::PayloadRuntimeError::Event {block:payload.build.block.id(),error:error.to_string()},Self::Build(payload)));}
                            }
                        }
                        return Ok(Self::Build(payload));
                    }
                    if matches!(payload.logistics.as_deref(), Some(crate::world::blocks::distribution::runtime::LogisticsState::LiquidBlock | crate::world::blocks::distribution::runtime::LogisticsState::Storage { .. })) {
                        // LiquidBuild and StorageBuild inherit Building.updatePayload
                        // and the empty updateTile; CoreBuild has its own state and update.
                        use crate::world::consumers::{ConsumerContext, ConsumptionState};
                        payload.build.update_time_scale(delta);
                        let mut consumption = ConsumptionState::base(&payload.build);
                        consumption.cheating = rules.teams.get(payload.build.team).cheat;
                        payload.build.update_consumption(
                            world.resolve_block(&payload.build.block),
                            delta,
                            consumption,
                            ConsumerContext { items: &world.items, liquids: &world.liquids },
                        );
                        return Ok(Self::Build(payload));
                    }
                    if crate::world::blocks::distribution::runtime::LogisticsRuntime::update_power_payload(
                        world, frame, &mut payload.build, payload.logistics.as_mut().unwrap(), delta
                    ) {
                        Ok(Self::Build(payload))
                    } else {
                        Err((super::runtime::PayloadRuntimeError::RuntimeUnavailable(payload.build.block.id()), Self::Build(payload)))
                    }
                } else if world.resolve_block(&payload.build.block).legacy.is_some() {
                    // All four legacy classes inherit Building.updatePayload
                    // and the empty Building.updateTile without a local state.
                    use crate::world::consumers::{ConsumerContext, ConsumptionState};
                    payload.build.update_time_scale(delta);
                    let mut consumption = ConsumptionState::base(&payload.build);
                    consumption.cheating = rules.teams.get(payload.build.team).cheat;
                    payload.build.update_consumption(
                        world.resolve_block(&payload.build.block),
                        delta,
                        consumption,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    );
                    Ok(Self::Build(payload))
                } else if world
                    .processors
                    .definitions
                    .get(&payload.build.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            crate::world::blocks::logic::runtime::LogicDefinition::Memory(_)
                                | crate::world::blocks::logic::runtime::LogicDefinition::Message(_)
                                | crate::world::blocks::logic::runtime::LogicDefinition::Display(_)
                                | crate::world::blocks::logic::runtime::LogicDefinition::Canvas(_)
                                | crate::world::blocks::logic::runtime::LogicDefinition::Light(_)
                        )
                    })
                {
                    // These classes inherit updatePayload. Light additionally
                    // advances its source smoothTime in updateTile.
                    use crate::world::consumers::{ConsumerContext, ConsumptionState};
                    payload.build.update_time_scale(delta);
                    let mut consumption = ConsumptionState::base(&payload.build);
                    consumption.cheating = rules.teams.get(payload.build.team).cheat;
                    payload.build.update_consumption(
                        world.resolve_block(&payload.build.block),
                        delta,
                        consumption,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    );
                    if payload.build.enabled
                        || !world.resolve_block(&payload.build.block).no_update_disabled
                    {
                        if world
                            .processors
                            .definitions
                            .get(&payload.build.block.object_id())
                            .is_some_and(|definition| {
                                matches!(
                                    &*definition.borrow(),
                                    crate::world::blocks::logic::runtime::LogicDefinition::Light(_)
                                )
                            })
                        {
                            let crate::world::blocks::logic::runtime::LogicState::Light(state) =
                                payload.logic.as_mut().unwrap().as_mut()
                            else {
                                unreachable!("Light payload retains its original LightBuild")
                            };
                            state.update(&payload.build, delta);
                        }
                    }
                    Ok(Self::Build(payload))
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
                    Err((
                        super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                            payload.build.block.id(),
                        ),
                        Self::Build(payload),
                    ))
                }
            }
        }
    }
    pub fn dump(
        self,
        world: &mut crate::core::World,
        units: &mut crate::entities::unit_world::UnitWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Result<(), Self>> {
        match self {
            Self::Unit(payload) => units
                .dump_unit_payload(world, frame, payload)
                .map(|result| result.map_err(Self::Unit)),
            Self::Build(payload) => Ok(Err(Self::Build(payload))),
        }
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
        matches!((self,other),(Self::Unit(a),Self::Unit(b))if a.unit.type_id==b.unit.type_id)
            || matches!((self,other),(Self::Build(a),Self::Build(b))if a.build.block==b.build.block)
    }
}
