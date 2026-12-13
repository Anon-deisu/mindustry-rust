// Source: core/src/mindustry/mod/ContentParser.java (classParsers/internalRead)
use super::patch_fields::{Field, Stored, array};
use crate::{
    content::ContentRegistry,
    io::json_reader::Jval,
    world::{blocks::defense::turrets::TurretCoolant, consumers::Consumer},
};
use std::collections::HashSet;

pub type EffectReader<'a> = dyn Fn(&Jval, &EffectSoundContext<'_>, &mut Vec<String>) -> Result<String, String> + 'a;

/// A nested Effect constructor reads Sound fields at the same assignment site
/// as every other declared asset, using the same Sound object graph.
pub struct EffectSoundContext<'a> {
    pub sounds: &'a super::declared_sounds::DeclaredSounds,
    pub headless: bool,
    pub allow_asset_loading: bool,
    pub loaded_sounds: &'a HashSet<String>,
}

impl EffectSoundContext<'_> {
    pub(crate) fn read(&self, value: &Jval, warnings: &mut Vec<String>) -> Result<crate::audio::SoundId, String> {
        let binding = self.sounds.read(
            value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings,
        )?;
        Ok(self.sounds.reference(&binding))
    }
}

/// Parser services borrow the actual effect owner and share the application's
/// sound declarations. Nested reflected constructors use the same reader.
pub struct DeclaredReadAssets<'a> {
    pub(super) bullets: Option<super::patch_bullets::read::BulletReads>,
    pub effect: &'a EffectReader<'a>,
    pub sounds: &'a super::declared_sounds::DeclaredSounds,
    pub headless: bool,
    pub allow_asset_loading: bool,
    pub loaded_sounds: &'a HashSet<String>,
}

