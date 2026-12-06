// Source: core/src/mindustry/entities/units/WeaponMount.java
use crate::{
    EntityId,
    arc::math::Vec2,
    audio::SoundLoop,
    type_::weapon_ref::WeaponRef,
    entities::{UnitRef, entity_pool::EntityHandle},
    world::BuildingRef,
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum WeaponTargetRef {
    Unit(UnitRef),
    Building(BuildingRef),
    Bullet(EntityHandle),
    Position {
        team: crate::TeamId,
        x_bits: u32,
        y_bits: u32,
    },
}

/// A read-only projection of a canonical unit/building used for target selection.
#[derive(Clone, Debug)]
pub struct WeaponTarget {
    pub reference: WeaponTargetRef,
    pub team: crate::TeamId,
    pub position: Vec2,
    pub delta: Vec2,
    pub hit_size: f32,
    pub priority: f32,
    pub flying: bool,
    pub under_bullets: bool,
    pub valid: bool,
}

#[derive(Clone, Debug)]
pub enum WeaponEvent {
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    SoundLoop {
        name: String,
        unit: EntityId,
        mount: usize,
        x: f32,
        y: f32,
        playing: bool,
        volume: f32,
    },
    ActiveSound {
        name: String,
        unit: EntityId,
        volume: f32,
    },
    Shake {
        intensity: f32,
        duration: f32,
        x: f32,
        y: f32,
    },
}

/// Mutable state of one original WeaponMount, with its original Weapon receiver.
pub struct WeaponMount {
    pub weapon: WeaponRef,
    pub weapon_index: usize,
    pub reload: f32,
    pub rotation: f32,
    pub recoil: f32,
    pub recoils: Option<Vec<f32>>,
    pub target_rotation: f32,
    pub heat: f32,
    pub warmup: f32,
    pub charging: bool,
    pub charge: f32,
    pub smooth_reload: f32,
    pub aim_x: f32,
    pub aim_y: f32,
    pub shoot: bool,
    pub allow_shoot_effects: bool,
    pub rotate: bool,
    pub side: bool,
    pub total_shots: i32,
    pub barrel_counter: i32,
    pub last_length: f32,
    pub bullet: Option<crate::entities::entity_pool::EntityHandle>,
    pub sound: Option<SoundLoop>,
    pub target: Option<WeaponTargetRef>,
    pub retarget: f32,
    pub events: Vec<WeaponEvent>,
    pub sound_started: bool,
    pub heal: Option<crate::type_::weapons::repair_beam_weapon::HealBeamMount>,
}
impl WeaponMount {
    pub fn new(weapon_index: usize, weapon: WeaponRef) -> Self {
        let rotation = weapon.borrow().base_rotation;
        let heal = matches!(&weapon.borrow().behavior, crate::type_::weapon::WeaponBehavior::RepairBeam(_))
            .then(crate::type_::weapons::repair_beam_weapon::HealBeamMount::default);
        Self {
            weapon,
            weapon_index,
            reload: 0.0,
            rotation,
            recoil: 0.0,
            recoils: None,
            target_rotation: 0.0,
            heat: 0.0,
            warmup: 0.0,
            charging: false,
            charge: 0.0,
            smooth_reload: 0.0,
            aim_x: 0.0,
            aim_y: 0.0,
            shoot: false,
            allow_shoot_effects: true,
            rotate: false,
            side: false,
            total_shots: 0,
            barrel_counter: 0,
            last_length: 0.0,
            bullet: None,
            sound: None,
            target: None,
            retarget: 0.0,
            events: Vec::new(),
            sound_started: false,
            heal,
        }
    }
}
impl std::fmt::Debug for WeaponMount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WeaponMount")
            .field("weapon", &self.weapon)
            .field("weapon_index", &self.weapon_index)
            .field("rotation", &self.rotation)
            .field("reload", &self.reload)
            .field("shoot", &self.shoot)
            .field("bullet", &self.bullet)
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}


/// Java WeaponMount references retain the same mutable mount after an array replacement.
#[derive(Clone, Debug)]
pub struct WeaponMountRef(std::rc::Rc<std::cell::RefCell<WeaponMount>>);

impl WeaponMountRef {
    pub fn new(index: usize, weapon: WeaponRef) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(WeaponMount::new(index, weapon))))
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, WeaponMount> { self.0.borrow() }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, WeaponMount> { self.0.borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &other.0) }
    pub(crate) fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.0) as usize }
    pub(crate) fn reference_count(&self) -> usize { std::rc::Rc::strong_count(&self.0) }
}
impl PartialEq for WeaponMountRef {
    fn eq(&self, other: &Self) -> bool { self.ptr_eq(other) }
}
impl Eq for WeaponMountRef {}
impl std::hash::Hash for WeaponMountRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}

/// One original fixed-length WeaponMount[] array. Cloning retains that array.
/// Mutating a Unit's mounts field replaces this owner, not any captured array.
#[derive(Clone, Debug, Default)]
pub struct WeaponMounts(std::rc::Rc<std::cell::RefCell<Vec<WeaponMountRef>>>);
impl WeaponMounts {
    pub fn from_refs(values: Vec<WeaponMountRef>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(values)))
    }
    pub fn len(&self) -> usize { self.0.borrow().len() }
    pub fn is_empty(&self) -> bool { self.0.borrow().is_empty() }
    pub fn get(&self, index: usize) -> Option<WeaponMountRef> { self.0.borrow().get(index).cloned() }
    pub fn first(&self) -> Option<WeaponMountRef> { self.get(0) }
    pub fn borrow(&self) -> std::cell::Ref<'_, [WeaponMountRef]> {
        std::cell::Ref::map(self.0.borrow(), |values| values.as_slice())
    }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, [WeaponMountRef]> {
        std::cell::RefMut::map(self.0.borrow_mut(), |values| values.as_mut_slice())
    }
    pub fn ptr_eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &other.0) }
    pub(crate) fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.0) as usize }
    pub(crate) fn reference_count(&self) -> usize { std::rc::Rc::strong_count(&self.0) }
    pub fn iter(&self) -> WeaponMountIter {
        WeaponMountIter { array: self.clone(), index: 0, length: self.len() }
    }
}
impl FromIterator<WeaponMountRef> for WeaponMounts {
    fn from_iter<T: IntoIterator<Item = WeaponMountRef>>(iter: T) -> Self {
        Self::from_refs(iter.into_iter().collect())
    }
}
pub struct WeaponMountIter {
    array: WeaponMounts,
    index: usize,
    length: usize,
}
impl Iterator for WeaponMountIter {
    type Item = WeaponMountRef;
    fn next(&mut self) -> Option<Self::Item> {
        if self.index == self.length { return None; }
        let result = self.array.borrow()[self.index].clone();
        self.index += 1;
        Some(result)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.length - self.index;
        (remaining, Some(remaining))
    }
}
impl ExactSizeIterator for WeaponMountIter {}
impl IntoIterator for &WeaponMounts {
    type Item = WeaponMountRef;
    type IntoIter = WeaponMountIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
impl IntoIterator for &mut WeaponMounts {
    type Item = WeaponMountRef;
    type IntoIter = WeaponMountIter;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
