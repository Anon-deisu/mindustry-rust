// Source: core/src/mindustry/type/weather/SolarFlare.java
//! The stock SolarFlare type is currently a marker subclass of `Weather`.
//! Keeping a constructor for it preserves the content parser's concrete class
//! without inventing particle or rain behaviour that the Java class does not
//! implement.
use super::Weather;
use crate::ContentId;

#[derive(Clone, Copy, Debug, Default)]
pub struct SolarFlare;

impl SolarFlare {
    pub fn new(id: ContentId, name: impl Into<String>) -> Weather {
        Weather::new(id, name)
    }
}
