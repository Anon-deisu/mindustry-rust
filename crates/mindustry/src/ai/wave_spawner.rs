// Source: core/src/mindustry/ai/WaveSpawner.java

use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::{Angles, Mathf, Vec2},
    core::World,
    ctype::ContentRef,
    entities::{UnitWorld, simulation_timers::SimulationTask},
    game::{GameState, SpawnGroup},
    world::{Building, BuildingRef, TILE_SIZE, Tile, command_building::CommandPositionRef},
};

/// Runtime operations used by the spawner. Implementations create/register
/// actual units through SpawnGroup::create_unit and apply real area damage.
/// No operation has a no-op default.
pub trait WaveSpawnHost {
    fn unit_world(&self) -> &UnitWorld;
    fn unit_flying(&self, unit_type: ContentId) -> bool;
    fn campaign_enemy_spawn_multiplier(&self, state: &GameState) -> f32;
    fn boss_status(&self) -> ContentId;
    fn core_command_position(&self, world: &World, core: &Building) -> Option<CommandPositionRef>;
    fn shockwave(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        spawner: &mut WaveSpawner,
        team: TeamId,
        x: f32,
        y: f32,
        radius: f32,
        damage: f32,
    ) -> std::io::Result<()>;
    fn spawn_wave_unit(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        spawner: &mut WaveSpawner,
        group: &SpawnGroup,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        wave: i32,
    ) -> std::io::Result<EntityId>;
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

pub fn core_command_position(
    world: &World,
    units: &UnitWorld,
    core: &Building,
) -> Option<CommandPositionRef> {
    crate::world::blocks::storage::core_lifecycle::core_state_in_world(
        world,
        units,
        &core.reference,
    )
    .command_position
    .clone()
}

#[derive(Clone, Debug, Default)]
pub struct WaveSpawner {
    spawns: Vec<TilePosition>,
    spawning: bool,
    /// The original wave diagnostic queue, also reached by world-processor spawning.
    pub events: Vec<super::WaveSpawnEvent>,
}

#[derive(Clone, Copy, Debug)]
pub enum WaveTask {
    FinishSpawning,
}

/// Like SeqIterator, advance one spawn at a time. UnitSpawnEvent listeners
/// can change overlays, cores or command positions before the next iteration.
struct SpawnCursor {
    filter: TilePosition,
    flying: bool,
    index: usize,
    overlays: bool,
    cores: Option<SpawnCores>,
}

struct SpawnCores {
    team: TeamId,
    first_player_core: Option<BuildingRef>,
}

impl SpawnCursor {
    fn new(state: &GameState, filter: TilePosition, flying: bool) -> Self {
        Self {
            filter,
            flying,
            index: 0,
            overlays: flying || state.has_spawns(),
            cores: None,
        }
    }

    fn next(
        &mut self,
        spawner: &WaveSpawner,
        world: &World,
        state: &GameState,
        units: &UnitWorld,
        core_command: impl Fn(&Building) -> Option<CommandPositionRef>,
    ) -> Option<Vec2> {
        if self.overlays {
            while let Some(&position) = spawner.spawns.get(self.index) {
                self.index += 1;
                if self.filter != -1 && self.filter != position {
                    continue;
                }
                let tile = world
                    .tile_at(position)
                    .expect("Spawn overlays identify existing world tiles");
                return Some(if self.flying && !state.rules.air_use_spawns {
                    Self::flyer_at_edge(world, tile)
                } else {
                    Vec2::new(tile.worldx(), tile.worldy())
                });
            }
            self.index = 0;
            self.overlays = false;
        }
        let cores = match &mut self.cores {
            Some(cores) => cores,
            slot => {
                let team = state.rules.wave_team;
                if !state.rules.waves_spawn_at_cores
                    || !state.rules.attack_mode
                    || !state.teams.is_active(team, &state.rules)
                {
                    return None;
                }
                slot.insert(SpawnCores {
                    team,
                    first_player_core: if self.flying {
                        None
                    } else {
                        Some(state.teams.player_cores(&state.rules).first()?.clone())
                    },
                })
            }
        };
        while let Some(reference) = state.teams.cores(cores.team).get(self.index) {
            self.index += 1;
            let core = world.resolve_building_ref(units, reference, None);
            if self.filter != -1 && self.filter != core.tile {
                continue;
            }
            let Some(first) = &cores.first_player_core else {
                return Some(Vec2::new(core.x, core.y));
            };
            if let Some(command) = core_command(core) {
                let command = command.borrow();
                return Some(Vec2::new(command.x, command.y));
            }
            let first = world.resolve_building_ref(units, first, None);
            if let Some(point) = Self::ground_at_core(world, first, core) {
                return Some(point);
            }
        }
        None
    }

    fn flyer_at_edge(world: &World, tile: &Tile) -> Vec2 {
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
        Vec2::new(x, y)
    }

    fn ground_at_core(world: &World, first: &Building, core: &Building) -> Option<Vec2> {
        let mut vector = Vec2::new(first.x - core.x, first.y - core.y);
        vector.limit(
            TILE_SIZE * 2.0
                + world.resolve_block(&core.block).size as f32 * TILE_SIZE / 2.0
                    * std::f32::consts::SQRT_2,
        );
        for _ in 0..30 {
            let tx = World::to_tile(core.x + vector.x);
            let ty = World::to_tile(core.y + vector.y);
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
                return Some(Vec2::new(core.x + vector.x, core.y + vector.y));
            }
            vector.set_length(vector.len() + TILE_SIZE * 1.1);
        }
        None
    }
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

