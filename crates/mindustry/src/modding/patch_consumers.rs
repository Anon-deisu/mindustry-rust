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
    world::{Block, consumers::*},
};

#[derive(Clone)]
pub(crate) struct Snapshot {
    consumers: Vec<ConsumerRef>,
    has_items: bool,
    has_liquids: bool,
    has_power: bool,
    accepts_items: bool,
}

pub(crate) fn snapshot(world: &World, reference: &ContentRef) -> Snapshot {
    let block = world.resolve_block(reference);
    Snapshot {
        consumers: block.consume_builder.clone(),
        has_items: block.has_items,
        has_liquids: block.has_liquids,
        has_power: block.has_power,
        accepts_items: block.accepts_items,
    }
}
pub(crate) fn restore(world: &mut World, reference: &ContentRef, snapshot: Snapshot, registry: &ContentRegistry) {
    let block = world.blocks.resolve_mut(reference);
    // DataPatcher.java resetCons deliberately leaves data-patch content unchanged.
    if block.content.is_patch_content() { return; }
    block.consume_builder = snapshot.consumers;
    reinitialize(world, reference, registry);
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
    if let Err(error) = read_using(block, value, registry, reader) {
        // This restoration is the original DataPatcher resetCons exception path.
        restore(world, reference, previous, registry);
        return Err(error);
    }
    reinitialize(world, reference, registry);
    Ok(())
}

/// Preserve BaseTurret's virtual reinitializeConsumers before the base arrays
/// are rebuilt. Coolant is the same original consumer, even after a patch has
/// removed it from consumeBuilder.
fn reinitialize(world: &mut World, reference: &ContentRef, registry: &ContentRegistry) {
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
        &world.items[..registry.count(ContentType::Item)],
        &world.liquids[..registry.count(ContentType::Liquid)],
    );
}

pub(crate) fn read(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    read_using(block, value, registry, &mut ScalarFields)
}

pub(crate) fn read_with_assets(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<(), String> {
    read_using(block, value, registry, assets)
}

fn read_using(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    reader: &mut impl ConsumerFields,
) -> Result<(), String> {
    for warning in read_declared_using(block, value, registry, reader)? {
        eprintln!("{warning}");
    }
    Ok(())
}

pub(crate) fn read_declared(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Vec<String>, String> {
    read_declared_using(block, value, registry, &mut ScalarFields)
}

pub(crate) fn read_declared_with_assets(
    block: &mut Block,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    read_declared_using(block, value, registry, assets)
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
                let family = match remove_family(if kind == "all" || normalized != "all" { &normalized } else { &kind }) {
                    Ok(family) => family,
                    Err(error) => {
                        let mut chars = kind.chars();
                        let class = format!("Consume{}", match chars.next() {
                            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                            None => String::new(),
                        });
                        if super::block_class_map::CLASSES.iter().any(|(simple, _)| *simple == class) && class != "Consume" {
                            return Err(error);
                        }
                        warnings.push(format!("Unknown consumer type '{kind}' (Class: {class}) in consume: remove."));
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
                fields(&mut value_out, value, registry, reader, &mut warnings)?;
                value_out
            }
            "items" | "itemsBoost" => {
                let mut out = Consumer::Items(ConsumeItems::new(Vec::new()));
                if matches!(value, Jval::Array(_)) {
                    let Consumer::Items(items) = &mut out else {
                        unreachable!()
                    };
                    reader.assign(Field::RequiredItems(&mut items.items), value, registry, &mut warnings)?;
                } else if name == "items" && matches!(value, Jval::String(_)) {
                    let Consumer::Items(items) = &mut out else {
                        unreachable!()
                    };
                    reader.assign(
                        Field::RequiredItems(&mut items.items),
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
                    let mut out = Consumer::Liquid(ConsumeLiquid::new(-1, 0.0));
                    fields(&mut out, value, registry, reader, &mut warnings)?;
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
fn remove_family(name: &str) -> Result<fn(&Consumer) -> bool, String> {
    Ok(match name {
        "all" => |_| true,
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
        name => {
            return Err(format!(
                "Consume class '{name}' typed removal is not implemented"
            ));
        }
    })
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
        if let Consumer::ItemCharged(charged) = &mut *consumer {
            if name == "itemDurationMultipliers" {
                charged.item_duration_multipliers = if matches!(value, Jval::Null) {
                    None
                } else {
                    let mut multipliers = std::collections::BTreeMap::new();
                    reader.assign(
                        Field::ContentFloatMap(&mut multipliers, ContentType::Item),
                        value,
                        registry,
                        warnings,
                    )?;
                    Some(multipliers)
                };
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
            (Self::ItemExplode(value), "explodeEffect") => Field::EffectName(&mut value.explode_effect),
            (Self::ItemRadioactive(value), "minRadioactivity") => {
                Field::F32(&mut value.min_radioactivity)
            }
            (Self::ItemCharged(value), "minCharge") => Field::F32(&mut value.min_charge),
            (Self::ItemCharged(value), "itemDurationMultipliers") => Field::ContentFloatMap(
                value.item_duration_multipliers.as_mut().ok_or(
                    "ConsumeItemCharged.itemDurationMultipliers is null",
                )?,
                ContentType::Item,
            ),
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
