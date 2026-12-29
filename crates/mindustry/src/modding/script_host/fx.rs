// Source: core/src/mindustry/content/Fx.java
// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/entities/comp/EffectStateComp.java
// Source: core/src/mindustry/entities/LegDestroyData.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
// Source: core/src/mindustry/mod/Scripts.java
//! The script realm and game share the same effect definitions, IDs and live entities.
use super::{
    EventObject, GameHost, HostError, HostEventHub, HostHandle, HostReference, HostValue,
    bool_value, call_global, into_js, number_arg, number_value, renderer, with_runtime,
};
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Rect, Vec2},
    },
    content::Fx,
    core::logic::effect_parent_with_data,
    ctype::ContentType,
    entities::{
        abilities::{AbilityHealthRef, ShieldEffectData},
        damage_suppression::SuppressionSource,
        decals::Decals,
        effect::{
            BlockEffectData, Effect, EffectContainer, EffectData, EffectSpawn, EffectSystem,
            ItemEffectData, LegDestroyData, PayloadDepositData, PayloadEffectContent,
        },
        entity_pool::EntityHandle,
        units::weapon_mount::WeaponEvent,
    },
    graphics::{
        DrawList, TextureRegion, Trail,
        light_renderer::{LightRenderer, Lighting},
    },
    world::blocks::payloads::payload_mass_driver::{PayloadDriverReference, PayloadMassDriverData},
};
use boa_engine::{Context, JsResult, JsValue};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};

/// The native renderer runs with World and Units borrowed by EffectContainer.
/// The draw group consumes this call immediately after draw_ref releases those
/// borrows, before it advances to the next entity.
#[derive(Default)]
pub(super) struct ScriptEffects {
    pending: RefCell<Option<RenderCall>>,
    released: RefCell<Vec<u64>>,
}

struct RenderCall {
    callback: u64,
    id: EntityId,
    time: f32,
    lifetime: f32,
    rotation: f32,
    x: f32,
    y: f32,
    data: Option<EffectData>,
}

/// Definitions and delayed/live effect data retain a callback in their own
/// realm, not a borrowed GameHost, Context or World.
struct Callback {
    id: u64,
    owner: Weak<ScriptEffects>,
}

impl Callback {
    fn new(hub: &HostEventHub, id: u64) -> Self {
        Self {
            id,
            owner: Rc::downgrade(&hub.effects),
        }
    }
}

impl Drop for Callback {
    fn drop(&mut self) {
        if let Some(owner) = self.owner.upgrade() {
            owner.released.borrow_mut().push(self.id);
        }
    }
}

fn render_script(e: &mut EffectContainer, _: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let callback = e.definition_data::<Callback>().unwrap();
    if let Some(owner) = callback.owner.upgrade() {
        owner.pending.replace(Some(RenderCall {
            callback: callback.id,
            id: e.id,
            time: e.time,
            lifetime: e.lifetime,
            rotation: e.rotation,
            x: e.x,
            y: e.y,
            data: e.data.clone(),
        }));
    }
}

fn is_script_effect(effect: &Effect) -> bool {
    effect.definition_data.as_ref().is_some_and(|def| {
        def.is::<Callback>() || def.downcast_ref::<Effect>().is_some_and(is_script_effect)
    })
}

impl HostEventHub {
    pub(in crate::modding) fn has_pending_effect(&self) -> bool {
        self.effects.pending.borrow().is_some()
    }

    pub(in crate::modding) fn release_effect_callbacks(
        &self,
        context: &mut Context,
    ) -> JsResult<()> {
        for id in self.effects.released.take() {
            call_global(
                context,
                "__releaseHostCallback",
                &[JsValue::from(id as f64)],
            )?;
        }
        Ok(())
    }
}

fn region_value(region: &TextureRegion) -> HostValue {
    HostHandle::new(
        "arc.graphics.g2d.TextureRegion",
        format!("graphics:region:{:?}", region.identity),
    )
    .retaining(HostReference::Drawing(renderer::DrawObject::Region(
        region.clone(),
    )))
}

