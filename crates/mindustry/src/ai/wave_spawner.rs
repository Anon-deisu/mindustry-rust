// Source: core/src/mindustry/ai/WaveSpawner.java

use crate::{
    arc::math::{Angles, Mathf, Vec2},
    core::World,
    game::{GameState, SpawnGroup},
    world::{Building, Tile, TILE_SIZE},
    ContentId, EntityId, TeamId, TilePosition,
};

/// Runtime operations used by the spawner. Implementations create/register
/// actual units through SpawnGroup::create_unit and apply real area damage.
/// No operation has a no-op default.
pub trait WaveSpawnHost {
    fn unit_flying(&self, unit_type: ContentId) -> bool;
    fn campaign_enemy_spawn_multiplier(&self, state: &GameState) -> f32;
    fn boss_status(&self) -> ContentId;
    fn core_command_position(&self, core: &Building) -> Option<Vec2>;
    fn shockwave(
        &mut self,
        world: &mut World,
        team: TeamId,
        x: f32,
        y: f32,
        radius: f32,
        damage: f32,
    );
    fn spawn_wave_unit(
        &mut self,
        world: &mut World,
        group: &SpawnGroup,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        wave: i32,
    ) -> EntityId;
}

/// Unit access for the standard wave-spawn customization callback.
pub trait WaveSpawnUnit {
    fn apply_status(&mut self, effect: ContentId, duration: f32);
    fn unloaded(&mut self);
}

#[derive(Clone, Copy, Debug)]
pub struct GroundSpawn {
    pub x: f32,
    pub y: f32,
    pub shockwave: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WaveSpawner {
    spawns: Vec<TilePosition>,
    spawning: bool,
    spawning_deadlines: Vec<f32>,
}

impl WaveSpawner {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn count_spawns(&self) -> usize {
        self.spawns.len()
    }
    pub fn get_spawns(&self) -> &[TilePosition] {
        &self.spawns
    }
    pub fn is_spawning(&self, network_client: bool) -> bool {
        self.spawning && !network_client
    }

    pub fn reset(&mut self, world: &World, spawn_overlay: ContentId) {
        self.spawning = false;
        self.spawns.clear();
        for tile in world.tiles.iter() {
            if tile.overlay == spawn_overlay {
                self.spawns.push(tile.pos());
            }
        }
    }

    pub fn overlay_changed(
        &mut self,
        position: TilePosition,
        previous: ContentId,
        overlay: ContentId,
        spawn_overlay: ContentId,
    ) {
        if previous == spawn_overlay {
            if let Some(index) = self.spawns.iter().position(|&spawn| spawn == position) {
                self.spawns.swap_remove(index);
            }
        }
        if overlay == spawn_overlay {
            self.spawns.push(position);
        }
    }

    /// Advances the original Time.run(121) tasks. Earlier outstanding tasks
    /// still clear the flag even when a later wave was started meanwhile.
    pub fn update(&mut self, delta: f32) {
        for time in &mut self.spawning_deadlines {
            *time -= delta;
            if *time <= 0.0 {
                self.spawning = false;
            }
        }
        self.spawning_deadlines.retain(|&time| time > 0.0);
    }

    pub fn player_near(
        &self,
        world: &World,
        state: &GameState,
        player_dead: bool,
        player_team: TeamId,
        x: f32,
        y: f32,
    ) -> bool {
        state.has_spawns()
            && !player_dead
            && self.spawns.iter().any(|&position| {
                let tile = world
                    .tile_at(position)
                    .expect("Spawn overlays identify existing world tiles");
                let (dx, dy) = (tile.worldx() - x, tile.worldy() - y);
                Mathf::sqrt(dx * dx + dy * dy) < state.rules.drop_zone_radius
                    && player_team != state.rules.wave_team
            })
    }

