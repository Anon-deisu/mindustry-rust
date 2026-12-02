// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use crate::{
    EntityId, TeamId,
    core::World,
    world::{
        Block, Building,
        blocks::{
            defense::runtime::DefensePayloadState, distribution::runtime::LogisticsState,
            logic::runtime::LogicState, production::runtime::ProductionPayloadState,
        },
    },
};
pub struct BuildPayload {
    pub build: Building,
    pub production: Option<Box<ProductionPayloadState>>,
    pub defense: Option<Box<DefensePayloadState>>,
    pub logistics: Option<Box<LogisticsState>>,
    pub logic: Option<Box<LogicState>>,
    pub payloads: Option<Box<super::runtime::PayloadState>>,
}
impl BuildPayload {
    /// Moves implemented subclass state before world removal runs its hooks.
    pub fn capture(world: &mut World, id: EntityId) -> Self {
        let building = &world.buildings[&id];
        let block = building.block;
        let position = building.tile;
        let production = world.production.take_payload_state(id, block).map(Box::new);
        let defense = Some(Box::new(world.defense.take_payload_state(id)));
        let mut logistics = world.take_logistics_payload_state(position);
        let logic = world.processors.take_payload_state(id).map(Box::new);
        let payloads = world.payloads.take_payload_state(id).map(Box::new);
        let mut build = world.take_building(id).unwrap();
        build.update_group = None;
        world.finish_logistics_pickup(&mut build, &mut logistics);
        Self {
            build,
            production,
            defense,
            logistics: logistics.map(Box::new),
            logic,
            payloads,
        }
    }
    /// Places the same Building and all transient state at its new tile.
    pub fn place(mut self, world: &mut World, x: i32, y: i32, rotation: i32) -> EntityId {
        let id = world
            .set_block_with(
                x,
                y,
                self.build.block,
                self.build.team,
                rotation,
                Some(self.build),
            )
            .unwrap();
        if let Some(state) = self.production {
            world.production.restore_payload_state(id, *state);
        }
        if let Some(state) = self.defense {
            world.defense.restore_payload_state(id, *state);
        }
        if let Some(state) = self.logic {
            world
                .processors
                .restore_payload_state(id, world.tiles.getn(x, y).pos(), *state);
        }
        if let Some(state) = self.payloads {
            world.payloads.restore_payload_state(id, *state);
        }
        world.restore_logistics_payload_state(
            world.tiles.getn(x, y).pos(),
            self.logistics.map(|state| *state),
        );
        world.rebuild_proximity();
        id
    }
    pub fn new(block: &Block, team: TeamId, content_counts: (usize, usize), graph_id: i32) -> Self {
        Self::from_building(Building::new(block, team, content_counts, graph_id))
    }
    pub fn from_building(build: Building) -> Self {
        Self {
            build,
            production: None,
            defense: None,
            logistics: None,
            logic: None,
            payloads: None,
        }
    }
    pub fn set(&mut self, x: f32, y: f32) {
        self.build.x = x;
        self.build.y = y;
    }
}
