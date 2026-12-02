// Source: core/src/mindustry/audio/AmbientSource.java
use super::SoundId;

pub trait AmbientSource {
    fn x(&self) -> f32;
    fn y(&self) -> f32;
    fn is_valid(&self) -> bool;
    fn should_ambient_sound(&self) -> bool;
    fn ambient_volume(&self) -> f32;
    fn ambient_sound(&self) -> SoundId;
}
