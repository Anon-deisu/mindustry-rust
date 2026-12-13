// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/production/Separator.java
// Source: core/src/mindustry/world/blocks/production/WallCrafter.java
use super::{
    block_class_map::CLASSES,
    declared_assets::DeclaredReadAssets,
    patch_fields::{Field, PatchObject, string},
};
use crate::{
    ContentId,
    content::{ContentRegistry, Items},
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    type_::ItemStackArrayRef,
    world::{
        Block, BlockClass, Definition,
        blocks::production::{ProductionBlock, Separator, WallCrafter},
        consumers::{ConsumeItems, ConsumeLiquid, ConsumeLiquidFilter, ConsumeLiquids, ConsumePower,
            Consumer, ConsumerRef},
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut base = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::Separator => {
            let mut separator = Separator::new(&mut base);
            // Java leaves this required array null until deferred field reads.
            separator.results = ItemStackArrayRef::null();
            ("Separator", ProductionBlock::Separator(separator))
        }
        BlockClass::WallCrafter => {
            let sand = world.processors.registry.item_builtin_reference(Items::SAND);
            ("WallCrafter", ProductionBlock::WallCrafter(WallCrafter::new(&mut base, sand)))
        }
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.production.blocks.insert(
        reference.object_id(), Definition::new(reference.clone(), config),
    );
    reference
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(definition) = world.production.blocks.get(&reference.object_id()) else {
        return false;
    };
    let mut config = definition.borrow_mut();
    match &mut *config {
        ProductionBlock::Separator(separator) => {
            let block = world.blocks.resolve_mut(reference);
            block.initialize_content(&world.items, &world.liquids, false);
            // The retained consumer supplies its current items array on every update.
            separator.consumed_items = block.find_consumer(|c| matches!(c, Consumer::Items(_)));
        }
        ProductionBlock::WallCrafter(crafter) => {
            let block = world.blocks.resolve_mut(reference);
            block.initialize_content(&world.items, &world.liquids, false);
            crafter.init(block);
        }
        _ => return false,
    }
    true
}

pub(super) fn check_results(world: &World, reference: &ContentRef) -> Result<(), String> {
    if let Some(definition) = world.production.blocks.get(&reference.object_id()) {
        if let ProductionBlock::Separator(separator) = &*definition.borrow() {
            check_stacks(&separator.results, "results", "Separator")?;
        }
    }
    Ok(())
}

fn check_stacks(stacks: &ItemStackArrayRef, field: &str, class: &str) -> Result<(), String> {
    if stacks.is_null() {
        return Err(format!("'{field}' in {class} is missing!"));
    }
    for entry in stacks.borrow().iter() {
        let stack = entry.as_ref().ok_or_else(|| format!("Null stack in {class}.{field}"))?;
        if stack.borrow().item.is_none() {
            return Err("'item' in ItemStack is missing!".into());
        }
    }
    Ok(())
}

// results, craftTime, output, attribute, boost parameters and updateEffect
// already use ProductionBlock::block_field with the deferred registry.
pub(super) fn read_field(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let Some(definition) = world.production.blocks.get(&reference.object_id()) else {
        return Ok(false);
    };
    let allow_classes = !world.resolve_block(reference).content.is_patch_content();
    match (&mut *definition.borrow_mut(), name) {
        (ProductionBlock::Separator(separator), "drawer") => {
            separator.drawer = super::crafter_content::read_drawer(value, registry, allow_classes, warnings)?;
        }
        (ProductionBlock::Separator(separator), "consItems") => {
            separator.consumed_items = match value {
                Jval::Null => None,
                _ => Some(read_consumer(value, "ConsumeItems", registry, assets, warnings)?),
            };
        }
        (ProductionBlock::WallCrafter(crafter), "itemConsumer") => {
            // ContentParser assigns a separate Consume field. Only "consumes"
            // appends to the block's consumeBuilder.
            crafter.item_consumer = Some(read_typed_consumer(value, allow_classes, registry, assets, warnings)?);
        }
        (ProductionBlock::WallCrafter(crafter), "timerUse") => {
            Field::Usize(&mut crafter.timer_use).assign(value, registry)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

// ContentParser.classParsers[Consume] constructs a standalone consumer.
pub(super) fn read_typed_consumer(
    value: &Jval,
    allow_classes: bool,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<ConsumerRef, String> {
    let Jval::Object(entries) = value else {
        return Err("Consume requires a concrete type".into());
    };
    let raw = entries.iter().find(|(key, _)| key.eq_ignore_ascii_case("type"))
        .map(|(_, value)| string(value)).transpose()?.ok_or("Cannot instantiate abstract class Consume")?;
    let mut mapped = raw.clone();
    if let Some(first) = mapped.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let class = CLASSES.iter().find(|(simple, qualified)| {
        *simple == mapped || (allow_classes && *qualified == raw)
    }).map(|(simple, _)| *simple).ok_or_else(|| format!("Unknown Consume type '{raw}'"))?;
    read_consumer(value, class, registry, assets, warnings)
}

fn read_consumer(
    value: &Jval,
    class: &str,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<ConsumerRef, String> {
    let Jval::Object(entries) = value else {
        return Err(format!("{class} requires an object"));
    };
    let mut consumer = match class {
        "ConsumeItems" => Consumer::Items(ConsumeItems::new(ItemStackArrayRef::empty())),
        "ConsumeItemFilter" => Consumer::ItemFilter(Default::default()),
        "ConsumeItemEfficiency" => Consumer::ItemEfficiency(Default::default()),
        "ConsumeItemList" => Consumer::ItemList(Default::default()),
        "ConsumeItemExplode" => Consumer::ItemExplode(Default::default()),
        "ConsumeItemExplosive" => Consumer::ItemExplosive(Default::default()),
        "ConsumeItemCharged" => Consumer::ItemCharged(Default::default()),
        "ConsumeItemFlammable" => Consumer::ItemFlammable(Default::default()),
        "ConsumeItemRadioactive" => Consumer::ItemRadioactive(Default::default()),
        "ConsumeLiquid" => Consumer::Liquid(ConsumeLiquid::serialization()),
        "ConsumeLiquidFilter" => Consumer::LiquidFilter(ConsumeLiquidFilter::new(|_| false, 0.0)),
        "ConsumeLiquidFlammable" => Consumer::LiquidFlammable(Default::default()),
        "ConsumeCoolant" => Consumer::Coolant(Default::default()),
        "ConsumeLiquids" => Consumer::Liquids(ConsumeLiquids::new(Vec::new())),
        "ConsumePower" => Consumer::Power(ConsumePower::new(0.0, 0.0, false)),
        _ => return Err(format!("Cannot instantiate '{class}' as a no-argument Consume")),
    };
    for (raw, value) in entries {
        if raw.eq_ignore_ascii_case("type") || raw.eq_ignore_ascii_case("research") {
            continue;
        }
        let name = raw.replace(' ', "_");
        if name == "itemDurationMultipliers" {
            let slot = match &mut consumer {
                Consumer::ItemEfficiency(c) => Some(&mut c.item_duration_multipliers),
                Consumer::ItemCharged(c) => Some(&mut c.item_duration_multipliers),
                Consumer::ItemFlammable(c) => Some(&mut c.item_duration_multipliers),
                Consumer::ItemExplosive(c) => Some(&mut c.item_duration_multipliers),
                Consumer::ItemRadioactive(c) => Some(&mut c.item_duration_multipliers),
                _ => None,
            };
            if let Some(slot) = slot {
                if matches!(value, Jval::Null) {
                    *slot = None;
                } else {
                    Field::ItemMultiplierMap(slot.insert(Default::default())).assign(value, registry)?;
                }
                continue;
            }
        }
        if name == "multiplier" || (name == "filter" && !matches!(&consumer,
            Consumer::Items(_) | Consumer::Liquid(_) | Consumer::Liquids(_) | Consumer::Power(_)))
        {
            return Err(format!("Cannot construct function field '{name}' on {class}"));
        }
        match consumer.field(&name) {
            Ok(field) => assets.assign(field, value, registry, warnings)?,
            Err(_) => warnings.push(format!("Unknown field '{raw}' for class '{class}'")),
        }
    }
    match &consumer {
        Consumer::Items(c) => check_stacks(&c.items, "items", "ConsumeItems")?,
        Consumer::Liquid(c) if c.liquid.is_none() => return Err("'liquid' in ConsumeLiquid is missing!".into()),
        _ => {}
    }
    Ok(ConsumerRef::new(consumer))
}
