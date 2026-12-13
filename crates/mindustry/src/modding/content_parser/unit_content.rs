// Source: core/src/mindustry/mod/ContentParser.java (unit parser)
// Mod and embedded JSON declarations share the application's canonical UnitTypeStore.
mod mod_lists;

use super::ContentParser;
use std::collections::{HashMap, HashSet};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    entities::{CombatWorld, UnitWorld, effect::EffectSystem},
    game::{SpawnGroup, SpawnGroupRef, SpawnGroups, Waves},
    io::json_reader::Jval,
    modding::{
        declared_assets::DeclaredReadAssets,
        patch_fields::{Field, string},
    },
    type_::{
        ItemStackArrayRef, UnitEntityKind, UnitType, UnitTypeClass,
        unit::{ErekirUnitType, MissileUnitType, NeoplasmUnitType, TankUnitType},
    },
    world::blocks::{
        payloads::PayloadDefinition,
        units::{UnitDefinition, UnitPlan},
    },
};

pub(super) fn declare(
    name: &str,
    fields: &mut Vec<(String, Jval)>,
    units: &mut UnitWorld,
    registry: &mut ContentRegistry,
    allow_class_resolution: bool,
    warnings: &mut Vec<String>,
) -> Result<ContentRef, String> {
    let template = match fields.iter().find(|(key, _)| key == "template").map(|(_, value)| value) {
        None | Some(Jval::Null | Jval::Object(_) | Jval::Array(_)) => String::new(),
        Some(value) => string(value)?,
    };
    // ClassMap accepts the simple name with the first character capitalized,
    // and ContentParser can also resolve the original qualified class name.
    let mut chars = template.chars();
    let class = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
        None => String::new(),
    };
    // DataPatcher.createParser disables raw class resolution. Only ClassMap
    // names are available there; resolve(base, UnitType.class) warns on a miss.
    let qualified = allow_class_resolution.then_some(template.as_str());
    let class = match (class.as_str(), qualified) {
        ("" | "UnitType", _) | (_, Some("mindustry.type.UnitType")) => UnitTypeClass::Unit,
        ("ErekirUnitType", _) | (_, Some("mindustry.type.unit.ErekirUnitType")) => UnitTypeClass::Erekir,
        ("TankUnitType", _) | (_, Some("mindustry.type.unit.TankUnitType")) => UnitTypeClass::Tank,
        ("MissileUnitType", _) | (_, Some("mindustry.type.unit.MissileUnitType")) => UnitTypeClass::Missile,
        ("NeoplasmUnitType", _) | (_, Some("mindustry.type.unit.NeoplasmUnitType")) => UnitTypeClass::Neoplasm,
        _ if !allow_class_resolution && !crate::modding::block_class_map::CLASSES.iter()
            .any(|(simple, _)| *simple == class.as_str()) => {
            warnings.push(format!("No type '{template}' found, defaulting to type 'UnitType'"));
            UnitTypeClass::Unit
        }
        _ => return Err(format!("Unit template '{template}' has no native ContentParser constructor")),
    };
    let entity_type = fields.iter().find(|(key, _)| key == "type").map(|(_, value)| value);
    // A map declaration is already registered when Java validates type.
    // DataPatcher can therefore detach the exact lastAdded on a type error.
    let constructor = if allow_class_resolution {
        entity_kind(name, entity_type, registry)?
    } else {
        None
    };
    let id = registry.register(ContentType::Unit, name).map_err(|error| error.to_string())?;
    let mut unit = match class {
        UnitTypeClass::Unit => UnitType::new(id, name),
        UnitTypeClass::Erekir => ErekirUnitType::new(id, name),
        UnitTypeClass::Tank => TankUnitType::new(id, name),
        UnitTypeClass::Missile => MissileUnitType::new(id, name),
        UnitTypeClass::Neoplasm => NeoplasmUnitType::new(id, name, registry),
    };
    // A missing type preserves the template's constructor (notably missiles).
    if let Some(constructor) = constructor {
        unit.constructor = constructor;
    }
    let reference = units.unit_types.declare(unit);
    registry.bind_unit(reference.clone());
    // Teams.updateCount grows its canonical type-count arrays with this bound.
    units.content_unit_count = registry.count(ContentType::Unit);
    if !allow_class_resolution {
        if let Some(kind) = entity_kind(name, entity_type, registry)? {
            units.resolve_unit_type_mut(&reference).constructor = kind;
        }
    }
    fields.retain(|(key, _)| key != "template");
    Ok(reference)
}

