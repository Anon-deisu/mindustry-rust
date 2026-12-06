// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/entities/GroupDefs.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
//! The one WeatherState allocation store, shared by Groups.weather/all/draw/sync.
use std::collections::HashMap;

use crate::{
    arc::math::{Mathf, Vec2},
    core::World,
    ctype::ContentRef,
};
use super::{
    all_group::AllEntity,
    comp::weather_comp::WeatherState,
    entity_pool::{EntityHandle, EntityPoolTask},
    sync_group::{EntityReferenceGroup, GroupEntity, SyncEntity},
    weather_world::WeatherEvent,
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WeatherEntity(pub EntityHandle);
impl GroupEntity for WeatherEntity {
    const MAPPING: bool = false;
    fn id(&self) -> crate::EntityId { self.0.id() }
}

#[derive(Default)]
pub struct WeatherEntities {
    states: HashMap<EntityHandle, WeatherState>,
    pub group: EntityReferenceGroup<WeatherEntity>,
    pub events: Vec<WeatherEvent>,
    pool: Vec<EntityHandle>,
    pool_created: bool,
}

impl WeatherEntities {
    pub fn resolve(&self, reference: &EntityHandle) -> &WeatherState {
        &self.states[reference]
    }

    pub fn resolve_mut(&mut self, reference: &EntityHandle) -> &mut WeatherState {
        self.states.get_mut(reference).unwrap()
    }

    pub fn insert(&mut self, state: WeatherState) -> EntityHandle {
        let reference = state.identity.clone();
        self.states.insert(reference.clone(), state);
        reference
    }

    /// A fresh unadded network object has no generated remove/Pools.free call.
    pub fn discard_unadded(&mut self, reference: &EntityHandle) {
        self.states.remove(reference);
    }

    pub fn instance(&self, weather: &ContentRef) -> Option<&WeatherState> {
        let mut index = 0;
        while index < self.group.size() {
            let reference = self.group.index(index).0;
            index += 1;
            let state = self.resolve(&reference);
            if state.weather.as_ref() == Some(weather) {
                return Some(state);
            }
        }
        None
    }

    pub fn is_active(&self, weather: &ContentRef) -> bool {
        self.instance(weather).is_some()
    }

    pub fn obtain(world: &mut World) -> EntityHandle {
        world.weather_entities.pool_created = true;
        match world.weather_entities.pool.pop() {
            Some(reference) => reference,
            None => {
                let state = WeatherState::new(&mut world.rng);
                world.weather_entities.insert(state)
            }
        }
    }

    /// Pool entries retain the same allocation; duplicate frees reset and push
    /// the original object again rather than manufacture another WeatherState.
    pub fn free_weather(&mut self, reference: EntityHandle) {
        if !self.pool_created { return; }
        self.resolve_mut(&reference).reset();
        if self.pool.len() < 5000 { self.pool.push(reference); }
    }

    pub fn collect_unreferenced(&mut self) {
        // The map key and body.identity are the allocation's two owner handles.
        self.states.retain(|reference, _| reference.reference_count() > 2);
    }

    pub fn add(world: &mut World, state: WeatherState) -> EntityHandle {
        let reference = world.weather_entities.insert(state);
        Self::add_existing(world, &reference);
        reference
    }

    pub fn add_existing(world: &mut World, reference: &EntityHandle) {
        if world.weather_entities.resolve(reference).added { return; }
        world.all_entities.add(AllEntity::Weather(reference.clone()));
        world.sync_entities.add(SyncEntity::Weather(reference.clone()));
        world.draw_entities.add(super::draw_group::DrawEntity::Weather(reference.clone()));
        world.weather_entities.group.add(WeatherEntity(reference.clone()));
        world.weather_entities.resolve_mut(reference).added = true;
    }

    pub fn create(
        world: &mut World,
        weather: ContentRef,
        intensity: f32,
        duration: f32,
    ) -> EntityHandle {
        let reference = Self::obtain(world);
        let state = world.weather_entities.resolve_mut(&reference);
        state.weather = Some(weather.clone());
        state.intensity = Mathf::clamp(intensity);
        state.life = duration;
        Self::add_existing(world, &reference);
        world.weather_entities.events.push(WeatherEvent::Created {
            id: reference.id(), weather: weather.id(),
            intensity: Mathf::clamp(intensity), duration,
        });
        reference
    }

    pub fn create_weather(
        world: &mut World,
        weather: ContentRef,
        intensity: f32,
        duration: f32,
        wind: Vec2,
    ) -> EntityHandle {
        let reference = Self::create(world, weather, intensity, duration);
        world.weather_entities.resolve_mut(&reference).wind_vector = wind;
        reference
    }

    pub fn remove_ref(world: &mut World, reference: &EntityHandle, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        let state = world.weather_entities.resolve_mut(reference);
        if !state.added { return; }
        state.added = false;
        let weather = state.weather.as_ref().map_or(-1, |weather| weather.id());
        world.all_entities.remove(&AllEntity::Weather(reference.clone()));
        world.sync_entities.remove(&SyncEntity::Weather(reference.clone()));
        world.draw_entities.remove(&super::draw_group::DrawEntity::Weather(reference.clone()));
        world.weather_entities.group.remove(&WeatherEntity(reference.clone()));
        if services.net.client() {
            services.net_client.as_deref_mut().unwrap().add_removed_entity(reference.id());
        }
        world.weather_entities.events.push(WeatherEvent::Removed {
            id: reference.id(), weather,
        });
        world.entity_free_queue.queue_free(EntityPoolTask::Weather(reference.clone()));
    }

    pub fn clear(world: &mut World, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        let group = world.weather_entities.group.clone();
        group.clear(|reference| Self::remove_ref(world, &reference.0, services));
        world.weather_entities.events.clear();
    }
}
