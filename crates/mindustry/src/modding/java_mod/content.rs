// Source: core/src/mindustry/mod/Mods.java (loadContent)
// Source: core/src/mindustry/core/ContentLoader.java (handleContent, handleMappableContent)
use super::{LoadedMod, Mods, before_network};
use crate::{
    arc::{graphics::Color, settings::Settings},
    content::ContentRegistry,
    core::World,
    ctype::{ContentType, ModOrigin, UnlockableContent},
    entities::UnitWorld,
    modding::patch_fields::{Field, PatchObject},
    type_::{Item, Liquid, StatusEffect},
    ui::Bundle,
};
use mindustry_jvm_host::FieldValue;
use std::{io, ops::DerefMut};

impl Mods {
    pub(in crate::modding) fn load_java_content(
        &self,
        world: &mut World,
        mut units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
        bundle: Option<&Bundle>,
        settings: Option<&Settings>,
    ) -> io::Result<()> {
        let result = self.each_class(|host, instance, loaded| {
            if loaded.meta.hidden {
                return Ok(Vec::new());
            }
            registry.set_current_mod(Some(loaded.name.clone()));
            let counts = ContentType::ALL.map(|kind| registry.count(kind) as i32);
            let (actions, declarations) = host.load_content(instance, &loaded.name, counts)?;
            before_network(actions)?;
            for declaration in declarations {
                let kind = ContentType::from_ordinal(declaration.kind as u8).unwrap();
                let id = registry.count(kind) as crate::ContentId;
                if declaration.id != id {
                    return Err(io::Error::other(format!(
                        "Out-of-order IDs for content '{}' (expected {id} but got {})",
                        declaration.name, declaration.id
                    )));
                }
                let name = declaration.name;
                macro_rules! publish {
                    ($owner:expr, $object:expr) => {{
                        let mut content = $object;
                        populate(&mut content, loaded, declaration.fields, bundle, settings)
                            .map_err(io::Error::other)?;
                        registry.register(kind, &name).map_err(io::Error::other)?;
                        $owner.push(content);
                    }};
                }
                match kind {
                    ContentType::Item => publish!(world.items, Item::new(id, &name, Color::BLACK)),
                    ContentType::Liquid => {
                        publish!(world.liquids, Liquid::new(id, &name, Color::BLACK));
                    }
                    ContentType::Status => {
                        let units = units
                            .as_deref_mut()
                            .ok_or_else(|| io::Error::other("StatusEffect requires UnitWorld"))?;
                        publish!(units.status_effects, StatusEffect::new(id, &name));
                    }
                    _ => {
                        return Err(io::Error::other(format!(
                            "Unknown Java content type {kind}"
                        )));
                    }
                }
            }
            Ok(Vec::new())
        });
        registry.set_current_mod(None);
        result.map(|_| ()).map_err(io::Error::other)
    }
}

// The same fields used by JSON/data patches write directly to canonical
// Rust definitions. Keep Java floats (including Color components) unrounded.
fn populate(
    content: &mut (impl PatchObject + DerefMut<Target = UnlockableContent>),
    loaded: &LoadedMod,
    fields: Vec<(&'static str, FieldValue)>,
    bundle: Option<&Bundle>,
    settings: Option<&Settings>,
) -> Result<(), String> {
    content.minfo.origin = Some(ModOrigin::Mod {
        name: loaded.name.clone(),
        display_name: loaded.meta.display_name.clone().unwrap(),
    });
    content.minfo.source_file = Some(content.name.clone().into());
    if let Some(bundle) = bundle {
        content.load_services(bundle, settings);
    } else if let Some(settings) = settings {
        content.load_unlock_settings(settings);
    }
    for (name, value) in fields {
        match (content.field(name)?, value) {
            (Field::Bool(field), FieldValue::Bool(value)) => *field = value,
            (Field::I32(field), FieldValue::Int(value)) => *field = value,
            (Field::F32(field), FieldValue::Float(value)) => *field = value,
            (Field::Text(field), FieldValue::Text(value)) => *field = value,
            (Field::OptionalText(field), FieldValue::Text(value)) => *field = Some(value),
            (Field::Color(field), FieldValue::Color([r, g, b, a])) => {
                *field = Color { r, g, b, a };
            }
            (Field::OptionalColor(field), FieldValue::Color([r, g, b, a])) => {
                *field = Some(Color { r, g, b, a });
            }
            (Field::Content(field, ContentType::Status), FieldValue::Status(id)) => *field = id,
            _ => return Err(format!("Invalid Java declaration field '{name}'")),
        }
    }
    Ok(())
}
