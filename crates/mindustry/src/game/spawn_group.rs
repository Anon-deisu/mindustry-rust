// Source: core/src/mindustry/game/SpawnGroup.java
use crate::{
    TeamId, TilePosition, content::{ContentRegistry, UnitTypes}, ctype::{ContentRef, ContentType}, type_::{ItemStackRef, StatusEffectRef},
};
use serde_json::{Map, Value};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug)]
pub struct SpawnGroup {
    /// The original nullable UnitType field. A copied group owns a new field slot.
    pub unit_type: RefCell<Option<ContentRef>>,
    pub end: i32,
    pub begin: i32,
    pub spacing: i32,
    pub max: i32,
    pub unit_scaling: f32,
    pub shields: f32,
    pub shield_scaling: f32,
    pub unit_amount: i32,
    pub spawn: TilePosition,
    /// SpawnGroup.copy is shallow: the optional original Seq remains shared.
    pub payloads: Option<Rc<RefCell<Vec<Option<ContentRef>>>>>,
    pub effect: Option<StatusEffectRef>,
    pub items: Option<ItemStackRef>,
    pub team: Option<TeamId>,
}

impl SpawnGroup {
    pub const NEVER: i32 = i32::MAX;
    pub fn new(unit_type: Option<ContentRef>) -> Self {
        Self {
            unit_type: RefCell::new(unit_type),
            end: Self::NEVER,
            begin: 0,
            spacing: 1,
            max: 40,
            unit_scaling: Self::NEVER as f32,
            shields: 0.0,
            shield_scaling: 0.0,
            unit_amount: 1,
            spawn: -1,
            payloads: None,
            effect: None,
            items: None,
            team: None,
        }
    }
    pub fn unit_type_ref(&self) -> Option<ContentRef> {
        self.unit_type.borrow().clone()
    }
    pub fn set_unit_type(&self, unit_type: Option<ContentRef>) {
        self.unit_type.replace(unit_type);
    }
    pub fn can_spawn(&self, position: TilePosition) -> bool {
        self.spawn == -1 || self.spawn == position
    }
    pub fn get_spawned(&mut self, wave: i32) -> i32 {
        if self.spacing == 0 {
            self.spacing = 1;
        }
        let elapsed = wave.wrapping_sub(self.begin);
        if wave < self.begin || wave > self.end || elapsed.wrapping_rem(self.spacing) != 0 {
            return 0;
        }
        self.unit_amount
            .wrapping_add((elapsed.wrapping_div(self.spacing) as f32 / self.unit_scaling) as i32)
            .min(self.max)
    }
    pub fn get_shield(&self, wave: i32) -> f32 {
        let value = self.shields + self.shield_scaling * wave.wrapping_sub(self.begin) as f32;
        if value.is_nan() {
            value
        } else {
            value.max(0.0)
        }
    }
    pub fn to_json(&self, registry: &ContentRegistry) -> Result<Value, String> {
        // SpawnGroup.write mutates the original field, not only the serialized value.
        if self.unit_type.borrow().is_none() {
            self.set_unit_type(Some(registry.unit_builtin_reference(UnitTypes::DAGGER)));
        }
        let unit_type = self.unit_type_ref().unwrap();
        let mut out = Map::new();
        out.insert("type".into(), registry.unit_name(&unit_type).into());
        for (name, value, default) in [
            ("begin", self.begin, 0),
            ("end", self.end, Self::NEVER),
            ("spacing", self.spacing, 1),
            ("max", self.max, 40),
            ("amount", self.unit_amount, 1),
            ("spawn", self.spawn, -1),
        ] {
            if value != default {
                out.insert(name.into(), value.into());
            }
        }
        for (name, value, default) in [
            ("scaling", self.unit_scaling, Self::NEVER as f32),
            ("shields", self.shields, 0.0),
            ("shieldScaling", self.shield_scaling, 0.0),
        ] {
            if value != default {
                // A zero per-wave increment gives scaling = 1 / 0. Arc reads
                // Infinity through JsonValue.asFloat, while JSON numbers cannot hold it.
                let encoded = if value.is_finite() {
                    Value::from(value)
                } else if value.is_nan() {
                    Value::String("NaN".into())
                } else if value.is_sign_positive() {
                    Value::String("Infinity".into())
                } else {
                    Value::String("-Infinity".into())
                };
                out.insert(name.into(), encoded);
            }
        }
        if let Some(effect) = &self.effect {
            out.insert("effect".into(), effect.declared_name().into());
        }
        if let Some(payloads) = &self.payloads {
            let payloads = payloads.borrow();
            if !payloads.is_empty() {
                out.insert(
                    "payloads".into(),
                    Value::Array(
                        payloads
                            .iter()
                            .map(|reference| Value::from(registry.unit_name(reference.as_ref().unwrap())))
                            .collect(),
                    ),
                );
            }
        }
        if let Some(items) = &self.items {
            if items.amount() > 0 {
                out.insert("items".into(), items.to_json());
            }
        }
        if let Some(team) = self.team {
            out.insert("team".into(), team.into());
        }
        Ok(Value::Object(out))
    }

