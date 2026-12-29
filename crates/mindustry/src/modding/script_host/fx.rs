// Source: core/src/mindustry/content/Fx.java
// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/mod/Scripts.java
//! The script realm and game share the same effect definitions, IDs and live entities.
use super::{
    EventObject, GameHost, HostError, HostHandle, HostReference, HostValue, bool_value, number_arg,
    number_value, renderer,
};
use crate::{
    EntityId,
    arc::{graphics::Color, math::Vec2},
    content::Fx,
    core::logic::effect_parent_with_data,
    ctype::ContentType,
    entities::{
        effect::{BlockEffectData, EffectData, EffectSpawn, EffectSystem, ItemEffectData},
        units::weapon_mount::WeaponEvent,
    },
};
use std::rc::Rc;

pub(super) fn effect_value(id: i32) -> HostValue {
    HostHandle::new("mindustry.entities.Effect", format!("fx:definition:{id}"))
        .retaining(HostReference::Effect(id))
}

pub(super) fn named(effects: &EffectSystem, name: &str) -> Result<HostValue, String> {
    effects
        .find(name)
        .map(|effect| effect_value(effect.id))
        .ok_or_else(|| format!("Unknown Effect '{name}'"))
}

fn effect_id(object: &HostHandle) -> Result<i32, HostError> {
    match &object.reference {
        Some(HostReference::Effect(id)) => Ok(*id),
        _ => Err(HostError::new("Expected Effect")),
    }
}

pub(super) fn effect_name(effects: &EffectSystem, value: &HostValue) -> Result<String, HostError> {
    let HostValue::Object(object) = value else {
        return Err(HostError::new("Expected Effect"));
    };
    Ok(effects.definitions[&effect_id(object)?].name.clone())
}

fn number(n: f32) -> HostValue {
    HostValue::Number(n.into())
}

