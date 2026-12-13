// Source: core/src/mindustry/entities/Fires.java
use super::{
    CombatWorld, UnitWorld,
    all_group::AllEntity,
    comp::fire_comp::Fire,
    draw_group::DrawEntity,
    entity_group,
    entity_pool::{EntityHandle, EntityPoolTask},
    sync_group::SyncEntity,
};
use crate::{
    EntityId, TilePosition,
    core::World,
    game::GameState,
    world::meta::{Attribute, env},
};
use std::collections::{BTreeMap, HashMap};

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
            env: state.rules.borrow().env,
            network_client,
            headless,
            fire_enabled: state.rules.borrow().fire,
            wave_team: state.rules.borrow().wave_team,
        }
    }
}

#[derive(Clone, Debug)]
pub enum FireEvent {
    Extinguished,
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
    retired: HashMap<EntityHandle, Fire>,
    free: Vec<Fire>,
    retained: HashMap<EntityHandle, Fire>,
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
        let mut fire = world.fires.retired.remove(&handle).unwrap();
        // EntityMapping uses Class::new for loading, while Pools.obtain creates
        // the class pool. Pools.free ignores classes whose pool does not exist.
        if !world.fires.pool_created {
            world.fires.retained.insert(fire.identity.clone(), fire);
            return;
        }
        fire.reset_generated(&mut world.rng);
        if world.fires.free.len() < 5000 {
            world.fires.free.push(fire);
        } else {
            world.fires.retained.insert(fire.identity.clone(), fire);
        }
    }
    /// Each map key here is an allocation identity, not a network ID. Moving
    /// bodies between these stores never clones a generated entity.
    pub fn store_unadded(&mut self, fire: Fire) {
        if let Some(previous) = self.by_id.insert(fire.id, fire) {
            self.retained.insert(previous.identity.clone(), previous);
        }
    }
    /// Own the original save object during afterRead, before generated add.
    /// Its saved ID does not replace an existing live lookup until add.
    pub fn retain_unadded(&mut self, fire: Fire) -> EntityHandle {
        let reference = fire.identity.clone();
        self.retained.insert(reference.clone(), fire);
        reference
    }
    /// SaveVersion adds the same afterRead object, possibly after changing its ID.
    /// Tile registration belongs to afterRead, not this generated add.
    pub fn add_retained(world: &mut World, reference: &EntityHandle) {
        if world.fires.resolve(reference).added {
            return;
        }
        let fire = world.fires.retained.remove(reference).unwrap();
        let id = fire.id;
        world.fires.store_unadded(fire);
        Self::add_existing(world, id);
    }
    pub fn collect_unreferenced(&mut self) {
        // One reference belongs to the HashMap key and one to the Fire body.
        self.retained
            .retain(|identity, _| identity.reference_count() > 2);
    }
    /// Resolve the captured allocation even after removal, pool reset, ID
    /// mutation, or replacement by another object with the same network ID.
    pub fn resolve(&self, handle: &EntityHandle) -> &Fire {
        if let Some(fire) = self
            .by_id
            .values()
            .find(|fire| fire.identity.ptr_eq(handle))
        {
            return fire;
        }
        if let Some(fire) = self.retired.get(handle) {
            return fire;
        }
        if let Some(fire) = self.retained.get(handle) {
            return fire;
        }
        self.free
            .iter()
            .find(|fire| fire.identity.ptr_eq(handle))
            .unwrap()
    }
    pub fn resolve_mut(&mut self, handle: &EntityHandle) -> &mut Fire {
        if let Some(key) = self
            .by_id
            .iter()
            .find_map(|(&key, fire)| fire.identity.ptr_eq(handle).then_some(key))
        {
            return self.by_id.get_mut(&key).unwrap();
        }
        if self.retired.contains_key(handle) {
            return self.retired.get_mut(handle).unwrap();
        }
        if self.retained.contains_key(handle) {
            return self.retained.get_mut(handle).unwrap();
        }
        self.free
            .iter_mut()
            .find(|fire| fire.identity.ptr_eq(handle))
            .unwrap()
    }
    /// Returns true after a new Fire is added and registered; the caller fires FireCreate immediately.
    pub fn create(world: &mut World, tile: Option<TilePosition>, context: FireContext) -> bool {
        Self::create_for_environment(
            world,
            tile,
            context.network_client,
            context.fire_enabled,
            context.env,
        )
    }
    pub fn create_for_environment(
        world: &mut World,
        tile: Option<TilePosition>,
        network_client: bool,
        fire_enabled: bool,
        environment: i32,
    ) -> bool {
        if network_client || tile.is_none() || !fire_enabled || environment & env::OXYGEN == 0 {
            return false;
        }
        let position = tile.unwrap();
        let Some(tile) = world.tile_at(position) else {
            return false;
        };
        let index = tile.array(world.width());
        let (x, y) = (tile.worldx(), tile.worldy());
        if let Some(reference) = world.tiles.get_fire(index) {
            let fire = world.fires.resolve_mut(&reference);
            fire.lifetime = Self::BASE_LIFETIME;
            fire.time = 0.0;
            false
        } else {
            let mut fire = Self::obtain(world);
            fire.tile = Some(position);
            fire.lifetime = Self::BASE_LIFETIME;
            fire.x = x;
            fire.y = y;
            Self::add(world, fire);
            true
        }
    }
    pub fn get(world: &World, position: TilePosition) -> Option<&Fire> {
        let tile = world.tile_at(position)?;
        Some(
            world
                .fires
                .resolve(&world.tiles.get_fire(tile.array(world.width()))?),
        )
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
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        let Some(reference) = position
            .and_then(|position| Self::get(world, position))
            .map(|fire| fire.identity.clone())
        else {
            return;
        };
        let fire = world.fires.resolve_mut(&reference);
        fire.time += intensity * delta;
        let (x, y) = (fire.x, fire.y);
        frame.emit_plain_effect(&world.timers, "steam", x, y, 0.0, crate::arc::graphics::Color::WHITE);
        let fire = world.fires.resolve(&reference);
        if fire.time >= fire.lifetime {
            world.fires.events.push(FireEvent::Extinguished);
        }
    }
    pub fn register(world: &mut World, id: EntityId) {
        let reference = world.fires.by_id[&id].identity.clone();
        Self::register_ref(world, &reference);
    }
    pub fn register_ref(world: &mut World, reference: &EntityHandle) {
        if let Some(position) = world.fires.resolve(reference).tile {
            let tile = world.tile_at(position).unwrap();
            let index = tile.array(world.width());
            world.tiles.set_fire(index, Some(reference.clone()));
        }
    }
    pub fn add(world: &mut World, mut fire: Fire) {
        entity_group::check_next_id(fire.id);
        fire.identity.set_id(fire.id);
        let id = fire.id;
        world.fires.store_unadded(fire);
        Self::add_existing(world, id);
        Self::register(world, id);
    }
    /// Generated Fire.add for a sync object already installed in the canonical
    /// store. EntityMapping's network path does not advance the local ID sequence.
    pub fn add_existing(world: &mut World, id: EntityId) {
        let fire = world.fires.by_id.get_mut(&id).unwrap();
        if fire.added {
            return;
        }
        world
            .all_entities
            .add(AllEntity::Fire(fire.identity.clone()));
        world
            .sync_entities
            .add(SyncEntity::Fire(fire.identity.clone()));
        world
            .draw_entities
            .add(DrawEntity::Fire(fire.identity.clone()));
        fire.added = true;
    }
    /// The static Java remove only clears the tile mapping.
    pub fn remove_tile(world: &mut World, position: Option<TilePosition>) {
        if let Some(tile) = position.and_then(|position| world.tile_at(position)) {
            let index = tile.array(world.width());
            world.tiles.set_fire(index, None);
        }
    }
    pub fn remove(
        world: &mut World,
        id: EntityId,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        let identity = world.fires.by_id[&id].identity.clone();
        Self::remove_ref(world, &identity, frame);
    }
    pub fn remove_ref(
        world: &mut World,
        identity: &EntityHandle,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        // EntityProcess injects this guard before group removal and FireComp.
        let fire = world.fires.resolve(identity);
        if !fire.added {
            return;
        }
        let mut fire = if let Some(key) = world
            .fires
            .by_id
            .iter()
            .find_map(|(&key, fire)| fire.identity.ptr_eq(identity).then_some(key))
        {
            world.fires.by_id.remove(&key).unwrap()
        } else {
            world.fires.retained.remove(identity).unwrap()
        };
        world
            .all_entities
            .remove(&AllEntity::Fire(fire.identity.clone()));
        world
            .sync_entities
            .remove(&SyncEntity::Fire(fire.identity.clone()));
        world
            .draw_entities
            .remove(&DrawEntity::Fire(fire.identity.clone()));
        // EntityProcess orders equal-priority bodies by component name:
        // EntityComp.remove -> FireComp.remove -> SyncComp.remove.
        fire.added = false;
        frame.emit_plain_effect(
            &world.timers,
            "fireRemove",
            fire.x,
            fire.y,
            fire.animation,
            crate::arc::graphics::Color::WHITE,
        );
        Self::remove_tile(world, fire.tile);
        if frame.services.net.client() {
            frame
                .services
                .net_client
                .as_deref_mut()
                .unwrap()
                .add_removed_entity(fire.id);
        }
        world
            .entity_free_queue
            .queue_free(EntityPoolTask::Fire(fire.identity.clone()));
        world.fires.retired.insert(fire.identity.clone(), fire);
    }
    /// Called by the shared Groups.all dispatcher at this entity's insertion position.
    pub fn update_one(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        id: EntityId,
        context: FireContext,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        Fire::update(world, units, combat, id, context, frame)
    }
    pub fn update_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        reference: &EntityHandle,
        context: FireContext,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        Fire::update_ref(world, units, combat, reference, context, frame)
    }
}
