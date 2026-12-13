// Source: core/src/mindustry/mod/ContentParser.java (readBlockConsumers)
//! Typed consumer parsing. The DataPatcher caller owns snapshots and the
//! subclass reinitializeConsumers dispatch after these source-order edits.
use super::{
    declared_assets::DeclaredReadAssets,
    patch_fields::{Field, PatchObject, number, string},
};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    type_::{ItemStackArrayRef, ItemStackRef},
    world::{Block, consumers::*},
};

#[derive(Clone)]
pub(crate) struct Snapshot {
    consumers: Vec<ConsumerRef>,
    dynamic_power: Option<ConsumerRef>,
    has_items: bool,
    has_liquids: bool,
    has_power: bool,
    accepts_items: bool,
}

pub(crate) fn snapshot(world: &World, reference: &ContentRef) -> Snapshot {
    let block = world.resolve_block(reference);
    // PayloadLoader.init stores its dynamic consumer as Power; the payload
    // definition dispatches requestedPower. Retain its identity, not its usage.
    let dynamic_power = world.payloads.definitions.get(&reference.object_id())
        .filter(|definition| definition.borrow().as_loader().is_some_and(|loader| loader.dynamic_power_active))
        .and_then(|_| block.cons_power.clone());
    Snapshot {
        consumers: block.consume_builder.clone(),
        dynamic_power,
        has_items: block.has_items,
        has_liquids: block.has_liquids,
        has_power: block.has_power,
        accepts_items: block.accepts_items,
    }
}
pub(crate) fn restore(world: &mut World, reference: &ContentRef, snapshot: Snapshot, _registry: &ContentRegistry) {
    let block = world.blocks.resolve_mut(reference);
    // DataPatcher.java resetCons deliberately leaves data-patch content unchanged.
    if block.content.is_patch_content() { return; }
    block.consume_builder = snapshot.consumers;
    reinitialize(world, reference, snapshot.dynamic_power.as_ref());
    let block = world.blocks.resolve_mut(reference);
    block.has_items = snapshot.has_items;
    block.has_liquids = snapshot.has_liquids;
    block.has_power = snapshot.has_power;
    block.accepts_items = snapshot.accepts_items;
}
pub(crate) fn apply(
    world: &mut World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    apply_using(world, reference, value, registry, &mut ScalarFields)
}

pub(crate) fn apply_with_assets(
    world: &mut World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<(), String> {
    apply_using(world, reference, value, registry, assets)
}

fn apply_using(
    world: &mut World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    reader: &mut impl ConsumerFields,
) -> Result<(), String> {
    let previous = snapshot(world, reference);
    let block = world.blocks.resolve_mut(reference);
    // DataPatcher's special consumes branch resets only this capability before
    // parsing. Consumer.apply or outputsPower restore it in reinitialization.
    block.has_power = false;
    if let Err(error) = read_using(block, value, registry, reader, Some(&previous)) {
        // This restoration is the original DataPatcher resetCons exception path.
        restore(world, reference, previous, registry);
        return Err(error);
    }
    reinitialize(world, reference, previous.dynamic_power.as_ref());
    Ok(())
}

/// Preserve BaseTurret's virtual reinitializeConsumers before the base arrays
/// are rebuilt. Coolant is the same original consumer, even after a patch has
/// removed it from consumeBuilder.
fn reinitialize(world: &mut World, reference: &ContentRef, dynamic_power: Option<&ConsumerRef>) {
    let block = world.blocks.resolve_mut(reference);
    let turrets = &world.defense.turrets;
    if let Some(config) = turrets.blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = turrets.point_blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = turrets.tractor_blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = world.defense.blocks.get(&reference.object_id()) {
        if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) = &*config.borrow() {
            config.base.check_init_coolant(block);
        }
    }
    block.reinitialize_consumers(
        &world.items,
        &world.liquids,
    );
    if let Some(power) = dynamic_power {
        let mut definition = world.payloads.definitions[&reference.object_id()].borrow_mut();
        definition.as_loader_mut().unwrap().dynamic_power_active = block.has_consumer(power);
    }
}

pub(crate) fn read(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    read_using(block, value, registry, &mut ScalarFields, None)
}

