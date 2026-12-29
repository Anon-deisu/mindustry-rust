// Source: core/src/mindustry/game/SpawnGroup.java
// Source: core/src/mindustry/io/versions/LegacyIO.java
// Source: Arc/arc-core/src/arc/util/serialization/JsonValue.java
use crate::{
    ContentId, TeamId, TilePosition, content::ContentRegistry, ctype::ContentType, type_::ItemStack,
};
use crate::io::json_value::{as_float, as_int, field, float_json};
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
        use crate::{
            arc::graphics::Color,
            entities::unit_creation::DetachedUnit,
            entities::units::weapon_mount::WeaponEvent,
            type_::UnitEntityKind,
            world::blocks::payloads::{Payload, UnitPayload},
        };
        let unit_type = self.unit_type;
        let mut reference = None;
        units.spawn_with(
            unit_type,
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
        if let Some(effect) = self.effect {
            units.apply_status_ref(
                context.world,
                combat,
                context.frame,
                &reference,
                effect,
                999999.0,
                None,
            )?;
        }
        if let Some(items) = self.items {
            let def = units.unit_type_ref(units.resolve_ref(context.world, &reference, None).type_id);
            units
                .resolve_ref_mut(context.world, &reference, None)
                .add_item(items.item, items.amount, &def);
        }
        units
            .resolve_ref_mut(context.world, &reference, None)
            .shield_comp
            .shield = self.get_shield(wave);
        let is_payload = matches!(
            units
                .resolve_ref(context.world, &reference, None)
                .entity_kind,
            UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
        );
        if is_payload {
            for &payload in self.payloads.iter().flatten() {
                let team = units.resolve_ref(context.world, &reference, None).team;
                let DetachedUnit { unit, controller } =
                    units.create_detached(payload, team, &context.frame.state.rules, context.world)?;
                let child = unit.unit_ref();
                let (id, x, y) = (unit.id, unit.x, unit.y);
                let mut payload = UnitPayload::new(unit);
                payload.controller_state = Some(Box::new(controller));
                units
                    .resolve_ref_mut(context.world, &reference, None)
                    .payloads
                    .push(Payload::Unit(payload));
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
                units.weapon_events.push(WeaponEvent::Sound {
                    name: "payloadPickup".into(),
                    x,
                    y,
                    pitch: context.world.rng.random(0.9, 1.1),
                    volume: 1.0,
                });
                context.frame.fire_event(
                    context.world,
                    units,
                    &mut super::event_type::PickupEvent::new(reference.clone(), Some(child), None),
                    None,
                    None,
                )?;
            }
        }
        Ok(reference.id())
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
                out.insert(name.into(), float_json(value));
            }
        }
        if self.unit_amount != 1 {
            out.insert("amount".into(), self.unit_amount.into());
        }
        if let Some(effect) = self.effect {
            out.insert(
                "effect".into(),
                content_name(registry, ContentType::Status, effect)?.into(),
            );
        }
        if self.spawn != -1 {
            out.insert("spawn".into(), self.spawn.into());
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

    /// The resolver receives the current unit name, after LegacyIO.unitMap.
    pub fn from_json_with_units(
        value: &Value,
        registry: &ContentRegistry,
        mut resolve_unit: impl FnMut(&str) -> Option<ContentId>,
    ) -> Result<Self, String> {
        let object = value.as_object().ok_or("SpawnGroup must be an object")?;
        let field = |name: &str| field(object, name);
        let mut out = Self::default();
        let unit_name = match field("type").and_then(Value::as_str).unwrap_or("dagger") {
            "titan" => "mace",
            "chaos-array" => "scepter",
            "eradicator" => "reign",
            "eruptor" => "atrax",
            "wraith" => "flare",
            "ghoul" => "horizon",
            "revenant" => "zenith",
            "lich" => "antumbra",
            "reaper" => "eclipse",
            "draug" => "mono",
            "phantom" | "spirit" => "poly",
            name => name,
        };
        out.unit_type = resolve_unit(unit_name)
            .or_else(|| registry.id(ContentType::Unit, "dagger"))
            .ok_or("Unit registry has no dagger")?;
        let int = |name: &str, default| match field(name) {
            None | Some(Value::Null | Value::Object(_) | Value::Array(_)) => Ok(default),
            Some(value) => as_int(value, name),
        };
        out.begin = int("begin", 0)?;
        out.end = int("end", Self::NEVER)?;
        out.spacing = int("spacing", 1)?;
        out.max = int("max", 40)?;
        out.unit_scaling = read_float(field("scaling"), "scaling", Self::NEVER as f32)?;
        out.shields = read_float(field("shields"), "shields", 0.0)?;
        out.shield_scaling = read_float(field("shieldScaling"), "shieldScaling", 0.0)?;
        out.unit_amount = int("amount", 1)?;
        out.spawn = int("spawn", -1)?;
        if let Some(payloads) = field("payloads") {
            let names = payloads.as_array().ok_or("SpawnGroup.payloads must be an array")?;
            out.payloads = Some(
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .filter_map(|name| registry.id(ContentType::Unit, name))
                    .collect(),
            );
        }
        if let Some(items) = field("items") {
            out.items = Some(ItemStack::from_json(items, registry)?);
        }
        if let Some(team) = field("team") {
            out.team = Some(as_int(team, "team")? as TeamId);
        }
        out.effect = match field("effect") {
            Some(value @ Value::Number(_)) if as_int(value, "effect")? == 8 => {
                registry.id(ContentType::Status, "boss")
            }
            Some(Value::String(name)) => registry.id(ContentType::Status, name),
            _ => registry.id(ContentType::Status, "none"),
        };
        Ok(out)
    }
    pub fn from_json_runtime(
        value: &Value,
        registry: &ContentRegistry,
        units: &crate::entities::UnitWorld,
    ) -> Result<Self, String> {
        Self::from_json_with_units(value, registry, |name| {
            registry
                .id(ContentType::Unit, name)
                .filter(|&id| !units.unit_type(id).internal)
        })
    }
    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        Self::from_json_with_units(value, registry, |name| {
            registry
                .id(ContentType::Unit, name)
                .filter(|&id| !registry.unit_internal(id))
        })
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
// Arc JsonValue.getFloat/asFloat also parses strings, including the
// unquoted Infinity found in Serpulo sector wave definitions.
fn read_float(value: Option<&Value>, name: &str, default: f32) -> Result<f32, String> {
    match value {
        None | Some(Value::Null | Value::Array(_) | Value::Object(_)) => Ok(default),
        Some(value) => as_float(value, name),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game::Rules, io::json_io};

    #[test]
    fn sector_wave_infinite_scaling_survives_rule_load_and_resave() {
        let mut registry = ContentRegistry::new();
        registry.register(ContentType::Unit, "scepter").unwrap();
        let mut rules: Rules = json_io::read(
            r#"{spawns:[{type:scepter,begin:20,end:38,spacing:2,max:2,scaling:Infinity,shields:2400,shieldScaling:"2.5"}]}"#,
            &registry,
        )
        .unwrap();
        let wave = &mut rules.spawns[0];
        assert_eq!(wave.unit_scaling, f32::INFINITY);
        assert_eq!((wave.get_spawned(20), wave.get_spawned(38)), (1, 1));
        assert_eq!(wave.get_shield(22), 2405.0);
        let saved = wave.to_json(&registry).unwrap();
        assert_eq!(saved["scaling"], "Infinity");
        assert!(saved["shields"].is_number());
        assert_eq!(SpawnGroup::from_json(&saved, &registry).unwrap(), *wave);
    }
}
