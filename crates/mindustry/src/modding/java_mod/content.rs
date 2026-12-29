// Source: core/src/mindustry/mod/Mods.java (loadContent)
// Source: core/src/mindustry/core/ContentLoader.java (handleContent, handleMappableContent)
use super::{LoadedMod, Mods, before_network};
use crate::{
    arc::{graphics::Color, settings::Settings},
    content::{ContentRegistry, Items},
    core::World,
    ctype::{ContentType, ModOrigin, UnlockableContent},
    entities::UnitWorld,
    modding::{
        block_content, patch_blocks,
        patch_fields::{Field, PatchObject},
    },
    type_::{
        Item, ItemStack, Liquid, StatusEffect, UnitType,
        unit::{ErekirUnitType, MissileUnitType, NeoplasmUnitType, TankUnitType},
    },
    ui::Bundle,
    world::BlockClass,
};
use mindustry_jvm_host::{ContentDeclaration, FieldValue};
use std::io;

// Ordered exactly as Items::load and the Java registry's short item IDs.
const ITEM_FIELDS: [&str; 22] = [
    "copper",
    "lead",
    "metaglass",
    "graphite",
    "sand",
    "coal",
    "titanium",
    "thorium",
    "scrap",
    "silicon",
    "plastanium",
    "phaseFabric",
    "surgeAlloy",
    "sporePod",
    "blastCompound",
    "pyratite",
    "beryllium",
    "tungsten",
    "oxide",
    "carbide",
    "fissileMatter",
    "dormantCyst",
];

fn item_declaration(item: &Item) -> ContentDeclaration {
    use FieldValue::*;
    let c = item.color;
    let mut fields = vec![
        ("localizedName", Text(item.localized_name.clone())),
        ("color", Color([c.r, c.g, c.b, c.a])),
        ("alwaysUnlocked", Bool(item.always_unlocked)),
        ("inlineDescription", Bool(item.inline_description)),
        ("hideDetails", Bool(item.hide_details)),
        ("hideDatabase", Bool(item.hide_database)),
        ("generateIcons", Bool(item.generate_icons)),
        ("allDatabaseTabs", Bool(item.all_database_tabs)),
        ("fullOverride", Text(item.full_override.clone())),
        ("selectionSize", Float(item.selection_size)),
        ("explosiveness", Float(item.explosiveness)),
        ("flammability", Float(item.flammability)),
        ("radioactivity", Float(item.radioactivity)),
        ("charge", Float(item.charge)),
        ("hardness", Int(item.hardness)),
        ("cost", Float(item.cost)),
        ("healthScaling", Float(item.health_scaling)),
        ("lowPriority", Bool(item.low_priority)),
        ("frames", Int(item.frames)),
        ("transitionFrames", Int(item.transition_frames)),
        ("frameTime", Float(item.frame_time)),
        ("buildable", Bool(item.buildable)),
        ("hidden", Bool(item.hidden)),
    ];
    for (key, value) in [
        ("description", &item.description),
        ("details", &item.details),
        ("credit", &item.credit),
        ("databaseCategory", &item.database_category),
        ("databaseTag", &item.database_tag),
    ] {
        if let Some(value) = value {
            fields.push((key, Text(value.clone())));
        }
    }
    ContentDeclaration {
        kind: ContentType::Item as i32,
        id: item.id,
        name: item.name.clone(),
        native_type: None,
        fields,
    }
}

impl Mods {
    pub(in crate::modding) fn load_java_content(
        &self,
        world: &mut World,
        mut units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
        bundle: Option<&Bundle>,
        settings: Option<&Settings>,
    ) -> io::Result<()> {
        let Some(provider) = &self.java.provider else {
            return Ok(());
        };
        let items = world
            .items
            .iter()
            .take(Items::DORMANT_CYST as usize + 1)
            .map(|item| (ITEM_FIELDS[item.id as usize], item_declaration(item)))
            .collect::<Vec<_>>();
        provider.0.host.bind_builtin_items(
            &items,
            &[
                ("serpuloItems", Items::SERPULO_ITEMS),
                ("erekirItems", Items::EREKIR_ITEMS),
                ("erekirOnlyItems", Items::EREKIR_ONLY_ITEMS),
            ],
        )?;
        let result = self.each_class(|host, instance, loaded| {
            if loaded.meta.hidden {
                return Ok(Vec::new());
            }
            registry.set_current_mod(Some(loaded.name.clone()));
            let counts = ContentType::ALL.map(|kind| registry.count(kind) as i32);
            let (actions, declarations) = host.load_content(instance, &loaded.name, counts)?;
            before_network(actions)?;
            // Reserve each ID and install every concrete Rust factory before
            // binding fields: Java initializers can point at later objects.
            for declaration in &declarations {
                let kind = ContentType::from_ordinal(declaration.kind as u8).unwrap();
                let id = registry.count(kind) as crate::ContentId;
                if declaration.id != id {
                    return Err(io::Error::other(format!(
                        "Out-of-order IDs for content '{}' (expected {id} but got {})",
                        declaration.name, declaration.id
                    )));
                }
                let name = &declaration.name;
                registry.register(kind, name).map_err(io::Error::other)?;
                macro_rules! publish {
                    ($owner:expr, $object:expr) => {{
                        let mut content = $object;
                        metadata(&mut content, loaded, bundle, settings);
                        $owner.push(content);
                    }};
                }
                match kind {
                    ContentType::Item => publish!(world.items, Item::new(id, name, Color::BLACK)),
                    ContentType::Block => {
                        let class_name = declaration.native_type.as_deref().unwrap();
                        let class = BlockClass::from_java_name(class_name).ok_or_else(|| {
                            io::Error::other(format!("Unknown Java block class {class_name}"))
                        })?;
                        let reference = block_content::install(world, class, id, name, None)
                            .map_err(io::Error::other)?;
                        metadata(
                            world.resolve_block_mut(&reference),
                            loaded,
                            bundle,
                            settings,
                        );
                        registry.bind_block(reference.clone());
                        world
                            .logistics
                            .pending_content_initialization
                            .push(reference);
                    }
                    ContentType::Liquid => {
                        publish!(world.liquids, Liquid::new(id, name, Color::BLACK));
                    }
                    ContentType::Status => {
                        let units = units
                            .as_deref_mut()
                            .ok_or_else(|| io::Error::other("StatusEffect requires UnitWorld"))?;
                        publish!(units.status_effects, StatusEffect::new(id, name));
                    }
                    ContentType::Unit => {
                        let units = units
                            .as_deref_mut()
                            .ok_or_else(|| io::Error::other("UnitType requires UnitWorld"))?;
                        let mut unit = match declaration.native_type.as_deref().unwrap() {
                            "UnitType" => UnitType::new(id, name),
                            "ErekirUnitType" => ErekirUnitType::new(id, name),
                            "TankUnitType" => TankUnitType::new(id, name),
                            "MissileUnitType" => MissileUnitType::new(id, name),
                            "NeoplasmUnitType" => NeoplasmUnitType::new(id, name),
                            class => {
                                return Err(io::Error::other(format!(
                                    "Unknown Java unit class {class}"
                                )));
                            }
                        };
                        metadata(&mut unit, loaded, bundle, settings);
                        units.unit_types.insert(id, unit.into());
                    }
                    _ => {
                        return Err(io::Error::other(format!(
                            "Unknown Java content type {kind}"
                        )));
                    }
                }
            }
            for declaration in declarations {
                assign_declaration(world, units.as_deref_mut(), registry, declaration)
                    .map_err(io::Error::other)?;
            }
            Ok(Vec::new())
        });
        registry.set_current_mod(None);
        result.map_err(io::Error::other)?;
        for item in provider.0.host.builtin_item_values()? {
            assign_declaration(world, None, registry, item).map_err(io::Error::other)?;
        }
        Ok(())
    }
}

