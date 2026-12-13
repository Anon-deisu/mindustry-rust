// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/payloads/{PayloadConveyor,PayloadRouter}.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
// Source: core/src/mindustry/world/blocks/payloads/{PayloadBlock,PayloadSource,PayloadVoid}.java
// Source: core/src/mindustry/world/blocks/payloads/{PayloadLoader,PayloadUnloader,PayloadDeconstructor}.java
// Source: core/src/mindustry/world/blocks/payloads/{BlockProducer,Constructor}.java
// Source: core/src/mindustry/world/blocks/production/SingleBlockProducer.java
// Source: core/src/mindustry/world/blocks/units/UnitBlock.java
use super::patch_fields::Field;
use crate::{
    ContentId,
    core::World,
    content::{Blocks, ContentRegistry},
    ctype::{ContentRef, ContentType},
    world::{
        Block, BlockClass, Definition,
        blocks::production::SingleBlockProducer,
        blocks::units::UnitBlock,
        blocks::payloads::{
            BlockProducer, Constructor,
            PayloadBlock, PayloadConveyor, PayloadDefinition, PayloadExtraDefinition,
            PayloadLoader, PayloadUnloader, payload_deconstructor::PayloadDeconstructor,
            payload_mass_driver::PayloadMassDriver,
            PayloadRouter, PayloadVoid, payload_source::PayloadSource,
        },
    },
};

pub(super) fn construct(
    world: &mut World, class: BlockClass, id: ContentId, name: &str,
    registry: &ContentRegistry,
) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::PayloadBlock => (
            "PayloadBlock", PayloadDefinition::Block(PayloadBlock::new(&mut block)),
        ),
        BlockClass::UnitBlock => (
            "UnitBlock", PayloadDefinition::UnitBlock(UnitBlock::new(&mut block)),
        ),
        BlockClass::Constructor => (
            "Constructor", PayloadDefinition::Constructor(Constructor::new(&mut block)),
        ),
        BlockClass::SingleBlockProducer => (
            "SingleBlockProducer",
            PayloadDefinition::SingleBlockProducer(SingleBlockProducer::new(
                &mut block, registry.block_builtin_reference(Blocks::ROUTER),
            )),
        ),
        BlockClass::PayloadConveyor => (
            "PayloadConveyor", PayloadDefinition::Conveyor(PayloadConveyor::new(&mut block)),
        ),
        BlockClass::PayloadRouter => (
            "PayloadRouter", PayloadDefinition::Router(PayloadRouter::new(&mut block)),
        ),
        BlockClass::PayloadMassDriver => (
            "PayloadMassDriver",
            PayloadDefinition::Extra(PayloadExtraDefinition::MassDriver(
                PayloadMassDriver::new(&mut block),
            )),
        ),
        BlockClass::PayloadLoader => (
            "PayloadLoader", PayloadDefinition::Loader(PayloadLoader::new(&mut block)),
        ),
        BlockClass::PayloadUnloader => (
            "PayloadUnloader", PayloadDefinition::Unloader(PayloadUnloader::new(&mut block)),
        ),
        BlockClass::PayloadDeconstructor => (
            "PayloadDeconstructor",
            PayloadDefinition::Extra(PayloadExtraDefinition::Deconstructor(
                PayloadDeconstructor::new(&mut block),
            )),
        ),
        BlockClass::PayloadSource => (
            "PayloadSource",
            PayloadDefinition::Extra(PayloadExtraDefinition::Source(PayloadSource::new(&mut block))),
        ),
        BlockClass::PayloadVoid => (
            "PayloadVoid", PayloadDefinition::Void(PayloadVoid::new(&mut block)),
        ),
        _ => unreachable!("payload declaration class"),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.payloads.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), definition),
    );
    reference
}