fn entity_kind(
    name: &str,
    value: Option<&Jval>,
    registry: &ContentRegistry,
) -> Result<Option<UnitEntityKind>, String> {
    let Some(value) = value else { return Ok(None) };
    if !matches!(value, Jval::String(_)) {
        return Err(format!("Unit '{name}' has an incorrect type. Types must be strings."));
    }
    let mut kind = UnitEntityKind::Unit;
    Field::UnitKind(&mut kind).assign(value, registry)?;
    Ok(Some(kind))
}

pub(super) fn read_mod_fields(
    world: &mut World,
    reference: &ContentRef,
    fields: &[(String, Jval)],
    units: &mut UnitWorld,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    waves: &mut Waves,
    changed_factories: &mut HashSet<ContentRef>,
) -> Result<Vec<String>, String> {
    read_deferred(world, reference, fields, units, registry, assets, waves, changed_factories, None)
}

pub(crate) fn read_map_fields(
    world: &mut World,
    units: Option<&mut UnitWorld>,
    waves: &mut Waves,
    reference: &ContentRef,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    changes: &mut MapUnitChanges,
) -> Result<Vec<String>, String> {
    read_deferred(
        world, reference, fields, units.ok_or("Missing unit owner")?, registry, assets,
        waves, &mut changes.factories, Some(&mut changes.links),
    )
}

fn read_deferred(
    world: &mut World,
    reference: &ContentRef,
    fields: &[(String, Jval)],
    units: &mut UnitWorld,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    waves: &mut Waves,
    changed_factories: &mut HashSet<ContentRef>,
    mut links: Option<&mut Vec<(ContentRef, UnitLink)>>,
) -> Result<Vec<String>, String> {
    let mut fields = fields.to_vec();
    let unit = units.resolve_unit_type_mut(reference);
    unit.before_parse();
    // Only DataPatcher supplies an undo list. Mod special keys use JsonValue.get/remove.
    let is_mod = links.is_none();
    let take_list = if is_mod { mod_lists::take } else { take };
    if let Some(value) = take_list(&mut fields, "requirements") {
        add_requirements(world, reference, value, registry, changed_factories, links.as_deref_mut())?;
    }
    read_controllers(unit, &fields, registry)?;
    if let Some(value) = take_list(&mut fields, "waves") {
        add_waves(waves, reference, value, registry, units, links)?;
    }
    let mut warnings = Vec::new();
    if is_mod {
        // Additional occurrences are unknown UnitType fields after remove(name).
        fields.retain(|(name, _)| {
            if name.eq_ignore_ascii_case("requirements") || name.eq_ignore_ascii_case("waves") {
                warnings.push(format!("Unknown field '{name}' for UnitType"));
                return false;
            }
            true
        });
    }
    warnings.extend(read_remaining(units.resolve_unit_type_mut(reference), fields, registry, assets)?);
    Ok(warnings)
}

pub(super) fn read_fields(
    unit: &mut UnitType,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    unit.before_parse();
    read_controllers(unit, fields, registry)?;
    read_remaining(unit, fields.to_vec(), registry, assets)
}

fn read_controllers(
    unit: &mut UnitType,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
) -> Result<(), String> {
    // ContentParser's legacy controller key assigns the AI supplier, not the
    // default per-unit controller. aiController remains a reflected field and
    // can override the legacy value in the ensuing ordinary field pass.
    if let Some((_, value)) = fields.iter().find(|(key, _)| key == "controller")
        .or_else(|| fields.iter().find(|(key, _)| key == "aiController"))
    {
        Field::AiController(&mut unit.ai_controller).assign(value, registry)?;
    }
    if let Some((_, value)) = fields.iter().find(|(key, _)| key == "defaultController") {
        Field::Controller(&mut unit.controller).assign(value, registry)?;
    }
    Ok(())
}

fn read_remaining(
    unit: &mut UnitType,
    mut fields: Vec<(String, Jval)>,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    // The type key only selects a constructor on NEW declarations. An override
    // of existing vanilla/mod content must not change its generated entity kind.
    let mut warnings = Vec::new();
    if fields.iter().any(|(key, _)| key == "template") {
        // New declarations already consumed template. On existing objects it is
        // not a reflected UnitType field and must not replace the original body.
        warnings.push("Unknown field 'template' for UnitType".into());
    }
    fields.retain(|(key, _)| !matches!(key.as_str(), "type" | "template" | "controller" | "defaultController"));
    let research = unit.is_patch_content() && take(&mut fields, "research").is_some();
    ContentParser::read_fields(unit, &fields, registry, assets, &mut warnings)?;
    if research {
        warnings.push(format!("Modifying the tech tree is not allowed ({})",
            unit.minfo.source_file.as_ref().unwrap().display()));
    }
    Ok(warnings)
}