    /// `resolve_unit` applies LegacyIO aliases and the internal-unit filter.
    pub fn from_json_with_units(
        value: &Value,
        registry: &ContentRegistry,
        mut resolve_unit: impl FnMut(&str) -> Option<ContentRef>,
    ) -> Result<Self, String> {
        let object = value.as_object().ok_or("SpawnGroup must be an object")?;
        // JsonValue.getString(name, default) uses its default for null/non-values.
        let unit_name = match object.get("type") {
            Some(Value::String(name)) => name.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Bool(value)) => value.to_string(),
            None | Some(Value::Null | Value::Array(_) | Value::Object(_)) => "dagger".into(),
        };
        let unit_type = resolve_unit(&unit_name).unwrap_or_else(|| {
            registry.unit_builtin_reference(UnitTypes::DAGGER)
        });
        let mut out = Self::new(Some(unit_type));
        out.begin = read(object, "begin", 0)?;
        out.end = read(object, "end", Self::NEVER)?;
        out.spacing = read(object, "spacing", 1)?;
        out.max = read(object, "max", 40)?;
        let read_float = |name: &str, default: f32| -> Result<f32, String> {
            match object.get(name) {
                None | Some(Value::Null | Value::Array(_) | Value::Object(_)) => Ok(default),
                Some(Value::String(text)) => text.trim().parse::<f32>().map_err(|e| e.to_string()),
                Some(Value::Number(number)) => Ok(number.as_f64().unwrap() as f32),
                Some(Value::Bool(value)) => Ok(if *value { 1.0 } else { 0.0 }),
            }
        };
        out.unit_scaling = read_float("scaling", Self::NEVER as f32)?;
        out.shields = read_float("shields", 0.0)?;
        out.shield_scaling = read_float("shieldScaling", 0.0)?;
        out.unit_amount = read(object, "amount", 1)?;
        out.spawn = read(object, "spawn", -1)?;
        if let Some(payloads) = object.get("payloads") {
            let names = payloads.as_array().ok_or("SpawnGroup payloads must be an array")?
                .iter().map(|value| match value {
                    Value::Null => Ok(None),
                    Value::String(name) => Ok(Some(name.clone())),
                    Value::Number(number) => Ok(Some(number.to_string())),
                    Value::Bool(value) => Ok(Some(value.to_string())),
                    Value::Array(_) | Value::Object(_) => Err("SpawnGroup payload entry is not a String"),
                }).collect::<Result<Vec<_>, _>>()?;
            out.payloads = Some(Rc::new(RefCell::new(
                names
                    .iter()
                    .filter_map(|name| name.as_deref())
                    .filter_map(|name| registry.id(ContentType::Unit, name))
                    .map(|id| Some(registry.unit_reference(id)))
                    .collect(),
            )));
        }
        if let Some(items) = object.get("items") {
            out.items = Some(ItemStackRef::from_json(items, registry)?);
        }
        if let Some(team) = object.get("team") {
            let id: i32 = serde_json::from_value(team.clone()).map_err(|e| e.to_string())?;
            out.team = Some(id as u8);
        }
        out.effect = match object.get("effect") {
            Some(Value::Number(number)) if number.as_i64() == Some(8) => {
                Some(registry.status_builtin_reference(crate::content::StatusEffects::BOSS))
            }
            Some(Value::String(name)) => registry.id(ContentType::Status, name)
                .map(|id| registry.status_reference(id)),
            _ => registry.id(ContentType::Status, "none")
                .map(|id| registry.status_reference(id)),
        };
        Ok(out)
    }
    /// Source: io/versions/LegacyIO.java unitMap and SpawnGroup.read internal-unit filter.
    pub fn from_json_runtime(value: &Value, registry: &ContentRegistry, units: &crate::entities::UnitWorld) -> Result<Self, String> {
        Self::from_json(value, registry, &|reference| units.resolve_unit_type(reference).internal)
    }
    pub fn from_json(
        value: &Value,
        registry: &ContentRegistry,
        unit_internal: &dyn Fn(&ContentRef) -> bool,
    ) -> Result<Self, String> {
        Self::from_json_with_units(value, registry, |name| {
            let name = match name {
                "titan" => "mace", "chaos-array" => "scepter", "eradicator" => "reign",
                "eruptor" => "atrax", "wraith" => "flare", "ghoul" => "horizon",
                "revenant" => "zenith", "lich" => "antumbra", "reaper" => "eclipse",
                "draug" => "mono", "phantom" | "spirit" => "poly", name => name,
            };
            registry.id(ContentType::Unit, name)
                .map(|id| registry.unit_reference(id))
                .filter(|reference| !unit_internal(reference))
        })
    }
}

