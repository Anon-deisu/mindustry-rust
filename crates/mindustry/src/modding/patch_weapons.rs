// Source: core/src/mindustry/mod/DataPatcher.java
use super::patch_fields::{Field, PatchObject, Stored};
use crate::{
    entities::part::{PartArray, PartRef},
    entities::pattern::{BarrelArray, PatternArray, PatternRef},
    type_::{ItemStackRef, ItemStackArrayRef, weapon_array::WeaponArray, weapon_ref::{WeaponColorRef, WeaponRef}},
    world::consumers::ConsumerRef,
};

#[derive(Clone)]
pub(crate) enum SharedField {
    Stack(ItemStackRef, String),
    StackEntry(ItemStackArrayRef, usize),
    Weapon(WeaponRef, String),
    Pattern(PatternRef, String),
    Color(WeaponColorRef, String),
    WeaponEntry(WeaponArray, usize),
    PatternEntry(PatternArray, usize),
    BarrelEntry(BarrelArray, usize),
    PartEntry(PartArray, usize, Option<String>),
    Part {
        reference: PartRef,
        name: String,
        path: Vec<String>,
        prefix: Option<String>,
    },
    // Child fields borrow the exact consumer allocation retained by the turret.
    Consumer(ConsumerRef, String),
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub(crate) struct SharedFieldIdentity {
    kind: u8,
    allocation: usize,
    field: String,
}
impl SharedField {
    pub(crate) fn with_field<R>(&self, operation: impl FnOnce(Field<'_>) -> Result<R, String>) -> Result<R, String> {
        match self {
            Self::Stack(reference, name) => {
                let mut stack = reference.borrow_mut();
                match name.as_str() {
                    "item" => operation(Field::StackItem(&mut stack.item)),
                    "amount" => operation(Field::I32(&mut stack.amount)),
                    _ => Err(format!("Unknown ItemStack field '{name}'")),
                }
            }
            Self::StackEntry(array, index) => operation(Field::ItemStackObject(&mut array.borrow_mut()[*index])),
            Self::Weapon(reference, name) => operation(reference.borrow_mut().field(name)?),
            Self::Consumer(reference, name) => {
                let mut consumer = reference.borrow_mut();
                operation(consumer.field(name)?)
            }
            Self::Pattern(reference, name) => match reference {
                PatternRef::Single(value) => operation(value.borrow_mut().field(name)?),
                PatternRef::Alternate(value) => operation(value.borrow_mut().field(name)?),
                PatternRef::Barrel(value) => operation(value.borrow_mut().field(name)?),
                PatternRef::Helix(value) => operation(value.borrow_mut().field(name)?),
                PatternRef::Multi(value) => operation(value.borrow_mut().field(name)?),
                PatternRef::Sine(value) => operation(value.borrow_mut().field(name)?),
                PatternRef::Spread(value) => operation(value.borrow_mut().field(name)?),
                PatternRef::Summon(value) => operation(value.borrow_mut().field(name)?),
            },
            Self::Color(reference, name) => operation(reference.borrow_mut().field(name)?),
            Self::WeaponEntry(array, index) => operation(Field::WeaponRef(&mut array.borrow_mut()[*index])),
            Self::PatternEntry(array, index) => operation(Field::PatternRef(&mut array.borrow_mut()[*index])),
            Self::BarrelEntry(array, index) => operation(Field::F32(&mut array.borrow_mut()[*index])),
            Self::PartEntry(array, index, _) => operation(Field::PartRef(&mut array.borrow_mut()[*index])),
            Self::Part { reference, name, path, .. } => {
                let mut part = reference.borrow_mut();
                let mut field = part.field(name)?;
                for segment in path {
                    field = field.part_child(segment)?;
                }
                operation(field)
            }
        }
    }
    pub(crate) fn snapshot(&self) -> Result<Stored, String> {
        // Children and moves are owned by value. Snapshot their whole field
        // once, so replacing a list cannot invalidate a saved index.
        let mut receiver = self.clone();
        if let Self::Part { path, .. } = &mut receiver {
            path.clear();
        }
        let previous = receiver.with_field(|field| field.snapshot())?;
        Ok(Stored::Shared(receiver, Box::new(previous)))
    }
    pub(crate) fn identity(&self) -> Option<SharedFieldIdentity> {
        let (kind, allocation, field) = match self {
            Self::Stack(reference, name) => (3, reference.allocation_id(), name),
            Self::Weapon(reference, name) => (0, reference.allocation_id(), name),
            Self::Pattern(reference, name) => (1, reference.allocation_id(), name),
            Self::Color(reference, name) => (2, reference.allocation_id(), name),
            Self::Consumer(reference, name) => (4, reference.allocation_id(), name),
            Self::Part { reference, name, .. } => (5, reference.allocation_id(), name),
            Self::StackEntry(..) | Self::WeaponEntry(..) | Self::PatternEntry(..)
                | Self::BarrelEntry(..) | Self::PartEntry(..) => return None,
        };
        Some(SharedFieldIdentity { kind, allocation, field: field.clone() })
    }
    pub(crate) fn is_entry(&self) -> bool {
        matches!(self, Self::StackEntry(..) | Self::WeaponEntry(..) | Self::PatternEntry(..)
            | Self::BarrelEntry(..) | Self::PartEntry(..))
    }
    pub(crate) fn part_prefix(&self) -> Option<String> {
        match self {
            Self::Weapon(reference, name) if name == "parts" => Some(reference.borrow().name.clone()),
            Self::PartEntry(_, _, prefix) | Self::Part { prefix, .. } => prefix.clone(),
            _ => None,
        }
    }
    pub(crate) fn child(mut self, name: &str) -> Result<Self, String> {
        let child = if let Self::Part { path, .. } = &mut self {
            path.push(name.to_owned());
            self
        } else {
            let prefix = self.part_prefix();
            self.with_field(|field| capture_child(field, name, prefix))?
        };
        child.with_field(|_| Ok(()))?;
        Ok(child)
    }
}
/// Resolving a path captures the object currently in that field. A later parent
/// assignment does not retarget a recorded child mutation/resetter.
pub(crate) fn capture_child(field: Field<'_>, name: &str, prefix: Option<String>) -> Result<SharedField, String> {
    match field {
        Field::ItemStackObject(reference) => Ok(SharedField::Stack(
            reference.as_ref().ok_or("Cannot resolve field on null ItemStack")?.clone(), name.to_owned(),
        )),
        Field::ItemStackArray(array) => {
            if array.is_null() { return Err("Cannot resolve field on null ItemStack array".into()); }
            let index = super::patch_fields::index(name, array.len())?;
            Ok(SharedField::StackEntry(array.clone(), index))
        }
        Field::WeaponRef(reference) => Ok(SharedField::Weapon(reference.clone(), name.to_owned())),
        Field::PartArray(array) => {
            let index = super::patch_fields::index(name, array.len())?;
            Ok(SharedField::PartEntry(array.clone(), index, prefix))
        }
        Field::PartRef(reference) => Ok(SharedField::Part {
            reference: reference.clone(),
            name: name.to_owned(),
            path: Vec::new(),
            prefix,
        }),
        Field::PatternRef(reference) => Ok(SharedField::Pattern(reference.clone(), name.to_owned())),
        Field::OptionalPatternRef(reference) => Ok(SharedField::Pattern(
            reference.as_ref().ok_or("Cannot resolve field on null ShootPattern")?.clone(), name.to_owned(),
        )),
        Field::WeaponColor(reference) => Ok(SharedField::Color(reference.clone(), name.to_owned())),
        Field::Weapons(array) => {
            let index = super::patch_fields::index(name, array.len())?;
            Ok(SharedField::WeaponEntry(array.clone(), index))
        }
        Field::PatternArray(array) => {
            let index = super::patch_fields::index(name, array.len())?;
            Ok(SharedField::PatternEntry(array.clone(), index))
        }
        Field::BarrelArray(array) => {
            let index = super::patch_fields::index(name, array.len())?;
            Ok(SharedField::BarrelEntry(array.clone(), index))
        }
        _ => Err(format!("Cannot resolve child '{name}' on this typed field")),
    }
}
