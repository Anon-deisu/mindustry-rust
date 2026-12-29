// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/mod/DataPatcher.java
use super::patch_fields::{Field, PatchObject};
use crate::{content::ContentRegistry, io::json_reader::Jval};
use crate::entities::pattern::{
    Pattern, ShootAlternate, ShootBarrel, ShootHelix, ShootMulti, ShootPattern, ShootSine,
    ShootSpread, ShootSummon,
};

impl PatchObject for Pattern {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match self {
            Self::Single(value) => value.field(name),
            Self::Alternate(value) => value.field(name),
            Self::Barrel(value) => value.field(name),
            Self::Helix(value) => value.field(name),
            Self::Multi(value) => value.field(name),
            Self::Sine(value) => value.field(name),
            Self::Spread(value) => value.field(name),
            Self::Summon(value) => value.field(name),
        }
    }
}
impl PatchObject for ShootPattern {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "shots" => Field::I32(&mut self.shots),
            "firstShotDelay" => Field::F32(&mut self.first_shot_delay),
            "shotDelay" => Field::F32(&mut self.shot_delay),
            _ => {
                return Err(format!(
                    "Unknown or not-yet-mapped ShootPattern field '{name}'"
                ));
            }
        })
    }
}

macro_rules! pattern_fields {
    ($type:ty, $( $name:literal => $variant:ident($field:ident) ),* $(,)?) => {
        impl PatchObject for $type {
            fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
                Ok(match name {
                    $( $name => Field::$variant(&mut self.$field), )*
                    _ => return self.base.field(name),
                })
            }
        }
    };
}
pattern_fields!(ShootAlternate,
    "barrels" => I32(barrels), "spread" => F32(spread),
    "barrelOffset" => I32(barrel_offset), "mirror" => Bool(mirror),
);
pattern_fields!(ShootBarrel,
    "barrels" => F32Vec(barrels), "barrelOffset" => I32(barrel_offset),
);
pattern_fields!(ShootHelix,
    "scl" => F32(scl), "mag" => F32(mag), "offset" => F32(offset),
);
pattern_fields!(ShootSine, "scl" => F32(scl), "mag" => F32(mag));
pattern_fields!(ShootSpread, "spread" => F32(spread));
pattern_fields!(ShootSummon,
    "x" => F32(x), "y" => F32(y), "radius" => F32(radius), "spread" => F32(spread),
);
impl PatchObject for ShootMulti {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "source" => Field::Pattern(self.source.as_mut()),
            "dest" => Field::Patterns(&mut self.dest),
            _ => return self.base.field(name),
        })
    }
}

pub(crate) fn construct(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Pattern, String> {
    let mut warnings = Vec::new();
    let pattern = read_pattern(value, registry, &mut warnings)?;
    for warning in warnings {
        crate::arc::util::log::warn!("{warning}");
    }
    Ok(pattern)
}

pub(super) fn read_pattern(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<Pattern, String> {
    let Jval::Object(fields) = value else {
        return Err("ShootPattern constructor requires an object".into());
    };
    let name = fields
        .iter()
        .find(|(name, _)| name == "type")
        .map(|(_, value)| super::patch_fields::string(value))
        .transpose()?
        .unwrap_or_default();
    let class = super::block_content::resolve_nested(&name, "ShootPattern", warnings, registry);
    let mut pattern = match class {
        "ShootPattern" => Pattern::Single(ShootPattern::default()),
        "ShootAlternate" => Pattern::Alternate(ShootAlternate::default()),
        "ShootBarrel" => Pattern::Barrel(ShootBarrel::default()),
        "ShootHelix" => Pattern::Helix(ShootHelix::default()),
        "ShootSine" => Pattern::Sine(ShootSine::default()),
        "ShootSpread" => Pattern::Spread(ShootSpread::default()),
        "ShootSummon" => Pattern::Summon(ShootSummon::default()),
        "ShootMulti" => {
            // ContentParser.checkNullFields requires a real source pattern.
            let (_, source) = fields
                .iter()
                .find(|(name, _)| name == "source")
                .ok_or("'source' in ShootMulti is missing!")?;
            let source = read_pattern(source, registry, warnings)?;
            Pattern::Multi(ShootMulti::new(source, Vec::new()))
        }
        name => {
            return Err(format!(
                "ShootPattern class '{name}' has no typed constructor"
            ));
        }
    };
    for (name, value) in fields {
        if name == "type" || name == "research" || (class == "ShootMulti" && name == "source") {
            continue;
        }
        super::content_parser::read_property(&mut pattern, name, value, registry, warnings)?;
    }
    Ok(pattern)
}