/// One original SpawnGroup allocation. Cloning a reference does not copy its fields.
#[derive(Clone, Debug)]
pub struct SpawnGroupRef(Rc<RefCell<SpawnGroup>>);
impl SpawnGroupRef {
    pub fn new(group: SpawnGroup) -> Self { Self(Rc::new(RefCell::new(group))) }
    pub fn borrow(&self) -> std::cell::Ref<'_, SpawnGroup> { self.0.borrow() }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, SpawnGroup> { self.0.borrow_mut() }
    /// SpawnGroup.copy creates a new receiver and shallow-copies object-valued fields.
    pub fn copy(&self) -> Self { Self::new(self.borrow().clone()) }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn unit_type_ref(&self) -> Option<ContentRef> { self.borrow().unit_type_ref() }
    pub fn set_unit_type(&self, value: Option<ContentRef>) { self.borrow().set_unit_type(value); }
    pub fn get_spawned(&self, wave: i32) -> i32 { self.borrow_mut().get_spawned(wave) }
    pub fn get_shield(&self, wave: i32) -> f32 { self.borrow().get_shield(wave) }
    pub fn can_spawn(&self, position: TilePosition) -> bool { self.borrow().can_spawn(position) }
    pub fn to_json(&self, registry: &ContentRegistry) -> Result<Value, String> {
        self.borrow().to_json(registry)
    }
    pub fn create_unit(
        &self,
        units: &mut crate::entities::unit_world::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        wave: i32,
        context: &mut crate::entities::unit_creation::UnitCreateContext<'_, '_, '_>,
        customize: &mut dyn FnMut(
            &mut crate::entities::unit_world::UnitWorld,
            &mut crate::entities::CombatWorld,
            &crate::entities::UnitRef,
            &mut crate::entities::unit_creation::UnitCreateContext<'_, '_, '_>,
        ) -> std::io::Result<()>,
    ) -> std::io::Result<crate::EntityId> {
        create_from(
            self,
            units,
            combat,
            team,
            x,
            y,
            rotation,
            wave,
            context,
            customize,
        )
    }
}
impl PartialEq for SpawnGroupRef {
    fn eq(&self, other: &Self) -> bool { self.ptr_eq(other) }
}
impl Eq for SpawnGroupRef {}

