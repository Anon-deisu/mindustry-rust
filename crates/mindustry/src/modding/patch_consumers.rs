// Source: core/src/mindustry/mod/ContentParser.java (readBlockConsumers)
//! Typed consumer parsing. The DataPatcher caller owns snapshots and the
//! subclass reinitializeConsumers dispatch after these source-order edits.
use super::patch_fields::{Field, PatchObject, number, string};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    type_::ItemStack,
    world::{Block, consumers::*},
};

#[derive(Clone)]
pub(crate) struct Snapshot {
    consumers: Vec<ConsumerRef>,
    /// Keep PayloadLoader's ConsumePowerDynamic identity so a
    /// `remove: powerDynamic` patch can remove exactly that consumer and keep
    /// the loader's requested-power dispatch in sync.
    dynamic_power: Option<ConsumerRef>,
    has_items: bool,
    has_liquids: bool,
    has_power: bool,
    accepts_items: bool,
}

pub(crate) fn snapshot(world: &World, reference: &ContentRef) -> Snapshot {
    let block = world.resolve_block(reference);
    let dynamic_power = world
        .payloads
        .definitions
        .get(&reference.object_id())
        .and_then(|definition| {
            let definition = definition.borrow();
            let active = matches!(
                &*definition,
                crate::world::blocks::payloads::PayloadDefinition::Loader(config)
                    if config.dynamic_power_active
            );
            active.then(|| block.cons_power.clone()).flatten()
        });
    Snapshot {
        consumers: block.consume_builder.clone(),
        dynamic_power,
        has_items: block.has_items,
        has_liquids: block.has_liquids,
        has_power: block.has_power,
        accepts_items: block.accepts_items,
    }
}
pub(crate) fn restore(
    world: &mut World,
    reference: &ContentRef,
    snapshot: Snapshot,
    registry: &ContentRegistry,
) {
    let block = world.blocks.resolve_mut(reference);
    // DataPatcher.java resetCons deliberately leaves data-patch content unchanged.
    if block.content.is_patch_content() {
        return;
    }
    let dynamic_power = snapshot.dynamic_power.clone();
    block.consume_builder = snapshot.consumers;
    reinitialize(world, reference, registry, dynamic_power.as_ref());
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
    let previous = snapshot(world, reference);
    let block = world.blocks.resolve_mut(reference);
    // DataPatcher's special consumes branch resets only this capability before
    // parsing. Consumer.apply or outputsPower restore it in reinitialization.
    block.has_power = false;
    if let Err(error) =
        read_with_dynamic_power(block, value, registry, previous.dynamic_power.as_ref())
    {
        // This restoration is the original DataPatcher resetCons exception path.
        restore(world, reference, previous, registry);
        return Err(error);
    }
    reinitialize(world, reference, registry, previous.dynamic_power.as_ref());
    Ok(())
}

/// Preserve BaseTurret's virtual reinitializeConsumers before the base arrays
/// are rebuilt. Coolant is the same original consumer, even after a patch has
/// removed it from consumeBuilder.
fn reinitialize(
    world: &mut World,
    reference: &ContentRef,
    registry: &ContentRegistry,
    dynamic_power: Option<&ConsumerRef>,
) {
    let block = world.blocks.resolve_mut(reference);
    let turrets = &world.defense.turrets;
    if let Some(config) = turrets.blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = turrets.point_blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = turrets.tractor_blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = world.defense.blocks.get(&reference.object_id()) {
        if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) =
            &*config.borrow()
        {
            config.base.check_init_coolant(block);
        }
    }
    block.reinitialize_consumers(
        &world.items[..registry.count(ContentType::Item)],
        &world.liquids[..registry.count(ContentType::Liquid)],
    );
    if let Some(dynamic_power) = dynamic_power {
        let definition = world
            .payloads
            .definitions
            .get(&reference.object_id())
            .cloned();
        if let Some(definition) = definition {
            let mut definition = definition.borrow_mut();
            if let crate::world::blocks::payloads::PayloadDefinition::Loader(config) =
                &mut *definition
            {
                config.dynamic_power_active = block.has_consumer(dynamic_power);
            }
        }
    }
}

