// Source: core/src/mindustry/world/Tile.java (setTeams/reflowPower)

use std::{collections::BTreeSet, io};

use crate::{
    TeamId, TilePosition,
    arc::structs::ObjectSet,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    world::{Building, BuildingRef},
};

/// Tile's persistent scratch objects. `tile_set` is also the set used by
/// Tile.changeBuild; its owner must not substitute a separate adjacency set.
#[derive(Debug, Default)]
pub struct TeamChangeScratch {
    /// Only add/clear/contains are observed for the source IntSet; it is never
    /// traversed. Graph IDs are not building identities.
    pub stale_graphs: BTreeSet<i32>,
    /// Building references and Arc hash-table iteration, retaining capacity
    /// between invocations just as the source static ObjectSet does.
    pub tile_set: ObjectSet<BuildingRef>,
    tile_iterators: [TileSetIterator; 2],
}

#[derive(Debug, Default)]
struct TileSetIterator {
    valid: bool,
    next_index: Option<usize>,
}

impl TeamChangeScratch {
    /// Arc ObjectSet.iterator alternates its two cached iterators and
    /// invalidates the other one. Store the cursors without borrowing World
    /// across updateProximity's synchronous callbacks.
    pub(crate) fn begin_tiles(&mut self) -> usize {
        let index = usize::from(self.tile_iterators[0].valid);
        self.tile_iterators[index] = TileSetIterator {
            valid: true,
            next_index: self.tile_set.next_occupied_index(0),
        };
        self.tile_iterators[1 - index].valid = false;
        index
    }

    pub(crate) fn next_tile(&mut self, iterator: usize) -> Option<BuildingRef> {
        assert!(self.tile_iterators[iterator].valid, "#iterator() cannot be used nested.");
        let index = self.tile_iterators[iterator].next_index?;
        let reference = self.tile_set.key_at(index).unwrap().clone();
        // Java next() locates the following slot before invoking the loop body.
        self.tile_iterators[iterator].next_index = self.tile_set.next_occupied_index(index + 1);
        Some(reference)
    }
}

/// Concrete Tile.setTeams on the one World and original runtime services.
pub fn set_teams_runtime(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    positions: Option<&[TilePosition]>,
    team: TeamId,
) -> io::Result<()> {
    set_teams(&mut RuntimeTeamChange { world, combat, units, frame }, positions, team)
}

struct RuntimeTeamChange<'a, 'units, 'frame, 'services> {
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    units: &'a mut UnitCombatAccess<'units>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
}

impl TeamChangeContext for RuntimeTeamChange<'_, '_, '_, '_> {
    fn scratch(&self) -> &TeamChangeScratch { &self.world.team_change_scratch }
    fn scratch_mut(&mut self) -> &mut TeamChangeScratch { &mut self.world.team_change_scratch }
    fn build_at(&self, position: TilePosition) -> Option<BuildingRef> {
        self.world.current_build_ref(position)
    }
    fn building(&self, reference: &BuildingRef) -> &Building {
        crate::world::blocks::defense::block_unit_world::resolve_building(
            self.world, self.units, reference, None, None,
        )
    }
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut Building {
        crate::world::blocks::defense::block_unit_world::resolve_building_mut(
            self.world, self.units, reference, None, None,
        )
    }
    fn change_team(&mut self, reference: &BuildingRef, team: TeamId, update_power: bool) -> io::Result<()> {
        crate::world::blocks::defense::block_unit_world::change_team(
            self.world, self.combat, self.units.world, self.frame,
            reference, team, update_power, None, None,
        )
    }
    fn reflow_power_graph(&mut self, reference: &BuildingRef) -> io::Result<()> {
        self.world.beam_reflow_power_ref(reference, self.units, None, None);
        Ok(())
    }
    fn update_power_graph(&mut self, reference: &BuildingRef) -> io::Result<()> {
        self.world.power_proximity_added_ref(reference, self.units, self.frame);
        Ok(())
    }
}

