// Source: core/src/mindustry/type/weather/MagneticStorm.java
//! Marker weather subclass.  The Java implementation adds no fields or
//! rendering hooks, so its runtime representation is the base weather kind.
use super::Weather;
use crate::ContentId;

#[derive(Clone, Copy, Debug, Default)]
pub struct MagneticStorm;

impl MagneticStorm {
    pub fn new(id: ContentId, name: impl Into<String>) -> Weather {
        Weather::new(id, name)
    }
}