pub(crate) fn read(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    for warning in read_declared_with_dynamic_power(block, value, registry, None)? {
        eprintln!("{warning}");
    }
    Ok(())
}

pub(crate) fn read_declared(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Vec<String>, String> {
    read_declared_with_dynamic_power(block, value, registry, None)
}

fn read_with_dynamic_power(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    dynamic_power: Option<&ConsumerRef>,
) -> Result<(), String> {
    for warning in read_declared_with_dynamic_power(block, value, registry, dynamic_power)? {
        eprintln!("{warning}");
    }
    Ok(())
}

fn read_declared_with_dynamic_power(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    dynamic_power: Option<&ConsumerRef>,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    let Jval::Object(entries) = value else {
        return Err("consumes must be an object".into());
    };
    for (name, value) in entries {
        if name == "remove" {
            let kinds: Vec<String> = match value {
                Jval::Array(values) => values.iter().map(string).collect::<Result<_, _>>()?,
                value => vec![string(value)?],
            };
            for kind in kinds {
                let mut chars = kind.chars();
                let normalized = match chars.next() {
                    Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                };
                if matches!(normalized.as_str(), "powerDynamic" | "consumePowerDynamic") {
                    if let Some(consumer) =
                        dynamic_power.filter(|consumer| block.has_consumer(consumer))
                    {
                        block.remove_consumer_ref(consumer);
                    } else {
                        block.remove_consumers(|consumer| {
                            matches!(consumer, Consumer::PowerDynamic(_))
                        });
                    }
                    continue;
                }
                let family = match remove_family(if kind == "all" || normalized != "all" {
                    &normalized
                } else {
                    &kind
                }) {
                    Ok(family) => family,
                    Err(error) => {
                        let class = if kind.starts_with("Consume") {
                            kind.clone()
                        } else if let Some(rest) = kind.strip_prefix("consume") {
                            let mut rest = rest.chars();
                            format!(
                                "Consume{}",
                                match rest.next() {
                                    Some(first) =>
                                        first.to_uppercase().collect::<String>() + rest.as_str(),
                                    None => String::new(),
                                }
                            )
                        } else {
                            let mut chars = kind.chars();
                            format!(
                                "Consume{}",
                                match chars.next() {
                                    Some(first) =>
                                        first.to_uppercase().collect::<String>() + chars.as_str(),
                                    None => String::new(),
                                }
                            )
                        };
                        if super::block_class_map::CLASSES
                            .iter()
                            .any(|(simple, _)| *simple == class)
                            && class != "Consume"
                        {
                            return Err(error);
                        }
                        warnings.push(format!(
                            "Unknown consumer type '{kind}' (Class: {class}) in consume: remove."
                        ));
                        continue;
                    }
                };
                block.remove_consumers(family);
            }
            continue;
        }
        let consumer = match name.as_str() {
            "power" if matches!(value, Jval::Number(_)) => {
                Consumer::Power(ConsumePower::new(number(value)? as f32, 0.0, false))
            }
            "powerBuffered" => Consumer::Power(ConsumePower::new(0.0, number(value)? as f32, true)),
            "power" => {
                let mut value_out = Consumer::Power(ConsumePower::new(0.0, 0.0, false));
                fields(&mut value_out, value, registry)?;
                value_out
            }
            "item" => {
                let item_name = string(value)?;
                let item = registry
                    .id(ContentType::Item, &item_name)
                    .or_else(|| {
                        registry.id(ContentType::Item, &registry.transform_name(&item_name))
                    })
                    .ok_or_else(|| format!("No item found with name '{item_name}'"))?;
                let mut out = Consumer::Items(ConsumeItems::new(Vec::new()));
                let Consumer::Items(items) = &mut out else {
                    unreachable!()
                };
                items.items = RequirementArray::new(vec![ItemStack::new(item, 1)]);
                out
            }
            "items" | "itemsBoost" => {
                let mut out = Consumer::Items(ConsumeItems::new(Vec::new()));
                if matches!(value, Jval::Array(_)) {
                    let Consumer::Items(items) = &mut out else {
                        unreachable!()
                    };
                    Field::RequiredItems(&mut items.items).assign(value, registry)?;
                } else if name == "items" && matches!(value, Jval::String(_)) {
                    let Consumer::Items(items) = &mut out else {
                        unreachable!()
                    };
                    Field::RequiredItems(&mut items.items)
                        .assign(&Jval::Array(vec![value.clone()]), registry)?;
                } else {
                    fields(&mut out, value, registry)?;
                }
                out
            }
            "liquid" => {
                let mut stack = None;
                if matches!(value, Jval::String(_)) {
                    Field::OptionalLiquidStack(&mut stack).assign(value, registry)?;
                    let stack = stack.unwrap();
                    Consumer::Liquid(ConsumeLiquid::new(stack.liquid, stack.amount))
                } else {
                    let mut out = Consumer::Liquid(ConsumeLiquid::new(-1, 0.0));
                    fields(&mut out, value, registry)?;
                    let Consumer::Liquid(liquid) = &out else {
                        unreachable!()
                    };
                    if liquid.liquid < 0 {
                        return Err("ConsumeLiquid.liquid is required".into());
                    }
                    out
                }
            }
            "liquids" | "liquidsBoost" => {
                let mut out = Consumer::Liquids(ConsumeLiquids::new(Vec::new()));
                if matches!(value, Jval::Array(_)) {
                    let mut stacks = None;
                    Field::OptionalLiquidStacks(&mut stacks).assign(value, registry)?;
                    let Consumer::Liquids(liquids) = &mut out else {
                        unreachable!()
                    };
                    liquids.liquids = RequirementArray::new(stacks.unwrap());
                } else {
                    fields(&mut out, value, registry)?;
                }
                out
            }
            "coolant" => {
                let mut out = Consumer::Coolant(ConsumeCoolant::default());
                fields(&mut out, value, registry)?;
                out
            }
            "liquidFlammable" => {
                let mut out = Consumer::LiquidFlammable(ConsumeLiquidFlammable::default());
                fields(&mut out, value, registry)?;
                out
            }
            "itemFlammable" => {
                let mut out = Consumer::ItemFlammable(ConsumeItemFlammable::default());
                fields(&mut out, value, registry)?;
                out
            }
            "itemExplosive" => {
                let mut out = Consumer::ItemExplosive(ConsumeItemExplosive::default());
                fields(&mut out, value, registry)?;
                out
            }
            "itemRadioactive" => {
                let mut out = Consumer::ItemRadioactive(ConsumeItemRadioactive::default());
                fields(&mut out, value, registry)?;
                out
            }
            "itemCharged" => {
                let mut out = Consumer::ItemCharged(ConsumeItemCharged::default());
                fields(&mut out, value, registry)?;
                out
            }
            "itemList" => {
                let mut out = Consumer::ItemList(ConsumeItemList::default());
                fields(&mut out, value, registry)?;
                out
            }
            "itemExplode" => {
                let mut out = Consumer::ItemExplode(ConsumeItemExplode::default());
                fields(&mut out, value, registry)?;
                out
            }
            name => return Err(format!("Unknown consumption type '{name}'")),
        };
        let consumer = block.add_consumer(consumer);
        if name == "itemsBoost" || name == "liquidsBoost" {
            let mut base = consumer.base_mut();
            base.optional = true;
            base.booster = true;
        }
    }
    Ok(warnings)
}

fn remove_family(input: &str) -> Result<fn(&Consumer) -> bool, String> {
    // ContentParser resolves `Consume` + capitalize(type), while patches in
    // the wild also pass the concrete class name (`ConsumePower`). Normalize
    // both forms to the same typed consumer family before matching.
    let name = if let Some(rest) = input
        .strip_prefix("Consume")
        .or_else(|| input.strip_prefix("consume"))
    {
        if rest.is_empty() {
            "consume".to_owned()
        } else {
            let mut chars = rest.chars();
            chars.next().unwrap().to_lowercase().collect::<String>() + chars.as_str()
        }
    } else {
        let mut chars = input.chars();
        match chars.next() {
            Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    };

    Ok(match name.as_str() {
        "all" => |_| true,
        "power" => |value| matches!(value, Consumer::Power(_) | Consumer::PowerDynamic(_)),
        "powerDynamic" => |value| matches!(value, Consumer::PowerDynamic(_)),
        "items" => |value| matches!(value, Consumer::Items(_)),
        "itemDynamic" => |value| matches!(value, Consumer::ItemDynamic(_)),
        "liquid" => |value| matches!(value, Consumer::Liquid(_) | Consumer::LandingPadLiquid(_)),
        "liquids" => |value| matches!(value, Consumer::Liquids(_)),
        "liquidsDynamic" => |value| matches!(value, Consumer::LiquidsDynamic(_)),
        "payloadDynamic" => |value| matches!(value, Consumer::PayloadDynamic(_)),
        "payloads" => |value| matches!(value, Consumer::Payloads(_)),
        "payloadFilter" => |value| matches!(value, Consumer::PayloadFilter(_)),
        // Java's isAssignableFrom semantics include every concrete subclass.
        "itemFilter" => |value| {
            matches!(
                value,
                Consumer::ItemFilter(_)
                    | Consumer::ItemEfficiency(_)
                    | Consumer::ItemExplode(_)
                    | Consumer::ItemFlammable(_)
                    | Consumer::ItemExplosive(_)
                    | Consumer::ItemRadioactive(_)
                    | Consumer::ItemCharged(_)
                    | Consumer::ItemList(_)
            )
        },
        "itemEfficiency" => |value| {
            matches!(
                value,
                Consumer::ItemEfficiency(_)
                    | Consumer::ItemFlammable(_)
                    | Consumer::ItemExplosive(_)
                    | Consumer::ItemRadioactive(_)
                    | Consumer::ItemCharged(_)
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
        _ => {
            return Err(format!(
                "Consume class '{input}' typed removal is not implemented"
            ));
        }
    })
}

fn fields(consumer: &mut Consumer, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
    let Jval::Object(fields) = value else {
        return Err("Consumer constructor requires an object".into());
    };
    for (name, value) in fields {
        if name == "type" {
            continue;
        }
        if name == "itemDurationMultipliers" {
            let multipliers = match &mut *consumer {
                Consumer::ItemEfficiency(value) => Some(&mut value.item_duration_multipliers),
                Consumer::ItemFlammable(value) => Some(&mut value.item_duration_multipliers),
                Consumer::ItemExplosive(value) => Some(&mut value.item_duration_multipliers),
                Consumer::ItemRadioactive(value) => Some(&mut value.item_duration_multipliers),
                Consumer::ItemCharged(value) => Some(&mut value.item_duration_multipliers),
                _ => None,
            };
            if let Some(multipliers) = multipliers {
                // ContentParser.readFields assigns the nullable ObjectFloatMap
                // as a whole. Preserve null instead of silently creating an
                // empty map, which also keeps DataPatcher rollback lossless.
                // Java's generic readFields supports `{add: true}` for maps;
                // it merges an existing map and assigns a new one when the
                // nullable field is still null.
                if let Jval::Object(entries) = value {
                    let merge = entries
                        .iter()
                        .any(|(name, value)| name == "add" && matches!(value, Jval::Bool(true)));
                    if merge {
                        let entries = entries
                            .iter()
                            .filter(|(name, _)| name != "add")
                            .cloned()
                            .collect();
                        let mut read = std::collections::BTreeMap::new();
                        Field::ContentFloatMap(&mut read, ContentType::Item)
                            .assign(&Jval::Object(entries), registry)?;
                        if let Some(map) = multipliers.as_mut() {
                            map.extend(read);
                        } else {
                            *multipliers = Some(read);
                        }
                    } else {
                        Field::OptionalContentFloatMap(multipliers, ContentType::Item)
                            .assign(value, registry)?;
                    }
                } else {
                    Field::OptionalContentFloatMap(multipliers, ContentType::Item)
                        .assign(value, registry)?;
                }
                continue;
            }
        }
        let mut target = Field::Object(consumer);
        for part in name.split('.') {
            target = target.child(part, registry)?;
        }
        target.assign(value, registry)?;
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
        if name == "multiplier" {
            let base = self.base_mut();
            return match &mut base.multiplier {
                crate::world::consumers::ConsumeMultiplier::Constant(value) => {
                    Ok(Field::F32(value))
                }
                crate::world::consumers::ConsumeMultiplier::Function(_) => {
                    Err("Consumer field 'multiplier' cannot edit a function multiplier".into())
                }
            };
        }
        Ok(match (self, name) {
            (Self::Power(value), "usage") => Field::F32(&mut value.usage),
            (Self::Power(value), "capacity") => Field::F32(&mut value.capacity),
            (Self::Power(value), "buffered") => Field::Bool(&mut value.buffered),
            (Self::Items(value), "items") => Field::RequiredItems(&mut value.items),
            (Self::Liquids(value), "liquids") => Field::RequiredLiquids(&mut value.liquids),
            (Self::Liquid(value), "liquid") => {
                Field::Content(&mut value.liquid, ContentType::Liquid)
            }
            (Self::Liquid(value), "amount") => Field::F32(&mut value.amount),
            (Self::LandingPadLiquid(value), "liquid") => {
                Field::Content(&mut value.liquid.liquid, ContentType::Liquid)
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
            (Self::ItemExplode(value), "explodeEffect") => {
                Field::EffectName(&mut value.explode_effect)
            }
            (Self::ItemRadioactive(value), "minRadioactivity") => {
                Field::F32(&mut value.min_radioactivity)
            }
            (Self::ItemCharged(value), "minCharge") => Field::F32(&mut value.min_charge),
            (Self::ItemEfficiency(value), "itemDurationMultipliers") => {
                Field::OptionalContentFloatMap(
                    &mut value.item_duration_multipliers,
                    ContentType::Item,
                )
            }
            (Self::ItemFlammable(value), "itemDurationMultipliers") => {
                Field::OptionalContentFloatMap(
                    &mut value.item_duration_multipliers,
                    ContentType::Item,
                )
            }
            (Self::ItemExplosive(value), "itemDurationMultipliers") => {
                Field::OptionalContentFloatMap(
                    &mut value.item_duration_multipliers,
                    ContentType::Item,
                )
            }
            (Self::ItemRadioactive(value), "itemDurationMultipliers") => {
                Field::OptionalContentFloatMap(
                    &mut value.item_duration_multipliers,
                    ContentType::Item,
                )
            }
            (Self::ItemCharged(value), "itemDurationMultipliers") => {
                Field::OptionalContentFloatMap(
                    &mut value.item_duration_multipliers,
                    ContentType::Item,
                )
            }
            (Self::ItemList(value), "itemMultipliers") => {
                Field::ContentFloatMap(&mut value.item_multipliers, ContentType::Item)
            }
            (_, name) => {
                return Err(format!(
                    "Consumer field '{name}' typed parser is not implemented"
                ));
            }
        })
    }
}