impl GameHost<'_> {
    pub(super) fn fx_field(&self, object: &HostHandle, name: &str) -> Result<HostValue, HostError> {
        let effects = &self.logic.effects;
        match object.key() {
            "fx:Fx" => {
                return effects
                    .find(name)
                    .filter(|effect| effect.id < Fx::BUILTIN_COUNT)
                    .map(|effect| effect_value(effect.id))
                    .ok_or_else(|| HostError::new(format!("Unknown Fx field '{name}'")));
            }
            "fx:Effect" if name == "all" => return Ok(Self::handle("arc.struct.Seq", "fx:all")),
            "fx:all" if name == "size" => {
                return Ok(HostValue::Number(effects.definitions.len() as f64));
            }
            "fx:all" if name == "ordered" => return Ok(HostValue::Bool(true)),
            _ => {}
        }
        let effect = &effects.definitions[&effect_id(object)?];
        Ok(match name {
            "id" => HostValue::Number(effect.id.into()),
            "lifetime" => number(effect.lifetime),
            "clip" => number(effect.clip),
            "startDelay" => number(effect.start_delay),
            "baseRotation" => number(effect.base_rotation),
            "followParent" => HostValue::Bool(effect.follow_parent),
            "rotWithParent" => HostValue::Bool(effect.rot_with_parent),
            "layer" => number(effect.layer),
            "layerDuration" => number(effect.layer_duration),
            _ => return Err(HostError::new(format!("Unknown Effect field '{name}'"))),
        })
    }

    pub(super) fn set_fx_field(
        &mut self,
        object: &HostHandle,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        let effect = self
            .logic
            .effects
            .definitions
            .get_mut(&effect_id(object)?)
            .unwrap();
        match name {
            "lifetime" => effect.lifetime = number_value(value)? as f32,
            "clip" => effect.clip = number_value(value)? as f32,
            "startDelay" => effect.start_delay = number_value(value)? as f32,
            "baseRotation" => effect.base_rotation = number_value(value)? as f32,
            "followParent" => effect.follow_parent = bool_value(value)?,
            "rotWithParent" => effect.rot_with_parent = bool_value(value)?,
            "layer" => effect.layer = number_value(value)? as f32,
            "layerDuration" => effect.layer_duration = number_value(value)? as f32,
            _ => {
                return Err(HostError::new(format!(
                    "Effect field '{name}' is read-only"
                )));
            }
        }
        Ok(())
    }

    pub(super) fn fx_position(&self, value: &HostValue) -> Result<Vec2, HostError> {
        if let HostValue::Array(coords) = value {
            return Ok(Vec2::new(
                number_arg(coords, 0)? as f32,
                number_arg(coords, 1)? as f32,
            ));
        }
        let HostValue::Object(object) = value else {
            return Err(HostError::new("Expected Position"));
        };
        let logic = &*self.logic;
        Ok(match &object.reference {
            Some(HostReference::Unit(reference)) => {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                Vec2::new(unit.x, unit.y)
            }
            Some(HostReference::Building(reference)) => {
                let build = logic
                    .world
                    .resolve_building_ref(&logic.units, reference, None);
                Vec2::new(build.x, build.y)
            }
            Some(HostReference::Player(reference)) => {
                let player = logic.players.resolve_handle(reference);
                Vec2::new(player.x, player.y)
            }
            Some(HostReference::Tile(reference)) => {
                let tile = logic.world.resolve_tile(reference);
                Vec2::new(tile.worldx(), tile.worldy())
            }
            Some(HostReference::EventObject(EventObject::Bullet(reference))) => {
                let bullet = logic.combat.captured_bullet_ref(reference);
                Vec2::new(bullet.x, bullet.y)
            }
            Some(HostReference::EventObject(EventObject::Position(position))) => *position.borrow(),
            Some(HostReference::Entity(entity)) => Vec2::new(
                number_value(self.grouped_field(entity, "x")?)? as f32,
                number_value(self.grouped_field(entity, "y")?)? as f32,
            ),
            _ => return Err(HostError::new("Expected Position")),
        })
    }

    fn fx_data(
        &self,
        value: &HostValue,
    ) -> Result<(Option<EffectData>, Option<EntityId>), HostError> {
        let mut parent = None;
        let data: EffectData = match value {
            HostValue::Null | HostValue::Undefined => return Ok((None, None)),
            HostValue::Number(value) => Rc::new(*value as f32),
            HostValue::Array(values) if matches!(values.first(), Some(HostValue::Number(_))) => {
                Rc::new(self.fx_position(value)?)
            }
            HostValue::Array(values) => Rc::new(
                values
                    .iter()
                    .map(|v| self.fx_position(v))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            HostValue::Object(object) => match &object.reference {
                Some(HostReference::Unit(reference)) => {
                    parent = Some(reference.id());
                    Rc::new(reference.clone())
                }
                Some(HostReference::Building(reference)) => {
                    parent = Some(reference.id());
                    Rc::new(reference.clone())
                }
                Some(HostReference::EventObject(EventObject::Bullet(bullet))) => {
                    parent = Some(bullet.id());
                    Rc::new(self.fx_position(value)?)
                }
                Some(
                    HostReference::Player(_)
                    | HostReference::Tile(_)
                    | HostReference::Entity(_)
                    | HostReference::EventObject(EventObject::Position(_)),
                ) => Rc::new(self.fx_position(value)?),
                Some(HostReference::Drawing(renderer::DrawObject::Region(region))) => {
                    Rc::new(region.clone())
                }
                Some(HostReference::Block(block)) => Rc::new(BlockEffectData {
                    block: block.clone(),
                }),
                _ if object.key().starts_with("content:") => {
                    let (kind, id) = Self::parse_content(object)?;
                    match kind {
                        ContentType::Item => Rc::new(ItemEffectData { item: id }),
                        ContentType::Unit => Rc::new(self.logic.units.unit_type_ref(id)),
                        _ => Rc::new(value.clone()),
                    }
                }
                _ => Rc::new(value.clone()),
            },
            _ => Rc::new(value.clone()),
        };
        Ok((Some(data), parent))
    }

    fn fx_at(&mut self, id: i32, args: &[HostValue]) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, Object};
        let mut color = Color::WHITE;
        let mut rotation = 0.0;
        let mut data = &Null;
        let point = match args {
            [Number(x), Number(y), rest @ ..] => {
                match rest {
                    [] => {}
                    [c] if matches!(c, Object(h) if h.class() == "arc.graphics.Color") => {
                        color = renderer::color(&self.resolve_color_arg(c.clone())?)?;
                    }
                    [Number(r)] => rotation = *r as f32,
                    [Number(r), c, other @ ..]
                        if other.len() <= 1
                            && matches!(c, Object(h) if h.class() == "arc.graphics.Color") =>
                    {
                        rotation = *r as f32;
                        color = renderer::color(&self.resolve_color_arg(c.clone())?)?;
                        if let [v] = other {
                            data = v;
                        }
                    }
                    [Number(r), v] => {
                        rotation = *r as f32;
                        data = v;
                    }
                    _ => return Err(HostError::new("Invalid Effect.at coordinates")),
                }
                Vec2::new(*x as f32, *y as f32)
            }
            [position] => self.fx_position(position)?,
            [position, Bool(parentize)] => {
                if *parentize {
                    data = position;
                }
                self.fx_position(position)?
            }
            [position, Number(r)] => {
                rotation = *r as f32;
                self.fx_position(position)?
            }
            _ => return Err(HostError::new("Invalid Effect.at parameters")),
        };
        if self.headless
            || !self.settings.get_bool_or("effects", true)
            || self.logic.effects.definitions[&id].is_none
        {
            return Ok(HostValue::Undefined);
        }
        let camera = self.graphics_view()?.0;
        let (data, parent) = self.fx_data(data)?;
        let logic = &mut *self.logic;
        logic.effects.create(
            EffectSpawn {
                effect: id,
                x: point.x,
                y: point.y,
                rotation,
                color,
                data: data.clone(),
                parent,
            },
            camera,
            false,
            true,
            &logic.world.timers,
            |parent| {
                effect_parent_with_data(
                    &logic.world,
                    &logic.units,
                    &logic.combat,
                    parent,
                    data.as_ref(),
                )
            },
        );
        Ok(HostValue::Undefined)
    }

    pub(super) fn fx_method(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, Object, Undefined};
        match object.key() {
            "fx:all" => {
                let effects = &self.logic.effects.definitions;
                let key = match (name, args) {
                    ("isEmpty", []) => return Ok(Bool(effects.is_empty())),
                    ("any", []) => return Ok(Bool(!effects.is_empty())),
                    ("toArray", []) => {
                        return Ok(HostValue::Array(
                            effects.keys().copied().map(effect_value).collect(),
                        ));
                    }
                    ("first", []) => effects.keys().next(),
                    ("peek", []) => effects.keys().next_back(),
                    ("get", [Number(index)]) => effects.keys().nth(*index as i32 as usize),
                    _ => return Err(HostError::new(format!("Unknown Seq method '{name}'"))),
                };
                return key
                    .copied()
                    .map(effect_value)
                    .ok_or_else(|| HostError::new("Effect index out of bounds"));
            }
            "fx:Effect" => {
                match (name, args) {
                    ("get", [Number(id)]) => {
                        return Ok(self
                            .logic
                            .effects
                            .get(*id as i32)
                            .map_or(Null, |effect| effect_value(effect.id)));
                    }
                    ("shockwaveDust", [Number(x), Number(y), Number(radius), density @ ..]) => {
                        let density = match density {
                            [] => 1.0,
                            [Number(n)] => *n as f32,
                            _ => return Err(HostError::new("Expected shockwave dust density")),
                        };
                        crate::entities::effect::Effect::shockwave_dust(
                            &self.logic.world,
                            *x as f32,
                            *y as f32,
                            *radius as f32,
                            density,
                        );
                    }
                    ("shake", [Number(intensity), Number(duration), position @ ..]) => {
                        let point = match position {
                            [v] => self.fx_position(v)?,
                            [Number(x), Number(y)] => Vec2::new(*x as f32, *y as f32),
                            _ => return Err(HostError::new("Expected shake position")),
                        };
                        if !self.headless {
                            self.logic.units.weapon_events.push(WeaponEvent::Shake {
                                intensity: *intensity as f32,
                                duration: *duration as f32,
                                x: point.x,
                                y: point.y,
                            });
                        }
                    }
                    ("floorDust", [Number(x), Number(y), Number(size)]) => {
                        let id = self.logic.effects.find("unitLand").unwrap().id;
                        self.fx_floor_dust(id, *x, *y, *size)?;
                    }
                    ("floorDustAngle", [Object(effect), Number(x), Number(y), Number(angle)]) => {
                        self.fx_floor_dust(effect_id(effect)?, *x, *y, *angle)?;
                    }
                    _ => return Err(HostError::new(format!("Unknown Effect method '{name}'"))),
                }
                return Ok(Undefined);
            }
            _ => {}
        }
        let id = effect_id(object)?;
        Ok(match (name, args) {
            ("at" | "create", _) => self.fx_at(id, args)?,
            ("shouldCreate", []) => Bool(
                !self.headless
                    && !self.logic.effects.definitions[&id].is_none
                    && self.settings.get_bool_or("effects", true),
            ),
            ("init", []) => {
                self.logic.effects.definitions.get_mut(&id).unwrap().init();
                Undefined
            }
            ("wrap", [color, more @ ..]) => {
                let color = renderer::color(&self.resolve_color_arg(color.clone())?)?;
                let rotation = match more {
                    [] => 0.0,
                    [Number(value)] => *value as f32,
                    _ => return Err(HostError::new("Expected wrap rotation")),
                };
                let system = &mut self.logic.effects;
                let name = format!("script:wrap:{}", system.definitions.len());
                effect_value(system.register_wrap(name, id, color, rotation))
            }
            (
                "startDelay" | "baseRotation" | "followParent" | "rotWithParent" | "layer",
                [value],
            ) => {
                self.set_fx_field(object, name, value.clone())?;
                Object(object.clone())
            }
            ("layer", [layer, duration]) => {
                self.set_fx_field(object, "layer", layer.clone())?;
                self.set_fx_field(object, "layerDuration", duration.clone())?;
                Object(object.clone())
            }
            _ => return Err(HostError::new(format!("Unknown Effect method '{name}'"))),
        })
    }

    fn fx_floor_dust(&mut self, id: i32, x: f64, y: f64, angle: f64) -> Result<(), HostError> {
        let world = &self.logic.world;
        if let Some(tile) = world.tile_world(x as f32, y as f32) {
            let color = crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor);
            self.fx_at(
                id,
                &[
                    HostValue::Number(x),
                    HostValue::Number(y),
                    HostValue::Number(angle),
                    renderer::color_value(color),
                ],
            )?;
        }
        Ok(())
    }
}
