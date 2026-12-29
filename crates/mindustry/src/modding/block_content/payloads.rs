// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/payloads/*.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    modding::{
        block_content_fields::assign_declared,
        patch_blocks::BlockPatch,
        patch_fields::{Field, PatchObject},
    },
    world::{
        Block, BlockClass, Definition,
        blocks::payloads::{
            BlockProducer, Constructor, PayloadBlock, PayloadConveyor, PayloadDefinition,
            PayloadExtraDefinition as Extra, PayloadLoader, PayloadRouter, PayloadUnloader,
            PayloadVoid, payload_deconstructor::PayloadDeconstructor,
            payload_mass_driver::PayloadMassDriver, payload_source::PayloadSource,
        },
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    let construct: fn(&mut Block) -> PayloadDefinition = match class {
        BlockClass::PayloadBlock => |base| PayloadDefinition::Block(PayloadBlock::new(base)),
        BlockClass::PayloadConveyor => {
            |base| PayloadDefinition::Conveyor(PayloadConveyor::new(base))
        }
        BlockClass::PayloadRouter => |base| PayloadDefinition::Router(PayloadRouter::new(base)),
        BlockClass::PayloadVoid => |base| PayloadDefinition::Void(PayloadVoid::new(base)),
        BlockClass::Constructor => |base| {
            let config = Constructor::new(base);
            // ConsumeItemDynamic.apply sets this in Block.init, after any
            // declaration-time removal from consumeBuilder.
            base.accepts_items = false;
            PayloadDefinition::Constructor(config)
        },
        BlockClass::PayloadLoader => |base| PayloadDefinition::Loader(PayloadLoader::new(base)),
        BlockClass::PayloadUnloader => {
            |base| PayloadDefinition::Unloader(PayloadUnloader::new(base))
        }
        BlockClass::PayloadDeconstructor => {
            |base| PayloadDefinition::Extra(Extra::Deconstructor(PayloadDeconstructor::new(base)))
        }
        BlockClass::PayloadMassDriver => {
            |base| PayloadDefinition::Extra(Extra::MassDriver(PayloadMassDriver::new(base)))
        }
        BlockClass::PayloadSource => {
            |base| PayloadDefinition::Extra(Extra::Source(PayloadSource::new(base)))
        }
        BlockClass::BlockProducer => return Err("BlockProducer is abstract".into()),
        _ => return Err(format!("Not a payload block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    let definition = construct(&mut base);
    let reference = world.blocks.declare(base, class);
    world.payloads.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), definition),
    );
    Ok(reference)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let mut definition = world.payloads.definitions[&reference.object_id()].borrow_mut();
    let base = world.blocks.resolve_mut(reference);
    // PayloadLoader replaces consPower before Block.init snapshots the consumer
    // arrays. PayloadUnloader inherits init, but defaults loadPowerDynamic off.
    match &mut *definition {
        PayloadDefinition::Loader(config) => config.init(base),
        PayloadDefinition::Unloader(config) => config.loader.init(base),
        _ => {}
    }
    let configuration = matches!(
        &*definition,
        PayloadDefinition::Constructor(_)
            | PayloadDefinition::Router(_)
            | PayloadDefinition::Extra(Extra::Source(_))
    );
    base.initialize_content(&world.items, &world.liquids, configuration);
    // These overrides grow clipSize after Block.init has set lightClipSize.
    match &mut *definition {
        PayloadDefinition::Conveyor(config) => config.init(base),
        PayloadDefinition::Router(config) => config.conveyor.init(base),
        PayloadDefinition::Extra(Extra::MassDriver(config)) => config.init(base),
        _ => {}
    }
    Ok(())
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let mut definition = world.payloads.definitions[&reference.object_id()].borrow_mut();
    match (&mut *definition, name) {
        (PayloadDefinition::Constructor(config), "filter") => {
            if let Jval::Object(fields) = value
                && let Some((_, add @ Jval::Array(_))) = fields
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case("add"))
            {
                Field::Blocks(&mut config.filter).append(add, registry)?;
                return Ok(true);
            }
            Ok(false)
        }
        (PayloadDefinition::Loader(config), "basePowerUse")
        | (PayloadDefinition::Unloader(PayloadUnloader { loader: config, .. }), "basePowerUse") => {
            // ContentParser can read protected fields during construction.
            assign_declared(
                Field::F32(&mut config.base_power_use),
                value,
                registry,
                warnings,
            )?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

impl BlockPatch for PayloadDefinition {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        let field = match self {
            PayloadDefinition::Block(config) => payload_field(config, name)?,
            PayloadDefinition::Conveyor(config) => conveyor_field(config, name)?,
            PayloadDefinition::Router(config) => match name {
                "invert" => Some(Field::Bool(&mut config.invert)),
                "overRegion" => return Err(region_error(name)),
                _ => conveyor_field(&mut config.conveyor, name)?,
            },
            PayloadDefinition::Void(config) => match name {
                "incinerateEffect" => Some(Field::EffectName(&mut config.incinerate_effect)),
                "incinerateSound" => Some(Field::SoundName(&mut config.incinerate_sound)),
                _ => payload_field(&mut config.payload, name)?,
            },
            PayloadDefinition::Constructor(config) => match name {
                "filter" => Some(Field::Blocks(&mut config.filter)),
                "minBlockSize" => Some(Field::I32(&mut config.min_block_size)),
                "maxBlockSize" => Some(Field::I32(&mut config.max_block_size)),
                _ => producer_field(&mut config.producer, name)?,
            },
            PayloadDefinition::Loader(config) => loader_field(config, name)?,
            PayloadDefinition::Unloader(config) => match name {
                "offloadSpeed" => Some(Field::I32(&mut config.offload_speed)),
                "maxPowerUnload" => Some(Field::F32(&mut config.max_power_unload)),
                _ => loader_field(&mut config.loader, name)?,
            },
            PayloadDefinition::Extra(Extra::Deconstructor(config)) => match name {
                "maxPayloadSize" => Some(Field::F32(&mut config.max_payload_size)),
                "deconstructSpeed" => Some(Field::F32(&mut config.deconstruct_speed)),
                "dumpRate" => Some(Field::I32(&mut config.dump_rate)),
                "itemBuffer" => Some(Field::I32(&mut config.item_buffer)),
                _ => payload_field(&mut config.payload, name)?,
            },
            PayloadDefinition::Extra(Extra::MassDriver(config)) => driver_field(config, name)?,
            PayloadDefinition::Extra(Extra::Source(config)) => {
                payload_field(&mut config.payload, name)?
            }
            PayloadDefinition::SingleBlockProducer(config) => match name {
                "result" => Some(Field::Block(&mut config.result)),
                _ => producer_field(&mut config.producer, name)?,
            },
            PayloadDefinition::Units(config) => return config.block_field(base, name),
        };
        match field {
            Some(field) => Ok(field),
            None => base.field(name),
        }
    }
}

pub(super) fn payload_field<'a>(
    config: &'a mut PayloadBlock,
    name: &str,
) -> Result<Option<Field<'a>>, String> {
    Ok(Some(match name {
        "payloadSpeed" => Field::F32(&mut config.payload_speed),
        "payloadRotateSpeed" => Field::F32(&mut config.payload_rotate_speed),
        "regionSuffix" => Field::Text(&mut config.region_suffix),
        "topRegion" | "outRegion" | "inRegion" => return Err(region_error(name)),
        _ => return Ok(None),
    }))
}