pub(super) fn definition(world: &World, reference: &ContentRef) -> Option<Definition<PayloadDefinition>> {
    world.payloads.definitions.get(&reference.object_id()).filter(|definition| {
        matches!(
            &*definition.borrow(),
            PayloadDefinition::Block(_)
                | PayloadDefinition::UnitBlock(_)
                | PayloadDefinition::Constructor(_)
                | PayloadDefinition::SingleBlockProducer(_)
                | PayloadDefinition::Conveyor(_)
                | PayloadDefinition::Router(_)
                | PayloadDefinition::Extra(PayloadExtraDefinition::MassDriver(_))
                | PayloadDefinition::Loader(_)
                | PayloadDefinition::Unloader(_)
                | PayloadDefinition::Extra(PayloadExtraDefinition::Deconstructor(_))
                | PayloadDefinition::Extra(PayloadExtraDefinition::Source(_))
                | PayloadDefinition::Void(_)
        )
    }).cloned()
}

/// Return the actual member for both deferred declarations and patch/undo.
/// Block fields are handled by the caller after the subtype borrow ends.
pub(super) fn field<'a>(definition: &'a mut PayloadDefinition, name: &str) -> Option<Field<'a>> {
    match definition {
        PayloadDefinition::Block(payload) => payload_field(payload, name),
        PayloadDefinition::UnitBlock(unit) => payload_field(&mut unit.payload, name),
        PayloadDefinition::Constructor(config) => match name {
            "filter" => Some(Field::ContentRefVec(&mut config.filter, ContentType::Block)),
            "minBlockSize" => Some(Field::I32(&mut config.min_block_size)),
            "maxBlockSize" => Some(Field::I32(&mut config.max_block_size)),
            _ => producer_field(&mut config.producer, name),
        },
        PayloadDefinition::SingleBlockProducer(config) => match name {
            "result" => Some(Field::Block(&mut config.result)),
            _ => producer_field(&mut config.producer, name),
        },
        PayloadDefinition::Conveyor(conveyor) => conveyor_field(conveyor, name),
        PayloadDefinition::Router(router) => match name {
            "invert" => Some(Field::Bool(&mut router.invert)),
            _ => conveyor_field(&mut router.conveyor, name),
        },
        PayloadDefinition::Extra(PayloadExtraDefinition::MassDriver(driver)) => match name {
            "range" => Some(Field::F32(&mut driver.range)),
            "rotateSpeed" => Some(Field::F32(&mut driver.rotate_speed)),
            "length" => Some(Field::F32(&mut driver.length)),
            "knockback" => Some(Field::F32(&mut driver.knockback)),
            "reload" => Some(Field::F32(&mut driver.reload)),
            "chargeTime" => Some(Field::F32(&mut driver.charge_time)),
            "maxPayloadSize" => Some(Field::F32(&mut driver.max_payload_size)),
            "grabWidth" => Some(Field::F32(&mut driver.grab_width)),
            "grabHeight" => Some(Field::F32(&mut driver.grab_height)),
            "shootEffect" => Some(Field::EffectName(&mut driver.shoot_effect)),
            "smokeEffect" => Some(Field::EffectName(&mut driver.smoke_effect)),
            "receiveEffect" => Some(Field::EffectName(&mut driver.receive_effect)),
            "shootSound" => Some(Field::SoundName(&mut driver.shoot_sound)),
            "receiveSound" => Some(Field::SoundName(&mut driver.receive_sound)),
            "shootSoundVolume" => Some(Field::F32(&mut driver.shoot_sound_volume)),
            "shake" => Some(Field::F32(&mut driver.shake)),
            "transferEffect" => Some(Field::EffectName(&mut driver.transfer_effect)),
            _ => payload_field(&mut driver.payload, name),
        },
        PayloadDefinition::Loader(loader) => loader_field(loader, name),
        PayloadDefinition::Unloader(unloader) => match name {
            "offloadSpeed" => Some(Field::I32(&mut unloader.offload_speed)),
            "maxPowerUnload" => Some(Field::F32(&mut unloader.max_power_unload)),
            _ => loader_field(&mut unloader.loader, name),
        },
        PayloadDefinition::Extra(PayloadExtraDefinition::Deconstructor(config)) => match name {
            "maxPayloadSize" => Some(Field::F32(&mut config.max_payload_size)),
            "deconstructSpeed" => Some(Field::F32(&mut config.deconstruct_speed)),
            "dumpRate" => Some(Field::I32(&mut config.dump_rate)),
            "itemBuffer" => Some(Field::I32(&mut config.item_buffer)),
            _ => payload_field(&mut config.payload, name),
        },
        PayloadDefinition::Extra(PayloadExtraDefinition::Source(source)) => {
            payload_field(&mut source.payload, name)
        }
        PayloadDefinition::Void(void) => match name {
            "incinerateEffect" => Some(Field::EffectName(&mut void.incinerate_effect)),
            "incinerateSound" => Some(Field::SoundName(&mut void.incinerate_sound)),
            _ => payload_field(&mut void.payload, name),
        },
        _ => None,
    }
}

