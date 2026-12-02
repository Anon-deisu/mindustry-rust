// Source: core/src/mindustry/content/Planets.java
use super::{ContentRegistry, DuplicateContentName};
use crate::ContentId;
use crate::ctype::ContentType;

/// Source-order IDs shared by Rules and PlanetParams. Planet construction is not yet ported here.
pub struct Planets;
impl Planets {
    pub const SUN: ContentId = 0;
    pub const EREKIR: ContentId = 1;
    pub const GIER: ContentId = 2;
    pub const NOTVA: ContentId = 3;
    pub const TANTROS: ContentId = 4;
    pub const SERPULO: ContentId = 5;
    pub const VERILUS: ContentId = 6;
    pub const NAMES: [&'static str; 7] = [
        "sun", "erekir", "gier", "notva", "tantros", "serpulo", "verilus",
    ];
    /// Registers the actual source-order identity table without claiming planet generators are initialized.
    pub fn register_names(registry: &mut ContentRegistry) -> Result<(), DuplicateContentName> {
        for name in Self::NAMES {
            registry.register(ContentType::Planet, name)?;
        }
        Ok(())
    }
}