fn producer_field<'a>(
    config: &'a mut BlockProducer,
    name: &str,
) -> Result<Option<Field<'a>>, String> {
    match name {
        "buildSpeed" => Ok(Some(Field::F32(&mut config.build_speed))),
        _ => payload_field(&mut config.payload, name),
    }
}

fn conveyor_field<'a>(
    config: &'a mut PayloadConveyor,
    name: &str,
) -> Result<Option<Field<'a>>, String> {
    Ok(Some(match name {
        "moveTime" => Field::F32(&mut config.move_time),
        "moveForce" => Field::F32(&mut config.move_force),
        "interp" => Field::Interp(&mut config.interp),
        "payloadLimit" => Field::F32(&mut config.payload_limit),
        "pushUnits" => Field::Bool(&mut config.push_units),
        "topRegion" | "edgeRegion" => return Err(region_error(name)),
        _ => return Ok(None),
    }))
}

fn loader_field<'a>(
    config: &'a mut PayloadLoader,
    name: &str,
) -> Result<Option<Field<'a>>, String> {
    Ok(Some(match name {
        "timerLoad" => Field::Usize(&mut config.timer_load),
        "loadTime" => Field::F32(&mut config.load_time),
        "itemsLoaded" => Field::I32(&mut config.items_loaded),
        "liquidsLoaded" => Field::F32(&mut config.liquids_loaded),
        "maxBlockSize" => Field::I32(&mut config.max_block_size),
        "maxPowerConsumption" => Field::F32(&mut config.max_power_consumption),
        "loadPowerDynamic" => Field::Bool(&mut config.load_power_dynamic),
        "basePowerUse" => return Err(format!("Field '{name}' cannot be edited (protected)")),
        "overRegion" => return Err(region_error(name)),
        _ => return payload_field(&mut config.payload, name),
    }))
}