pub(crate) fn read_with_assets(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<(), String> {
    read_using(block, value, registry, assets, None)
}

fn read_using(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    reader: &mut impl ConsumerFields,
    patch: Option<&Snapshot>,
) -> Result<(), String> {
    for warning in read_declared_using(block, value, registry, reader, patch)? {
        eprintln!("{warning}");
    }
    Ok(())
}

pub(crate) fn read_declared(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Vec<String>, String> {
    read_declared_using(block, value, registry, &mut ScalarFields, None)
}

pub(crate) fn read_declared_with_assets(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    read_declared_using(block, value, registry, assets, None)
}

/// ContentParser.classParsers[ConsumeLiquidBase] for mod block declarations
/// and DataPatcher. Both resolve liquids through the active content registry.
pub(super) fn read_liquid_base(
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<ConsumerRef, String> {
    const ABSTRACT: &str = "Cannot instantiate abstract class ConsumeLiquidBase";
    let Jval::Object(entries) = value else {
        return Err("ConsumeLiquidBase constructor requires an object with a concrete type".into());
    };
    // JsonValue.getString/remove use the first case-insensitive key. ClassMap
    // accepts lower-initial short names; DataPatcher disables Class.forName.
    let type_index = entries.iter().position(|(key, _)| key.eq_ignore_ascii_case("type"))
        .ok_or(ABSTRACT)?;
    let raw = match &entries[type_index].1 {
        Jval::Null | Jval::Array(_) | Jval::Object(_) => return Err(ABSTRACT.into()),
        value => string(value)?,
    };
    let mut class = raw.clone();
    if let Some(initial) = class.get_mut(..1) {
        initial.make_ascii_uppercase();
    }
    let mut consumer = match class.as_str() {
        "ConsumeLiquid" => Consumer::Liquid(ConsumeLiquid::serialization()),
        // ConsumeLiquidFilter() inherits amount = 0 and initializes filter = l -> false.
        "ConsumeLiquidFilter" => Consumer::LiquidFilter(ConsumeLiquidFilter::new(|_| false, 0.0)),
        "ConsumeLiquidFlammable" => Consumer::LiquidFlammable(ConsumeLiquidFlammable::default()),
        "ConsumeCoolant" => Consumer::Coolant(ConsumeCoolant::default()),
        "" | "ConsumeLiquidBase" => return Err(ABSTRACT.into()),
        _ if super::block_class_map::CLASSES.iter().any(|(simple, _)| *simple == class) => {
            return Err(format!("Class '{class}' is not a ConsumeLiquidBase"));
        }
        _ => {
            warnings.push(format!("No type '{raw}' found, defaulting to type 'ConsumeLiquidBase'"));
            return Err(format!("{ABSTRACT} (unknown type '{raw}')"));
        }
    };

    let research = entries.iter().position(|(key, _)| key.eq_ignore_ascii_case("research"));
    for (index, (name, value)) in entries.iter().enumerate() {
        if index == type_index || Some(index) == research {
            continue;
        }
        // These are real function fields. The restricted parser cannot
        // construct a Floatf or Boolf implementation from patch data.
        if name == "multiplier" || (name == "filter" && !matches!(&consumer, Consumer::Liquid(_))) {
            return Err(format!("Cannot construct function field '{name}' on {class}"));
        }
        let field = match consumer.field(&name.replace(' ', "_")) {
            Ok(field) => field,
            Err(_) => {
                warnings.push(format!("Unknown field '{name}' for class '{class}'"));
                continue;
            }
        };
        assets.assign(field, value, registry, warnings)?;
    }
    if matches!(&consumer, Consumer::Liquid(liquid) if liquid.liquid.is_none()) {
        return Err("'liquid' in ConsumeLiquid is missing!".into());
    }
    Ok(ConsumerRef::new(consumer))
}

/// Both entry points execute the same constructor and source-order mutations.
/// The declaration reader adds real assets; the original scalar entry point
/// retains its existing Field.assign semantics.
trait ConsumerFields {
    fn assign(
        &mut self,
        field: Field<'_>,
        value: &Jval,
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
    ) -> Result<(), String>;
}

struct ScalarFields;
impl ConsumerFields for ScalarFields {
    fn assign(
        &mut self,
        field: Field<'_>,
        value: &Jval,
        registry: &ContentRegistry,
        _warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        field.assign(value, registry)
    }
}

impl ConsumerFields for DeclaredReadAssets<'_> {
    fn assign(
        &mut self,
        field: Field<'_>,
        value: &Jval,
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        DeclaredReadAssets::assign(self, field, value, registry, warnings)
    }
}

fn read_declared_using(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    reader: &mut impl ConsumerFields,
    patch: Option<&Snapshot>,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    let Jval::Object(entries) = value else {
        return Err("consumes must be an object".into());
    };
    for (name, value) in entries {
        if name == "remove" {
            let kinds = match value {
                Jval::String(_) => std::slice::from_ref(value),
                Jval::Array(values) => values.as_slice(),
                _ => return Err("Consumer removal requires a class name or an array".into()),
            };
            for kind in kinds.iter().map(string).collect::<Result<Vec<_>, _>>()? {
                if kind == "all" {
                    block.remove_consumers(|_| true);
                    continue;
                }
                let mut chars = kind.chars();
                let normalized = match chars.next() {
                    Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                };
                if normalized == "powerDynamic" {
                    // A preceding power or powerBuffered entry may have replaced this
                    // particular consumer already. Never match a static zero-use one.
                    if patch.and_then(|s| s.dynamic_power.as_ref()).is_some_and(|p| block.has_consumer(p)) {
                        block.remove_consumers(Consumer::is_power);
                    }
                } else if let Some(family) = remove_family(&normalized) {
                    block.remove_consumers(family);
                } else {
                    let mut chars = kind.chars();
                    let class = format!("Consume{}", match chars.next() {
                        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                        None => String::new(),
                    });
                    // ClassMap also contains ConsumeGenerator and its build class;
                    // neither is assignable from a Consume instance.
                    if class == "Consume" || !super::block_class_map::CLASSES.iter().any(|(simple, _)| *simple == class) {
                        warnings.push(format!("Unknown consumer type '{kind}' (Class: {class}) in consume: remove."));
                    }
                }
            }
            continue;
        }
        let consumer = match name.as_str() {
            "item" => {
                // ContentParser.find checks the literal name first. During a patch
                // finishParsing has cleared currentMod; declarations still have it.
                let name = string(value)?;
                let id = registry.id(ContentType::Item, &name).or_else(|| {
                    if patch.is_some() { return None; }
                    registry.id(ContentType::Item, &registry.transform_name(&name))
                }).ok_or_else(|| format!("No item found with name '{name}'"))?;
                let stack = ItemStackRef::from_item(registry.item_reference(id), 1);
                Consumer::Items(ConsumeItems::new(ItemStackArrayRef::from_stacks(vec![stack])))
            }
            "power" if matches!(value, Jval::Number(_)) => {
                Consumer::Power(ConsumePower::new(number(value)? as f32, 0.0, false))
            }
            "powerBuffered" => Consumer::Power(ConsumePower::new(0.0, number(value)? as f32, true)),
            "power" => {
                let mut value_out = Consumer::Power(ConsumePower::new(0.0, 0.0, false));
                fields(&mut value_out, value, registry, reader, &mut warnings)?;
                value_out
            }
            "items" | "itemsBoost" => {
                let mut out = Consumer::Items(ConsumeItems::new(ItemStackArrayRef::empty()));
                if matches!(value, Jval::Array(_)) {
                    let Consumer::Items(items) = &mut out else {
                        unreachable!()
                    };
                    reader.assign(Field::ItemStackArray(&mut items.items), value, registry, &mut warnings)?;
                } else if name == "items" && matches!(value, Jval::String(_)) {
                    let Consumer::Items(items) = &mut out else {
                        unreachable!()
                    };
                    reader.assign(
                        Field::ItemStackArray(&mut items.items),
                        &Jval::Array(vec![value.clone()]),
                        registry,
                        &mut warnings,
                    )?;
                } else {
                    fields(&mut out, value, registry, reader, &mut warnings)?;
                }
                out
            }
            "liquid" => {
                let mut stack = None;
                if matches!(value, Jval::String(_)) {
                    reader.assign(Field::OptionalLiquidStack(&mut stack), value, registry, &mut warnings)?;
                    let stack = stack.unwrap();
                    Consumer::Liquid(ConsumeLiquid::new(stack.liquid, stack.amount))
                } else {
                    let mut out = Consumer::Liquid(ConsumeLiquid::serialization());
                    fields(&mut out, value, registry, reader, &mut warnings)?;
                    out
                }
            }
            "liquids" | "liquidsBoost" => {
                let mut out = Consumer::Liquids(ConsumeLiquids::new(Vec::new()));
                if matches!(value, Jval::Array(_)) {
                    let mut stacks = None;
                    reader.assign(Field::OptionalLiquidStacks(&mut stacks), value, registry, &mut warnings)?;
                    let Consumer::Liquids(liquids) = &mut out else {
                        unreachable!()
                    };
                    liquids.liquids = RequirementArray::new(stacks.unwrap());
                } else {
                    fields(&mut out, value, registry, reader, &mut warnings)?;
                }
                out
            }
            "coolant" => {
                let mut out = Consumer::Coolant(ConsumeCoolant::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            "liquidFlammable" => {
                let mut out = Consumer::LiquidFlammable(ConsumeLiquidFlammable::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            "itemFlammable" => {
                let mut out = Consumer::ItemFlammable(ConsumeItemFlammable::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            "itemExplosive" => {
                let mut out = Consumer::ItemExplosive(ConsumeItemExplosive::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            "itemRadioactive" => {
                let mut out = Consumer::ItemRadioactive(ConsumeItemRadioactive::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            "itemCharged" => {
                let mut out = Consumer::ItemCharged(ConsumeItemCharged::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            "itemList" => {
                let mut out = Consumer::ItemList(ConsumeItemList::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            "itemExplode" => {
                let mut out = Consumer::ItemExplode(ConsumeItemExplode::default());
                fields(&mut out, value, registry, reader, &mut warnings)?;
                out
            }
            name => return Err(format!("Unknown consumption type '{name}'")),
        };
        // ContentParser checks required references before the consumer is applied.
        // Return through resetCons rather than entering apply with a null stack.
        match &consumer {
            Consumer::Liquid(c) if c.liquid.is_none() => {
                return Err("'liquid' in ConsumeLiquid is missing!".into());
            }
            Consumer::Items(c) => {
                if c.items.is_null() {
                    return Err("'items' in ConsumeItems is missing!".into());
                }
                for stack in c.items.borrow().iter() {
                    let stack = stack.as_ref().ok_or("Null stack in ConsumeItems.items")?;
                    if stack.borrow().item.is_none() {
                        return Err("'item' in ItemStack is missing!".into());
                    }
                }
            }
            _ => {}
        }
        let consumer = block.add_consumer(consumer);
        if name == "itemsBoost" || name == "liquidsBoost" {
            let mut base = consumer.base_mut();
            base.optional = true;
            base.booster = true;
        }
    }
    Ok(warnings)
}

// Dynamic, payload, and conditional-power classes participate in Java's
// isAssignableFrom removal; readBlockConsumers adds no constructor keys for them.
fn remove_family(name: &str) -> Option<fn(&Consumer) -> bool> {
    Some(match name {
        "power" => |value| matches!(value, Consumer::Power(_) | Consumer::PowerCondition(_)),
        "powerCondition" => |value| matches!(value, Consumer::PowerCondition(_)),
        "items" => |value| matches!(value, Consumer::Items(_)),
        "itemDynamic" => |value| matches!(value, Consumer::ItemDynamic(_)),
        "liquid" => |value| matches!(value, Consumer::Liquid(_) | Consumer::LandingPadLiquid(_)),
        "liquids" => |value| matches!(value, Consumer::Liquids(_)),
        "liquidsDynamic" => |value| matches!(value, Consumer::LiquidsDynamic(_)),
        "payloadDynamic" => |value| matches!(value, Consumer::PayloadDynamic(_)),
        "payloadFilter" => |value| matches!(value, Consumer::PayloadFilter(_)),
        "payloads" => |value| matches!(value, Consumer::Payloads(_)),
        "itemFilter" => |value| {
            matches!(
                value,
                Consumer::ItemFilter(_)
                    | Consumer::ItemExplode(_)
                    | Consumer::ItemList(_)
                    | Consumer::ItemEfficiency(_)
                    | Consumer::ItemCharged(_)
                    | Consumer::ItemFlammable(_)
                    | Consumer::ItemExplosive(_)
                    | Consumer::ItemRadioactive(_)
            )
        },
        "itemEfficiency" => |value| {
            matches!(
                value,
                Consumer::ItemEfficiency(_)
                    | Consumer::ItemCharged(_)
                    | Consumer::ItemFlammable(_)
                    | Consumer::ItemExplosive(_)
                    | Consumer::ItemRadioactive(_)
            )
        },
        "itemFlammable" => |value| matches!(value, Consumer::ItemFlammable(_)),
        "itemExplosive" => |value| matches!(value, Consumer::ItemExplosive(_)),
        "itemExplode" => |value| matches!(value, Consumer::ItemExplode(_)),
        "itemRadioactive" => |value| matches!(value, Consumer::ItemRadioactive(_)),
        "itemCharged" => |value| matches!(value, Consumer::ItemCharged(_)),
        "itemList" => |value| matches!(value, Consumer::ItemList(_)),
        "liquidBase" => |value| {
            matches!(
                value,
                Consumer::Liquid(_)
                    | Consumer::LandingPadLiquid(_)
                    | Consumer::LiquidFilter(_)
                    | Consumer::LiquidFlammable(_)
                    | Consumer::Coolant(_)
            )
        },
        "liquidFilter" => |value| {
            matches!(
                value,
                Consumer::LiquidFilter(_) | Consumer::LiquidFlammable(_) | Consumer::Coolant(_)
            )
        },
        "liquidFlammable" => |value| matches!(value, Consumer::LiquidFlammable(_)),
        "coolant" => |value| matches!(value, Consumer::Coolant(_)),
        _ => return None,
    })
}

fn duration_multipliers(
    consumer: &mut Consumer,
) -> Option<&mut Option<crate::type_::item::ItemMultiplierMap>> {
    match consumer {
        Consumer::ItemEfficiency(c) => Some(&mut c.item_duration_multipliers),
        Consumer::ItemCharged(c) => Some(&mut c.item_duration_multipliers),
        Consumer::ItemFlammable(c) => Some(&mut c.item_duration_multipliers),
        Consumer::ItemExplosive(c) => Some(&mut c.item_duration_multipliers),
        Consumer::ItemRadioactive(c) => Some(&mut c.item_duration_multipliers),
        _ => None,
    }
}

/// ContentParser.readFields merges ObjectFloatMap fields when their object has
/// `add: true`; otherwise it replaces the field. Item keys use the active mod
/// lookup and values are narrowed to Java float just like the other maps.
fn item_multiplier_map(
    value: &Jval,
    registry: &ContentRegistry,
    reader: &mut impl ConsumerFields,
    warnings: &mut Vec<String>,
) -> Result<(crate::type_::item::ItemMultiplierMap, bool), String> {
    let mut merge = false;
    let mut map_value = value.clone();
    if let Jval::Object(entries) = value {
        if let Some((index, (_, flag))) = entries.iter().enumerate().find(|(_, (name, _))| name == "add") {
            if matches!(flag, Jval::Bool(true)) {
                merge = true;
                let mut entries = entries.clone();
                entries.remove(index);
                map_value = Jval::Object(entries);
            }
        }
    }

    let mut multipliers = std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
    reader.assign(
        Field::ItemMultiplierMap(&mut multipliers),
        &map_value,
        registry,
        warnings,
    )?;
    Ok((multipliers, merge))
}

fn fields(
    consumer: &mut Consumer,
    value: &Jval,
    registry: &ContentRegistry,
    reader: &mut impl ConsumerFields,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let Jval::Object(fields) = value else {
        return Err("Consumer constructor requires an object".into());
    };
    for (name, value) in fields {
        if name == "itemDurationMultipliers" {
            if let Some(slot) = duration_multipliers(consumer) {
                *slot = if matches!(value, Jval::Null) {
                    None
                } else {
                    let (multipliers, merge) = item_multiplier_map(value, registry, reader, warnings)?;
                    if merge {
                        if let Some(existing) = slot.as_ref() {
                            existing.borrow_mut().extend(
                                multipliers.borrow().iter().map(|(item, value)| (item.clone(), *value)),
                            );
                            slot.clone()
                        } else {
                            // Java's merge path falls back to assignment when
                            // the nullable map has no existing receiver.
                            Some(multipliers)
                        }
                    } else {
                        Some(multipliers)
                    }
                };
                continue;
            }
        }
        if name == "itemMultipliers" {
            if let Consumer::ItemList(list) = consumer {
                let (multipliers, merge) = item_multiplier_map(value, registry, reader, warnings)?;
                if merge {
                    list.item_multipliers.borrow_mut().extend(
                        multipliers.borrow().iter().map(|(item, value)| (item.clone(), *value)),
                    );
                } else {
                    list.item_multipliers = multipliers;
                }
                continue;
            }
        }
        let mut target = Field::Object(consumer);
        for part in name.split('.') {
            target = target.child(part, registry)?;
        }
        reader.assign(target, value, registry, warnings)?;
    }
    Ok(())
}

impl PatchObject for Consumer {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        if matches!(name, "optional" | "booster" | "update") {
            let base = self.base_mut();
            return Ok(match name {
                "optional" => Field::Bool(&mut base.optional),
                "booster" => Field::Bool(&mut base.booster),
                "update" => Field::Bool(&mut base.update),
                _ => unreachable!(),
            });
        }
        Ok(match (self, name) {
            (Self::Power(value), "usage") => Field::F32(&mut value.usage),
            (Self::Power(value), "capacity") => Field::F32(&mut value.capacity),
            (Self::Power(value), "buffered") => Field::Bool(&mut value.buffered),
            (Self::PowerCondition(value), "usage") => Field::F32(&mut value.power.usage),
            (Self::PowerCondition(value), "capacity") => Field::F32(&mut value.power.capacity),
            (Self::PowerCondition(value), "buffered") => Field::Bool(&mut value.power.buffered),
            (Self::Items(value), "items") => Field::ItemStackArray(&mut value.items),
            (Self::Liquids(value), "liquids") => Field::RequiredLiquids(&mut value.liquids),
            (Self::Liquid(value), "liquid") => {
                Field::OptionalContentRef(&mut value.liquid, ContentType::Liquid)
            }
            (Self::Liquid(value), "amount") => Field::F32(&mut value.amount),
            (Self::LandingPadLiquid(value), "liquid") => {
                Field::OptionalContentRef(&mut value.liquid.liquid, ContentType::Liquid)
            }
            (Self::LandingPadLiquid(value), "amount") => Field::F32(&mut value.liquid.amount),
            (Self::LiquidFilter(value), "amount") => Field::F32(&mut value.amount),
            (Self::LiquidFlammable(value), "amount") => Field::F32(&mut value.amount),
            (Self::LiquidFlammable(value), "minFlammability") => {
                Field::F32(&mut value.min_flammability)
            }
            (Self::Coolant(value), "amount") => Field::F32(&mut value.amount),
            (Self::Coolant(value), "maxTemp") => Field::F32(&mut value.max_temp),
            (Self::Coolant(value), "maxFlammability") => Field::F32(&mut value.max_flammability),
            (Self::Coolant(value), "allowLiquid") => Field::Bool(&mut value.allow_liquid),
            (Self::Coolant(value), "allowGas") => Field::Bool(&mut value.allow_gas),
            (Self::ItemFlammable(value), "minFlammability") => {
                Field::F32(&mut value.min_flammability)
            }
            (Self::ItemExplosive(value), "minExplosiveness") => {
                Field::F32(&mut value.min_explosiveness)
            }
            (Self::ItemExplode(value), "damage") => Field::F32(&mut value.damage),
            (Self::ItemExplode(value), "threshold") => Field::F32(&mut value.threshold),
            (Self::ItemExplode(value), "baseChance") => Field::F32(&mut value.base_chance),
            (Self::ItemExplode(value), "explodeEffect") => Field::EffectName(&mut value.explode_effect),
            (Self::ItemRadioactive(value), "minRadioactivity") => {
                Field::F32(&mut value.min_radioactivity)
            }
            (Self::ItemCharged(value), "minCharge") => Field::F32(&mut value.min_charge),
            (consumer, "itemDurationMultipliers") => Field::ItemMultiplierMap(
                duration_multipliers(consumer)
                    .ok_or("Consumer has no itemDurationMultipliers field")?
                    .as_mut().ok_or("ConsumeItemEfficiency.itemDurationMultipliers is null")?,
            ),
            (Self::ItemList(value), "itemMultipliers") => {
                Field::ItemMultiplierMap(&mut value.item_multipliers)
            }
            (_, name) => {
                return Err(format!(
                    "Consumer field '{name}' typed parser is not implemented"
                ));
            }
        })
    }
}
