// Source: core/src/mindustry/mod/DataPatcher.java
use super::patch_fields::{Field, PatchObject};
use crate::{
    content::ContentRegistry,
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
        }
    }
    pub(crate) fn identity(&self) -> Option<SharedFieldIdentity> {
        let (kind, allocation, field) = match self {
            Self::Stack(reference, name) => (3, reference.allocation_id(), name),
            Self::Weapon(reference, name) => (0, reference.allocation_id(), name),
            Self::Pattern(reference, name) => (1, reference.allocation_id(), name),
            Self::Color(reference, name) => (2, reference.allocation_id(), name),
            Self::Consumer(reference, name) => (4, reference.allocation_id(), name),
            Self::StackEntry(..) | Self::WeaponEntry(..) | Self::PatternEntry(..) | Self::BarrelEntry(..) => return None,
        };
        Some(SharedFieldIdentity { kind, allocation, field: field.clone() })
    }
    pub(crate) fn is_entry(&self) -> bool {
        matches!(self, Self::StackEntry(..) | Self::WeaponEntry(..) | Self::PatternEntry(..) | Self::BarrelEntry(..))
    }
    pub(crate) fn child(&self, name: &str, registry: &ContentRegistry) -> Result<Self, String> {
        let child = self.with_field(|field| capture_child(field, name, registry))?;
        child.with_field(|_| Ok(()))?;
        Ok(child)
    }

}
/// Resolving a path captures the object currently in that field. A later parent
/// assignment does not retarget a recorded child mutation/resetter.
pub(crate) fn capture_child(field: Field<'_>, name: &str, _registry: &ContentRegistry) -> Result<SharedField, String> {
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
