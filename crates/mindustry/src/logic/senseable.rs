// Source: core/src/mindustry/logic/Senseable.java
use super::{GlobalVars, LAccess, LogicObject};
use crate::ContentId;
/// Distinguishes the upstream `noSensed` sentinel from a sensed null object.
pub enum SensedObject {
    NoSensed,
    Object(Option<LogicObject>),
}
pub trait Senseable {
    fn sense(&self, sensor: LAccess, globals: &GlobalVars) -> f64;
    fn sense_content(&self, _kind: u8, _content: ContentId) -> f64 {
        0.0
    }
    fn sense_object(&self, _sensor: LAccess) -> SensedObject {
        SensedObject::NoSensed
    }
}