fn add_waves(
    waves: &mut Waves,
    unit: &ContentRef,
    value: Jval,
    registry: &ContentRegistry,
    units: &UnitWorld,
    links: Option<&mut Vec<(ContentRef, UnitLink)>>,
) -> Result<(), String> {
    let Jval::Array(values) = value else {
        return Err("Unit waves must be an array".into());
    };
    let mut groups = Vec::new();
    for value in values {
        let mut fields = match value {
            value if links.is_none() => mod_lists::wave_fields(value)?,
            Jval::Object(fields) => fields,
            _ => return Err("SpawnGroup must be an object".into()),
        };
        // SpawnGroup.read delegates items to its caller's Json. Here that is
        // ContentParser (mod-prefixed names and item/amount), not save JsonIO.
        let items = take(&mut fields, "items");
        let mut group = SpawnGroup::from_json_runtime(
            &Jval::Object(fields).into_serde(), registry, units,
        )?;
        if let Some(items) = items {
            Field::ItemStackObject(&mut group.items).assign(&items, registry)?;
            if group.items.as_ref().is_some_and(|stack| stack.borrow().item.is_none()) {
                return Err("ItemStack.item cannot be null".into());
            }
        }
        groups.push(group);
    }
    // Read the whole array before changing the shared default wave sequence.
    for group in &groups {
        group.set_unit_type(Some(unit.clone()));
    }
    let defaults = waves.get(registry)?;
    let mut links = links;
    for group in groups {
        let group = SpawnGroupRef::new(group);
        if let Some(entries) = &mut links {
            entries.push((unit.clone(), UnitLink::Wave(defaults.clone(), group.clone())));
        }
        defaults.push(group);
    }
    Ok(())
}

fn take(fields: &mut Vec<(String, Jval)>, name: &str) -> Option<Jval> {
    fields.iter().position(|(key, _)| key == name).map(|index| fields.remove(index).1)
}

fn add_requirements(
    world: &World,
    unit: &ContentRef,
    value: Jval,
    registry: &ContentRegistry,
    changed_factories: &mut HashSet<ContentRef>,
    links: Option<&mut Vec<(ContentRef, UnitLink)>>,
) -> Result<(), String> {
    let Jval::Object(mut fields) = value else {
        return Err("Unit requirements must be an object".into());
    };
    let mut block = None;
    let mut previous = None;
    let mut time = 60.0 * 10.0; // UnitReq.time is in ticks, including explicit values.
    let mut requirements = ItemStackArrayRef::new(Vec::new());
    for (name, value) in &mut fields {
        if links.is_none() {
            mod_lists::requirement_field(name, value)?;
        }
        match name.as_str() {
            "block" => Field::OptionalBlock(&mut block).assign(value, registry)?,
            "previous" => Field::OptionalUnit(&mut previous).assign(value, registry)?,
            "time" => Field::F32(&mut time).assign(value, registry)?,
            "requirements" => Field::ItemStackArray(&mut requirements).assign(value, registry)?,
            _ => {}
        }
    }
    if requirements.is_null() {
        return Err("UnitReq.requirements cannot be null".into());
    }
    for entry in requirements.borrow().iter() {
        let stack = entry.as_ref().ok_or("UnitReq.requirements contains a null ItemStack")?;
        if stack.borrow().item.is_none() {
            return Err("ItemStack.item cannot be null".into());
        }
    }
    let Some(block) = block else {
        return Err("UnitReq.block cannot be null".into());
    };
    let Some(definition) = world.payloads.definitions.get(&block.object_id()) else {
        return Err("Missing a valid 'block' in 'requirements'".into());
    };
    let mut definition = definition.borrow_mut();
    match &mut *definition {
        PayloadDefinition::Units(UnitDefinition::Factory(factory)) => {
            if let Some(entries) = links {
                entries.push((unit.clone(), UnitLink::Plan(block.clone(), requirements.clone())));
            }
            factory.plans.push(UnitPlan::new(unit.clone(), time, requirements));
            changed_factories.insert(block);
        }
        PayloadDefinition::Units(UnitDefinition::Reconstructor(reconstructor)) => {
            if let Some(previous) = previous {
                if let Some(entries) = links {
                    entries.push((unit.clone(), UnitLink::Upgrade(block, previous.clone())));
                }
                reconstructor.add_upgrade(previous, unit.clone());
            }
        }
        _ => return Err("Missing a valid 'block' in 'requirements'".into()),
    }
    Ok(())
}

