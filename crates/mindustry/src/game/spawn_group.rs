// Source: core/src/mindustry/game/SpawnGroup.java
use crate::{
    ContentId, TeamId, TilePosition, content::ContentRegistry, ctype::ContentType, type_::ItemStack,
};
use serde_json::{Map, Value};

#[derive(Clone, Debug)]
pub struct SpawnGroup {
    pub unit_type: ContentId,
    pub end: i32,
    pub begin: i32,
    pub spacing: i32,
    pub max: i32,
    pub unit_scaling: f32,
    pub shields: f32,
    pub shield_scaling: f32,
    pub unit_amount: i32,
    pub spawn: TilePosition,
    pub payloads: Option<Vec<ContentId>>,
    pub effect: Option<ContentId>,
    pub items: Option<ItemStack>,
    pub team: Option<TeamId>,
}

impl Default for SpawnGroup {
    fn default() -> Self {
        Self {
            unit_type: 0,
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
}

impl SpawnGroup {
    pub const NEVER: i32 = i32::MAX;
    pub fn new(unit_type: ContentId) -> Self {
        Self {
            unit_type,
            ..Self::default()
        }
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
    pub fn create_unit(
        &self,
        units: &mut crate::entities::unit_world::UnitWorld,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: f32,
        wave: i32,
        wave_team: TeamId,
        random: &mut crate::arc::math::Rand,
        customize: impl FnMut(
            &mut crate::entities::unit_world::UnitWorld,
            crate::EntityId,
            &mut crate::arc::math::Rand,
        ),
    ) -> crate::EntityId {
        use crate::type_::UnitEntityKind;
        let id = units.spawn_with_rng(self.unit_type, team, x, y, rotation, random, customize);
        if let Some(effect) = self.effect {
            units.apply_status(id, effect, 999999.0, wave_team, random);
        }
        if let Some(items) = self.items {
            let definition = &units.unit_types[&self.unit_type];
            units
                .units
                .get_mut(&id)
                .unwrap()
                .add_item(items.item, items.amount, definition);
        }
        units.units.get_mut(&id).unwrap().shield_comp.shield = self.get_shield(wave);
        if let Some(payloads) = &self.payloads {
            if matches!(
                units.unit_types[&self.unit_type].constructor,
                UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
            ) {
                let payload_team = units.units[&id].team;
                for &payload in payloads {
                    let unit = units.create_detached_with_rng(payload, payload_team, random);
                    units.units.get_mut(&id).unwrap().pickup_unit(unit);
                }
            }
        }
        id
    }
    pub fn to_json(&self, registry: &ContentRegistry) -> Result<Value, String> {
        let mut out = Map::new();
        out.insert(
            "type".into(),
            content_name(registry, ContentType::Unit, self.unit_type)?.into(),
        );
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
                out.insert(
                    name.into(),
                    serde_json::to_value(value).map_err(|e| e.to_string())?,
                );
            }
        }
        if let Some(effect) = self.effect {
            out.insert(
                "effect".into(),
                content_name(registry, ContentType::Status, effect)?.into(),
            );
        }
        if let Some(payloads) = &self.payloads {
            if !payloads.is_empty() {
                out.insert(
                    "payloads".into(),
                    Value::Array(
                        payloads
                            .iter()
                            .map(|&id| {
                                content_name(registry, ContentType::Unit, id).map(Value::from)
                            })
                            .collect::<Result<_, _>>()?,
                    ),
                );
            }
        }
        if let Some(items) = self.items {
            if items.amount > 0 {
                out.insert("items".into(), items.to_json(registry)?);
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
        mut resolve_unit: impl FnMut(&str) -> Option<ContentId>,
    ) -> Result<Self, String> {
        let object = value.as_object().ok_or("SpawnGroup must be an object")?;
        let mut out = Self::default();
        let unit_name = read::<String>(object, "type", "dagger".into())?;
        out.unit_type = resolve_unit(&unit_name)
            .or_else(|| registry.id(ContentType::Unit, "dagger"))
            .ok_or("Unit registry has no dagger")?;
        out.begin = read(object, "begin", 0)?;
        out.end = read(object, "end", Self::NEVER)?;
        out.spacing = read(object, "spacing", 1)?;
        out.max = read(object, "max", 40)?;
        out.unit_scaling = read(object, "scaling", Self::NEVER as f32)?;
        out.shields = read(object, "shields", 0.0)?;
        out.shield_scaling = read(object, "shieldScaling", 0.0)?;
        out.unit_amount = read(object, "amount", 1)?;
        out.spawn = read(object, "spawn", -1)?;
        if let Some(payloads) = object.get("payloads") {
            let names: Vec<String> =
                serde_json::from_value(payloads.clone()).map_err(|e| e.to_string())?;
            out.payloads = Some(
                names
                    .iter()
                    .filter_map(|name| registry.id(ContentType::Unit, name))
                    .collect(),
            );
        }
        if let Some(items) = object.get("items") {
            out.items = Some(ItemStack::from_json(items, registry)?);
        }
        if let Some(team) = object.get("team") {
            let id: i32 = serde_json::from_value(team.clone()).map_err(|e| e.to_string())?;
            out.team = Some(id as u8);
        }
        out.effect = match object.get("effect") {
            Some(Value::Number(number)) if number.as_i64() == Some(8) => {
                registry.id(ContentType::Status, "boss")
            }
            Some(Value::String(name)) => registry.id(ContentType::Status, name),
            _ => registry.id(ContentType::Status, "none"),
        };
        Ok(out)
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        Self::from_json_with_units(value, registry, |name| registry.id(ContentType::Unit, name))
    }
}

fn content_name(
    registry: &ContentRegistry,
    kind: ContentType,
    id: ContentId,
) -> Result<&str, String> {
    registry
        .name(kind, id)
        .ok_or_else(|| format!("Unknown {kind:?} content ID {id}"))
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
            && self.unit_type == other.unit_type
            && self.effect == other.effect
            && self.items == other.items
    }
}
impl Eq for SpawnGroup {}