// The same fields used by JSON/data patches write directly to canonical
// Rust definitions. Keep Java floats (including Color components) unrounded.
fn metadata(
    content: &mut UnlockableContent,
    loaded: &LoadedMod,
    bundle: Option<&Bundle>,
    settings: Option<&Settings>,
) {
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
}

fn assign_declaration(
    world: &mut World,
    mut units: Option<&mut UnitWorld>,
    registry: &ContentRegistry,
    declaration: ContentDeclaration,
) -> Result<(), String> {
    let kind = ContentType::from_ordinal(declaration.kind as u8).unwrap();
    let id = declaration.id;
    for (name, value) in declaration.fields {
        if kind == ContentType::Block {
            let reference = registry.block_reference(id);
            let base = world.resolve_block_mut(&reference);
            let field = match name {
                "hasItems" => Field::Bool(&mut base.has_items),
                "hasLiquids" => Field::Bool(&mut base.has_liquids),
                "hasPower" => Field::Bool(&mut base.has_power),
                "update" => Field::Bool(&mut base.update),
                "hasConsumers" => Field::Bool(&mut base.has_consumers),
                "size" => Field::I32(&mut base.size),
                _ => {
                    patch_blocks::with_field(world, &reference, name, |field| {
                        assign(name, field, value, registry)
                    })?;
                    continue;
                }
            };
            assign(name, field, value, registry)?;
        } else {
            let content: &mut dyn PatchObject = match kind {
                ContentType::Item => &mut world.items[id as usize],
                ContentType::Liquid => &mut world.liquids[id as usize],
                ContentType::Status => {
                    &mut units.as_deref_mut().unwrap().status_effects[id as usize]
                }
                ContentType::Unit => {
                    let unit = units.as_deref_mut().unwrap().canonical_unit_type_mut(id)?;
                    if name == "constructor" {
                        let FieldValue::Int(class_id) = value else {
                            unreachable!()
                        };
                        unit.constructor = crate::io::entity_save::class_kind(
                            u8::try_from(class_id).map_err(|e| e.to_string())?,
                        )
                        .map_err(|e| e.to_string())?;
                        continue;
                    }
                    unit
                }
                _ => unreachable!(),
            };
            assign(name, content.field(name)?, value, registry)?;
        }
    }
    Ok(())
}

fn assign(
    name: &str,
    field: Field<'_>,
    value: FieldValue,
    registry: &ContentRegistry,
) -> Result<(), String> {
    let stacks = |entries: Vec<(i16, i32)>| {
        entries
            .into_iter()
            .map(|(item, amount)| ItemStack::new(item, amount))
            .collect()
    };
    match (field, value) {
        (Field::Bool(field), FieldValue::Bool(value)) => *field = value,
        (Field::I32(field), FieldValue::Int(value)) => *field = value,
        (Field::F32(field), FieldValue::Float(value)) => *field = value,
        (Field::F32Cell(field), FieldValue::Float(value)) => field.set(value),
        (Field::Meta(field), FieldValue::Text(value)) => {
            field.assign(&crate::io::json_reader::Jval::String(value), registry)?
        }
        (Field::ItemStacks(field), FieldValue::Stacks(value)) => *field = stacks(value),
        (Field::OptionalItemStacks(field), FieldValue::Stacks(value)) => {
            *field = Some(stacks(value))
        }
        (Field::OptionalContent(field, _), FieldValue::Reference(id)) => *field = Some(id),
        (Field::OptionalBlock(field), FieldValue::Reference(id)) => {
            *field = Some(registry.block_reference(id))
        }
        (Field::ContentVec(field, _), FieldValue::References(ids)) => *field = ids,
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
    Ok(())
}
