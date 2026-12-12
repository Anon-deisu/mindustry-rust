// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/production/{Drill,BurstDrill,BeamDrill}.java
use super::patch_fields::{Field, number, resource_ref};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    type_::{ItemRef, item::ItemMultiplierMap},
    world::{
        Block, BlockClass, Definition,
        blocks::production::{BeamDrill, BurstDrill, Drill, ProductionBlock},
    },
};

pub(super) fn construct(
    world: &mut World, class: BlockClass, id: ContentId, name: &str,
) -> ContentRef {
    let mut base = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::Drill => ("Drill", ProductionBlock::Drill(Drill::new(&mut base))),
        BlockClass::BurstDrill => ("BurstDrill", ProductionBlock::BurstDrill(BurstDrill::new(&mut base))),
        BlockClass::BeamDrill => ("BeamDrill", ProductionBlock::BeamDrill(BeamDrill::new(&mut base))),
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.production.blocks.insert(
        reference.object_id(),
        Definition::new(reference.clone(), config),
    );
    reference
}

pub(super) fn is_drill(config: &ProductionBlock) -> bool {
    matches!(config, ProductionBlock::Drill(_) | ProductionBlock::BurstDrill(_) | ProductionBlock::BeamDrill(_))
}

// Built-ins have already run init. Reopen the derived values once, before
// any no-type overrides, so later explicit values survive subsequent reads.
pub(super) fn begin_declaration(world: &mut World, reference: &ContentRef) {
    let Some(definition) = world.production.blocks.get(&reference.object_id()) else { return };
    let mut config = definition.borrow_mut();
    match &mut *config {
        ProductionBlock::Drill(drill) if drill.effect_rnd_from_size => {
            drill.drill_effect_rnd = -1.0;
            drill.effect_rnd_from_size = false;
        }
        ProductionBlock::BeamDrill(beam) => {
            if let Some((clip, light)) = beam.pre_init_clip.take() {
                let base = world.blocks.resolve_mut(reference);
                base.clip_size = clip;
                base.light_clip_size = light;
            }
        }
        _ => {}
    }
}

// All ordinary fields, including BurstDrill's inherited members, use
// patch_production with the current declaration's sound and effect readers.
pub(super) fn read_field(
    world: &World, reference: &ContentRef, name: &str, value: &Jval, registry: &ContentRegistry,
) -> Result<bool, String> {
    if !matches!(name, "blockedItems" | "drillMultipliers") {
        return Ok(false);
    }
    let Some(definition) = world.production.blocks.get(&reference.object_id()) else { return Ok(false) };
    let mut config = definition.borrow_mut();
    let (items, declared, multipliers) = match &mut *config {
        ProductionBlock::Drill(d) | ProductionBlock::BurstDrill(BurstDrill { drill: d, .. }) =>
            (&mut d.blocked_items, &mut d.blocked_items_declared, &mut d.drill_multipliers),
        ProductionBlock::BeamDrill(d) =>
            (&mut d.blocked_items, &mut d.blocked_items_declared, &mut d.drill_multipliers),
        _ => return Ok(false),
    };
    if name == "blockedItems" {
        read_blocked_items(items, declared, value, registry)?;
    } else {
        read_multipliers(multipliers, value, registry)?;
    }
    Ok(true)
}

fn read_blocked_items(
    items: &mut Vec<ItemRef>, declared: &mut bool, value: &Jval, registry: &ContentRegistry,
) -> Result<(), String> {
    if matches!(value, Jval::Null) {
        items.clear();
        *declared = false;
        return Ok(());
    }
    if let Jval::Object(fields) = value {
        if let Some((_, add)) = fields.iter().find(|(key, _)| key == "add") {
            let mut extra = Vec::new();
            Field::ContentRefVec(&mut extra, ContentType::Item).assign(add, registry)?;
            if !*declared {
                return Err("Cannot append to null blockedItems".into());
            }
            items.extend(extra);
            return Ok(());
        }
    }
    Field::ContentRefVec(items, ContentType::Item).assign(value, registry)?;
    *declared = true;
    Ok(())
}

pub(super) fn read_multipliers(
    target: &mut ItemMultiplierMap, value: &Jval, registry: &ContentRegistry,
) -> Result<(), String> {
    let Jval::Object(fields) = value else { return Err("Expected map object".into()) };
    let merge = fields.iter().position(|(key, _)| key == "add")
        .filter(|&index| matches!(fields[index].1, Jval::Bool(true)));
    let mut entries = std::collections::HashMap::new();
    for (index, (key, value)) in fields.iter().enumerate() {
        if Some(index) == merge {
            continue;
        }
        let item = resource_ref(&Jval::String(key.clone()), ContentType::Item, registry)?;
        // Arc Json reads ObjectFloatMap entries with JsonValue.asFloat().
        let speed = match value {
            Jval::Bool(true) => 1.0,
            Jval::Bool(false) => 0.0,
            _ => number(value)? as f32,
        };
        entries.insert(item, speed);
    }
    if merge.is_some() {
        target.borrow_mut().extend(entries);
    } else {
        *target = std::rc::Rc::new(std::cell::RefCell::new(entries));
    }
    Ok(())
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(definition) = world.production.blocks.get(&reference.object_id()) else { return false };
    let mut config = definition.borrow_mut();
    match &mut *config {
        ProductionBlock::Drill(drill) | ProductionBlock::BurstDrill(BurstDrill { drill, .. }) => {
            let base = world.blocks.resolve_mut(reference);
            base.initialize_content(&world.items, &world.liquids, false);
            drill.init(base);
        }
        ProductionBlock::BeamDrill(beam) => {
            let base = world.blocks.resolve_mut(reference);
            beam.update_clip(base);
            base.initialize_content(&world.items, &world.liquids, false);
            if !beam.blocked_items_declared {
                beam.blocked_items = beam.blocked_item.iter().cloned().collect();
            }
        }
        _ => return false,
    }
    true
}
