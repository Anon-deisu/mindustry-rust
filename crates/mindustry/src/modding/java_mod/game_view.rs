// Source: core/src/mindustry/{Vars,core/GameState,core/World,core/Logic}.java
// Source: core/src/mindustry/{game/Rules,maps/Map}.java
use super::{
    JavaModProvider, Mods, PlayerRef,
    simulation::{building_ref, tile_ref},
};
use crate::{
    core::{Logic, World, simulation_events::SimulationEventContext},
    game::{GameState, State as Phase},
    maps::map::MapRef,
    modding::data_manager::DataManager,
    net::{
        Net,
        client_commands::{player_ref, player_ref_parts},
    },
    world::{Building, BuildingRef},
};
use mindustry_jvm_host::{GameField::*, GameView, WorldQuery};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

/// Logic.reset replaces GameState (including its data manager), but not World.
/// A reload of the same map file may still point at a different Map.
#[derive(Default)]
pub(super) struct Identities {
    state: Option<Weak<RefCell<DataManager>>>,
    map: Option<MapRef>,
}

impl Mods {
    pub fn with_java_logic<T>(
        &self,
        logic: &Logic,
        net: &Net,
        call: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        match self.java.provider.as_ref() {
            Some(provider) => provider.with_logic(logic, net, call),
            None => call(),
        }
    }
}

impl JavaModProvider {
    pub fn with_logic<T>(
        &self,
        logic: &Logic,
        net: &Net,
        call: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let local = logic
            .players
            .players
            .values()
            .find(|p| p.local)
            .map(|player| player_ref(player, logic, net));
        self.with_game(
            &logic.state,
            &logic.world,
            local,
            |reference| {
                logic
                    .world
                    .resolve_building_ref(&logic.units, reference, None)
            },
            call,
        )
    }

    pub(crate) fn with_simulation<T>(
        &self,
        context: &SimulationEventContext<'_>,
        call: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let local = context.local_player_id.map(|id| {
            let player = context.players.player(id);
            let unit = player
                .unit
                .as_ref()
                .map(|reference| context.unit(reference));
            player_ref_parts(player, unit, &context.units, context.net)
        });
        self.with_game(
            context.state,
            context.world,
            local,
            |reference| context.building(reference),
            call,
        )
    }

    pub(crate) fn has_trigger(&self, name: &str) -> bool {
        self.0.host.has_trigger(name)
    }

