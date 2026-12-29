// Source: core/src/mindustry/entities/comp/TeamComp.java
// Source: core/src/mindustry/entities/comp/UnitComp.java

use crate::{
    TeamId,
    core::World,
    entities::{Unit, UnitWorld, bullet::Bullet},
    game::{GameState, Teams, fog_control::FogControl},
    world::Building,
};

/// Team-owned queries shared by units and other team-bearing entities.
///
/// Java's `TeamComp` reads `Vars.state`, `Vars.world`, and `Vars.fogControl`
/// directly. Rust keeps those owners explicit at the call site while retaining
/// the same team, fog, and core selection semantics.
fn cheating(team: TeamId, state: &GameState) -> bool {
    state.rules.teams.get(team).cheat
}

fn in_fog_to(
    team: TeamId,
    x: f32,
    y: f32,
    viewer: TeamId,
    fog: &FogControl,
    state: &GameState,
    campaign: bool,
) -> bool {
    team != viewer && !fog.is_visible(Some(viewer), x, y, &state.rules, campaign)
}

fn core<'a>(
    team: TeamId,
    teams: &'a Teams,
    world: &'a World,
    units: &'a UnitWorld,
) -> Option<&'a Building> {
    crate::game::Team::get(team.into()).core(teams, world, units)
}

fn closest_core<'a>(
    team: TeamId,
    x: f32,
    y: f32,
    teams: &'a Teams,
    world: &'a World,
    units: &'a UnitWorld,
) -> Option<&'a Building> {
    teams.closest_core(x, y, team, world, units)
}

fn closest_enemy_core<'a>(
    team: TeamId,
    x: f32,
    y: f32,
    teams: &'a Teams,
    world: &'a World,
    units: &'a UnitWorld,
) -> Option<&'a Building> {
    teams.closest_enemy_core(x, y, team, world, units)
}

impl Unit {
    /// Returns whether this unit's team has the per-team cheat rule enabled.
    pub fn cheating(&self, state: &GameState) -> bool {
        cheating(self.team, state)
    }

    /// UnitComp overrides TeamComp: large units test the eight points around the hull.
    pub fn in_fog_to(
        &self,
        viewer: TeamId,
        fog: &FogControl,
        state: &GameState,
        campaign: bool,
    ) -> bool {
        crate::input::command_selection_queries::unit_in_fog(self, viewer, fog, &state.rules, campaign)
    }

    pub(crate) fn in_fog_to_player(
        &self,
        frame: &crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> bool {
        let player = frame.players.player(frame.services.local_player_id.unwrap());
        self.in_fog_to(player.team, frame.fog, frame.state, frame.state.is_campaign())
    }

    /// Returns this unit's team's first core, if one exists.
    pub fn core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        core(self.team, teams, world, units)
    }

    /// Returns the closest core belonging to this unit's team.
    pub fn closest_core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        closest_core(self.team, self.x, self.y, teams, world, units)
    }

    /// Returns the closest core belonging to an enemy of this unit's team.
    pub fn closest_enemy_core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        closest_enemy_core(self.team, self.x, self.y, teams, world, units)
    }
}

impl Bullet {
    /// Returns whether this bullet's team has the per-team cheat rule enabled.
    pub fn cheating(&self, state: &GameState) -> bool {
        cheating(self.team, state)
    }

    /// Returns whether this bullet's center is hidden from `viewer` by fog.
    pub fn in_fog_to(
        &self,
        viewer: TeamId,
        fog: &FogControl,
        state: &GameState,
        campaign: bool,
    ) -> bool {
        in_fog_to(self.team, self.x, self.y, viewer, fog, state, campaign)
    }

    pub fn core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        core(self.team, teams, world, units)
    }

    pub fn closest_core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        closest_core(self.team, self.x, self.y, teams, world, units)
    }

    pub fn closest_enemy_core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        closest_enemy_core(self.team, self.x, self.y, teams, world, units)
    }
}

impl Building {
    /// Returns whether this building's team has the per-team cheat rule enabled.
    pub fn cheating(&self, state: &GameState) -> bool {
        cheating(self.team, state)
    }

    /// Returns whether this building's center is hidden from `viewer` by fog.
    pub fn in_fog_to(
        &self,
        viewer: TeamId,
        fog: &FogControl,
        state: &GameState,
        campaign: bool,
    ) -> bool {
        in_fog_to(self.team, self.x, self.y, viewer, fog, state, campaign)
    }

    pub fn core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        core(self.team, teams, world, units)
    }

    pub fn closest_core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        closest_core(self.team, self.x, self.y, teams, world, units)
    }

    pub fn closest_enemy_core<'a>(
        &self,
        teams: &'a Teams,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        closest_enemy_core(self.team, self.x, self.y, teams, world, units)
    }
}
