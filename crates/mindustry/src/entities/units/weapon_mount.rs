// Source: core/src/mindustry/entities/units/WeaponMount.java
use crate::{
    ContentId,
    arc::math::Vec2,
    audio::SoundLoop,
    entities::{UnitRef, UnitWorld, entity_pool::EntityHandle},
    type_::Weapon,
    world::BuildingRef,
};
use std::{cell::RefCell, rc::Rc};

/// The delayed pattern callback and the unit's array refer to the same mount.
pub type WeaponMountRef = Rc<RefCell<WeaponMount>>;

/// SoundLoop belongs to one WeaponMount even while its unit changes network ID.
/// The platform supplies the mixer and resolves the sound when consuming the update.
#[derive(Debug)]
pub struct WeaponSoundLoop {
    pub name: String,
    pub voice: RefCell<Option<SoundLoop>>,
}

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
        sound: Rc<WeaponSoundLoop>,
        x: f32,
        y: f32,
        playing: bool,
    },
    SoundStop {
        sound: Rc<WeaponSoundLoop>,
    },
    ActiveSound {
        name: String,
        x: f32,
        y: f32,
        volume: f32,
    },
    Shake {
        intensity: f32,
        duration: f32,
        x: f32,
        y: f32,
    },
}

/// UnitComp.setType keeps the original weapon when the new array has equal length.
pub struct WeaponMount {
    pub source_type: ContentId,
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
    pub sound: Option<Rc<WeaponSoundLoop>>,
    pub target: Option<WeaponTargetRef>,
    pub retarget: f32,
    pub heal: Option<crate::type_::weapons::repair_beam_weapon::HealBeamMount>,
}
impl WeaponMount {
    pub fn weapon<'a>(&self, units: &'a UnitWorld) -> &'a Weapon {
        &units.unit_type(self.source_type).weapons[self.weapon_index]
    }

    pub fn into_ref(self) -> WeaponMountRef {
        Rc::new(RefCell::new(self))
    }

    pub fn new(source_type: ContentId, weapon_index: usize, weapon: &Weapon) -> Self {
        Self {
            source_type,
            weapon_index,
            reload: 0.0,
            rotation: weapon.base_rotation,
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
            heal: matches!(
                &weapon.behavior,
                crate::type_::weapon::WeaponBehavior::RepairBeam(_)
            )
            .then(crate::type_::weapons::repair_beam_weapon::HealBeamMount::default),
        }
    }
}
impl std::fmt::Debug for WeaponMount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WeaponMount")
            .field("weapon_index", &self.weapon_index)
            .field("rotation", &self.rotation)
            .field("reload", &self.reload)
            .field("shoot", &self.shoot)
            .field("bullet", &self.bullet)
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}