fn driver_field<'a>(
    config: &'a mut PayloadMassDriver,
    name: &str,
) -> Result<Option<Field<'a>>, String> {
    Ok(Some(match name {
        "range" => Field::F32(&mut config.range),
        "rotateSpeed" => Field::F32(&mut config.rotate_speed),
        "length" => Field::F32(&mut config.length),
        "knockback" => Field::F32(&mut config.knockback),
        "reload" => Field::F32(&mut config.reload),
        "chargeTime" => Field::F32(&mut config.charge_time),
        "maxPayloadSize" => Field::F32(&mut config.max_payload_size),
        "grabWidth" => Field::F32(&mut config.grab_width),
        "grabHeight" => Field::F32(&mut config.grab_height),
        "shootEffect" => Field::EffectName(&mut config.shoot_effect),
        "smokeEffect" => Field::EffectName(&mut config.smoke_effect),
        "receiveEffect" => Field::EffectName(&mut config.receive_effect),
        "shootSound" => Field::SoundName(&mut config.shoot_sound),
        "receiveSound" => Field::SoundName(&mut config.receive_sound),
        "shootSoundVolume" => Field::F32(&mut config.shoot_sound_volume),
        "shake" => Field::F32(&mut config.shake),
        "transferEffect" => Field::EffectName(&mut config.transfer_effect),
        "baseRegion" | "capRegion" | "leftRegion" | "rightRegion" | "capOutlineRegion"
        | "leftOutlineRegion" | "rightOutlineRegion" | "arrow" => return Err(region_error(name)),
        _ => return payload_field(&mut config.payload, name),
    }))
}