/// The adapter borrows the canonical World, unit store and synchronous frame.
/// Reflow starts from the referenced object, not a new building at its tile.
pub trait TeamChangeContext {
    fn scratch(&self) -> &TeamChangeScratch;
    fn scratch_mut(&mut self) -> &mut TeamChangeScratch;
    fn build_at(&self, position: TilePosition) -> Option<BuildingRef>;
    fn building(&self, reference: &BuildingRef) -> &Building;
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut Building;

    /// Concrete Building.changeTeam, including Core's override, synchronous
    /// listeners, indexing, proximity and pathfinder updates.
    fn change_team(
        &mut self,
        reference: &BuildingRef,
        team: TeamId,
        update_power: bool,
    ) -> io::Result<()>;

    /// `new PowerGraph().reflow(build)`: register its real updater and retire
    /// replaced updater memberships without destroying their graph objects.
    fn reflow_power_graph(&mut self, reference: &BuildingRef) -> io::Result<()>;

    /// Building.updatePowerGraph: merge the current real connection graphs.
    fn update_power_graph(&mut self, reference: &BuildingRef) -> io::Result<()>;
}

/// Tile.setTeams' local body. Networking wraps this body; null is the source
/// early return and an empty array still clears both scratch collections.
pub fn set_teams(
    context: &mut impl TeamChangeContext,
    positions: Option<&[TilePosition]>,
    team: TeamId,
) -> io::Result<()> {
    let Some(positions) = positions else {
        return Ok(());
    };
    context.scratch_mut().stale_graphs.clear();
    context.scratch_mut().tile_set.clear();

    for &position in positions {
        let Some(build) = context.build_at(position) else {
            continue;
        };
        if let Some(power) = context.building(&build).power.as_ref() {
            let graph = power.graph;
            context.scratch_mut().stale_graphs.insert(graph);
            let mut index = 0;
            while index < context.building(&build).power.as_ref().unwrap().links.len() {
                let position = context.building(&build).power.as_ref().unwrap().links[index];
                if let Some(other) = context.build_at(position) {
                    if let Some(power) = context.building(&other).power.as_ref() {
                        let graph = power.graph;
                        context.scratch_mut().tile_set.add(other);
                        context.scratch_mut().stale_graphs.insert(graph);
                    }
                }
                index += 1;
            }
        }
        // This is deliberately false: all graph rebuilding belongs to the two
        // passes below, after the complete set of source team changes.
        context.change_team(&build, team, false)?;
    }

    let iterator = context.scratch_mut().begin_tiles();
    while let Some(build) = context.scratch_mut().next_tile(iterator) {
        reflow_power(context, team, Some(&build))?;
    }

    for &position in positions {
        let build = context.build_at(position);
        reflow_power(context, team, build.as_ref())?;
    }
    Ok(())
}

/// The exact private Tile.reflowPower helper, shared by both batch passes.
fn reflow_power(
    context: &mut impl TeamChangeContext,
    team: TeamId,
    build: Option<&BuildingRef>,
) -> io::Result<()> {
    let Some(build) = build else {
        return Ok(());
    };
    let Some(power) = context.building(build).power.as_ref() else {
        return Ok(());
    };
    if !context.scratch().stale_graphs.contains(&power.graph) {
        return Ok(());
    }

    let mut index = 0;
    while index < context.building(build).power.as_ref().unwrap().links.len() {
        let position = context.building(build).power.as_ref().unwrap().links[index];
        let other = context.build_at(position);
        let split = other.as_ref().is_some_and(|reference| {
            let other = context.building(reference);
            other.team != team
                && other
                    .power
                    .as_ref()
                    .is_some_and(|power| context.scratch().stale_graphs.contains(&power.graph))
        });
        if split {
            let other = other.unwrap();
            context
                .building_mut(build)
                .power
                .as_mut()
                .unwrap()
                .links
                .remove(index);
            let position = context.building(build).pos();
            let links = &mut context.building_mut(&other).power.as_mut().unwrap().links;
            if let Some(other_index) = links.iter().position(|&link| link == position) {
                links.remove(other_index);
            }
            context.reflow_power_graph(&other)?;
        } else {
            index += 1;
        }
    }
    context.reflow_power_graph(build)?;
    context.update_power_graph(build)
}
