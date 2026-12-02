pub mod abilities;
pub mod bullet;
pub mod combat_world;
pub mod comp;
pub mod damage;
pub mod effect;
pub mod entity_collisions;
pub mod entity_group;
pub mod mover;
pub mod pattern;
pub mod predict;
pub mod target_priority;
pub mod unit_sorts;
pub mod unit_world;
pub mod units;
pub use combat_world::{BulletSpawn, CombatEvent, CombatWorld};
pub use comp::unit_comp::{Unit, UnitEvent};
pub use unit_world::UnitWorld;

/// Effect IDs are distinct from short content IDs.
pub type EffectId = i32;