fn region_error(name: &str) -> String {
    format!(
        "Payload TextureRegion '{name}' is resolved by the atlas at draw time, not stored on the block"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        content::Blocks,
        core::ContentLoader,
        ctype::ContentType,
        io::json_reader::parse_document,
        modding::{Mods, block_content_fields::read_fields, block_content_init::Family},
        world::{BlockStore, TILE_SIZE, consumers::Consumer},
    };

    fn declare(class: BlockClass) -> (World, ContentRegistry, ContentRef) {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let mut world = World::new(blocks, 0, 0);
        let id = registry
            .register(ContentType::Block, "test-payload")
            .unwrap();
        let reference = install(&mut world, class, id, "test-payload").unwrap();
        registry.bind_block(reference.clone());
        (world, registry, reference)
    }

    fn read(world: &mut World, registry: &ContentRegistry, reference: &ContentRef, text: &str) {
        let Jval::Object(fields) = parse_document(text).unwrap() else {
            unreachable!()
        };
        let warnings = read_fields(world, reference, &fields, registry, None).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn payload_classes_install_runtime_states_and_unlockable_configurations() {
        for class in [
            BlockClass::PayloadBlock,
            BlockClass::PayloadConveyor,
            BlockClass::PayloadRouter,
            BlockClass::PayloadVoid,
            BlockClass::Constructor,
            BlockClass::PayloadLoader,
            BlockClass::PayloadUnloader,
            BlockClass::PayloadDeconstructor,
            BlockClass::PayloadMassDriver,
            BlockClass::PayloadSource,
        ] {
            let (mut world, _, reference) = declare(class);
            initialize(&mut world, &reference).unwrap();
            assert_eq!(world.blocks.class(&reference), class);
            let definition = &world.payloads.definitions[&reference.object_id()];
            assert_eq!(definition.content_ref(), &reference);
            assert!(world.payloads.create_payload_state(&reference, 0).is_some());
            assert_eq!(
                world.resolve_block(&reference).logic_configurable,
                matches!(
                    class,
                    BlockClass::Constructor | BlockClass::PayloadRouter | BlockClass::PayloadSource
                )
            );
        }
    }

    #[test]
    fn abstract_producer_is_rejected_without_publishing_a_block_or_definition() {
        let (mut world, _, _) = declare(BlockClass::PayloadBlock);
        let previous = world.blocks.snapshot_membership();
        let definitions = world.payloads.definitions.len();
        assert!(install(&mut world, BlockClass::BlockProducer, 2, "abstract").is_err());
        assert_eq!(world.blocks.snapshot_membership(), previous);
        assert_eq!(world.payloads.definitions.len(), definitions);
    }

    #[test]
    fn constructor_filter_resolves_forward_block_references_and_appends_in_order() {
        let (mut world, mut registry, reference) = declare(BlockClass::Constructor);
        let mut target = |name: &str| {
            let id = registry.register(ContentType::Block, name).unwrap();
            let block = world
                .blocks
                .declare(Block::new(id, name), BlockClass::Block);
            registry.bind_block(block.clone());
            block
        };
        target("wall");
        let wall = target("test-wall");
        registry.set_current_mod(Some("test".into()));
        read(
            &mut world,
            &registry,
            &reference,
            r#"{"filter":["wall"],"buildSpeed":1.5,"payloadSpeed":2.5,"category":"units","consumes":{"remove":"itemDynamic"}}"#,
        );
        read(
            &mut world,
            &registry,
            &reference,
            r#"{"filter":{"add":["air","wall"]}}"#,
        );
        initialize(&mut world, &reference).unwrap();
        let definition = world.payloads.definitions[&reference.object_id()].borrow();
        let PayloadDefinition::Constructor(config) = &*definition else {
            unreachable!()
        };
        assert_eq!(config.filter, [wall.clone(), world.block_ref(0), wall]);
        assert_eq!(config.producer.build_speed, 1.5);
        assert_eq!(config.producer.payload.payload_speed, 2.5);
        assert!(!world.resolve_block(&reference).accepts_items);
    }

    #[test]
    fn unloader_can_enable_inherited_dynamic_power_before_consumer_initialization() {
        let (mut world, registry, reference) = declare(BlockClass::PayloadUnloader);
        read(
            &mut world,
            &registry,
            &reference,
            r#"{"offloadSpeed":7,"itemsLoaded":6,"loadPowerDynamic":true,"consumes":{"power":2.5}}"#,
        );
        initialize(&mut world, &reference).unwrap();
        let definition = world.payloads.definitions[&reference.object_id()].borrow();
        let PayloadDefinition::Unloader(config) = &*definition else {
            unreachable!()
        };
        assert_eq!(config.offload_speed, 7);
        assert_eq!(config.loader.items_loaded, 6);
        assert_eq!(config.loader.base_power_use, 2.5);
        assert!(config.loader.dynamic_power_active);
        let base = world.resolve_block(&reference);
        assert_eq!(base.consumers.len(), 1);
        assert!(base.consumers[0].ptr_eq(base.cons_power.as_ref().unwrap()));
        assert!(matches!(
            &*base.consumers[0].borrow(),
            Consumer::PowerDynamic(_)
        ));
    }

    #[test]
    fn router_and_driver_adjust_clip_after_base_geometry() {
        let (mut world, registry, router) = declare(BlockClass::PayloadRouter);
        world.resolve_block_mut(&router).subclass = Some("PayloadBlock".into());
        read(
            &mut world,
            &registry,
            &router,
            r#"{"size":4,"invert":true,"interp":"linear","pushUnits":false}"#,
        );
        initialize(&mut world, &router).unwrap();
        let definition = world.payloads.definitions[&router.object_id()].borrow();
        let PayloadDefinition::Router(config) = &*definition else {
            unreachable!()
        };
        assert!(config.invert && !config.conveyor.push_units);
        assert_eq!((config.conveyor.interp)(0.25), 0.25);
        assert_eq!(
            world.resolve_block(&router).light_clip_size,
            4.0 * TILE_SIZE
        );
        assert_eq!(
            world.resolve_block(&router).clip_size,
            4.0 * TILE_SIZE * 2.1
        );

        let (mut world, registry, driver) = declare(BlockClass::PayloadMassDriver);
        read(&mut world, &registry, &driver, r#"{"size":5,"range":77.5}"#);
        initialize(&mut world, &driver).unwrap();
        let base = world.resolve_block(&driver);
        assert_eq!(base.light_clip_size, 5.0 * TILE_SIZE);
        assert_eq!(base.clip_size, 5.0 * TILE_SIZE + (77.5 + 4.0) * 2.0);
    }

    #[test]
    fn stock_payloads_initialize_without_mods_at_the_global_content_boundary() {
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let pending: Vec<_> = world
            .logistics
            .pending_content_initialization
            .iter()
            .filter(|r| Family::of(&world, r).unwrap() == Family::Payloads)
            .map(|r| r.id())
            .collect();
        assert_eq!(
            pending,
            [
                Blocks::PAYLOAD_CONVEYOR,
                Blocks::PAYLOAD_ROUTER,
                Blocks::REINFORCED_PAYLOAD_CONVEYOR,
                Blocks::REINFORCED_PAYLOAD_ROUTER,
                Blocks::PAYLOAD_MASS_DRIVER,
                Blocks::LARGE_PAYLOAD_MASS_DRIVER,
                Blocks::SMALL_DECONSTRUCTOR,
                Blocks::DECONSTRUCTOR,
                Blocks::CONSTRUCTOR,
                Blocks::LARGE_CONSTRUCTOR,
                Blocks::PAYLOAD_LOADER,
                Blocks::PAYLOAD_UNLOADER,
                Blocks::PAYLOAD_SOURCE,
                Blocks::PAYLOAD_VOID,
            ]
        );
        for &id in &pending {
            let block = world.block(id);
            assert_eq!(block.build_time, -1.0);
            assert!(block.requirements.is_sorted_by_key(|stack| stack.item));
            assert!(block.consumers.is_empty());
        }
        let unloader_power = world
            .block(Blocks::PAYLOAD_UNLOADER)
            .cons_power
            .clone()
            .unwrap();
        let mut mods = Mods::new(Default::default(), Default::default());
        let mut weather = crate::entities::WeatherWorld::default();
        let report = mods
            .load_content(&mut world, None, &mut loader.registry, None, &mut weather)
            .unwrap();
        assert!(report.failures.is_empty(), "{report:?}");
        assert!(world.logistics.pending_content_initialization.is_empty());
        for id in pending {
            let block = world.block(id);
            assert!(block.build_time > 0.0);
            assert_eq!(block.consumers, block.consume_builder);
            assert_eq!(block.item_filter.len(), world.items.len());
            assert_eq!(block.liquid_filter.len(), world.liquids.len());
        }
        let base = world.block(Blocks::PAYLOAD_LOADER);
        let definition = world.payloads.definitions[&base.object_id()].borrow();
        assert!(matches!(&*definition, PayloadDefinition::Loader(config)
            if config.dynamic_power_active && config.base_power_use == 2.0));
        assert!(matches!(
            &*base.consumers[0].borrow(),
            Consumer::PowerDynamic(_)
        ));
        assert!(world.block(Blocks::PAYLOAD_UNLOADER).consumers[0].ptr_eq(&unloader_power));
        assert!(world.block(Blocks::CONSTRUCTOR).accepts_items);
        assert!(world.block(Blocks::PAYLOAD_ROUTER).logic_configurable);
        assert_eq!(
            world.block(Blocks::PAYLOAD_CONVEYOR).light_clip_size,
            3.0 * TILE_SIZE
        );
    }

    #[test]
    fn stock_overrides_mutate_the_original_builder_before_its_only_init() {
        use crate::{arc::settings::Settings, core::Version, modding::mods::ModLoadOptions};
        use std::fs;

        let root = std::env::temp_dir().join(format!("mindustry-payload-{}", uuid::Uuid::new_v4()));
        let folder = root.join("mods/owner");
        let content = folder.join("content/blocks");
        fs::create_dir_all(&content).unwrap();
        fs::write(folder.join("mod.json"), r#"{"name":"owner"}"#).unwrap();
        for (name, text) in [
            (
                "payload-loader",
                r#"{"loadPowerDynamic":false,"itemsLoaded":9}"#,
            ),
            (
                "payload-unloader",
                r#"{"loadPowerDynamic":true,"consumes":{"power":4.25}}"#,
            ),
            ("constructor", r#"{"consumes":{"remove":"itemDynamic"}}"#),
            ("payload-mass-driver", r#"{"range":12,"size":2}"#),
        ] {
            fs::write(content.join(format!("{name}.json")), text).unwrap();
        }
        let mut mods = Mods::new(root.join("mods"), root.join("cache"));
        let loaded = mods
            .load(
                &mut Settings::new(),
                &ModLoadOptions {
                    version: &Version::custom(),
                    headless: true,
                    failed_to_launch: false,
                    skip_mod_code: false,
                    workshop_files: &[],
                },
            )
            .unwrap();
        assert!(loaded.failures.is_empty(), "{loaded:?}");
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let original = world.block_ref(Blocks::PAYLOAD_LOADER);
        let definition = world.payloads.definitions[&original.object_id()].clone();
        let power = world.resolve_block(&original).cons_power.clone().unwrap();
        let mut weather = crate::entities::WeatherWorld::default();
        let prepared = mods
            .prepare_content_with_bundle(
                &mut world,
                None,
                &mut loader.registry,
                None,
                None,
                &mut weather,
            )
            .unwrap();
        fs::remove_dir_all(root).unwrap();
        assert!(prepared.failures.is_empty(), "{prepared:?}");
        assert!(prepared.warnings.is_empty(), "{prepared:?}");
        assert!(
            matches!(&*definition.borrow(), PayloadDefinition::Loader(config)
            if !config.load_power_dynamic && config.items_loaded == 9)
        );
        assert!(world.resolve_block(&original).consumers.is_empty());
        let result = mods
            .initialize_content(&mut world, None, &mut loader.registry, None)
            .unwrap();
        assert!(result.failures.is_empty(), "{result:?}");
        assert_eq!(world.block_ref(Blocks::PAYLOAD_LOADER), original);
        assert!(world.resolve_block(&original).consumers[0].ptr_eq(&power));
        assert_eq!(power.power().usage, 2.0);
        let unloader = world.block(Blocks::PAYLOAD_UNLOADER);
        assert_eq!(unloader.consumers.len(), 1);
        assert!(
            matches!(&*unloader.consumers[0].borrow(), Consumer::PowerDynamic(config)
            if config.displayed_power_usage == 4.25)
        );
        let constructor = world.block(Blocks::CONSTRUCTOR);
        assert!(!constructor.accepts_items);
        assert_eq!(constructor.consumers.len(), 1);
        assert!(constructor.consumers[0].is_power());
        let driver = world.block(Blocks::PAYLOAD_MASS_DRIVER);
        assert_eq!(driver.light_clip_size, 2.0 * TILE_SIZE);
        assert_eq!(driver.clip_size, 2.0 * TILE_SIZE + (12.0 + 4.0) * 2.0);
    }
}
