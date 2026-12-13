// Source: core/src/mindustry/mod/ContentParser.java
//! The data-asset parser declares real content before deferred field reads, so
//! forward references resolve against the same canonical registry as gameplay.
use super::{
    data::ContentAsset,
    patch_fields::{Field, PatchObject, string},
};
use crate::{
    ContentId,
    arc::graphics::Color,
    content::ContentRegistry,
    core::World,
    ctype::{ContentKey, ContentType, ModOrigin, UnlockableContent},
    entities::UnitWorld,
    io::json_reader::{Jval, parse_hjson_document},
    type_::{CellLiquid, Item, Liquid, StatusEffect},
};

pub struct PendingContent {
    pub key: ContentKey,
    pub asset_index: usize,
    pub fields: Vec<(String, Jval)>,
}

pub struct ContentParser;
impl ContentParser {
    pub fn declare(
        asset: &mut ContentAsset,
        asset_index: usize,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
    ) -> Result<PendingContent, String> {
        let Jval::Object(mut fields) =
            parse_hjson_document(&asset.data).map_err(|error| error.to_string())?
        else {
            return Err("Content must be a JSON object".into());
        };
        let name = format!("dp-{}", asset.base.name);
        for (name, value) in &fields {
            if name == "name" || name == "description" {
                string(value)?;
            }
        }
        let class = fields
            .iter()
            .find(|(key, _)| key == "type")
            .map(|(_, value)| string(value))
            .transpose()?;
        match asset.content_type {
            ContentType::Item => {
                let id = registry
                    .register(ContentType::Item, &name)
                    .map_err(|error| error.to_string())?;
                let mut value = Item::new(id, &name, Color::BLACK);
                metadata(&mut value.unlockable, asset, &mut fields)?;
                world.items.push(value);
                asset.content = Some(id);
            }
            ContentType::Liquid => {
                let cell = match class.as_deref() {
                    None | Some("Liquid") | Some("liquid") => false,
                    Some("CellLiquid") | Some("cellLiquid") => true,
                    Some(value) => {
                        return Err(format!(
                            "Concrete liquid class '{value}' has no typed parser"
                        ));
                    }
                };
                let id = registry
                    .register(ContentType::Liquid, &name)
                    .map_err(|error| error.to_string())?;
                let mut value = Liquid::new(id, &name, Color::BLACK);
                if cell {
                    value.cell = Some(CellLiquid::default());
                }
                metadata(&mut value.unlockable, asset, &mut fields)?;
                if let Some(index) = fields.iter().position(|(key, _)| key == "type") {
                    fields.remove(index);
                }
                world.liquids.push(value);
                asset.content = Some(id);
            }
            ContentType::Status => {
                let units = units.ok_or("New StatusEffect requires the canonical UnitWorld")?;
                let id = registry
                    .register(ContentType::Status, &name)
                    .map_err(|error| error.to_string())?;
                let mut value = StatusEffect::new(id, &name);
                metadata(&mut value.unlockable, asset, &mut fields)?;
                units.status_effects.push(value);
                asset.content = Some(id);
            }
            kind => {
                return Err(format!(
                    "Concrete {} content construction has not been ported",
                    kind.name()
                ));
            }
        }
        let key = ContentKey {
            content_type: asset.content_type,
            id: asset.content.unwrap(),
        };
        asset.errored = false;
        Ok(PendingContent {
            key,
            asset_index,
            fields,
        })
    }

    pub(crate) fn read_fields(
        object: &mut dyn PatchObject,
        fields: &[(String, Jval)],
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        for (name, value) in fields {
            let mut field = Field::Object(object);
            for segment in name.replace(' ', "_").split('.') {
                field = field.child(segment, registry)?;
            }
            read_field(field, value, registry)?;
        }
        Ok(())
    }
}

fn metadata(
    value: &mut UnlockableContent,
    asset: &ContentAsset,
    fields: &mut Vec<(String, Jval)>,
) -> Result<(), String> {
    value.minfo.origin = Some(ModOrigin::DataPatch);
    value.minfo.source_file = Some(asset.base.path.clone().into());
    value.minfo.asset = Some(asset.base.path.clone());
    if let Some(index) = fields.iter().position(|(key, _)| key == "name") {
        value.localized_name = string(&fields.remove(index).1)?;
    }
    if let Some(index) = fields.iter().position(|(key, _)| key == "description") {
        value.description = Some(string(&fields.remove(index).1)?);
    }
    Ok(())
}

fn read_field(field: Field<'_>, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
    if field.nested() && !matches!(field, Field::Attributes(_)) {
        if let Jval::Object(children) = value {
            // New content properties are ordinary ContentParser object reads,
            // not DataPatcher append expressions.
            match field {
                Field::Object(object) => {
                    return ContentParser::read_fields(object, children, registry);
                }
                Field::Color(color) => {
                    return ContentParser::read_fields(color, children, registry);
                }
                field => return field.assign(value, registry),
            }
        }
    }
    field.assign(value, registry)
}

pub(crate) fn definition_mut<'a>(
    world: &'a mut World,
    units: Option<&'a mut UnitWorld>,
    key: ContentKey,
) -> Result<&'a mut dyn PatchObject, String> {
    Ok(match key.content_type {
        ContentType::Item => &mut world.items[key.id as usize],
        ContentType::Liquid => &mut world.liquids[key.id as usize],
        ContentType::Status => {
            &mut units.ok_or("Missing status owner")?.status_effects[key.id as usize]
        }
        _ => return Err("Content constructor did not produce a supported typed definition".into()),
    })
}

pub(crate) fn initialize(
    world: &mut World,
    units: Option<&mut UnitWorld>,
    key: ContentKey,
) -> Result<(), String> {
    match key.content_type {
        ContentType::Item => world.items[key.id as usize].post_init(),
        ContentType::Liquid => {
            let liquid = &mut world.liquids[key.id as usize];
            liquid.init();
            liquid.post_init();
        }
        ContentType::Status => {
            let units = units.ok_or("Missing status owner")?;
            let effect = &units.status_effects[key.id as usize];
            let opposites: Vec<_> = effect.opposites.iter().copied().collect();
            let affinities: Vec<_> = effect.affinities.iter().copied().collect();
            for other in opposites {
                units.status_effects[key.id as usize]
                    .trans(other, crate::type_::StatusTransition::Opposite);
                units.status_effects[other as usize]
                    .opposites
                    .insert(key.id);
                units.status_effects[other as usize]
                    .trans(key.id, crate::type_::StatusTransition::Opposite);
            }
            for other in affinities {
                units.status_effects[other as usize]
                    .affinities
                    .insert(key.id);
                units.status_effects[key.id as usize].trans(
                    other,
                    crate::type_::StatusTransition::Damage {
                        amount: crate::type_::StatusDamage::Transition,
                        piercing: true,
                        wave_trigger: None,
                    },
                );
            }
            units.status_effects[key.id as usize].post_init();
        }
        _ => return Err("Unimplemented initialization for this content type".into()),
    }
    Ok(())
}
