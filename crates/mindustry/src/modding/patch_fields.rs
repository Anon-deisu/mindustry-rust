// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/mod/ContentParser.java
//! Checked, typed field references replace Java reflection. Unknown and protected
//! fields are errors, and every successful assignment mutates the live object.
use crate::{
    ContentId,
    arc::graphics::Color,
    content::ContentRegistry,
    ctype::{ContentType, UnlockableContent},
    io::json_reader::Jval,
    type_::{
        ControllerFactory, ControllerSelection, ItemStack, LiquidStack, UnitEngine, UnitEntityKind,
        Weapon,
    },
    world::blocks::Attributes,
};
use std::collections::{BTreeMap, HashSet};

pub(crate) trait PatchObject {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String>;
}

pub(crate) enum Field<'a> {
    F32(&'a mut f32),
    F32Cell(&'a std::cell::Cell<f32>),
    F64(&'a mut f64),
    I32(&'a mut i32),
    Usize(&'a mut usize),
    AttributeId(&'a mut usize),
    OptionalAttributeId(&'a mut Option<usize>),
    Bool(&'a mut bool),
    UnitKind(&'a mut UnitEntityKind),
    Controller(&'a mut ControllerSelection),
    AiController(&'a mut Option<ControllerFactory>),
    Text(&'a mut String),
    SoundName(&'a mut String),
    EffectName(&'a mut String),
    OptionalEffectName(&'a mut Option<String>),
    OptionalText(&'a mut Option<String>),
    Color(&'a mut Color),
    OptionalColor(&'a mut Option<Color>),
    Content(&'a mut ContentId, ContentType),
    OptionalContent(&'a mut Option<ContentId>, ContentType),
    ContentSet(&'a mut HashSet<ContentId>, ContentType),
    ContentVec(&'a mut Vec<ContentId>, ContentType),
    ContentFloatMap(&'a mut BTreeMap<ContentId, f32>, ContentType),
    ContentFloatEntry(&'a mut BTreeMap<ContentId, f32>, ContentId),
    F32Vec(&'a mut Vec<f32>),
    I32Vec(&'a mut Vec<i32>),
    BoolVec(&'a mut Vec<bool>),
    ItemStacks(&'a mut Vec<ItemStack>),
    OptionalItemStacks(&'a mut Option<Vec<ItemStack>>),
    OptionalLiquidStack(&'a mut Option<LiquidStack>),
    OptionalLiquidStacks(&'a mut Option<Vec<LiquidStack>>),
    Patterns(&'a mut Vec<crate::entities::pattern::Pattern>),
    Weapons(&'a mut Vec<Weapon>),
    Engines(&'a mut Vec<UnitEngine>),
    Attributes(&'a mut Attributes),
    Attribute(&'a mut Attributes, usize),
    Object(&'a mut dyn PatchObject),
    BlockObject(&'a mut crate::core::World, ContentId),
}

#[derive(Clone)]
pub(crate) enum Stored {
    F32(f32),
    F64(f64),
    I32(i32),
    Usize(usize),
    OptionalUsize(Option<usize>),
    Bool(bool),
    UnitKind(UnitEntityKind),
    Controller(ControllerSelection),
    AiController(Option<ControllerFactory>),
    Text(String),
    OptionalText(Option<String>),
    Color(Color),
    OptionalColor(Option<Color>),
    Content(ContentId),
    OptionalContent(Option<ContentId>),
    ContentSet(HashSet<ContentId>),
    ContentVec(Vec<ContentId>),
    ContentFloatMap(BTreeMap<ContentId, f32>),
    ContentFloatEntry(Option<f32>),
    F32Vec(Vec<f32>),
    I32Vec(Vec<i32>),
    BoolVec(Vec<bool>),
    ItemStacks(Vec<ItemStack>),
    OptionalItemStacks(Option<Vec<ItemStack>>),
    OptionalLiquidStack(Option<LiquidStack>),
    OptionalLiquidStacks(Option<Vec<LiquidStack>>),
    Patterns(Vec<crate::entities::pattern::Pattern>),
    Weapons(Vec<Weapon>),
    Engines(Vec<UnitEngine>),
    Attributes(Attributes),
}

pub(crate) const ATTRIBUTE_NAMES: [&str; 7] =
    ["heat", "spores", "water", "oil", "light", "sand", "steam"];

impl<'a> Field<'a> {
    /// BulletType strings refer to fields of Bullets, not ContentLoader's
    /// MappableContent name table. The IDs come from the live CombatWorld.
    pub fn assign_with_bullets(
        self,
        value: &Jval,
        registry: &ContentRegistry,
        bullets: Option<crate::content::bullets::Bullets>,
    ) -> Result<(), String> {
        match self {
            Self::Content(target, ContentType::Bullet) => {
                *target = builtin_bullet(value, bullets)?;
            }
            Self::OptionalContent(target, ContentType::Bullet) => {
                *target = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(builtin_bullet(value, bullets)?)
                };
            }
            Self::ContentVec(target, ContentType::Bullet) => {
                *target = array(value)?
                    .iter()
                    .map(|value| builtin_bullet(value, bullets))
                    .collect::<Result<_, _>>()?;
            }
            field => return field.assign(value, registry),
        }
        Ok(())
    }
    pub fn append_with_bullets(
        self,
        value: &Jval,
        registry: &ContentRegistry,
        bullets: Option<crate::content::bullets::Bullets>,
    ) -> Result<(), String> {
        if let Self::ContentVec(target, ContentType::Bullet) = self {
            let values = match value {
                Jval::Array(values) => values.as_slice(),
                value => std::slice::from_ref(value),
            };
            target.extend(
                values
                    .iter()
                    .map(|value| builtin_bullet(value, bullets))
                    .collect::<Result<Vec<_>, _>>()?,
            );
            Ok(())
        } else {
            self.append(value, registry)
        }
    }
    pub fn content_target(&self) -> Option<crate::ctype::ContentKey> {
        match self {
            Self::Content(id, kind) => Some(crate::ctype::ContentKey {
                content_type: *kind,
                id: **id,
            }),
            Self::OptionalContent(Some(id), kind) => Some(crate::ctype::ContentKey {
                content_type: *kind,
                id: *id,
            }),
            _ => None,
        }
    }
    pub fn child(self, name: &str, registry: &ContentRegistry) -> Result<Field<'a>, String> {
        match self {
            Self::Object(object) => object.field(name),
            Self::BlockObject(world, id) => super::patch_blocks::field(world, id, name),
            Self::Color(color) => color.field(name),
            Self::OptionalColor(color) => color
                .as_mut()
                .ok_or("Cannot resolve field on null Color")?
                .field(name),
            Self::Weapons(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::Patterns(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::Engines(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::ItemStacks(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::OptionalItemStacks(values) => {
                let values = values
                    .as_mut()
                    .ok_or("Cannot resolve field on null ItemStack array")?;
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::OptionalLiquidStack(value) => value
                .as_mut()
                .ok_or("Cannot resolve field on null LiquidStack")?
                .field(name),
            Self::OptionalLiquidStacks(values) => {
                let values = values
                    .as_mut()
                    .ok_or("Cannot resolve field on null LiquidStack array")?;
                let index = index(name, values.len())?;
                Ok(Self::Object(&mut values[index]))
            }
            Self::ContentVec(values, kind) => {
                let index = index(name, values.len())?;
                Ok(Self::Content(&mut values[index], kind))
            }
            Self::ContentFloatMap(values, kind) => {
                let key = registry
                    .id(kind, name)
                    .ok_or_else(|| format!("Unknown {} map key '{name}'", kind.name()))?;
                Ok(Self::ContentFloatEntry(values, key))
            }
            Self::F32Vec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::F32(&mut values[index]))
            }
            Self::I32Vec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::I32(&mut values[index]))
            }
            Self::BoolVec(values) => {
                let index = index(name, values.len())?;
                Ok(Self::Bool(&mut values[index]))
            }
            Self::Attributes(values) => {
                let index = ATTRIBUTE_NAMES
                    .iter()
                    .position(|&key| key == name)
                    .ok_or_else(|| format!("Unknown attribute: '{name}'"))?;
                Ok(Self::Attribute(values, index))
            }
            _ => Err(format!("Cannot resolve child '{name}' on this typed field")),
        }
    }
    pub fn nested(&self) -> bool {
        matches!(
            self,
            Self::Object(_)
                | Self::BlockObject(_, _)
                | Self::Color(_)
                | Self::OptionalColor(Some(_))
                | Self::Weapons(_)
                | Self::Patterns(_)
                | Self::Engines(_)
                | Self::ItemStacks(_)
                | Self::OptionalItemStacks(Some(_))
                | Self::OptionalLiquidStack(Some(_))
                | Self::OptionalLiquidStacks(Some(_))
                | Self::ContentVec(_, _)
                | Self::ContentFloatMap(_, _)
                | Self::F32Vec(_)
                | Self::I32Vec(_)
                | Self::BoolVec(_)
                | Self::Attributes(_)
        )
    }
    pub fn snapshot(&self) -> Result<Stored, String> {
        Ok(match self {
            Self::F32(v) => Stored::F32(**v),
            Self::F32Cell(v) => Stored::F32(v.get()),
            Self::F64(v) => Stored::F64(**v),
            Self::I32(v) => Stored::I32(**v),
            Self::Usize(v) | Self::AttributeId(v) => Stored::Usize(**v),
            Self::OptionalAttributeId(v) => Stored::OptionalUsize(**v),
            Self::Bool(v) => Stored::Bool(**v),
            Self::UnitKind(v) => Stored::UnitKind(**v),
            Self::Controller(v) => Stored::Controller(**v),
            Self::AiController(v) => Stored::AiController(**v),
            Self::Text(v) => Stored::Text((**v).clone()),
            Self::SoundName(v) => Stored::Text((**v).clone()),
            Self::EffectName(v) => Stored::Text((**v).clone()),
            Self::OptionalEffectName(v) => Stored::OptionalText((**v).clone()),
            Self::OptionalText(v) => Stored::OptionalText((**v).clone()),
            Self::Color(v) => Stored::Color(**v),
            Self::OptionalColor(v) => Stored::OptionalColor(**v),
            Self::Content(v, _) => Stored::Content(**v),
            Self::OptionalContent(v, _) => Stored::OptionalContent(**v),
            Self::ContentSet(v, _) => Stored::ContentSet((**v).clone()),
            Self::ContentVec(v, _) => Stored::ContentVec((**v).clone()),
            Self::ContentFloatMap(v, _) => Stored::ContentFloatMap((**v).clone()),
            Self::ContentFloatEntry(v, key) => Stored::ContentFloatEntry(v.get(key).copied()),
            Self::F32Vec(v) => Stored::F32Vec((**v).clone()),
            Self::I32Vec(v) => Stored::I32Vec((**v).clone()),
            Self::BoolVec(v) => Stored::BoolVec((**v).clone()),
            Self::ItemStacks(v) => Stored::ItemStacks((**v).clone()),
            Self::OptionalItemStacks(v) => Stored::OptionalItemStacks((**v).clone()),
            Self::OptionalLiquidStack(v) => Stored::OptionalLiquidStack(**v),
            Self::OptionalLiquidStacks(v) => Stored::OptionalLiquidStacks((**v).clone()),
            Self::Weapons(v) => Stored::Weapons((**v).clone()),
            Self::Patterns(v) => Stored::Patterns((**v).clone()),
            Self::Engines(v) => Stored::Engines((**v).clone()),
            Self::Attributes(v) => Stored::Attributes((**v).clone()),
            Self::Attribute(v, index) => Stored::F32(v.get(*index)),
            Self::Object(_) | Self::BlockObject(_, _) => {
                return Err(
                    "Whole-object assignment requires its concrete ContentParser constructor"
                        .into(),
                );
            }
        })
    }
    pub fn restore(self, previous: Stored) -> Result<(), String> {
        match (self, previous) {
            (Self::F32(v), Stored::F32(p)) => *v = p,
            (Self::F32Cell(v), Stored::F32(p)) => v.set(p),
            (Self::F64(v), Stored::F64(p)) => *v = p,
            (Self::I32(v), Stored::I32(p)) => *v = p,
            (Self::Usize(v) | Self::AttributeId(v), Stored::Usize(p)) => *v = p,
            (Self::OptionalAttributeId(v), Stored::OptionalUsize(p)) => *v = p,
            (Self::Bool(v), Stored::Bool(p)) => *v = p,
            (Self::UnitKind(v), Stored::UnitKind(p)) => *v = p,
            (Self::Controller(v), Stored::Controller(p)) => *v = p,
            (Self::AiController(v), Stored::AiController(p)) => *v = p,
            (Self::Text(v), Stored::Text(p)) => *v = p,
            (Self::SoundName(v), Stored::Text(p)) => *v = p,
            (Self::EffectName(v), Stored::Text(p)) => *v = p,
            (Self::OptionalEffectName(v), Stored::OptionalText(p)) => *v = p,
            (Self::OptionalText(v), Stored::OptionalText(p)) => *v = p,
            (Self::Color(v), Stored::Color(p)) => *v = p,
            (Self::OptionalColor(v), Stored::OptionalColor(p)) => *v = p,
            (Self::Content(v, _), Stored::Content(p)) => *v = p,
            (Self::OptionalContent(v, _), Stored::OptionalContent(p)) => *v = p,
            (Self::ContentSet(v, _), Stored::ContentSet(p)) => *v = p,
            (Self::ContentVec(v, _), Stored::ContentVec(p)) => *v = p,
            (Self::ContentFloatMap(v, _), Stored::ContentFloatMap(p)) => *v = p,
            (Self::ContentFloatEntry(v, key), Stored::ContentFloatEntry(p)) => {
                if let Some(value) = p {
                    v.insert(key, value);
                } else {
                    v.remove(&key);
                }
            }
            (Self::F32Vec(v), Stored::F32Vec(p)) => *v = p,
            (Self::I32Vec(v), Stored::I32Vec(p)) => *v = p,
            (Self::BoolVec(v), Stored::BoolVec(p)) => *v = p,
            (Self::ItemStacks(v), Stored::ItemStacks(p)) => *v = p,
            (Self::OptionalItemStacks(v), Stored::OptionalItemStacks(p)) => *v = p,
            (Self::OptionalLiquidStack(v), Stored::OptionalLiquidStack(p)) => *v = p,
            (Self::OptionalLiquidStacks(v), Stored::OptionalLiquidStacks(p)) => *v = p,
            (Self::Weapons(v), Stored::Weapons(p)) => *v = p,
            (Self::Patterns(v), Stored::Patterns(p)) => *v = p,
            (Self::Engines(v), Stored::Engines(p)) => *v = p,
            (Self::Attributes(v), Stored::Attributes(p)) => *v = p,
            (Self::Attribute(v, index), Stored::F32(p)) => v.set(index, p),
            _ => return Err("Patch reset record no longer matches the live typed field".into()),
        }
        Ok(())
    }
    pub fn assign(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        match self {
            Self::F32(v) => *v = number(value)? as f32,
            Self::F32Cell(v) => v.set(number(value)? as f32),
            Self::F64(v) => *v = number(value)?,
            Self::I32(v) => *v = integer(value)?,
            Self::Usize(v) => {
                *v = usize::try_from(integer(value)?)
                    .map_err(|_| "Negative integer cannot be represented by this typed capacity")?;
            }
            Self::AttributeId(v) => *v = attribute_id(value)?,
            Self::OptionalAttributeId(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(attribute_id(value)?)
                };
            }
            Self::Bool(v) => *v = boolean(value)?,
            Self::UnitKind(v) => *v = unit_kind(value)?,
            Self::Controller(v) => *v = ControllerSelection::Always(controller(value)?),
            Self::AiController(v) => *v = Some(controller(value)?),
            Self::Text(v) => *v = string(value)?,
            Self::EffectName(v) => *v = effect_name(value)?,
            Self::OptionalEffectName(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(effect_name(value)?)
                };
            }
            Self::SoundName(v) => {
                let name = string(value)?;
                if !super::patch_assets::VANILLA_SOUNDS.contains(&name.as_str()) {
                    return Err(format!(
                        "Sound asset '{name}' requires the unimplemented asset-manager patch hook"
                    ));
                }
                *v = name;
            }
            Self::OptionalText(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(string(value)?)
                }
            }
            Self::Color(v) => *v = color(value)?,
            Self::OptionalColor(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(color(value)?)
                }
            }
            Self::Content(v, kind) => *v = content(value, kind, registry)?,
            Self::OptionalContent(v, kind) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(content(value, kind, registry)?)
                }
            }
            Self::ContentSet(v, kind) => {
                *v = array(value)?
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::ContentVec(v, kind) => {
                *v = array(value)?
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::ContentFloatMap(v, kind) => {
                let Jval::Object(fields) = value else {
                    return Err("Expected map object".into());
                };
                *v = fields
                    .iter()
                    .map(|(key, value)| {
                        Ok((
                            registry.id(kind, key).ok_or_else(|| {
                                format!("Unknown {} map key '{key}'", kind.name())
                            })?,
                            number(value)? as f32,
                        ))
                    })
                    .collect::<Result<_, String>>()?;
            }
            Self::ContentFloatEntry(v, key) => {
                if matches!(value,Jval::String(value) if value=="-") {
                    v.remove(&key);
                } else {
                    v.insert(key, number(value)? as f32);
                }
            }
            Self::F32Vec(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| number(value).map(|value| value as f32))
                    .collect::<Result<_, _>>()?
            }
            Self::I32Vec(v) => {
                *v = array(value)?
                    .iter()
                    .map(integer)
                    .collect::<Result<_, _>>()?
            }
            Self::BoolVec(v) => {
                *v = array(value)?
                    .iter()
                    .map(boolean)
                    .collect::<Result<_, _>>()?
            }
            Self::ItemStacks(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| item_stack(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::OptionalItemStacks(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(
                        array(value)?
                            .iter()
                            .map(|value| item_stack(value, registry))
                            .collect::<Result<_, _>>()?,
                    )
                }
            }
            Self::OptionalLiquidStack(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(liquid_stack(value, registry)?)
                };
            }
            Self::OptionalLiquidStacks(v) => {
                *v = if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(
                        array(value)?
                            .iter()
                            .map(|value| liquid_stack(value, registry))
                            .collect::<Result<_, _>>()?,
                    )
                };
            }
            Self::Weapons(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| weapon(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Patterns(_) => {
                return Err("ShootPattern array constructors are not implemented".into());
            }
            Self::Engines(v) => {
                *v = array(value)?
                    .iter()
                    .map(|value| engine(value, registry))
                    .collect::<Result<_, _>>()?
            }
            Self::Attribute(v, index) => v.set(index, number(value)? as f32),
            Self::Attributes(v) => {
                let Jval::Object(values) = value else {
                    return Err("Attributes must be an object".into());
                };
                let mut next = v.clone();
                next.clear();
                for (name, value) in values {
                    let index = ATTRIBUTE_NAMES
                        .iter()
                        .position(|key| key == name)
                        .ok_or_else(|| format!("Unknown attribute: '{name}'"))?;
                    next.set(index, number(value)? as f32);
                }
                *v = next;
            }
            Self::Object(_) | Self::BlockObject(_, _) => {
                return Err(
                    "New object requires a supported concrete ContentParser constructor".into(),
                );
            }
        }
        Ok(())
    }
    pub fn append(self, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
        let values = match value {
            Jval::Array(values) => values.as_slice(),
            value => std::slice::from_ref(value),
        };
        match self {
            Self::ContentSet(target, kind) => target.extend(
                values
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::ContentVec(target, kind) => target.extend(
                values
                    .iter()
                    .map(|value| content(value, kind, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::F32Vec(target) => target.extend(
                values
                    .iter()
                    .map(|value| number(value).map(|v| v as f32))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::I32Vec(target) => {
                target.extend(values.iter().map(integer).collect::<Result<Vec<_>, _>>()?)
            }
            Self::BoolVec(target) => {
                target.extend(values.iter().map(boolean).collect::<Result<Vec<_>, _>>()?)
            }
            Self::ItemStacks(target) => target.extend(
                values
                    .iter()
                    .map(|value| item_stack(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::OptionalItemStacks(target) => target
                .as_mut()
                .ok_or("Cannot append to null array")?
                .extend(
                    values
                        .iter()
                        .map(|value| item_stack(value, registry))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            Self::OptionalLiquidStacks(target) => target
                .as_mut()
                .ok_or("Cannot append to null array")?
                .extend(
                    values
                        .iter()
                        .map(|value| liquid_stack(value, registry))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            Self::Weapons(target) => target.extend(
                values
                    .iter()
                    .map(|value| weapon(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Engines(target) => target.extend(
                values
                    .iter()
                    .map(|value| engine(value, registry))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Self::Patterns(_) => {
                return Err("ShootPattern array constructors are not implemented".into());
            }
            _ => return Err("'+' is valid only for arrays, sequences and sets".into()),
        }
        Ok(())
    }
}

fn index(name: &str, length: usize) -> Result<usize, String> {
    let index = name
        .parse::<i32>()
        .map_err(|_| format!("Invalid number for array access: '{name}'"))?;
    if index < 0 || index as usize >= length {
        return Err(format!(
            "Number outside of array bounds: '{name}' (length is {length})"
        ));
    }
    Ok(index as usize)
}
pub(crate) fn number(value: &Jval) -> Result<f64, String> {
    match value {
        Jval::Number(value) => value.as_f64().ok_or("Invalid JSON number".into()),
        Jval::String(value) => value
            .parse()
            .map_err(|_| format!("Invalid number '{value}'")),
        _ => Err("Expected number".into()),
    }
}
fn integer(value: &Jval) -> Result<i32, String> {
    match value {
        Jval::Number(value) => Ok(value.as_i64().map_or_else(
            || number(&Jval::Number(value.clone())).map(|n| n as i32),
            |n| Ok(n as i32),
        )?),
        Jval::String(value) => value
            .parse()
            .map_err(|_| format!("Invalid integer '{value}'")),
        _ => Err("Expected integer".into()),
    }
}
fn boolean(value: &Jval) -> Result<bool, String> {
    match value {
        Jval::Bool(value) => Ok(*value),
        Jval::String(value) => Ok(value.eq_ignore_ascii_case("true")),
        _ => Err("Expected boolean".into()),
    }
}
fn unit_kind(value: &Jval) -> Result<UnitEntityKind, String> {
    if matches!(value, Jval::Null) {
        return Ok(UnitEntityKind::Unit);
    }
    Ok(match string(value)?.as_str() {
        "flying" => UnitEntityKind::Unit,
        "mech" => UnitEntityKind::Mech,
        "legs" => UnitEntityKind::Legs,
        "naval" => UnitEntityKind::WaterMove,
        "payload" => UnitEntityKind::Payload,
        "missile" => UnitEntityKind::TimedKill,
        "tank" => UnitEntityKind::Tank,
        "hover" => UnitEntityKind::ElevationMove,
        "tether" => UnitEntityKind::BuildingTetherPayload,
        "crawl" => UnitEntityKind::Crawl,
        value => return Err(format!("Invalid unit type: '{value}'")),
    })
}
fn controller(value: &Jval) -> Result<ControllerFactory, String> {
    let name = string(value)?;
    let mut name = name.chars();
    let first = name.next();
    let name = first.map_or_else(String::new, |first| {
        first.to_uppercase().chain(name).collect()
    });
    Ok(match name.as_str() {
        "" | "FlyingAI" => ControllerFactory::Flying,
        "GroundAI" => ControllerFactory::Ground,
        "CommandAI" => ControllerFactory::Command,
        "MissileAI" => ControllerFactory::Missile,
        "SuicideAI" => ControllerFactory::Suicide,
        "DefenderAI" => ControllerFactory::Defender,
        "FlyingFollowAI" => ControllerFactory::FlyingFollow,
        "HugAI" => ControllerFactory::Hug,
        "CargoAI" => ControllerFactory::Cargo,
        "AssemblerAI" => ControllerFactory::Assembler,
        "RepairAI" => ControllerFactory::Repair,
        "MinerAI" => ControllerFactory::Miner,
        "BuilderAI" => ControllerFactory::Builder {
            always_flee: false,
            flee_range: 370.0,
            only_assist: false,
        },
        name => return Err(format!("Controller class '{name}' has no typed factory")),
    })
}
pub(crate) fn string(value: &Jval) -> Result<String, String> {
    match value {
        Jval::String(value) => Ok(value.clone()),
        Jval::Bool(value) => Ok(value.to_string()),
        Jval::Number(value) => Ok(value.to_string()),
        _ => Err("Expected scalar string".into()),
    }
}
fn color(value: &Jval) -> Result<Color, String> {
    Color::from_hex(&string(value)?).map_err(|error| format!("Invalid color: {error}"))
}
fn effect_name(value: &Jval) -> Result<String, String> {
    let Jval::String(name) = value else {
        return Err("Inline Effect constructor patch provider is not implemented".into());
    };
    if !super::patch_assets::VANILLA_EFFECTS.contains(&name.as_str()) {
        return Err(format!("Unknown Fx field '{name}'"));
    }
    Ok(name.clone())
}
fn attribute_id(value: &Jval) -> Result<usize, String> {
    let name = string(value)?;
    ATTRIBUTE_NAMES
        .iter()
        .position(|&entry| entry == name)
        .ok_or_else(|| format!("Dynamic Attribute registration for '{name}' is not implemented"))
}
fn content(
    value: &Jval,
    kind: ContentType,
    registry: &ContentRegistry,
) -> Result<ContentId, String> {
    if kind == ContentType::Bullet {
        return Err("BulletType symbol resolution in this constructor is not implemented".into());
    }
    let name = string(value)?;
    registry
        .id(kind, &name)
        .or_else(|| registry.id(kind, &format!("dp-{name}")))
        .ok_or_else(|| format!("Unknown {} content '{name}'", kind.name()))
}
fn builtin_bullet(
    value: &Jval,
    bullets: Option<crate::content::bullets::Bullets>,
) -> Result<ContentId, String> {
    let Jval::String(name) = value else {
        return Err("Inline BulletType constructor is not implemented".into());
    };
    let bullets = bullets.ok_or("BulletType symbol resolution requires the live CombatWorld")?;
    Ok(match name.as_str() {
        "placeholder" => bullets.placeholder,
        "damageLightning" => bullets.damage_lightning,
        "damageLightningGround" => bullets.damage_lightning_ground,
        "damageLightningAir" => bullets.damage_lightning_air,
        "fireball" => bullets.fireball,
        "spaceLiquid" => bullets.space_liquid,
        _ => return Err(format!("Unknown Bullets field '{name}'")),
    })
}
fn array(value: &Jval) -> Result<&[Jval], String> {
    match value {
        Jval::Array(values) => Ok(values),
        _ => Err("Expected array".into()),
    }
}
fn item_stack(value: &Jval, registry: &ContentRegistry) -> Result<ItemStack, String> {
    if let Jval::String(text) = value {
        let (name, amount) = text
            .split_once('/')
            .ok_or("ItemStack string requires item/amount")?;
        return Ok(ItemStack::new(
            registry
                .id(ContentType::Item, name)
                .ok_or_else(|| format!("Unknown item '{name}'"))?,
            amount.parse().map_err(|_| "Invalid item amount")?,
        ));
    }
    let mut stack = ItemStack::default();
    assign_inline(&mut stack, value, registry)?;
    Ok(stack)
}
fn liquid_stack(value: &Jval, registry: &ContentRegistry) -> Result<LiquidStack, String> {
    if let Jval::String(text) = value {
        let (name, amount) = text
            .split_once('/')
            .ok_or("LiquidStack string requires liquid/amount")?;
        return Ok(LiquidStack::new(
            content(
                &Jval::String(name.to_owned()),
                ContentType::Liquid,
                registry,
            )?,
            amount.parse().map_err(|_| "Invalid liquid amount")?,
        ));
    }
    let mut stack = LiquidStack::default();
    assign_inline(&mut stack, value, registry)?;
    Ok(stack)
}
fn weapon(value: &Jval, registry: &ContentRegistry) -> Result<Weapon, String> {
    let mut weapon = Weapon::default();
    assign_inline(&mut weapon, value, registry)?;
    weapon.init();
    weapon.load_parts();
    Ok(weapon)
}
fn engine(value: &Jval, registry: &ContentRegistry) -> Result<UnitEngine, String> {
    let mut engine = UnitEngine::new(0.0, 0.0, 0.0, 0.0);
    assign_inline(&mut engine, value, registry)?;
    Ok(engine)
}
fn assign_inline(
    object: &mut dyn PatchObject,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    let Jval::Object(fields) = value else {
        return Err("Object constructor requires an object".into());
    };
    for (name, value) in fields {
        let mut field = Field::Object(object);
        for segment in name.split('.') {
            field = field.child(segment, registry)?;
        }
        field.assign(value, registry)?;
    }
    Ok(())
}

impl PatchObject for Color {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "r" => Field::F32(&mut self.r),
            "g" => Field::F32(&mut self.g),
            "b" => Field::F32(&mut self.b),
            "a" => Field::F32(&mut self.a),
            _ => return Err(format!("Unknown Color field '{name}'")),
        })
    }
}
impl PatchObject for ItemStack {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "item" => Field::Content(&mut self.item, ContentType::Item),
            "amount" => Field::I32(&mut self.amount),
            _ => return Err(format!("Unknown ItemStack field '{name}'")),
        })
    }
}
impl PatchObject for LiquidStack {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "liquid" => Field::Content(&mut self.liquid, ContentType::Liquid),
            "amount" => Field::F32(&mut self.amount),
            _ => return Err(format!("Unknown LiquidStack field '{name}'")),
        })
    }
}
pub(crate) fn unlockable_field<'a>(
    content: &'a mut UnlockableContent,
    name: &str,
) -> Result<Field<'a>, String> {
    Ok(match name {
        "id" | "name" | "minfo" | "removed" | "stats" | "techNode" | "techNodes" | "unlocked" => {
            return Err(format!("Field '{name}' cannot be edited (@NoPatch)"));
        }
        "localizedName" => Field::Text(&mut content.localized_name),
        "description" => Field::OptionalText(&mut content.description),
        "details" => Field::OptionalText(&mut content.details),
        "credit" => Field::OptionalText(&mut content.credit),
        "alwaysUnlocked" => Field::Bool(&mut content.always_unlocked),
        "inlineDescription" => Field::Bool(&mut content.inline_description),
        "hideDetails" => Field::Bool(&mut content.hide_details),
        "hideDatabase" => Field::Bool(&mut content.hide_database),
        "generateIcons" => Field::Bool(&mut content.generate_icons),
        "selectionSize" => Field::F32(&mut content.selection_size),
        "fullOverride" => Field::Text(&mut content.full_override),
        "allDatabaseTabs" => Field::Bool(&mut content.all_database_tabs),
        "shownPlanets" => Field::ContentSet(&mut content.shown_planets, ContentType::Planet),
        "databaseCategory" => Field::OptionalText(&mut content.database_category),
        "databaseTag" => Field::OptionalText(&mut content.database_tag),
        _ => return Err(format!("Unknown or not-yet-mapped typed field '{name}'")),
    })
}
