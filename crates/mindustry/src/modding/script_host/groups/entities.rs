// Source: core/src/mindustry/entities/comp/{FireComp,PuddleComp,WorldLabelComp,DecalComp,EffectStateComp,LaunchCoreComp}.java
// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java
use super::{DrawEntity, GameHost, HostError, HostValue};
use crate::ctype::ContentType;

impl GameHost<'_> {
    pub(in crate::modding::script_host) fn grouped_field(
        &self,
        entity: &DrawEntity,
        field: &str,
    ) -> Result<HostValue, HostError> {
        use DrawEntity::*;
        use HostValue::{Bool, Null, Number};
        let world = &self.logic.world;
        let unknown = || HostError::new(format!("Unknown entity field '{field}'"));
        if field == "id" {
            return Ok(Number(entity.id().into()));
        }
        Ok(match entity {
            Effect(reference) => {
                let effect = self.logic.effects.resolve(reference);
                match field {
                    "isAdded" => Bool(effect.added),
                    "x" => Number(effect.position.x.into()),
                    "y" => Number(effect.position.y.into()),
                    "time" => Number(effect.timed.time.into()),
                    "lifetime" => Number(effect.timed.lifetime.into()),
                    "rotation" => Number(effect.rotation.into()),
                    "color" => super::super::renderer::color_handle(effect.color.clone()),
                    "data" => self.effect_data_value(effect.data.as_ref())?,
                    "effect" if effect.effect < 0 => Null,
                    "effect" => super::super::fx::effect_value(effect.effect),
                    _ => return Err(unknown()),
                }
            }
            Weather(reference) => {
                let weather = self.logic.weather.resolve(reference);
                match field {
                    "isAdded" => Bool(weather.added),
                    "x" => Number(weather.x.into()),
                    "y" => Number(weather.y.into()),
                    "life" => Number(weather.life.into()),
                    "opacity" => Number(weather.opacity.into()),
                    "intensity" => Number(weather.intensity.into()),
                    "effectTimer" => Number(weather.effect_timer.into()),
                    "weather" if weather.weather < 0 => Null,
                    "weather" => match &weather.retired_definition {
                        Some(reference) => Self::resource_value(reference.clone()),
                        None => self.catalog_value(ContentType::Weather, weather.weather),
                    },
                    _ => return Err(unknown()),
                }
            }
            Fire(reference) => {
                let fire = world.fires.resolve(reference);
                match field {
                    "isAdded" => Bool(fire.added),
                    "x" => Number(fire.x.into()),
                    "y" => Number(fire.y.into()),
                    "time" => Number(fire.time.into()),
                    "lifetime" => Number(fire.lifetime.into()),
                    "tile" => fire.tile.clone().map_or(Null, Self::tile_value),
                    "puddleFlammability" => Number(fire.puddle_flammability.into()),
                    "damageTimer" => Number(fire.damage_timer.into()),
                    "spreadTimer" => Number(fire.spread_timer.into()),
                    "fireballTimer" => Number(fire.fireball_timer.into()),
                    "warmup" => Number(fire.warmup.into()),
                    "animation" => Number(fire.animation.into()),
                    _ => return Err(unknown()),
                }
            }
            Puddle(reference) => {
                let puddle = world.puddles.resolve(reference);
                match field {
                    "isAdded" => Bool(puddle.added),
                    "x" => Number(puddle.x.into()),
                    "y" => Number(puddle.y.into()),
                    "amount" => Number(puddle.amount.into()),
                    "accepting" => Number(puddle.accepting.into()),
                    "updateTime" => Number(puddle.update_time.into()),
                    "lastRipple" => Number(puddle.last_ripple.into()),
                    "effectTime" => Number(puddle.effect_time.into()),
                    "tile" => puddle.tile.clone().map_or(Null, Self::tile_value),
                    "liquid" if puddle.liquid < 0 => Null,
                    "liquid" => self.catalog_value(ContentType::Liquid, puddle.liquid),
                    _ => return Err(unknown()),
                }
            }
            WorldLabel(reference) => {
                let label = world.world_labels.resolve(reference);
                match field {
                    "isAdded" => Bool(label.added),
                    "x" => Number(label.x.into()),
                    "y" => Number(label.y.into()),
                    "text" => label.text.clone().map_or(Null, HostValue::String),
                    "fontSize" => Number(label.font_size.into()),
                    "z" => Number(label.z.into()),
                    "flags" => Number(label.flags.into()),
                    "duration" => Number(label.duration.into()),
                    _ => return Err(unknown()),
                }
            }
            Decal(reference) => {
                let decal = world.decals.resolve(reference);
                match field {
                    "isAdded" => Bool(decal.added),
                    "x" => Number(decal.x.into()),
                    "y" => Number(decal.y.into()),
                    "time" => Number(decal.timed.time.into()),
                    "lifetime" => Number(decal.timed.lifetime.into()),
                    "rotation" => Number(decal.rotation.into()),
                    _ => return Err(unknown()),
                }
            }
            LaunchCore(reference) => {
                let core = reference.borrow();
                match field {
                    "isAdded" => Bool(reference.is_added()),
                    "x" => Number(core.x.into()),
                    "y" => Number(core.y.into()),
                    "time" => Number(core.timed.time.into()),
                    "lifetime" => Number(core.timed.lifetime.into()),
                    "block" => core.block.as_ref().map_or(Null, Self::block_value),
                    _ => return Err(unknown()),
                }
            }
            LaunchPayload(reference) => {
                let payload = world.launch_payload_ref(reference);
                match field {
                    "isAdded" => Bool(payload.added),
                    "x" => Number(payload.x.into()),
                    "y" => Number(payload.y.into()),
                    "time" => Number(payload.time.into()),
                    "lifetime" => Number(payload.lifetime.into()),
                    "team" => Self::team_value(payload.team),
                    _ => return Err(unknown()),
                }
            }
            Unit(_) | Bullet(_) | Player(_) => unreachable!(),
        })
    }
}
