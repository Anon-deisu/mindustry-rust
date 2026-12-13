// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/type/weather/ParticleWeather.java
//! Weather definitions use the one WeatherState allocation store in World.
use super::{UnitWorld, comp::weather_comp::WeatherState, weather_entities::WeatherEntities};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{math::{Mathf, Vec2}, util::noise::Noise},
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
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
    // Assets, patch resetters and WeatherState hold the original object even
    // after its active loader position is reused by another map.
    retained_definitions: BTreeMap<u64, Weather>,
}
impl WeatherWorld {
    pub fn definition(&self, reference: &ContentRef) -> &Weather {
        match self.retained_definitions.get(&reference.object_id()) {
            Some(weather) => weather,
            None => Weather::resolve(&self.definitions, reference),
        }
    }
    pub fn definition_mut(&mut self, reference: &ContentRef) -> &mut Weather {
        match self.retained_definitions.get_mut(&reference.object_id()) {
            Some(weather) => weather,
            None => Weather::resolve_mut(&mut self.definitions, reference),
        }
    }
    /// ContentLoader.remove compacts membership. The later postInit pass still
    /// visits the body captured before field errors were removed.
    pub(crate) fn remove_map_definition(&mut self, reference: &ContentRef) {
        let id = reference.object_id();
        let index = self.definitions.iter().position(|weather| weather.object_id() == id).unwrap();
        self.retained_definitions.insert(id, self.definitions.remove(index));
    }
    /// Map declarations only append. Failed entries have already left the suffix
    /// and do not receive DataPatcher.callContentRemove.
    pub(crate) fn restore_map_membership(&mut self, original_len: usize) {
        for mut weather in self.definitions.drain(original_len..) {
            weather.removed = true;
            self.retained_definitions.insert(weather.object_id(), weather);
        }
    }
    pub fn current_reference(&self, id: ContentId) -> Option<ContentRef> {
        self.definitions.get(id as usize).map(|weather| weather.reference())
    }
    pub fn is_active(&self, world: &World, id: ContentId) -> bool {
        world.weather_entities.is_active(&self.definitions[id as usize].reference())
    }
    pub fn add(&mut self, world: &mut World, state: WeatherState) {
        WeatherEntities::add(world, state);
    }
    pub fn create_weather(
        &mut self, world: &mut World, weather: ContentId,
        intensity: f32, duration: f32, wind: Vec2,
    ) -> EntityId {
        WeatherEntities::create_weather(
            world, self.definitions[weather as usize].reference(), intensity, duration, wind,
        ).id()
    }
    pub fn remove_ref(&mut self, world: &mut World, reference: &super::entity_pool::EntityHandle, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        WeatherEntities::remove_ref(world, reference, services);
    }
    pub fn clear(&mut self, world: &mut World, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        WeatherEntities::clear(world, services);
    }
    pub fn add_environment_attributes(&self, world: &World, attributes: &mut Attributes) {
        for reference in world.weather_entities.group.copy() {
            let state = world.weather_entities.resolve(&reference.0);
            attributes.add_scaled(&self.definition(state.weather.as_ref().unwrap()).attrs, state.opacity);
        }
    }
    pub fn update_ref(
        world: &mut World,
        combat: &mut super::CombatWorld,
        units: &mut UnitWorld,
        identity: &super::entity_pool::EntityHandle,
        delta: f32,
        wave_team: TeamId,
        headless: bool,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        {
            let state = world.weather_entities.resolve_mut(identity);
            if units.network_client {
                crate::io::world_entity_sync::interpolate_weather(state, crate::arc::util::Time::millis());
            }
            state.update_lifetime(delta);
        }
        let weather = world.weather_entities.resolve(identity).weather.as_ref().unwrap().clone();
        let definition = frame.weather.definition(&weather);
        if let WeatherKind::Particle(particle) = &definition.kind {
            let state = world.weather_entities.resolve(identity);
            let speed = particle.force * state.intensity * delta;
            if speed > 0.001 {
                let impulse = Vec2::new(state.wind_vector.x * speed, state.wind_vector.y * speed);
                let group = units.unit_group.clone();
                let mut index = 0;
                while index < group.size() {
                    let reference = group.index(index);
                    index += 1;
                    units.resolve_ref_mut(world, &reference, None).impulse(impulse);
                }
            }
        }
        // Weather.updateEffect is a second virtual invocation on the receiver
        // currently retained by the same original WeatherState.
        let weather = world.weather_entities.resolve(identity).weather.as_ref().unwrap().clone();
        let status = {
            let definition = frame.weather.definition(&weather);
            definition.status.clone()
        };
        if status.as_ref() != Some(units.status_none()) {
            if world.weather_entities.resolve(identity).effect_timer <= 0.0 {
                world.weather_entities.resolve_mut(identity).effect_timer = frame.weather.definition(&weather).status_duration - 5.0;
                let group = units.unit_group.clone();
                group.begin_update();
                while let Some(reference) = group.next_update() {
                    let (status, status_duration, status_air, status_ground) = {
                        let definition = frame.weather.definition(&weather);
                        (definition.status.clone(), definition.status_duration, definition.status_air, definition.status_ground)
                    };
                    if units.resolve_ref(world, &reference, None)
                        .check_target(status_air, status_ground)
                    {
                        if let Some(effect) = status.as_ref() {
                            units.apply_status_ref(
                                world, combat, &reference, effect, status_duration,
                                wave_team, None, frame,
                            )?;
                        }
                    }
                }
            } else {
                world.weather_entities.resolve_mut(identity).effect_timer -= delta;
            }
        }
        let definition = frame.weather.definition(&weather);
        if !headless && definition.sound != "none" {
            let noise = if definition.sound_vol_osc_mag > 0.0 {
                Noise::raw_noise((world.time / definition.sound_vol_osc_scl) as f64).abs() as f32
                    * definition.sound_vol_osc_mag
            } else { 0.0 };
            let opacity = world.weather_entities.resolve(identity).opacity;
            let volume = Mathf::max((definition.sound_vol + noise) * opacity, definition.sound_vol_min);
            frame.services.sound_loop_global(&definition.sound, volume, 1.0);
        }
        if world.weather_entities.resolve(identity).life < 0.0 {
            WeatherEntities::remove_ref(world, identity, frame.services);
        }
        Ok(())
    }
}
