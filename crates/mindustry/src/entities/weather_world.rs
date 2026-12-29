// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/type/weather/ParticleWeather.java
// Source: core/src/mindustry/entities/{EntityGroup,GroupDefs}.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
//! Canonical WeatherState storage and the source weather-group/all-group lifecycle.
use super::{
    CombatWorld, UnitWorld, all_group::AllEntity, comp::weather_comp::WeatherState,
    draw_group::DrawEntity,
    entity_pool::{EntityHandle, EntityPoolTask},
    sync_group::{EntityReferenceGroup, GroupEntity, SyncEntity},
};
use crate::{
    ContentId, EntityId,
    arc::{
        math::{Mathf, Vec2},
        util::noise::Noise,
    },
    content::StatusEffects,
    ctype::ContentRef,
    core::{
        World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    type_::{Weather, weather::WeatherKind},
    world::blocks::Attributes,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum WeatherEvent {
    Created {
        id: EntityId,
        weather: ContentId,
        intensity: f32,
        duration: f32,
    },
    Removed {
        id: EntityId,
        weather: ContentId,
    },
    SoundLoop {
        sound: String,
        volume: f32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WeatherGroupRef(pub EntityHandle);

impl GroupEntity for WeatherGroupRef {
    const MAPPING: bool = false;
    fn id(&self) -> EntityId {
        self.0.id()
    }
}

#[derive(Default)]
pub struct WeatherWorld {
    pub definitions: Vec<Weather>,
    retired_definitions: BTreeMap<u64, Weather>,
    /// Latest allocation per ID. Groups.weather itself has no ID mapping;
    /// displaced live objects stay in retained until removed by reference.
    pub states: BTreeMap<EntityId, WeatherState>,
    pub events: Vec<WeatherEvent>,
    pub group: EntityReferenceGroup<WeatherGroupRef>,
    pool: Vec<WeatherState>,
    pending_free: Vec<WeatherState>,
    retained: Vec<WeatherState>,
    pool_created: bool,
}
impl WeatherWorld {
    pub fn resolve_definition(&self, reference: &ContentRef) -> &Weather {
        match self.definitions.get(reference.id() as usize) {
            Some(weather) if weather.object_id() == reference.object_id() => weather,
            _ => &self.retired_definitions[&reference.object_id()],
        }
    }
    pub fn resolve_definition_mut(&mut self, reference: &ContentRef) -> &mut Weather {
        match self.definitions.get_mut(reference.id() as usize) {
            Some(weather) if weather.object_id() == reference.object_id() => weather,
            _ => self.retired_definitions.get_mut(&reference.object_id()).unwrap(),
        }
    }
    pub(crate) fn retire_definitions(&mut self, start: usize) {
        // DataPatcher has just detached these states. Generated pooling resets
        // WeatherState.weather later, not at removal from Groups.weather.
        for state in self.pending_free.iter_mut().chain(&mut self.retained) {
            if state.weather >= 0 && state.weather as usize >= start && state.retired_definition.is_none() {
                state.retired_definition = Some(self.definitions[state.weather as usize].reference());
            }
        }
        for weather in self.definitions.drain(start..) {
            if weather.reference_count() > 1 {
                self.retired_definitions.insert(weather.object_id(), weather);
            }
        }
    }

    /// Materialize staged mod declarations into the live definition table.
    /// Existing entries are kept in place: their state may already have been
    /// changed by a patch or referenced by live WeatherState entities.
    pub fn reconcile_definitions(&mut self, mut declared: Vec<Weather>) -> Result<(), String> {
        declared.sort_by_key(|weather| weather.id);
        for definition in declared {
            let id = definition.id as usize;
            if id < self.definitions.len() {
                continue;
            }
            if id != self.definitions.len() {
                return Err(format!(
                    "Weather definition id {id} is not the next live definition id {}",
                    self.definitions.len()
                ));
            }
            self.definitions.push(definition);
        }
        Ok(())
    }

    pub fn instance(&self, weather: ContentId) -> Option<&WeatherState> {
        self.group.copy().into_iter().find_map(|reference| {
            let state = self.resolve(&reference.0);
            (state.weather == weather).then_some(state)
        })
    }
    pub fn instance_mut(&mut self, weather: ContentId) -> Option<&mut WeatherState> {
        let identity = self.instance(weather)?.identity.clone();
        Some(self.resolve_mut(&identity))
    }
    pub fn is_active(&self, weather: ContentId) -> bool {
        self.instance(weather).is_some()
    }
    pub fn resolve(&self, handle: &EntityHandle) -> &WeatherState {
        self.states
            .values()
            .chain(self.pending_free.iter())
            .chain(self.pool.iter())
            .chain(self.retained.iter())
            .find(|state| state.identity.ptr_eq(handle))
            .expect("Referenced WeatherState allocation must remain in its canonical owning slot")
    }
    pub fn resolve_mut(&mut self, handle: &EntityHandle) -> &mut WeatherState {
        self.states
            .values_mut()
            .chain(self.pending_free.iter_mut())
            .chain(self.pool.iter_mut())
            .chain(self.retained.iter_mut())
            .find(|state| state.identity.ptr_eq(handle))
            .expect("Referenced WeatherState allocation must remain in its canonical owning slot")
    }
    /// Generated WeatherState.create obtains a pooled gameplay entity. Save
    /// EntityMapping uses the fresh constructor instead; group addition is separate.
    pub fn obtain(&mut self, world: &mut World) -> WeatherState {
        self.pool_created = true;
        match self.pool.pop() {
            Some(state) => state,
            None => WeatherState::new(&mut world.rng),
        }
    }
    pub fn free_weather(&mut self, handle: EntityHandle) {
        let index = self
            .pending_free
            .iter()
            .position(|state| state.identity.ptr_eq(&handle))
            .unwrap();
        let mut state = self.pending_free.remove(index);
        if !self.pool_created {
            // Pools.free ignores a class whose gameplay pool was never requested.
            self.retained.push(state);
            return;
        }
        state.reset();
        if self.pool.len() < 5000 {
            self.pool.push(state);
        } else {
            self.retained.push(state);
        }
    }
    pub fn collect_unreferenced(&mut self) {
        self.retained
            .retain(|state| state.identity.reference_count() > 1);
        self.retired_definitions.retain(|_, weather| weather.reference_count() > 1);
    }
    pub fn add(&mut self, world: &mut World, state: WeatherState) {
        // Save records construct separate entities, even for a repeated ID.
        // NetClient.readSyncEntity instead reads into an existing sync handle.
        let id = state.id;
        if let Some(previous) = self.states.insert(id, state) {
            self.retained.push(previous);
        }
        self.add_existing(world, id);
    }
    pub fn add_existing(&mut self, world: &mut World, id: EntityId) {
        let state = self.states.get_mut(&id).unwrap();
        if state.added {
            return;
        }
        world.all_entities.add(AllEntity::Weather(state.identity.clone()));
        world.sync_entities.add(SyncEntity::Weather(state.identity.clone()));
        world.draw_entities.add(DrawEntity::Weather(state.identity.clone()));
        self.group.add(WeatherGroupRef(state.identity.clone()));
        state.added = true;
    }
    pub fn create(
        &mut self,
        world: &mut World,
        weather: ContentId,
        intensity: f32,
        duration: f32,
    ) -> EntityId {
        let mut state = self.obtain(world);
        state.weather = weather;
        state.intensity = Mathf::clamp(intensity);
        state.life = duration;
        let id = state.id;
        self.add(world, state);
        id
    }
    pub fn create_weather(
        &mut self,
        world: &mut World,
        weather: ContentId,
        intensity: f32,
        duration: f32,
        wind: Vec2,
    ) -> EntityId {
        let id = self.create(world, weather, intensity, duration);
        self.states.get_mut(&id).unwrap().wind_vector = wind;
        id
    }
    pub fn remove_weather(&mut self, world: &mut World, weather: ContentId) {
        if let Some(handle) = self.instance(weather).map(|state| state.identity.clone()) {
            self.discard_ref(world, &handle);
        }
    }
    pub fn remove_ref(
        &mut self,
        world: &mut World,
        handle: &EntityHandle,
        services: &mut RuntimeServices<'_>,
    ) {
        if self.discard_ref(world, handle) && services.net.client() {
            services.net_client.as_deref_mut().unwrap().add_removed_entity(handle.id());
        }
    }
    /// Editor and patch rollback also retire weather outside a network frame.
    pub(crate) fn discard_ref(&mut self, world: &mut World, handle: &EntityHandle) -> bool {
        let state = self.resolve(handle);
        if !state.added {
            return false;
        }
        let id = state.id;
        let mut state = if self.states.get(&id).is_some_and(|s| s.identity.ptr_eq(handle)) {
            self.states.remove(&id).unwrap()
        } else {
            let index = self.retained.iter().position(|s| s.identity.ptr_eq(handle)).unwrap();
            self.retained.remove(index)
        };
        world.all_entities.remove(&AllEntity::Weather(handle.clone()));
        world.sync_entities.remove(&SyncEntity::Weather(handle.clone()));
        world.draw_entities.remove(&DrawEntity::Weather(handle.clone()));
        self.group.remove(&WeatherGroupRef(handle.clone()));
        state.added = false;
        self.pending_free.push(state);
        world.entity_free_queue.queue_free(EntityPoolTask::Weather(handle.clone()));
        true
    }
    pub fn clear(&mut self, world: &mut World) {
        self.group.clone().clear(|reference| {
            self.discard_ref(world, &reference.0);
        });
        self.events.clear();
    }
    pub fn add_environment_attributes(&self, attributes: &mut Attributes) {
        self.group.each(|reference| {
            let state = self.resolve(&reference.0);
            attributes.add_scaled(
                &self.definitions[state.weather as usize].attrs,
                state.opacity,
            );
        });
    }
    pub fn update_one(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        id: EntityId,
        delta: f32,
        combat: &mut CombatWorld,
        headless: bool,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let identity = self.states[&id].identity.clone();
        self.update_ref(world, units, &identity, delta, combat, headless, frame)
    }
    pub fn update_ref(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        identity: &EntityHandle,
        delta: f32,
        combat: &mut CombatWorld,
        headless: bool,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let state = self.resolve_mut(identity);
        if frame.services.net.client() {
            crate::io::world_entity_sync::interpolate_weather(
                state,
                crate::arc::util::Time::millis(),
            );
        }
        state.update_lifetime(delta);
        let weather = state.weather as usize;
        let intensity = state.intensity;
        let wind = state.wind_vector;
        let definition = &self.definitions[weather];
        if let WeatherKind::Particle(particle) = &definition.kind {
            let speed = particle.force * intensity * delta;
            if speed > 0.001 {
                let impulse = Vec2::new(wind.x * speed, wind.y * speed);
                // ParticleWeather uses the Seq iterator, independently of
                // EntityGroup.each's shared callback cursor.
                let group = units.unit_group.clone();
                let mut index = 0;
                while index < group.size() {
                    let reference = group.index(index);
                    index += 1;
                    units
                        .resolve_ref_mut(world, &reference, None)
                        .impulse(impulse);
                }
            }
        }
        if definition.status != StatusEffects::NONE {
            let duration = definition.status_duration;
            let state = self.resolve_mut(identity);
            if state.effect_timer <= 0.0 {
                state.effect_timer = duration - 5.0;
                let definition = &self.definitions[weather];
                let group = units.unit_group.clone();
                group.begin_update();
                while let Some(reference) = group.next_update() {
                    if units
                        .resolve_ref(world, &reference, None)
                        .check_target(definition.status_air, definition.status_ground)
                    {
                        units.apply_status_ref(
                            world,
                            combat,
                            frame,
                            &reference,
                            definition.status,
                            definition.status_duration,
                            None,
                        )?;
                    }
                }
            } else {
                state.effect_timer -= delta;
            }
        }
        let definition = &self.definitions[weather];
        if !headless && definition.sound != "none" {
            let noise = if definition.sound_vol_osc_mag > 0.0 {
                Noise::raw_noise((world.time / definition.sound_vol_osc_scl) as f64).abs() as f32
                    * definition.sound_vol_osc_mag
            } else {
                0.0
            };
            let volume = Mathf::max(
                (definition.sound_vol + noise) * self.resolve(identity).opacity,
                definition.sound_vol_min,
            );
            self.events.push(WeatherEvent::SoundLoop {
                sound: definition.sound.clone(),
                volume,
            });
        }
        if self.resolve(identity).life < 0.0 {
            self.remove_ref(world, identity, frame.services);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::World,
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn reconciliation_appends_declared_ids_once_and_preserves_live_definitions() {
        let mut weather = WeatherWorld::default();
        let mut live = Weather::new(0, "live-weather");
        live.duration = 73.0;
        weather.definitions.push(live);

        let mut duplicate = Weather::new(0, "stale-registry-copy");
        duplicate.duration = 900.0;
        let second = Weather::new(2, "second-weather");
        let first = Weather::new(1, "first-weather");
        let declared = vec![second, duplicate, first];

        weather.reconcile_definitions(declared.clone()).unwrap();
        weather.reconcile_definitions(declared).unwrap();

        assert_eq!(weather.definitions.len(), 3);
        assert_eq!(weather.definitions[0].name, "live-weather");
        assert_eq!(weather.definitions[0].duration, 73.0);
        assert_eq!(weather.definitions[1].id, 1);
        assert_eq!(weather.definitions[1].name, "first-weather");
        assert_eq!(weather.definitions[2].id, 2);
        assert_eq!(weather.definitions[2].name, "second-weather");
    }

    #[test]
    fn same_id_weather_keeps_both_objects_and_maps_only_the_latest() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut world = World::new(blocks, 0, 0);
        let mut weather = WeatherWorld::default();

        let mut first = WeatherState::new(&mut world.rng);
        let id = first.id;
        first.weather = 0;
        first.intensity = 0.2;
        weather.add(&mut world, first);
        let handle = weather.states[&id].identity.clone();

        let mut replacement = WeatherState::new(&mut world.rng);
        replacement.set_id(id);
        replacement.weather = 1;
        replacement.intensity = 0.8;
        weather.add(&mut world, replacement);

        let latest = weather.states[&id].identity.clone();
        assert_eq!(weather.group.size(), 2);
        assert_eq!(weather.group.index(0).0, handle);
        assert_eq!(weather.group.index(1).0, latest);
        assert_ne!(latest, handle);
        assert_eq!(weather.resolve(&handle).intensity, 0.2);
        assert_eq!(weather.resolve(&latest).intensity, 0.8);
        assert_eq!(world.sync_entities.get_by_id(id), Some(SyncEntity::Weather(latest.clone())));

        weather.remove_weather(&mut world, 0);
        assert_eq!(weather.group.index(0).0, latest);
        assert!(weather.resolve(&latest).added);
        assert!(!weather.resolve(&handle).added);
        assert_eq!(world.sync_entities.get_by_id(id), None);
    }
}