/// The per-content init pass already owns the real combat definitions; only
/// initialize the newly declared body, never the entire active UnitTypeStore.
pub(crate) fn initialize_map_unit(
    units: Option<&mut UnitWorld>,
    combat: Option<&mut CombatWorld>,
    effects: &mut EffectSystem,
    reference: &ContentRef,
    registry: &ContentRegistry,
) -> Result<(), String> {
    let units = units.ok_or("Unit initialization requires UnitWorld")?;
    let combat = combat.ok_or("Unit initialization requires CombatWorld")?;
    units.resolve_unit_type_mut(reference).init_gameplay(combat, effects, registry);
    units.estimate_dps_ref(reference, &combat.bullet_types);
    Ok(())
}

/// Only the appends made by this map, not snapshots of pre-existing factory,
/// reconstructor or Waves collections. Record each append before the next
/// deferred field can fail, so failed definitions can be detached individually.
#[derive(Default)]
pub(crate) struct MapUnitChanges {
    factories: HashSet<ContentRef>,
    original_capacities: HashMap<ContentRef, (Vec<i32>, i32)>,
    links: Vec<(ContentRef, UnitLink)>,
}

enum UnitLink {
    Plan(ContentRef, ItemStackArrayRef),
    Upgrade(ContentRef, ContentRef),
    Wave(SpawnGroups, SpawnGroupRef),
}

impl MapUnitChanges {
    pub(crate) fn remove(&mut self, world: &World, unit: &ContentRef) {
        for index in (0..self.links.len()).rev() {
            if &self.links[index].0 == unit {
                let (owner, link) = self.links.remove(index);
                self.undo(world, &owner, link);
            }
        }
    }

    pub(crate) fn unapply(&mut self, world: &mut World) {
        while let Some((owner, link)) = self.links.pop() {
            self.undo(world, &owner, link);
        }
        self.refresh_factories(world);
    }

    fn undo(&mut self, world: &World, unit: &ContentRef, link: UnitLink) {
        match link {
            UnitLink::Wave(defaults, added) => {
                if let Some(index) = defaults.iter().position(|group| group.ptr_eq(&added)) {
                    defaults.remove(index);
                }
            }
            UnitLink::Plan(block, requirements) => {
                let mut def = world.payloads.definitions[&block.object_id()].borrow_mut();
                let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &mut *def else {
                    unreachable!("UnitPlan belongs to the original factory")
                };
                if let Some(index) = factory.plans.iter().position(|plan| {
                    &plan.unit == unit && plan.requirements.ptr_eq(&requirements)
                }) {
                    factory.plans.remove(index);
                }
                self.factories.insert(block);
            }
            UnitLink::Upgrade(block, previous) => {
                let mut def = world.payloads.definitions[&block.object_id()].borrow_mut();
                let PayloadDefinition::Units(UnitDefinition::Reconstructor(reconstructor)) = &mut *def else {
                    unreachable!("upgrade belongs to the original reconstructor")
                };
                if let Some(index) = reconstructor.upgrades.iter()
                    .position(|[from, to]| from == &previous && to == unit)
                {
                    reconstructor.upgrades.remove(index);
                }
            }
        }
    }

    pub(crate) fn refresh_factories(&mut self, world: &mut World) {
        let mut factories: Vec<_> = self.factories.drain().collect();
        factories.sort_by_key(|block| block.key().id);
        for block in factories {
            let mut def = world.payloads.definitions[&block.object_id()].borrow_mut();
            let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &mut *def else {
                unreachable!("only factories have changed UnitPlan capacities")
            };
            let base = world.blocks.resolve_mut(&block);
            if self.links.iter().any(|(_, link)| matches!(link, UnitLink::Plan(owner, _) if owner == &block)) {
                // Preserve the real pre-map allocation and any previously patched
                // itemCapacity. Only the factory's derived view is rebuilt.
                self.original_capacities.entry(block).or_insert_with(|| {
                    (std::mem::take(&mut factory.capacities), base.item_capacity)
                });
                factory.init_capacities(base, &world.items);
            } else if let Some((capacities, item_capacity)) = self.original_capacities.remove(&block) {
                factory.capacities = capacities;
                base.item_capacity = item_capacity;
            }
        }
    }
}