fn position_value(position: &Vec2) -> HostValue {
    EventObject::position(&Rc::new(RefCell::new(*position)))
}

fn data_handle(class: &str, data: &EffectData) -> HostValue {
    HostHandle::new(class, format!("fx:data:{class}:{:p}", Rc::as_ptr(data)))
        .retaining(HostReference::EffectData(data.clone()))
}

const DRIVER_DATA: &str = "mindustry.world.blocks.payloads.PayloadMassDriver.PayloadMassDriverData";
const UNIT_PAYLOAD: &str = "mindustry.world.blocks.payloads.UnitPayload";
const BUILD_PAYLOAD: &str = "mindustry.world.blocks.payloads.BuildPayload";

fn data_field(class: &str, data: &EffectData, name: &str) -> Result<HostValue, HostError> {
    let unknown = || HostError::new(format!("Unknown {class} field '{name}'"));
    Ok(if let Some(leg) = data.downcast_ref::<LegDestroyData>() {
        match name {
            "a" => position_value(&leg.a),
            "b" => position_value(&leg.b),
            "region" => region_value(&leg.region),
            _ => return Err(unknown()),
        }
    } else if let Some(deposit) = data.downcast_ref::<PayloadDepositData>() {
        match name {
            "target" => position_value(&deposit.target),
            "item" => match &deposit.item {
                PayloadEffectContent::Block(block) => GameHost::block_value(block),
                PayloadEffectContent::UnitType(unit) => {
                    GameHost::content(ContentType::Unit, unit.unlockable.mappable.content.id)
                }
            },
            _ => return Err(unknown()),
        }
    } else if let Some(driver) = data.downcast_ref::<PayloadMassDriverData>() {
        match (class, name, &driver.payload) {
            (UNIT_PAYLOAD, "unit", PayloadDriverReference::Unit(unit)) => {
                GameHost::unit_value(unit)
            }
            (BUILD_PAYLOAD, "build", PayloadDriverReference::Build(build)) => {
                GameHost::building_value(build)
            }
            (DRIVER_DATA, "x", _) => number(driver.x),
            (DRIVER_DATA, "y", _) => number(driver.y),
            (DRIVER_DATA, "ox", _) => number(driver.ox),
            (DRIVER_DATA, "oy", _) => number(driver.oy),
            (DRIVER_DATA, "payload", PayloadDriverReference::Unit(_)) => {
                data_handle(UNIT_PAYLOAD, data)
            }
            (DRIVER_DATA, "payload", PayloadDriverReference::Build(_)) => {
                data_handle(BUILD_PAYLOAD, data)
            }
            _ => return Err(unknown()),
        }
    } else if let Some(rect) = data.downcast_ref::<Rect>() {
        match name {
            "x" => number(rect.x),
            "y" => number(rect.y),
            "width" => number(rect.width),
            "height" => number(rect.height),
            _ => return Err(unknown()),
        }
    } else if let Some(ShieldEffectData::ForceField { sides, rotation }) =
        data.downcast_ref::<ShieldEffectData>()
    {
        match name {
            "sides" => HostValue::Number((*sides).into()),
            "rotation" => number(*rotation),
            _ => return Err(unknown()),
        }
    } else if let Some(trail) = data.downcast_ref::<RefCell<Trail>>() {
        match name {
            "length" => HostValue::Number(trail.borrow().length.into()),
            _ => return Err(unknown()),
        }
    } else {
        return Err(unknown());
    })
}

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
    pub(super) fn effect_data_value(
        &self,
        data: Option<&EffectData>,
    ) -> Result<HostValue, HostError> {
        let Some(data) = data else {
            return Ok(HostValue::Null);
        };
        Ok(if let Some(callback) = data.downcast_ref::<Callback>() {
            if !callback
                .owner
                .ptr_eq(&Rc::downgrade(&self.event_hub.effects))
            {
                return Err(HostError::new(
                    "Effect data belongs to another script realm",
                ));
            }
            HostValue::EffectValue(callback.id)
        } else if let Some(value) = data.downcast_ref::<HostValue>() {
            value.clone()
        } else if let Some(unit) = data.downcast_ref::<crate::entities::UnitRef>() {
            Self::unit_value(unit)
        } else if let Some(building) = data.downcast_ref::<crate::world::BuildingRef>() {
            Self::building_value(building)
        } else if let Some(block) = data.downcast_ref::<BlockEffectData>() {
            Self::block_value(&block.block)
        } else if let Some(item) = data.downcast_ref::<ItemEffectData>() {
            self.catalog_value(ContentType::Item, item.item)
        } else if let Some(unit) = data.downcast_ref::<std::sync::Arc<crate::type_::UnitType>>() {
            Self::content(ContentType::Unit, unit.unlockable.mappable.content.id)
        } else if let Some(position) = data.downcast_ref::<Vec2>() {
            position_value(position)
        } else if let Some(positions) = data.downcast_ref::<Vec<Vec2>>() {
            HostValue::Array(positions.iter().map(position_value).collect())
        } else if let Some(region) = data.downcast_ref::<TextureRegion>() {
            region_value(region)
        } else if let Some(value) = data.downcast_ref::<f32>() {
            number(*value)
        } else if let Some(value) = data.downcast_ref::<i32>() {
            HostValue::Number((*value).into())
        } else if let Some(value) = data.downcast_ref::<crate::logic::LogicObject>() {
            Self::script_value(Some(value))?
        } else if let Some(source) = data.downcast_ref::<SuppressionSource>() {
            match source {
                SuppressionSource::None => HostValue::Null,
                SuppressionSource::Position(position) => position_value(position),
                SuppressionSource::Unit(unit) => Self::unit_value(unit),
            }
        } else if let Some(shield) = data.downcast_ref::<ShieldEffectData>() {
            match shield {
                ShieldEffectData::Unit(unit)
                | ShieldEffectData::Target(AbilityHealthRef::Unit(unit)) => Self::unit_value(unit),
                ShieldEffectData::Target(AbilityHealthRef::Building(building)) => {
                    Self::building_value(building)
                }
                ShieldEffectData::Block(block) => Self::block_value(block),
                ShieldEffectData::Integer(value) => HostValue::Number((*value).into()),
                ShieldEffectData::ForceField { .. } => {
                    data_handle("mindustry.entities.abilities.ForceFieldAbility", data)
                }
            }
        } else if data.is::<LegDestroyData>() {
            data_handle("mindustry.entities.LegDestroyData", data)
        } else if data.is::<PayloadDepositData>() {
            data_handle("mindustry.world.blocks.units.UnitAssembler.YeetData", data)
        } else if data.is::<PayloadMassDriverData>() {
            data_handle(DRIVER_DATA, data)
        } else if data.is::<RefCell<Trail>>() {
            data_handle("mindustry.graphics.Trail", data)
        } else if data.is::<Rect>() {
            data_handle("arc.math.geom.Rect", data)
        } else {
            return Err(HostError::new("Unbound native Effect.data type"));
        })
    }

    pub(in crate::modding) fn draw_script_effect(
        &mut self,
        context: &mut Context,
        reference: &EntityHandle,
    ) -> JsResult<()> {
        let call = self.event_hub.effects.pending.take().unwrap();
        let color = self.logic.effects.resolve(reference).color.clone();
        let data = self.effect_data_value(call.data.as_ref())?;
        let lifetime = with_runtime(self, || {
            let color = into_js(renderer::color_handle(color), context)?;
            let data = into_js(data, context)?;
            call_global(
                context,
                "__dispatchEffect",
                &[
                    JsValue::from(call.callback as f64),
                    JsValue::from(call.id),
                    color,
                    JsValue::from(call.time as f64),
                    JsValue::from(call.lifetime as f64),
                    JsValue::from(call.rotation as f64),
                    JsValue::from(call.x as f64),
                    JsValue::from(call.y as f64),
                    data,
                ],
            )?
            .to_number(context)
        })?;
        let state = self.logic.effects.states.get_mut(reference).unwrap();
        state.timed.lifetime = lifetime as f32;
        Ok(())
    }

    pub(super) fn fx_field(&self, object: &HostHandle, name: &str) -> Result<HostValue, HostError> {
        if let Some(HostReference::EffectData(data)) = &object.reference {
            return data_field(object.class(), data, name);
        }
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
            "__script" => HostValue::Bool(is_script_effect(effect)),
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
        script: bool,
    ) -> Result<(Option<EffectData>, Option<EntityId>), HostError> {
        let mut parent = None;
        let data: EffectData = match value {
            HostValue::Null | HostValue::Undefined => return Ok((None, None)),
            HostValue::Number(_) if script => Rc::new(value.clone()),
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
                    if script {
                        Rc::new(value.clone())
                    } else {
                        Rc::new(self.fx_position(value)?)
                    }
                }
                _ if script => Rc::new(value.clone()),
                Some(HostReference::EffectData(data)) => data.clone(),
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
        // Root arbitrary JS data for the same lifetime as the actual spawn,
        // including a delayed add. Clipped and disabled calls release it too.
        let retained = match args.last() {
            Some(HostValue::Callback(callback)) => {
                Some(Rc::new(Callback::new(&self.event_hub, *callback)) as EffectData)
            }
            _ => None,
        };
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
        let (data, parent) = match retained {
            Some(data) => (Some(data), None),
            None => self.fx_data(data, is_script_effect(&self.logic.effects.definitions[&id]))?,
        };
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
                    ("new", [Number(life), Number(clip), HostValue::Callback(renderer)]) => {
                        let system = &mut self.logic.effects;
                        let mut effect = Effect::new(
                            format!("script:effect:{}", system.definitions.len()),
                            *life as f32,
                            *clip as f32,
                            render_script,
                        );
                        effect.definition_data =
                            Some(Rc::new(Callback::new(&self.event_hub, *renderer)));
                        return Ok(effect_value(system.register(effect)));
                    }
                    ("get", [Number(id)]) => {
                        return Ok(self
                            .logic
                            .effects
                            .get(*id as i32)
                            .map_or(Null, |effect| effect_value(effect.id)));
                    }
                    ("decal", [region, Number(x), Number(y), Number(rotation), style @ ..]) => {
                        if self.headless || matches!(region, Null) {
                            return Ok(Undefined);
                        }
                        let Object(HostHandle {
                            reference:
                                Some(HostReference::Drawing(renderer::DrawObject::Region(region))),
                            ..
                        }) = region
                        else {
                            return Err(HostError::new("Expected TextureRegion"));
                        };
                        let (lifetime, color) = match style {
                            [] => (3600.0, crate::graphics::Pal::RUBBLE),
                            [Number(life), color] => (
                                *life as f32,
                                renderer::color(&self.resolve_color_arg(color.clone())?)?,
                            ),
                            _ => return Err(HostError::new("Expected decal lifetime and color")),
                        };
                        Decals::decal(
                            &mut self.logic.world,
                            self.event_hub.atlas().as_ref(),
                            false,
                            Some(region.clone()),
                            *x as f32,
                            *y as f32,
                            *rotation as f32,
                            lifetime,
                            color,
                        );
                    }
                    ("scorch" | "rubble", [Number(x), Number(y), Number(size)]) => {
                        if self.headless {
                            return Ok(Undefined);
                        }
                        let atlas = self.event_hub.atlas();
                        let world = &mut self.logic.world;
                        let (x, y, size) = (*x as f32, *y as f32, *size as i32);
                        if name == "scorch" {
                            Effect::scorch(world, atlas.as_ref(), false, x, y, size);
                        } else {
                            Effect::rubble(world, atlas.as_ref(), false, x, y, size);
                        }
                    }
                    ("shockwaveDust", [Number(x), Number(y), Number(radius), density @ ..]) => {
                        let density = match density {
                            [] => 1.0,
                            [Number(n)] => *n as f32,
                            _ => return Err(HostError::new("Expected shockwave dust density")),
                        };
                        Effect::shockwave_dust(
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
