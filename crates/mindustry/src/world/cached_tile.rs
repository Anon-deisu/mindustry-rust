// Source: core/src/mindustry/world/CachedTile.java
//! The tile owns its detached building until it is replaced or transferred
//! into the menu grid. No pre-change event or proximity removal is run.
use super::{
    Block, Building, Tile,
    blocks::{payloads::BuildPayload, power::PowerGraph},
};
use crate::{
    TeamId, core::World, ctype::ContentRef, entities::entity_group::next_id, game::team::DERELICT,
};
use std::ops::{Deref, DerefMut};

pub struct CachedTile {
    tile: Tile,
    // The same detached owner as a carried building, including subclass fields.
    building: Option<BuildPayload>,
    power_graph: Option<PowerGraph>,
}

impl CachedTile {
    pub fn new(air: ContentRef) -> Self {
        Self {
            tile: Tile::new(0, 0, air),
            building: None,
            power_graph: None,
        }
    }

    pub fn as_tile(&self) -> &Tile {
        &self.tile
    }

    pub fn as_tile_mut(&mut self) -> &mut Tile {
        &mut self.tile
    }

    /// Reuses this tile object for another preview coordinate.  Existing
    /// `TileRef`s continue to observe the moved coordinate, matching Java.
    pub fn set_coordinates(&mut self, x: i32, y: i32) {
        self.tile.set_coordinates(x, y);
        if let Some(body) = &mut self.building {
            body.build.bind_tile_ref(self.tile.object_ref());
        }
    }

    pub fn building(&self) -> Option<&Building> {
        self.building.as_ref().map(|body| &body.build)
    }

    pub(crate) fn body_mut(&mut self) -> Option<&mut BuildPayload> {
        self.building.as_mut()
    }

    pub fn team(&self) -> TeamId {
        self.building().map_or(DERELICT, |build| build.team)
    }

    /// Tile.setBlock(Block) with CachedTile's preChanged and changeBuild.
    /// The outer setter applies forceTeam after changeBuild, not during init.
    pub fn set_block(&mut self, block: &Block, counts: (usize, usize)) {
        self.tile.block = block.reference();
        self.change_build(block, counts);
        if let Some(body) = &mut self.building {
            body.build.team = block.force_team.unwrap_or(DERELICT);
        }
    }

    fn change_build(&mut self, block: &Block, counts: (usize, usize)) {
        self.tile.build = None;
        self.building = None;
        self.power_graph = None;
        if block.has_building() {
            let id = next_id();
            let mut build = Building::cached(block, counts, id);
            build.set_id(id);
            build.bind_tile_ref(self.tile.object_ref());
            if let Some(power) = &mut build.power {
                let graph = PowerGraph::new();
                power.graph = graph.id();
                self.power_graph = Some(graph);
            }
            self.tile.build = Some(build.object_ref());
            self.building = Some(BuildPayload::from_building(build));
        }
    }

    /// MapIO's anonymous override calls init(this, team(), false, 0) even
    /// for air. team() still sees the preceding building at this point.
    pub(crate) fn set_preview_block(
        &mut self,
        block: &Block,
        counts: (usize, usize),
    ) -> &mut BuildPayload {
        self.tile.block = block.reference();
        let id = next_id();
        let mut build = Building::new(block, self.team(), counts, id);
        build.set_id(id);
        // Building.create adds the building to its own graph; shouldAdd=false
        // keeps the updater out of the active power graph group.
        self.power_graph = block.has_power.then(|| {
            let mut graph = PowerGraph::new();
            graph.add_building(&mut build, block);
            graph
        });
        build.set_tile(&self.tile, block, 0);
        self.tile.build = Some(build.object_ref());
        self.building.insert(BuildPayload::from_building(build))
    }

    pub(crate) fn install(self, world: &mut World) {
        let (x, y) = (i32::from(self.tile.x), i32::from(self.tile.y));
        let previous = world.tiles.getn(x, y).build_id();
        if let Some(build) = previous.and_then(|id| world.buildings.remove(&id)) {
            world.finish_removed_building(build);
        }
        if let Some(graph) = self.power_graph {
            world.logistics.graphs.insert(graph.id(), graph);
        }
        if let Some(body) = self.building {
            world.buildings.insert(body.build.id, body.build);
        }
        world.tiles.set(x, y, self.tile);
    }
}

impl Deref for CachedTile {
    type Target = Tile;

    fn deref(&self) -> &Self::Target {
        &self.tile
    }
}

impl DerefMut for CachedTile {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tile
    }
}
