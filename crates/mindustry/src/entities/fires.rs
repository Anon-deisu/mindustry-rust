// Source: core/src/mindustry/entities/Fires.java
use super::{
    CombatWorld, UnitWorld,
    comp::fire_comp::Fire,
    entity_group,
    entity_pool::{EntityHandle, EntityPoolTask},
};
use crate::{
    EntityId, TilePosition,
    core::World,
    game::GameState,
    world::meta::{Attribute, env},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct FireContext {
    pub delta: f32,
    pub environment_water: f32,
    pub env: i32,
    pub network_client: bool,
    pub headless: bool,
    pub fire_enabled: bool,
    pub wave_team: crate::TeamId,
}
impl FireContext {
    pub fn from_state(state: &GameState, delta: f32, network_client: bool, headless: bool) -> Self {
        Self {
            delta,
            environment_water: state.env_attrs.get(Attribute::WATER),
            env: state.rules.env,
            network_client,
            headless,
            fire_enabled: state.rules.fire,
            wave_team: state.rules.wave_team,
        }
    }
}

#[derive(Clone, Debug)]
pub enum FireEvent {
    Created,
    Extinguished,
    Effect {
        name: &'static str,
        x: f32,
        y: f32,
        rotation: f32,
    },
    SoundLoop {
        x: f32,
        y: f32,
        volume: f32,
    },
}

/// Tile ID slots and this entity group are the sole owners of active fires.
#[derive(Debug, Default)]
pub struct Fires {
    pub by_id: BTreeMap<EntityId, Fire>,
    pub events: Vec<FireEvent>,
    retired: BTreeMap<EntityId, Fire>,
    free: Vec<Fire>,
    pool_created: bool,
}

impl Fires {
    pub const BASE_LIFETIME: f32 = 1000.0;
    pub fn obtain(world: &mut World) -> Fire {
        world.fires.pool_created = true;
        match world.fires.free.pop() {
            Some(fire) => fire,
            None => Fire::new(&mut world.rng),
        }
    }
    pub fn free_fire(world: &mut World, handle: EntityHandle) {
        let mut fire = world.fires.retired.remove(&handle.id()).unwrap();
        // EntityMapping uses Class::new for loading, while Pools.obtain creates
        // the class pool. Pools.free ignores classes whose pool does not exist.
        if !world.fires.pool_created {
            return;
        }
        fire.reset_generated(&mut world.rng);
        if world.fires.free.len() < 5000 {
            world.fires.free.push(fire);
        }
    }
    pub fn create(world: &mut World, tile: Option<TilePosition>, context: FireContext) {
        Self::create_for_environment(
            world,
            tile,
            context.network_client,
            context.fire_enabled,
            context.env,
        );
    }
    pub fn create_for_environment(
        world: &mut World,
        tile: Option<TilePosition>,
        network_client: bool,
        fire_enabled: bool,
        environment: i32,
    ) {
        if network_client || tile.is_none() || !fire_enabled || environment & env::OXYGEN == 0 {
            return;
        }
        let position = tile.unwrap();
        let Some(tile) = world.tile_at(position) else {
            return;
        };
        let index = tile.array(world.width());
        let (x, y) = (tile.worldx(), tile.worldy());
        if let Some(id) = world.tiles.get_fire(index) {
            let fire = world.fires.by_id.get_mut(&id).unwrap();
            fire.lifetime = Self::BASE_LIFETIME;
            fire.time = 0.0;
        } else {
            let mut fire = Self::obtain(world);
            fire.tile = Some(position);
            fire.lifetime = Self::BASE_LIFETIME;
            fire.x = x;
            fire.y = y;
            Self::add(world, fire);
            world.fires.events.push(FireEvent::Created);
        }
    }
    pub fn get(world: &World, position: TilePosition) -> Option<&Fire> {
        let tile = world.tile_at(position)?;
        world
            .fires
            .by_id
            .get(&world.tiles.get_fire(tile.array(world.width()))?)
    }
    pub fn get_xy(world: &World, x: i32, y: i32) -> Option<&Fire> {
        Self::get(world, world.tile(x, y)?.pos())
    }
    pub fn has(world: &World, x: i32, y: i32) -> bool {
        Self::get_xy(world, x, y).is_some_and(|fire| {
            fire.added && fire.fin() < 1.0 && fire.tile == world.tile(x, y).map(|tile| tile.pos())
        })
    }
    pub fn extinguish(
        world: &mut World,
        position: Option<TilePosition>,
        intensity: f32,
        delta: f32,
    ) {
        let Some(id) = position
            .and_then(|position| Self::get(world, position))
            .map(|fire| fire.id)
        else {
            return;
        };
        let fire = world.fires.by_id.get_mut(&id).unwrap();
        fire.time += intensity * delta;
        world.fires.events.push(FireEvent::Effect {
            name: "steam",
            x: fire.x,
            y: fire.y,
            rotation: 0.0,
        });
        if fire.time >= fire.lifetime {
            world.fires.events.push(FireEvent::Extinguished);
        }
    }
    pub fn register(world: &mut World, id: EntityId) {
        if let Some(position) = world.fires.by_id[&id].tile {
            let tile = world.tile_at(position).unwrap();
            let index = tile.array(world.width());
            world.tiles.set_fire(index, Some(id));
        }
    }
    pub fn add(world: &mut World, mut fire: Fire) {
        entity_group::check_next_id(fire.id);
        fire.identity.set_id(fire.id);
        let id = fire.id;
        fire.added = true;
        world.all_entities.add(id);
        world.fires.by_id.insert(id, fire);
        Self::register(world, id);
    }
    /// The static Java remove only clears the tile mapping.
    pub fn remove_tile(world: &mut World, position: Option<TilePosition>) {
        if let Some(tile) = position.and_then(|position| world.tile_at(position)) {
            let index = tile.array(world.width());
            world.tiles.set_fire(index, None);
        }
    }
    pub fn remove(world: &mut World, id: EntityId) {
        let mut fire = world.fires.by_id.remove(&id).unwrap();
        world.all_entities.remove(id);
        world.fires.events.push(FireEvent::Effect {
            name: "fireRemove",
            x: fire.x,
            y: fire.y,
            rotation: fire.animation,
        });
        Self::remove_tile(world, fire.tile);
        fire.added = false;
        world
            .entity_free_queue
            .queue_free(EntityPoolTask::Fire(fire.identity.clone()));
        world.fires.retired.insert(id, fire);
    }
    /// Called by the shared Groups.all dispatcher at this entity's insertion position.
    pub fn update_one(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        id: EntityId,
        context: FireContext,
    ) {
        Fire::update(world, units, combat, id, context);
    }
}
