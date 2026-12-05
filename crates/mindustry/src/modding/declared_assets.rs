// Source: core/src/mindustry/mod/ContentParser.java (classParsers/internalRead)
use super::patch_fields::{Field, array};
use crate::{content::ContentRegistry, io::json_reader::Jval};
use std::collections::HashSet;

pub type EffectReader<'a> = dyn Fn(&Jval, &mut Vec<String>) -> Result<String, String> + 'a;

/// Parser services borrow the actual effect owner and share the application's
/// sound declarations. Nested reflected constructors use the same reader.
pub struct DeclaredReadAssets<'a> {
    pub effect: &'a EffectReader<'a>,
    pub sounds: &'a super::declared_sounds::DeclaredSounds,
    pub headless: bool,
    pub allow_asset_loading: bool,
    pub loaded_sounds: &'a HashSet<String>,
}

impl DeclaredReadAssets<'_> {
    pub(crate) fn assign(
        &mut self,
        field: Field<'_>,
        value: &Jval,
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        match field {
            Field::EffectName(target) => *target = (self.effect)(value, warnings)?,
            Field::OptionalEffectName(target) => {
                // ContentParser invokes the class parser before Json's nullable
                // value handling; an explicit null is not a missing property.
                *target = Some((self.effect)(value, warnings)?);
            }
            Field::SoundName(target) => {
                *target = self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?;
            }
            Field::BlockDestroySound(target, choices) => {
                let binding = self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?;
                *target = binding;
                *choices = Vec::new().into();
            }
            Field::SoundChoice(target) => {
                *target = crate::audio::SoundChoice::Named(self.sounds.read(
                    value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings,
                )?);
            }
            Field::Weapons(target) => {
                *target = array(value)?.iter().map(|value| {
                    super::patch_fields::weapon_with_assets(value, registry, self, warnings)
                }).collect::<Result<_, _>>()?;
            }
            Field::Object(object) => {
                let Jval::Object(fields) = value else { return Err("Object constructor requires an object".into()); };
                super::content_parser::ContentParser::read_fields(object, fields, registry, self, warnings)?;
            }
            Field::Consumers(world, reference) => {
                super::patch_consumers::apply_with_assets(world, &reference, value, registry, self)?;
            }
            field => field.assign(value, registry)?,
        }
        Ok(())
    }

    pub(crate) fn append(
        &mut self,
        field: Field<'_>,
        value: &Jval,
        registry: &ContentRegistry,
        bullets: Option<crate::content::bullets::Bullets>,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        match field {
            Field::Weapons(target) => {
                let values = match value {
                    Jval::Array(values) => values.as_slice(),
                    value => std::slice::from_ref(value),
                };
                target.extend(values.iter().map(|value| {
                    super::patch_fields::weapon_with_assets(value, registry, self, warnings)
                }).collect::<Result<Vec<_>, _>>()?);
                Ok(())
            }
            field => field.append_with_bullets(value, registry, bullets),
        }
    }
}
