// Source: core/src/mindustry/world/blocks/payloads/Payload.java
use super::{BuildPayload, UnitPayload};
use crate::{
    ContentId,
    world::{Block, TILE_SIZE},
};
pub enum Payload {
    Unit(UnitPayload),
    Build(BuildPayload),
}
impl Payload {
    pub fn remove(&mut self, world: &mut crate::core::World) {
        if let Self::Build(payload) = self {
            payload.remove(world);
        }
    }
    pub fn update(
        self,
        world: &mut crate::core::World,
        rules: &crate::game::Rules,
        unit_holder: Option<crate::EntityId>,
        _building_holder: Option<crate::EntityId>,
        delta: f32,
    ) -> Result<Self, (super::runtime::PayloadRuntimeError, Self)> {
        match self {
            Self::Unit(payload) => Ok(Self::Unit(payload)), // UnitType.updatePayload has no built-in overrides.
            Self::Build(mut payload) => {
                let block = world.block(payload.build.block);
                if unit_holder.is_some()
                    && (!block.update_in_units
                        || (!rules.unit_payload_update && !block.always_update_in_units))
                {
                    return Ok(Self::Build(payload));
                }
                let empty = i16::MAX as i32 - 20;
                payload.build.tile = (empty << 16) | (empty & 0xffff);
                if world.production.blocks.contains_key(&payload.build.block) {
                    let (building,state)=crate::world::blocks::production::runtime::ProductionRuntime::update_payload(
                        world,payload.build,payload.production.map(|state|*state),delta);
                    payload.build = building;
                    payload.production = Some(Box::new(state));
                    Ok(Self::Build(payload))
                } else if world
                    .logistics
                    .definitions
                    .contains_key(&payload.build.block)
                {
                    if payload.logistics.is_none() {
                        payload.logistics = world
                            .logistics
                            .create_payload_state(
                                world.block(payload.build.block),
                                world.items.len(),
                            )
                            .map(Box::new);
                    }
                    if crate::world::blocks::distribution::runtime::LogisticsRuntime::update_power_payload(
                        world, &mut payload.build, payload.logistics.as_mut().unwrap(), delta
                    ) {
                        Ok(Self::Build(payload))
                    } else {
                        Err((super::runtime::PayloadRuntimeError::RuntimeUnavailable(payload.build.block), Self::Build(payload)))
                    }
                } else {
                    Err((
                        super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                            payload.build.block,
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
        state: &crate::game::GameState,
        controllers: &mut std::collections::BTreeMap<
            crate::EntityId,
            crate::ai::types::ControllerState,
        >,
    ) -> Result<(), Self> {
        match self {
            Self::Unit(payload) => units
                .dump_unit_payload(world, state, payload, controllers)
                .map_err(Self::Unit),
            Self::Build(payload) => Err(Self::Build(payload)),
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
    pub fn size(&self, blocks: &[Block]) -> f32 {
        match self {
            Self::Unit(p) => p.unit.hit_size,
            Self::Build(p) => blocks[p.build.block as usize].size as f32 * TILE_SIZE,
        }
    }
    pub fn fits(&self, size: f32, blocks: &[Block]) -> bool {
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
            Self::Build(p) => p.build.block,
        }
    }
    pub fn content_equals(&self, other: &Self) -> bool {
        matches!((self,other),(Self::Unit(a),Self::Unit(b))if a.unit.type_id==b.unit.type_id)
            || matches!((self,other),(Self::Build(a),Self::Build(b))if a.build.block==b.build.block)
    }
}