impl DeclaredReadAssets<'_> {
    fn read_effect(&self, value: &Jval, warnings: &mut Vec<String>) -> Result<String, String> {
        let context = EffectSoundContext {
            sounds: self.sounds,
            headless: self.headless,
            allow_asset_loading: self.allow_asset_loading,
            loaded_sounds: self.loaded_sounds,
        };
        (self.effect)(value, &context, warnings)
    }

    pub(crate) fn assign(
        &mut self,
        field: Field<'_>,
        value: &Jval,
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        match field {
            Field::TurretCoolant(target) => {
                match (target.as_ref(), value) {
                    (Some(coolant), Jval::Object(children))
                        if !children.iter().any(|(name, _)| name.eq_ignore_ascii_case("type")) =>
                    {
                        let class = match &*coolant.consumer().borrow() {
                            Consumer::Coolant(_) => "ConsumeCoolant",
                            Consumer::Liquid(_) => "ConsumeLiquid",
                            Consumer::LiquidFilter(_) => "ConsumeLiquidFilter",
                            Consumer::LiquidFlammable(_) => "ConsumeLiquidFlammable",
                            Consumer::LandingPadLiquid(_) => "ConsumeLiquid",
                            _ => unreachable!("TurretCoolant stores ConsumeLiquidBase"),
                        };
                        'coolant_fields: for (name, child) in children {
                            if name.eq_ignore_ascii_case("research") {
                                continue;
                            }
                            let mut field = Field::TurretCoolant(target);
                            for segment in name.replace(' ', "_").split('.') {
                                field = match field.child(segment, registry) {
                                    Ok(field) => field,
                                    Err(error) if error.starts_with("Consumer field '") => {
                                        warnings.push(format!("Unknown field '{name}' for class '{class}'"));
                                        continue 'coolant_fields;
                                    }
                                    Err(error) => return Err(error),
                                };
                            }
                            if let Err(error) = self.assign(field, child, registry, warnings) {
                                warnings.push(format!("Failed to assign coolant field '{name}': {error}"));
                            }
                        }
                    }
                    _ => {
                        *target = Some(TurretCoolant::from_consumer(
                            super::patch_consumers::read_liquid_base(value, registry, self, warnings)?,
                        ));
                    }
                }
            }
            Field::Shared(reference) => {
                enum Read { Effect, OptionalEffect, Sound, NullableSound, SoundChoice, DestroySound, Weapon, Plain }
                let reader = reference.with_field(|field| Ok(match field {
                    Field::EffectName(_) => Read::Effect,
                    Field::OptionalEffectName(_) => Read::OptionalEffect,
                    Field::SoundName(_) => Read::Sound,
                    Field::NullableSoundName(_) => Read::NullableSound,
                    Field::SoundChoice(_) => Read::SoundChoice,
                    Field::BlockDestroySound(..) => Read::DestroySound,
                    Field::WeaponRef(_) => Read::Weapon,
                    _ => Read::Plain,
                }))?;
                let parsed = match reader {
                    Read::Effect => Stored::Text(self.read_effect(value, warnings)?),
                    Read::OptionalEffect => Stored::OptionalText(Some(self.read_effect(value, warnings)?)),
                    Read::Sound => Stored::Text(self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?),
                    Read::NullableSound => Stored::OptionalText(Some(self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?)),
                    Read::SoundChoice => Stored::SoundChoice(crate::audio::SoundChoice::Named(self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?)),
                    Read::DestroySound => Stored::BlockDestroySound(self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?, Vec::new().into()),
                    Read::Weapon => Stored::WeaponRef(super::patch_fields::weapon_with_assets(value, registry, self, warnings)?),
                    Read::Plain => return reference.with_field(|field| self.assign(field, value, registry, warnings)),
                };
                reference.with_field(|field| field.restore(parsed, registry))?;
            }
            Field::WeaponRef(target) => {
                *target = super::patch_fields::weapon_with_assets(value, registry, self, warnings)?;
            }
            Field::EffectName(target) => *target = self.read_effect(value, warnings)?,
            Field::OptionalEffectName(target) => {
                // ContentParser invokes the class parser before Json's nullable
                // value handling; an explicit null is not a missing property.
                *target = Some(self.read_effect(value, warnings)?);
            }
            Field::Music(target) => {
                *target = self.sounds.read_music(value, self.headless, self.allow_asset_loading, warnings)?
                    .map(crate::world::blocks::storage::core_block::LandingMusic::Bound);
            }
            Field::SoundName(target) => {
                *target = self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?;
            }
            Field::NullableSoundName(target) => {
                // ContentParser's Sound parser turns JSON null into Sounds.none
                // through the same failed static-name / asset lookup as the
                // literal name "null"; configureSound is not @Nullable.
                let null_name = Jval::String("null".into());
                let value = if matches!(value, Jval::Null) { &null_name } else { value };
                *target = Some(self.sounds.read(value, self.headless, self.allow_asset_loading, self.loaded_sounds, warnings)?);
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
            Field::Abilities(target) => {
                *target = array(value)?.iter().map(|value| {
                    super::patch_fields::ability_with_assets(value, registry, self, warnings)
                }).collect::<Result<_, _>>()?;
            }
            Field::Ability(target) => {
                *target = super::patch_fields::ability_with_assets(value, registry, self, warnings)?;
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
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        match field {
            Field::Shared(reference) => reference.with_field(|field| self.append(field, value, registry, warnings)),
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
            Field::Abilities(target) => {
                let values = match value {
                    Jval::Array(values) => values.as_slice(),
                    value => std::slice::from_ref(value),
                };
                target.extend(values.iter().map(|value| {
                    super::patch_fields::ability_with_assets(value, registry, self, warnings)
                }).collect::<Result<Vec<_>, _>>()?);
                Ok(())
            }
            Field::ContentVec(target, crate::ctype::ContentType::Bullet) => {
                let values = match value {
                    Jval::Array(values) => values.as_slice(),
                    value => std::slice::from_ref(value),
                };
                target.extend(self.read_bullet_array(values, registry, warnings)?);
                Ok(())
            }
            field => field.append(value, registry),
        }
    }
}
