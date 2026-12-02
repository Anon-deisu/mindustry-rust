// Source: core/src/mindustry/logic/Ranged.java
use crate::TeamId;
pub trait Ranged {
    fn x(&self) -> f32;
    fn y(&self) -> f32;
    fn team(&self) -> TeamId;
    fn range(&self) -> f32;
}