    pub fn ground_spawns(
        &self,
        world: &World,
        state: &GameState,
        filter: TilePosition,
        core_command: impl Fn(&Building) -> Option<Vec2>,
    ) -> Vec<GroundSpawn> {
        let mut result = Vec::new();
        if state.has_spawns() {
            for &position in &self.spawns {
                if filter != -1 && filter != position {
                    continue;
                }
                let spawn = world
                    .tile_at(position)
                    .expect("Spawn overlays identify existing world tiles");
                result.push(GroundSpawn {
                    x: spawn.worldx(),
                    y: spawn.worldy(),
                    shockwave: true,
                });
            }
        }
        if state.rules.waves_spawn_at_cores
            && state.rules.attack_mode
            && state.teams.is_active(state.rules.wave_team, &state.rules)
            && !state.teams.player_cores(&state.rules).is_empty()
        {
            let first = world
                .build_at(state.teams.player_cores(&state.rules)[0])
                .expect("Registered player core has a building");
            for &position in state.teams.cores(state.rules.wave_team) {
                if filter != -1 && filter != position {
                    continue;
                }
                let core = world
                    .build_at(position)
                    .expect("Registered wave core has a building");
                if let Some(command) = core_command(core) {
                    result.push(GroundSpawn {
                        x: command.x,
                        y: command.y,
                        shockwave: false,
                    });
                } else {
                    let mut vector = Vec2::new(first.x - core.x, first.y - core.y);
                    vector.limit(
                        TILE_SIZE * 2.0
                            + world.block(core.block).size as f32 * TILE_SIZE / 2.0
                                * std::f32::consts::SQRT_2,
                    );
                    let mut valid = false;
                    for _ in 0..30 {
                        let (tx, ty) = (
                            World::to_tile(core.x + vector.x),
                            World::to_tile(core.y + vector.y),
                        );
                        let mut any = false;
                        for x in (tx - 3).max(0)..=(tx + 3).min(world.width() - 1) {
                            for y in (ty - 3).max(0)..=(ty + 3).min(world.height() - 1) {
                                let (dx, dy) = (x - tx, y - ty);
                                if dx * dx + dy * dy < 9 && world.solid(x, y) {
                                    any = true;
                                }
                            }
                        }
                        if !any {
                            valid = true;
                            break;
                        }
                        vector.set_length(vector.len() + TILE_SIZE * 1.1);
                    }
                    if valid {
                        result.push(GroundSpawn {
                            x: core.x + vector.x,
                            y: core.y + vector.y,
                            shockwave: false,
                        });
                    }
                }
            }
        }
        result
    }

    pub fn flyer_spawns(
        &self,
        world: &World,
        state: &GameState,
        filter: TilePosition,
    ) -> Vec<Vec2> {
        let mut result = Vec::new();
        for &position in &self.spawns {
            if filter != -1 && filter != position {
                continue;
            }
            let tile = world
                .tile_at(position)
                .expect("Spawn overlays identify existing world tiles");
            if !state.rules.air_use_spawns {
                let angle = Angles::angle_between(
                    world.width() as f32 / 2.0,
                    world.height() as f32 / 2.0,
                    tile.x as f32,
                    tile.y as f32,
                );
                let length =
                    world.width().max(world.height()) as f32 * std::f32::consts::SQRT_2 * TILE_SIZE;
                let x = (world.width() as f32 * TILE_SIZE / 2.0 + Angles::trnsx(angle, length))
                    .clamp(-0.0, world.width() as f32 * TILE_SIZE);
                let y = (world.height() as f32 * TILE_SIZE / 2.0 + Angles::trnsy(angle, length))
                    .clamp(-0.0, world.height() as f32 * TILE_SIZE);
                result.push(Vec2::new(x, y));
            } else {
                result.push(Vec2::new(tile.worldx(), tile.worldy()));
            }
        }
        if state.rules.waves_spawn_at_cores
            && state.rules.attack_mode
            && state.teams.is_active(state.rules.wave_team, &state.rules)
        {
            for &position in state.teams.cores(state.rules.wave_team) {
                if filter != -1 && filter != position {
                    continue;
                }
                let core = world
                    .build_at(position)
                    .expect("Registered wave core has a building");
                result.push(Vec2::new(core.x, core.y));
            }
        }
        result
    }