fn create_from(
    source: &SpawnGroupRef,
    units: &mut crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    team: TeamId,
    x: f32,
    y: f32,
    rotation: f32,
    wave: i32,
    context: &mut crate::entities::unit_creation::UnitCreateContext<'_, '_, '_>,
    customize: &mut dyn FnMut(
        &mut crate::entities::UnitWorld,
        &mut crate::entities::CombatWorld,
        &crate::entities::UnitRef,
        &mut crate::entities::unit_creation::UnitCreateContext<'_, '_, '_>,
    ) -> std::io::Result<()>,
) -> std::io::Result<crate::EntityId> {
    use crate::{
        arc::graphics::Color,
        entities::unit_creation::DetachedUnit,
        type_::UnitEntityKind,
        world::blocks::payloads::{Payload, PayloadRef, UnitPayload},
    };
    let unit_type = source.unit_type_ref().unwrap();
    let mut reference = None;
    units.spawn_with_type_ref(
        &unit_type,
        team,
        x,
        y,
        rotation,
        context,
        &mut |units, unit, context| {
            if reference.is_none() {
                reference = Some(unit.clone());
            }
            customize(units, combat, unit, context)
        },
    )?;
    let reference = reference.unwrap();
    let effect = source.borrow().effect.clone();
    if let Some(effect) = effect {
        let wave_team = context.frame.state.rules.borrow().wave_team;
        units.apply_status_ref(context.world, combat, &reference, &effect, 999999.0, wave_team, None, context.frame)?;
    }
    let items = source.borrow().items.clone();
    if let Some(items) = items {
        let (item, amount) = {
            let items = items.borrow();
            (items.item.as_ref().unwrap().clone(), items.amount)
        };
        units.with_unit_ref_mut_access(context.world, &reference, |unit, _, units| {
            let def = units.resolve_unit_type(unit.type_ref());
            unit.add_item(item, amount, def);
        });
    }
    units
        .resolve_ref_mut(context.world, &reference, None)
        .shield_comp
        .shield = source.get_shield(wave);
    let is_payload = matches!(
        units
            .resolve_ref(context.world, &reference, None)
            .entity_kind,
        UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
    );
    if is_payload {
        // Java's enhanced for captures this Seq once; callbacks may mutate that
        // same Seq, but replacing the group's field does not replace the iterator.
        let payloads = source.borrow().payloads.clone();
        let mut index = 0;
        while let Some(payloads) = &payloads {
            let payload = payloads.borrow().get(index).cloned();
            let Some(payload) = payload else {
                break;
            };
            index += 1;
            let Some(payload) = payload else {
                continue;
            };
            let team = units.resolve_ref(context.world, &reference, None).team;
            let DetachedUnit { unit, controller } =
                units.create_detached_ref(&payload, team, &context.frame.state.rules.borrow(), context.world)?;
            let child = unit.unit_ref();
            let (id, x, y) = (unit.id, unit.x, unit.y);
            units.retain_removed_with_controller(unit, Some(Box::new(controller)));
            let payload = PayloadRef::new(Payload::Unit(UnitPayload::new(child.clone())));
            units
                .resolve_ref_mut(context.world, &reference, None)
                .payloads
                .push(payload);
            context.frame.emit_plain_effect(
                &context.world.timers,
                "unitPickup",
                x,
                y,
                0.0,
                Color::WHITE,
            );
            if context.frame.services.net.client() {
                context
                    .frame
                    .services
                    .net_client
                    .as_deref_mut()
                    .unwrap()
                    .clear_removed_entity(id);
            }
            let carrier = units.resolve_ref(context.world, &reference, None);
            let (x, y) = (carrier.x, carrier.y);
            let pitch = context.world.rng.random(0.9, 1.1);
            context.frame.services.sound_at(
                &mut context.world.rng, "payloadPickup", x, y, pitch, 1.0,
            );
            context.frame.fire_event(
                context.world,
                units,
                combat,
                &mut super::event_type::PickupEvent::new(reference.clone(), Some(child), None),
                None,
                None,
            )?;
        }
    }
    Ok(reference.id())
}

fn read<T: serde::de::DeserializeOwned>(
    object: &Map<String, Value>,
    name: &str,
    default: T,
) -> Result<T, String> {
    match object.get(name) {
        Some(value) => serde_json::from_value(value.clone()).map_err(|e| e.to_string()),
        None => Ok(default),
    }
}
fn float_equal(a: f32, b: f32) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}
impl PartialEq for SpawnGroup {
    fn eq(&self, other: &Self) -> bool {
        self.end == other.end
            && self.begin == other.begin
            && self.spacing == other.spacing
            && self.max == other.max
            && float_equal(self.unit_scaling, other.unit_scaling)
            && float_equal(self.shields, other.shields)
            && float_equal(self.shield_scaling, other.shield_scaling)
            && self.unit_amount == other.unit_amount
            && *self.unit_type.borrow() == *other.unit_type.borrow()
            && self.effect == other.effect
            && match (&self.items, &other.items) {
                (None, None) => true,
                (Some(a), Some(b)) => a.equals(Some(b)),
                _ => false,
            }
    }
}
impl Eq for SpawnGroup {}