    fn with_game<'a, T>(
        &self,
        state: &GameState,
        world: &World,
        player: Option<PlayerRef>,
        building: impl Fn(&BuildingRef) -> &'a Building,
        call: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let map = &state.map;
        let rules = &state.rules;
        let (new_state, new_map) = {
            let mut ids = self.0.game.borrow_mut();
            let next = Rc::downgrade(&state.data);
            let replaced = ids.state.as_ref().is_some_and(|old| !old.ptr_eq(&next));
            let next_map = map.reference();
            let changed = ids.map.as_ref() != Some(&next_map);
            ids.state = Some(next);
            ids.map = Some(next_map);
            (replaced, changed)
        };
        self.0.host.with_game_view(
            &GameView {
                new_state,
                new_map,
                player,
                state: &[
                    ("wave", Int(state.wave)),
                    ("wavetime", Float(state.wavetime)),
                    ("tick", Double(state.tick)),
                    ("updateId", Long(state.update_id)),
                    ("gameOver", Bool(state.game_over)),
                    ("afterGameOver", Bool(state.after_game_over)),
                    ("won", Bool(state.won)),
                    ("serverTps", Int(state.server_tps)),
                    ("enemies", Int(state.enemies)),
                    ("campaign", Bool(state.is_campaign())),
                    ("hasSpawns", Bool(state.has_spawns())),
                    ("planet", Planet(state.get_planet())),
                    (
                        "state",
                        State(match state.get_state() {
                            Phase::Paused => "paused",
                            Phase::Playing => "playing",
                            Phase::Menu => "menu",
                        }),
                    ),
                ],
                rules: &[
                    ("infiniteResources", Bool(rules.infinite_resources)),
                    ("waves", Bool(rules.waves)),
                    ("waveTimer", Bool(rules.wave_timer)),
                    ("waveSending", Bool(rules.wave_sending)),
                    ("pvp", Bool(rules.pvp)),
                    ("attackMode", Bool(rules.attack_mode)),
                    ("editor", Bool(rules.editor)),
                    ("canGameOver", Bool(rules.can_game_over)),
                    ("waitEnemies", Bool(rules.wait_enemies)),
                    ("fog", Bool(rules.fog)),
                    ("staticFog", Bool(rules.static_fog)),
                    ("lighting", Bool(rules.lighting)),
                    ("instantBuild", Bool(rules.instant_build)),
                    ("coreCapture", Bool(rules.core_capture)),
                    ("disableUnitCap", Bool(rules.disable_unit_cap)),
                    ("waveSpacing", Float(rules.wave_spacing)),
                    ("initialWaveSpacing", Float(rules.initial_wave_spacing)),
                    ("buildSpeedMultiplier", Float(rules.build_speed_multiplier)),
                    ("buildCostMultiplier", Float(rules.build_cost_multiplier)),
                    ("unitDamageMultiplier", Float(rules.unit_damage_multiplier)),
                    ("unitHealthMultiplier", Float(rules.unit_health_multiplier)),
                    (
                        "blockDamageMultiplier",
                        Float(rules.block_damage_multiplier),
                    ),
                    (
                        "blockHealthMultiplier",
                        Float(rules.block_health_multiplier),
                    ),
                    ("winWave", Int(rules.win_wave)),
                    ("unitCap", Int(rules.unit_cap)),
                    ("env", Int(rules.env)),
                    ("defaultTeam", Team(rules.default_team.into())),
                    ("waveTeam", Team(rules.wave_team.into())),
                    ("planet", Planet(rules.planet)),
                ],
                map: &[
                    ("custom", Bool(map.custom)),
                    ("workshop", Bool(map.workshop)),
                    ("width", Int(map.width)),
                    ("height", Int(map.height)),
                    ("version", Int(map.version)),
                    ("build", Int(map.build)),
                    ("spawns", Int(map.spawns)),
                    ("name", Text(map.name())),
                    ("author", Text(map.author())),
                    ("description", Text(map.description())),
                    ("plainName", Text(&map.plain_name())),
                    ("plainAuthor", Text(&map.plain_author())),
                    ("plainDescription", Text(&map.plain_description())),
                ],
                world: &[
                    ("width", Int(world.width())),
                    ("height", Int(world.height())),
                    ("generating", Bool(world.is_generating())),
                    ("invalidMap", Bool(world.is_invalid_map())),
                    ("tileChanges", Int(world.tile_changes)),
                    ("floorChanges", Int(world.floor_changes)),
                ],
                tile: &|x, y| {
                    let tile = world.tile(x, y)?;
                    let build = tile
                        .build
                        .as_ref()
                        .map(|reference| building_ref(world, building(reference)));
                    Some((tile_ref(world, tile), build))
                },
                query: &|query, x, y| match query {
                    WorldQuery::Solid => world.tile(x, y).is_none_or(|tile| {
                        tile.solid(
                            world.resolve_block(&tile.block),
                            world.resolve_block(&tile.floor),
                            tile.build
                                .as_ref()
                                .is_some_and(|reference| world.building_solid(building(reference))),
                        )
                    }),
                    WorldQuery::Passable => world.passable(x, y),
                    WorldQuery::WallSolid => world.wall_solid(x, y),
                    WorldQuery::WallSolidFull => world.wall_solid_full(x, y),
                    WorldQuery::Accessible => world.is_accessible(x, y),
                },
            },
            call,
        )
    }
}