    pub fn reset(&mut self, world: &World, spawn_overlay: &ContentRef) {
        self.spawning = false;
        self.spawns.clear();
        for tile in world.tiles.iter() {
            if &tile.overlay == spawn_overlay {
                self.spawns.push(tile.pos());
            }
        }
    }

    pub fn overlay_changed(
        &mut self,
        position: TilePosition,
        previous: &ContentRef,
        overlay: &ContentRef,
        spawn_overlay: &ContentRef,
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

    /// Earlier Time.run tasks still clear the flag when a later wave has begun.
    pub fn execute_task(&mut self, task: WaveTask) {
        match task {
            WaveTask::FinishSpawning => self.spawning = false,
        }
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
        core_command: impl Fn(&Building) -> Option<CommandPositionRef>,
        units: &UnitWorld,
    ) -> Vec<GroundSpawn> {
        let mut cursor = SpawnCursor::new(state, filter, false);
        let mut points = Vec::new();
        while let Some(point) = cursor.next(self, world, state, units, &core_command) {
            points.push(GroundSpawn {
                x: point.x,
                y: point.y,
                shockwave: cursor.overlays,
            });
        }
        points
    }

    pub fn flyer_spawns(
        &self,
        world: &World,
        state: &GameState,
        filter: TilePosition,
        units: &UnitWorld,
    ) -> Vec<Vec2> {
        let mut cursor = SpawnCursor::new(state, filter, true);
        std::iter::from_fn(|| {
            cursor.next(self, world, state, units, |core| {
                core_command_position(world, units, core)
            })
        })
        .collect()
    }

    /// Upstream assigns on every iteration: despite its name this returns the
    /// last ground spawn visited, not the first element of the overlay list.
    pub fn get_first_spawn<'a>(
        &self,
        world: &'a World,
        state: &GameState,
        core_command: impl Fn(&Building) -> Option<CommandPositionRef>,
        units: &UnitWorld,
    ) -> Option<&'a Tile> {
        self.ground_spawns(world, state, -1, core_command, units)
            .last()
            .and_then(|spawn| world.tile(World::to_tile(spawn.x), World::to_tile(spawn.y)))
    }

    pub fn count_ground_spawns(
        &self,
        world: &World,
        state: &GameState,
        core_command: impl Fn(&Building) -> Option<CommandPositionRef>,
        units: &UnitWorld,
    ) -> usize {
        self.ground_spawns(world, state, -1, core_command, units)
            .len()
    }
    pub fn count_flyer_spawns(&self, world: &World, state: &GameState, units: &UnitWorld) -> usize {
        self.flyer_spawns(world, state, -1, units).len()
    }

    pub fn spawn_enemies<H: WaveSpawnHost>(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        host: &mut H,
    ) -> std::io::Result<()> {
        self.spawning = true;
        // Only overlay spawns cause shockwaves; finish these before resolving
        // core-adjacent ground positions against the damaged world.
        if state.has_spawns() {
            let mut index = 0;
            while index < self.spawns.len() {
                let position = self.spawns[index];
                let spawn = world
                    .tile_at(position)
                    .expect("Spawn overlays identify existing world tiles");
                let (x, y) = (spawn.worldx(), spawn.worldy());
                let team = state.rules.wave_team;
                let radius = state.rules.drop_zone_radius;
                host.shockwave(world, state, self, team, x, y, radius, 99_999_999.0)?;
                index += 1;
            }
        }
        let mut index = 0;
        while index < state.rules.spawns.len() {
            let mut spawned = state.rules.spawns[index].get_spawned(state.wave - 1);
            if spawned == 0 {
                index += 1;
                continue;
            }
            // Keep the enhanced-for loop's group across UnitSpawnEvent callbacks,
            // which may remove or replace entries in rules.spawns.
            let group = state.rules.spawns[index].clone();
            if state.is_campaign() {
                let amount = spawned as f32 * host.campaign_enemy_spawn_multiplier(state);
                spawned = (if group.effect == Some(host.boss_status()) {
                    amount as i32
                } else {
                    Mathf::round(amount)
                })
                .max(1);
            }
            let flying = host.unit_flying(group.unit_type);
            let mut cursor = SpawnCursor::new(state, group.spawn, flying);
            while let Some(point) = cursor.next(self, world, state, host.unit_world(), |core| {
                host.core_command_position(world, core)
            }) {
                for _ in 0..spawned {
                    let mut offset = Vec2::ZERO;
                    if flying {
                        // margin is zero, but the two RNG draws are observable.
                        offset.x = world.rng.random(-0.0, 0.0);
                        offset.y = world.rng.random(-0.0, 0.0);
                    } else {
                        offset.rnd(&mut world.rng, TILE_SIZE * 2.0);
                    }
                    self.spawn_unit(
                        world,
                        state,
                        &group,
                        point.x + offset.x,
                        point.y + offset.y,
                        host,
                    )?;
                }
            }
            index += 1;
        }
        world
            .timers
            .run(121.0, SimulationTask::Wave(WaveTask::FinishSpawning));
        Ok(())
    }

    pub fn spawn_unit<H: WaveSpawnHost>(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        group: &SpawnGroup,
        x: f32,
        y: f32,
        host: &mut H,
    ) -> std::io::Result<EntityId> {
        let rotation = Angles::angle_between(
            x,
            y,
            world.width() as f32 / 2.0 * TILE_SIZE,
            world.height() as f32 / 2.0 * TILE_SIZE,
        );
        let team = group.team.unwrap_or(state.rules.wave_team);
        let wave = state.wave - 1;
        host.spawn_wave_unit(world, state, self, group, team, x, y, rotation, wave)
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
