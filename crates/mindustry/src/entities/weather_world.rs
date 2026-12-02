// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/type/weather/ParticleWeather.java
//! Canonical WeatherState storage and the source weather-group/all-group lifecycle.
use super::{comp::weather_comp::WeatherState, entity_group::EntityIdGroup, UnitWorld};
use crate::{
    arc::{
        math::{Mathf, Vec2},
        util::noise::Noise,
    },
    content::StatusEffects,
    core::World,
    type_::{weather::WeatherKind, Weather},
    world::blocks::Attributes,
    ContentId, EntityId, TeamId,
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
}
impl WeatherWorld {
    pub fn instance(&self, weather: ContentId) -> Option<&WeatherState> {
        self.group.copy().into_iter().find_map(|id| {
            let state = &self.states[&id];
            (state.weather == weather).then_some(state)
        })
    }
    pub fn is_active(&self, weather: ContentId) -> bool {
        self.instance(weather).is_some()
    }
    pub fn create(
        &mut self,
        world: &mut World,
        weather: ContentId,
        intensity: f32,
        duration: f32,
    ) -> EntityId {
        let mut state = match self.pool.pop() {
            Some(state) => state,
            None => WeatherState::new(&mut world.rng),
        };
        state.weather = weather;
        state.intensity = Mathf::clamp(intensity);
        state.life = duration;
        state.added = true;
        let id = state.id;
        self.states.insert(id, state);
        self.group.add(id);
        world.all_entities.add(id);
        self.events.push(WeatherEvent::Created {
            id,
            weather,
            intensity: Mathf::clamp(intensity),
            duration,
        });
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
        let mut state = self.states.remove(&id).unwrap();
        state.added = false;
        world.all_entities.remove(id);
        self.group.remove(id);
        self.events.push(WeatherEvent::Removed {
            id,
            weather: state.weather,
        });
        self.pending_free.push(state);
    }
    /// Called at the source Groups.updatePooling phase, before Groups.all.update.
    pub fn update_pooling(&mut self) {
        for mut state in self.pending_free.drain(..) {
            state.reset();
            self.pool.push(state);
        }
    }
    pub fn clear(&mut self, world: &mut World) {
        for id in self.group.copy() {
            self.remove(world, id);
        }
        self.update_pooling();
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
        wave_team: TeamId,
        headless: bool,
    ) {
        let state = self.states.get_mut(&id).unwrap();
        state.update_lifetime(delta);
        let definition = &self.definitions[state.weather as usize];
        if let WeatherKind::Particle(particle) = &definition.kind {
            let speed = particle.force * state.intensity * delta;
            if speed > 0.001 {
                let impulse = Vec2::new(state.wind_vector.x * speed, state.wind_vector.y * speed);
                for unit in units.units.values_mut() {
                    unit.impulse(impulse);
                }
            }
        }
        if definition.status != StatusEffects::NONE {
            if state.effect_timer <= 0.0 {
                state.effect_timer = definition.status_duration - 5.0;
                let ids: Vec<_> = units
                    .units
                    .values()
                    .filter(|unit| {
                        unit.check_target(definition.status_air, definition.status_ground)
                    })
                    .map(|unit| unit.id)
                    .collect();
                for id in ids {
                    units.apply_status(
                        id,
                        definition.status,
                        definition.status_duration,
                        wave_team,
                        &mut world.rng,
                    );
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
            let volume =
                ((definition.sound_vol + noise) * state.opacity).max(definition.sound_vol_min);
            self.events.push(WeatherEvent::SoundLoop {
                sound: definition.sound.clone(),
                volume,
            });
        }
        if state.life < 0.0 {
            self.remove(world, id);
        }
    }
}
