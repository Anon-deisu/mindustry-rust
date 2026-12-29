// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/type/weather/ParticleWeather.java
//! Canonical WeatherState storage and the source weather-group/all-group lifecycle.
use super::{CombatWorld, UnitWorld, comp::weather_comp::WeatherState, entity_group::EntityIdGroup};
use crate::{
    ContentId, EntityId,
    arc::{
        math::{Mathf, Vec2},
        util::noise::Noise,
    },
    content::StatusEffects,
    core::{World, runtime_context::UnitFrameContext},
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

#[derive(Default)]
pub struct WeatherWorld {
    pub definitions: Vec<Weather>,
    pub states: BTreeMap<EntityId, WeatherState>,
    pub events: Vec<WeatherEvent>,
    pub group: EntityIdGroup,
    pool: Vec<WeatherState>,
    pending_free: Vec<WeatherState>,
    retained: Vec<WeatherState>,
    pool_created: bool,
}
impl WeatherWorld {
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
        self.group.copy().into_iter().find_map(|id| {
            let state = &self.states[&id];
            (state.weather == weather).then_some(state)
        })
    }
    pub fn is_active(&self, weather: ContentId) -> bool {
        self.instance(weather).is_some()
    }
    pub fn resolve(&self, handle: &super::entity_pool::EntityHandle) -> &WeatherState {
        self.states
            .values()
            .chain(self.pending_free.iter())
            .chain(self.pool.iter())
            .chain(self.retained.iter())
            .find(|state| state.identity.ptr_eq(handle))
            .expect("Referenced WeatherState allocation must remain in its canonical owning slot")
    }
    pub fn resolve_mut(&mut self, handle: &super::entity_pool::EntityHandle) -> &mut WeatherState {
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
    pub fn free_weather(&mut self, handle: super::entity_pool::EntityHandle) {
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
    }
    pub fn add(&mut self, world: &mut World, mut state: WeatherState) {
        let id = state.id;
        if let Some(existing) = self.states.get_mut(&id) {
            // Entity IDs are expected to be unique, but a network/map replay
            // can deliver a second body before the first one is retired. Keep
            // the canonical allocation identity already held by all/sync/draw
            // groups, and replace only the gameplay fields.
            state.identity = existing.identity.clone();
            state.added = existing.added;
            let added = state.added;
            *existing = state;
            if !added {
                self.add_existing(world, id);
            }
            return;
        }
        self.states.insert(id, state);
        self.add_existing(world, id);
    }
    pub fn add_existing(&mut self, world: &mut World, id: EntityId) {
        let state = self.states.get_mut(&id).unwrap();
        if state.added {
            return;
        }
        world
            .all_entities
            .add(crate::entities::all_group::AllEntity::Weather(
                state.identity.clone(),
            ));
        world
            .sync_entities
            .add(crate::entities::sync_group::SyncEntity::Weather(
                state.identity.clone(),
            ));
        world
            .draw_entities
            .add(crate::entities::draw_group::DrawEntity::Weather(
                state.identity.clone(),
            ));
        self.group.add(id);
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
        if let Some(id) = self.instance(weather).map(|state| state.id) {
            self.remove(world, id);
        }
    }
    pub fn remove(&mut self, world: &mut World, id: EntityId) {
        let handle = self.states[&id].identity.clone();
        self.remove_ref(world, &handle);
    }
    pub fn remove_ref(&mut self, world: &mut World, handle: &super::entity_pool::EntityHandle) {
        if !self.resolve(handle).added {
            return;
        }
        let id = self.resolve(handle).id;
        let mut state = self.states.remove(&id).unwrap();
        state.added = false;
        world
            .all_entities
            .remove(&crate::entities::all_group::AllEntity::Weather(
                handle.clone(),
            ));
        world
            .sync_entities
            .remove(&crate::entities::sync_group::SyncEntity::Weather(
                state.identity.clone(),
            ));
        world
            .draw_entities
            .remove(&crate::entities::draw_group::DrawEntity::Weather(
                state.identity.clone(),
            ));
        self.group.remove(id);
        let handle = state.identity.clone();
        self.pending_free.push(state);
        world
            .entity_free_queue
            .queue_free(super::entity_pool::EntityPoolTask::Weather(handle));
    }
    pub fn clear(&mut self, world: &mut World) {
        for id in self.group.copy() {
            self.remove(world, id);
        }
        self.events.clear();
    }
    pub fn add_environment_attributes(&self, attributes: &mut Attributes) {
        for id in self.group.copy() {
            let state = &self.states[&id];
            attributes.add_scaled(
                &self.definitions[state.weather as usize].attrs,
                state.opacity,
            );
        }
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
        identity: &super::entity_pool::EntityHandle,
        delta: f32,
        combat: &mut CombatWorld,
        headless: bool,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let id = self.resolve(identity).id;
        let state = self.states.get_mut(&id).unwrap();
        if units.network_client {
            crate::io::world_entity_sync::interpolate_weather(
                state,
                crate::arc::util::Time::millis(),
            );
        }
        state.update_lifetime(delta);
        let definition = &self.definitions[state.weather as usize];
        if let WeatherKind::Particle(particle) = &definition.kind {
            let speed = particle.force * state.intensity * delta;
            if speed > 0.001 {
                let impulse = Vec2::new(state.wind_vector.x * speed, state.wind_vector.y * speed);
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
            if state.effect_timer <= 0.0 {
                state.effect_timer = definition.status_duration - 5.0;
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
        if !headless && definition.sound != "none" {
            let noise = if definition.sound_vol_osc_mag > 0.0 {
                Noise::raw_noise((world.time / definition.sound_vol_osc_scl) as f64).abs() as f32
                    * definition.sound_vol_osc_mag
            } else {
                0.0
            };
            let volume = Mathf::max(
                (definition.sound_vol + noise) * state.opacity,
                definition.sound_vol_min,
            );
            self.events.push(WeatherEvent::SoundLoop {
                sound: definition.sound.clone(),
                volume,
            });
        }
        if state.life < 0.0 {
            self.remove(world, id);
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
    fn same_id_weather_replaces_body_without_invalidating_group_handles() {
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

        assert_eq!(weather.group.copy(), vec![id]);
        assert!(weather.states[&id].identity.ptr_eq(&handle));
        assert_eq!(weather.resolve(&handle).weather, 1);
        assert_eq!(weather.resolve(&handle).intensity, 0.8);
    }
}
