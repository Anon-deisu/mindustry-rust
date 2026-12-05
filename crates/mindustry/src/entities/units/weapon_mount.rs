// Source: core/src/mindustry/entities/units/WeaponMount.java
use crate::{
    EntityId,
    arc::{graphics::Color, math::Vec2},
    audio::SoundLoop,
    type_::Weapon,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponTargetId {
    Unit(EntityId),
    Building(EntityId),
    Bullet(EntityId),
    Position {
        team: crate::TeamId,
        x_bits: u32,
        y_bits: u32,
    },
}

/// A read-only projection of a canonical unit/building used for target selection.
#[derive(Clone, Debug)]
pub struct WeaponTarget {
    pub id: WeaponTargetId,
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
    Effect {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        parent: Option<EntityId>,
    },
    BeamEffect {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        target: Vec2,
    },
    BlockEffect {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        block: crate::ctype::ContentRef,
    },
    Shake {
        intensity: f32,
        duration: f32,
        x: f32,
        y: f32,
    },
}

/// The immutable Weapon is addressed through its slot in UnitType.weapons.
#[derive(Clone)]
pub struct WeaponMount {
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
    pub target: Option<WeaponTargetId>,
    /// PointDefenseBulletWeapon retains the selected Bullet allocation, including after removal/reset.
    pub target_bullet: Option<crate::entities::entity_pool::EntityHandle>,
    pub retarget: f32,
    pub events: Vec<WeaponEvent>,
    pub sound_started: bool,
    pub heal: Option<crate::type_::weapons::repair_beam_weapon::HealBeamMount>,
}
impl WeaponMount {
    pub fn new(weapon_index: usize, weapon: &Weapon) -> Self {
        Self {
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
            target_bullet: None,
            retarget: 0.0,
            events: Vec::new(),
            sound_started: false,
            heal: None,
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