fn producer_field<'a>(config: &'a mut BlockProducer, name: &str) -> Option<Field<'a>> {
    match name {
        "buildSpeed" => Some(Field::F32(&mut config.build_speed)),
        _ => payload_field(&mut config.payload, name),
    }
}

fn conveyor_field<'a>(config: &'a mut PayloadConveyor, name: &str) -> Option<Field<'a>> {
    Some(match name {
        "moveTime" => Field::F32(&mut config.move_time),
        "moveForce" => Field::F32(&mut config.move_force),
        "interp" => Field::Interp(&mut config.interp),
        "payloadLimit" => Field::F32(&mut config.payload_limit),
        "pushUnits" => Field::Bool(&mut config.push_units),
        _ => return None,
    })
}

fn loader_field<'a>(config: &'a mut PayloadLoader, name: &str) -> Option<Field<'a>> {
    match name {
        "timerLoad" => Some(Field::Usize(&mut config.timer_load)),
        "loadTime" => Some(Field::F32(&mut config.load_time)),
        "itemsLoaded" => Some(Field::I32(&mut config.items_loaded)),
        "liquidsLoaded" => Some(Field::F32(&mut config.liquids_loaded)),
        "maxBlockSize" => Some(Field::I32(&mut config.max_block_size)),
        "maxPowerConsumption" => Some(Field::F32(&mut config.max_power_consumption)),
        "loadPowerDynamic" => Some(Field::Bool(&mut config.load_power_dynamic)),
        "basePowerUse" => Some(Field::F32(&mut config.base_power_use)),
        _ => payload_field(&mut config.payload, name),
    }
}

fn payload_field<'a>(config: &'a mut PayloadBlock, name: &str) -> Option<Field<'a>> {
    Some(match name {
        "payloadSpeed" => Field::F32(&mut config.payload_speed),
        "payloadRotateSpeed" => Field::F32(&mut config.payload_rotate_speed),
        "regionSuffix" => Field::Text(&mut config.region_suffix),
        _ => return None,
    })
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(definition) = definition(world, reference) else {
        return false;
    };
    let mut definition = definition.borrow_mut();
    // Constructor registers Block.class. Router and Source also accept UnitType.class.
    let content_config = matches!(
        &*definition,
        PayloadDefinition::Constructor(_)
            | PayloadDefinition::Router(_)
            | PayloadDefinition::Extra(PayloadExtraDefinition::Source(_))
    );
    let block = world.blocks.resolve_mut(reference);
    // Both loader classes capture declared consPower and install dynamic
    // power (when enabled) before Block.init builds the consumer arrays.
    if let Some(loader) = definition.as_loader_mut() {
        loader.init(block);
    }
    block.initialize_content(&world.items, &world.liquids, content_config);
    // Conveyors and drivers expand the clip after super.init() using the final size and range.
    match &mut *definition {
        PayloadDefinition::Conveyor(conveyor) => conveyor.init(block),
        PayloadDefinition::Router(router) => router.conveyor.init(block),
        PayloadDefinition::Extra(PayloadExtraDefinition::MassDriver(driver)) => driver.init(block),
        _ => {}
    }
    true
}
