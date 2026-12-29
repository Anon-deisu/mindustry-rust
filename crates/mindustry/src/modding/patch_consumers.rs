// Source: core/src/mindustry/mod/DataPatcher.java (consumes / resetCons)
//! Patch snapshots and virtual reinitialization around ContentParser's
//! shared reader. Consumer fields use the same object in either path.
use super::patch_fields::{Field, PatchObject};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    world::consumers::{Consumer, ConsumerRef},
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
    let mut warnings = Vec::new();
    let result = apply_with_warnings(world, reference, value, registry, &mut warnings);
    for warning in warnings {
        crate::arc::util::log::warn!("{warning}");
    }
    result
}

pub(super) fn apply_with_warnings(
    world: &mut World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let previous = snapshot(world, reference);
    let block = world.blocks.resolve_mut(reference);
    // DataPatcher's special consumes branch resets only this capability before
    // parsing. Consumer.apply or outputsPower restore it in reinitialization.
    block.has_power = false;
    let result = super::block_content::consumers::read(world, reference, value, registry, warnings);
    if let Err(error) = result {
        // This restoration is the original DataPatcher resetCons exception path.
        restore(world, reference, previous, registry);
        return Err(error);
    }
    reinitialize(world, reference, registry);
    Ok(())
}

pub(crate) fn with_field<R>(
    receiver: &ConsumerRef,
    path: &[String],
    registry: &ContentRegistry,
    operation: impl FnOnce(Field<'_>) -> Result<R, String>,
) -> Result<R, String> {
    let mut consumer = receiver.borrow_mut();
    let mut field = Field::Object(&mut *consumer);
    for part in path {
        field = field.child(part, registry)?;
    }
    operation(field)
}

/// Preserve BaseTurret's virtual reinitializeConsumers before the base arrays
/// are rebuilt. Coolant is the same original consumer, even after a patch has
/// removed it from consumeBuilder.
fn reinitialize(world: &mut World, reference: &ContentRef, registry: &ContentRegistry) {
    let block = world.blocks.resolve_mut(reference);
    let turrets = &world.defense.turrets;
    if let Some(config) = turrets.blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = turrets.base_blocks.get(&reference.object_id()) {
        config.borrow().check_init_coolant(block);
    } else if let Some(config) = turrets.reload_blocks.get(&reference.object_id()) {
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
    if let Some(definition) = world.payloads.definitions.get(&reference.object_id()) {
        use crate::world::blocks::payloads::PayloadDefinition;
        let mut definition = definition.borrow_mut();
        let loader = match &mut *definition {
            PayloadDefinition::Loader(loader) => loader,
            PayloadDefinition::Unloader(unloader) => &mut unloader.loader,
            _ => return,
        };
        // The original references are restored by resetCons. Follow the
        // installed consumer, not the editable loadPowerDynamic init switch.
        loader.dynamic_power_active = block
            .cons_power
            .as_ref()
            .is_some_and(|power| matches!(&*power.borrow(), Consumer::PowerDynamic(_)));
    }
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
            (Self::TurretLiquidAmmo(value), "amount") => Field::F32(&mut value.amount),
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
            (_, "filter") => return Err("Consumer callbacks cannot be edited".into()),
            (Self::Payloads(value), "payloads") => {
                Field::Plans(super::patch_plans::PlanField::Payloads(&mut value.payloads))
            }
            (Self::PayloadDynamic(_), "payloads") => {
                return Err("Consumer callbacks cannot be edited".into());
            }
            (_, name) => return Err(format!("Unknown Consumer field '{name}'")),
        })
    }
}