    /// Upstream assigns on every iteration: despite its name this returns the
    /// last ground spawn visited, not the first element of the overlay list.
    pub fn get_first_spawn<'a>(
        &self,
        world: &'a World,
        state: &GameState,
        core_command: impl Fn(&Building) -> Option<Vec2>,
    ) -> Option<&'a Tile> {
        self.ground_spawns(world, state, -1, core_command)
            .last()
            .and_then(|spawn| world.tile(World::to_tile(spawn.x), World::to_tile(spawn.y)))
    }

    pub fn count_ground_spawns(
        &self,
        world: &World,
        state: &GameState,
        core_command: impl Fn(&Building) -> Option<Vec2>,
    ) -> usize {
        self.ground_spawns(world, state, -1, core_command).len()
    }
    pub fn count_flyer_spawns(&self, world: &World, state: &GameState) -> usize {
        self.flyer_spawns(world, state, -1).len()
    }

    pub fn spawn_enemies<H: WaveSpawnHost>(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        host: &mut H,
    ) {
        self.spawning = true;
        // Only overlay spawns cause shockwaves; finish these before resolving
        // core-adjacent ground positions against the damaged world.
        if state.has_spawns() {
            for &position in &self.spawns {
                let spawn = world
                    .tile_at(position)
                    .expect("Spawn overlays identify existing world tiles");
                let (x, y) = (spawn.worldx(), spawn.worldy());
                host.shockwave(
                    world,
                    state.rules.wave_team,
                    x,
                    y,
                    state.rules.drop_zone_radius,
                    99_999_999.0,
                );
            }
        }
        for index in 0..state.rules.spawns.len() {
            let unit_type = state.rules.spawns[index].unit_type;
            let flying = host.unit_flying(unit_type);
            let mut spawned = state.rules.spawns[index].get_spawned(state.wave - 1);
            if spawned == 0 {
                continue;
            }
            let group = &state.rules.spawns[index];
            if state.is_campaign() {
                let amount = spawned as f32 * host.campaign_enemy_spawn_multiplier(state);
                spawned = (if group.effect == Some(host.boss_status()) {
                    amount as i32
                } else {
                    Mathf::round(amount)
                })
                .max(1);
            }
            if flying {
                for point in self.flyer_spawns(world, state, group.spawn) {
                    for _ in 0..spawned {
                        // margin is zero, but the two RNG draws are observable.
                        let x = point.x + world.rng.random(-0.0, 0.0);
                        let y = point.y + world.rng.random(-0.0, 0.0);
                        self.spawn_unit(world, state, group, x, y, host);
                    }
                }
            } else {
                let points = self.ground_spawns(world, state, group.spawn, |core| {
                    host.core_command_position(core)
                });
                for point in points {
                    for _ in 0..spawned {
                        let mut vector = Vec2::ZERO;
                        vector.rnd(&mut world.rng, TILE_SIZE * 2.0);
                        self.spawn_unit(
                            world,
                            state,
                            group,
                            point.x + vector.x,
                            point.y + vector.y,
                            host,
                        );
                    }
                }
            }
        }
        self.spawning_deadlines.push(121.0);
    }

    pub fn spawn_unit<H: WaveSpawnHost>(
        &self,
        world: &mut World,
        state: &GameState,
        group: &SpawnGroup,
        x: f32,
        y: f32,
        host: &mut H,
    ) -> EntityId {
        let rotation = Angles::angle_between(
            x,
            y,
            world.width() as f32 / 2.0 * TILE_SIZE,
            world.height() as f32 / 2.0 * TILE_SIZE,
        );
        host.spawn_wave_unit(
            world,
            group,
            group.team.unwrap_or(state.rules.wave_team),
            x,
            y,
            rotation,
            state.wave - 1,
        )
    }

    /// The caller's event and RPC closures run after the statuses and unloaded()
    /// callback, preserving the server-side spawnEffect order.
    pub fn spawn_effect<U: WaveSpawnUnit>(
        unit: &mut U,
        unmoving: ContentId,
        invincible: ContentId,
        fire_spawn_event: impl FnOnce(&mut U),
        send_spawn_effect: impl FnOnce(&U),
    ) {
        unit.apply_status(unmoving, 30.0);
        unit.apply_status(invincible, 60.0);
        unit.unloaded();
        fire_spawn_event(unit);
        send_spawn_effect(unit);
    }
}
