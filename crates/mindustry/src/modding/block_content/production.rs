// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/production/*.java
// Source: core/src/mindustry/world/blocks/heat/*.java
mod drawer;
pub(in crate::modding) use drawer::{field as drawer_field, read_drawer};

use crate::{
    ContentId,
    content::{Blocks, ContentRegistry, Items, Liquids},
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    modding::{block_content_fields::assign_declared, patch_fields::Field},
    world::{
        Block, BlockClass, Definition, TILE_SIZE,
        blocks::{
            heat::{HeatConductor, HeatProducer},
            payloads::PayloadDefinition,
            production::{
                AttributeCrafter, BeamDrill, BurstDrill, Drill, Fracker, GenericCrafter,
                HeatCrafter, Incinerator, ItemIncinerator, ProductionBlock, Pump, Separator,
                SingleBlockProducer, SolidPump, WallCrafter,
            },
        },
        consumers::ConsumerRef,
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    let construct: fn(&mut Block) -> ProductionBlock = match class {
        BlockClass::GenericCrafter => |b| ProductionBlock::Crafter(GenericCrafter::new(b)),
        BlockClass::AttributeCrafter => {
            |b| ProductionBlock::AttributeCrafter(AttributeCrafter::new(b))
        }
        BlockClass::HeatCrafter => |b| ProductionBlock::HeatCrafter(HeatCrafter::new(b)),
        BlockClass::HeatProducer => |b| ProductionBlock::HeatProducer(HeatProducer::new(b)),
        BlockClass::HeatConductor => |b| ProductionBlock::HeatConductor(HeatConductor::new(b)),
        BlockClass::Drill => |b| ProductionBlock::Drill(Drill::new(b)),
        BlockClass::BeamDrill => |b| ProductionBlock::BeamDrill(BeamDrill::new(b)),
        BlockClass::BurstDrill => |b| ProductionBlock::BurstDrill(BurstDrill::new(b)),
        BlockClass::Pump => |b| ProductionBlock::Pump(Pump::new(b)),
        BlockClass::SolidPump => |b| ProductionBlock::SolidPump(SolidPump::new(b, Liquids::WATER)),
        BlockClass::Fracker => |b| {
            let pump = SolidPump::new(b, Liquids::WATER);
            ProductionBlock::Fracker(Fracker::new(b, pump))
        },
        BlockClass::WallCrafter => {
            |b| ProductionBlock::WallCrafter(WallCrafter::new(b, Items::SAND))
        }
        BlockClass::Separator => |b| ProductionBlock::Separator(Separator::new(b)),
        BlockClass::Incinerator => |b| ProductionBlock::Incinerator(Incinerator::new(b)),
        BlockClass::ItemIncinerator => {
            |b| ProductionBlock::ItemIncinerator(ItemIncinerator::new(b))
        }
        BlockClass::SingleBlockProducer => {
            let mut base = super::base(class, id, name);
            let producer = SingleBlockProducer::new(&mut base, world.block_ref(Blocks::ROUTER));
            // ConsumeItemDynamic.apply sets this at init, unless the mod removes it.
            base.accepts_items = false;
            let reference = world.blocks.declare(base, class);
            world.payloads.definitions.insert(
                reference.object_id(),
                Definition::new(
                    reference.clone(),
                    PayloadDefinition::SingleBlockProducer(producer),
                ),
            );
            return Ok(reference);
        }
        _ => return Err(format!("Not a production or heat block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    let definition = construct(&mut base);
    let reference = world.blocks.declare(base, class);
    world.production.blocks.insert(
        reference.object_id(),
        Definition::new(reference.clone(), definition),
    );
    Ok(reference)
}

fn crafter_mut(definition: &mut ProductionBlock) -> Option<&mut GenericCrafter> {
    match definition {
        ProductionBlock::Crafter(crafter)
        | ProductionBlock::AttributeCrafter(AttributeCrafter { crafter, .. })
        | ProductionBlock::HeatCrafter(HeatCrafter { crafter, .. })
        | ProductionBlock::HeatProducer(HeatProducer { crafter, .. }) => Some(crafter),
        _ => None,
    }
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let id = reference.object_id();
    if let Some(payload) = world.payloads.definitions.get(&id) {
        let mut payload = payload.borrow_mut();
        let PayloadDefinition::SingleBlockProducer(config) = &mut *payload else {
            return Ok(false);
        };
        let field = if name == "result" {
            Field::Block(&mut config.result)
        } else if let Some(field) = super::payloads::producer_field(&mut config.producer, name)? {
            field
        } else {
            return Ok(false);
        };
        assign_declared(field, value, registry, warnings)?;
        return Ok(true);
    }

    let mut definition = world.production.blocks[&id].borrow_mut();
    // Patchable fields, including both forms of crafter outputs, go through
    // the normal BlockPatch chain so replacing a stack breaks its old link.
    match (&mut *definition, name) {
        (block, "legacyReadWarmup") => {
            let Some(crafter) = crafter_mut(block) else {
                return Ok(false);
            };
            assign_declared(
                Field::Bool(&mut crafter.legacy_read_warmup),
                value,
                registry,
                warnings,
            )?;
        }
        (block, "drawer") => {
            let target = match block {
                ProductionBlock::HeatConductor(config) => &mut config.drawer,
                ProductionBlock::Separator(config) => &mut config.drawer,
                ProductionBlock::Pump(pump) => &mut pump.drawer,
                ProductionBlock::SolidPump(config) => &mut config.pump.drawer,
                ProductionBlock::Fracker(config) => &mut config.pump.pump.drawer,
                block => {
                    let Some(crafter) = crafter_mut(block) else {
                        return Ok(false);
                    };
                    &mut crafter.drawer
                }
            };
            *target = read_drawer(value, registry, warnings)?;
        }
        (block, "blockedItems") => {
            let Jval::Object(fields) = value else {
                return Ok(false);
            };
            let items = match block {
                ProductionBlock::Drill(drill)
                | ProductionBlock::BurstDrill(BurstDrill { drill, .. }) => &mut drill.blocked_items,
                ProductionBlock::BeamDrill(drill) => &mut drill.blocked_items,
                _ => return Ok(false),
            };
            let Some((_, add @ Jval::Array(_))) =
                fields.iter().find(|(k, _)| k.eq_ignore_ascii_case("add"))
            else {
                return Err("blockedItems.add requires an array of items".into());
            };
            Field::OptionalContentVec(items, ContentType::Item).append(add, registry)?;
        }
        (ProductionBlock::WallCrafter(config), "timerUse") => {
            assign_declared(
                Field::Usize(&mut config.timer_use),
                value,
                registry,
                warnings,
            )?;
        }
        (ProductionBlock::WallCrafter(config), "itemConsumer") => {
            // This is a standalone reflected Consume reference, not a consumes entry.
            config.item_consumer = match value {
                Jval::Null => None,
                _ => Some(ConsumerRef::new(super::consumers::read_consumer(
                    value, registry,
                )?)),
            };
        }
        (ProductionBlock::Separator(config), "consItems") => {
            config.consumed_items = match value {
                Jval::Null => None,
                _ => Some(ConsumerRef::new(super::consumers::read_concrete(
                    "ConsumeItems",
                    value,
                    registry,
                )?)),
            };
        }
        (
            ProductionBlock::Drill(_) | ProductionBlock::BurstDrill(_),
            "oreCount" | "itemArray" | "returnItem" | "returnCount" | "rimRegion" | "rotatorRegion"
            | "topRegion" | "itemRegion",
        )
        | (
            ProductionBlock::BurstDrill(_),
            "topInvertRegion" | "glowRegion" | "arrowRegion" | "arrowBlurRegion",
        )
        | (
            ProductionBlock::BeamDrill(_),
            "rand" | "laser" | "laserEnd" | "laserCenter" | "laserBoost" | "laserEndBoost"
            | "laserCenterBoost" | "topRegion" | "glowRegion",
        )
        | (
            ProductionBlock::WallCrafter(_),
            "topRegion" | "rotatorBottomRegion" | "rotatorRegion",
        )
        | (ProductionBlock::ItemIncinerator(_), "liquidRegion" | "topRegion")
        | (
            ProductionBlock::Pump(_) | ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_),
            "liquidRegion" | "topRegion" | "bottomRegion",
        )
        | (ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_), "rotatorRegion") => {
            return Err(format!(
                "Production runtime field '{name}' cannot be assigned from JSON"
            ));
        }
        _ => return Ok(false),
    }
    Ok(true)
}

// Separator.results is not @Nullable. An explicitly empty ItemStack[] is valid.
pub(super) fn check_null_fields(world: &World, reference: &ContentRef) -> Result<(), String> {
    if let Some(definition) = world.production.blocks.get(&reference.object_id())
        && let ProductionBlock::Separator(separator) = &*definition.borrow()
        && separator.results.is_none()
    {
        let name = &world.blocks.resolve(reference).name;
        return Err(format!(
            "'results' in Separator is missing! {name}.results cannot be null."
        ));
    }
    Ok(())
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let id = reference.object_id();
    let base = world.blocks.resolve_mut(reference);
    if let Some(payload) = world.payloads.definitions.get(&id)
        && matches!(
            &*payload.borrow(),
            PayloadDefinition::SingleBlockProducer(_)
        )
    {
        base.initialize_content(&world.items, &world.liquids, false);
        return Ok(());
    }

    let mut definition = world.production.blocks[&id].borrow_mut();
    if let Some(crafter) = crafter_mut(&mut definition) {
        crafter.init(base, crafter.output_item, crafter.output_liquid);
    } else if let ProductionBlock::BeamDrill(drill) = &*definition {
        let radius = (drill.range + 2) as f32 * TILE_SIZE;
        base.clip_size = base
            .clip_size
            .max(base.size as f32 * TILE_SIZE + radius * 2.0);
    }
    base.initialize_content(&world.items, &world.liquids, false);
    match &mut *definition {
        ProductionBlock::Drill(drill) | ProductionBlock::BurstDrill(BurstDrill { drill, .. }) => {
            drill.init(base)
        }
        ProductionBlock::BeamDrill(drill) => drill.init_blocked_items(),
        ProductionBlock::WallCrafter(config) => config.init(base),
        ProductionBlock::Separator(config) => config.init(base),
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::ContentLoader,
        io::json_reader::parse_document,
        modding::{
            block_content_fields::read_fields,
            content_parser::{self, ContentParser},
            data::ContentAsset,
            data_patcher::PatchTarget,
        },
        type_::{ItemStack, LiquidStack},
        world::{
            BlockStore, Building,
            blocks::{payloads::PayloadState, production::runtime::ProductionState},
            consumers::Consumer,
            draw::DrawerKind,
        },
    };

    fn setup() -> (World, ContentRegistry) {
        let mut registry = ContentRegistry::new();
        let items = Items::load(&mut registry).unwrap().all;
        let liquids = Liquids::load(&mut registry).unwrap().all;
        let mut blocks = BlockStore::new();
        let id = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(id, "air"), BlockClass::AirBlock));
        let mut world = World::new(blocks, items.len(), liquids.len());
        world.items = items;
        world.liquids = liquids;
        (world, registry)
    }

    fn declare(
        world: &mut World,
        registry: &mut ContentRegistry,
        path: &str,
        json: &str,
    ) -> ContentRef {
        let mut asset = ContentAsset::new(path, ContentType::Block, json.into());
        let pending = ContentParser::declare(&mut asset, 0, world, None, registry, None).unwrap();
        registry.set_data_patch_namespace(false, world.processors.globals.vars.keys());
        let warnings = ContentParser::read_definition_fields(
            world,
            None,
            &pending.target,
            &pending.fields,
            registry,
            None,
            None,
        )
        .unwrap();
        registry.set_current_mod(None);
        assert!(warnings.is_empty(), "{warnings:?}");
        content_parser::initialize(world, None, &pending.target, registry, None).unwrap();
        let PatchTarget::Block(reference) = pending.target else {
            unreachable!()
        };
        reference
    }

    #[test]
    fn heat_producer_resolves_outputs_before_geometry_and_installs_heat_state() {
        let (mut world, mut registry) = setup();
        let reference = declare(
            &mut world,
            &mut registry,
            "heater.json",
            r#"{
            "type":"heatProducer", "heatOutput":22, "legacyReadWarmup":true,
            "hasItems":false, "outputItem":"silicon/2", "outputLiquids":["oil/0.25", "water/1"],
            "drawer":["DrawDefault", {"type":"drawHeatOutput","rotOffset":2}]
        }"#,
        );
        let base = world.resolve_block(&reference);
        assert!(base.has_items && base.has_liquids && base.outputs_liquid && base.emit_light);
        assert!(base.rotate && !base.can_overdrive);
        world.production.install_new_state(7, &reference);
        assert!(matches!(
            world.production.states[&7],
            ProductionState::Crafter { .. }
        ));
        assert!(world.production.heat_states.contains_key(&7));
        let definition = world.production.blocks[&reference.object_id()].borrow();
        let ProductionBlock::HeatProducer(config) = &*definition else {
            unreachable!()
        };
        assert_eq!(config.heat_output, 22.0);
        assert!(config.crafter.legacy_read_warmup);
        assert_eq!(
            config.crafter.output_items,
            Some(vec![ItemStack::new(Items::SILICON, 2)])
        );
        assert_eq!(
            config.crafter.output_liquid,
            Some(LiquidStack::new(Liquids::OIL, 0.25))
        );
        let DrawerKind::Multi(multi) = &config.crafter.drawer.kind else {
            unreachable!()
        };
        assert!(
            matches!(&multi.drawers[1].kind, DrawerKind::HeatOutput(heat) if heat.rot_offset == 2)
        );
    }

    #[test]
    fn drills_keep_explicit_empty_sequences_and_initialize_anonymous_beam_geometry() {
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let burst = declare(
            &mut world,
            &mut loader.registry,
            "burst.json",
            r#"{
            "type":"BurstDrill", "size":4, "drillEffectRnd":-1,
            "blockedItems":[], "blockedItem":"lead"
        }"#,
        );
        assert!(
            matches!(&*world.production.blocks[&burst.object_id()].borrow(),
            ProductionBlock::BurstDrill(config) if config.drill.drill_effect_rnd == 4.0
                && config.drill.blocked_items.as_ref().unwrap().is_empty())
        );
        let Jval::Object(add) =
            parse_document(r#"{"blockedItems":{"add":["coal","lead"]}}"#).unwrap()
        else {
            unreachable!()
        };
        read_fields(&mut world, &burst, &add, &loader.registry, None).unwrap();
        assert!(
            matches!(&*world.production.blocks[&burst.object_id()].borrow(),
            ProductionBlock::BurstDrill(config)
                if config.drill.blocked_items == Some(vec![Items::COAL, Items::LEAD]))
        );

        let beam = world.block_ref(Blocks::PLASMA_BORE);
        assert!(matches!(
            world.blocks.class(&beam),
            BlockClass::Anonymous(_)
        ));
        world.resolve_block_mut(&beam).subclass = Some("Drill".into());
        let Jval::Object(fields) = parse_document(r#"{"range":9,"blockedItem":"coal"}"#).unwrap()
        else {
            unreachable!()
        };
        assert!(
            read_fields(&mut world, &beam, &fields, &loader.registry, None)
                .unwrap()
                .is_empty()
        );
        content_parser::initialize(
            &mut world,
            None,
            &PatchTarget::Block(beam.clone()),
            &mut loader.registry,
            None,
        )
        .unwrap();
        let base = world.resolve_block(&beam);
        assert_eq!(base.clip_size, (base.size + 22) as f32 * TILE_SIZE);
        assert_eq!(base.light_clip_size, base.clip_size);
        assert!(
            matches!(&*world.production.blocks[&beam.object_id()].borrow(),
            ProductionBlock::BeamDrill(config) if config.blocked_items == Some(vec![Items::COAL]))
        );
    }

    #[test]
    fn wall_crafter_keeps_standalone_item_consumer_separate_from_boosters() {
        let (mut world, mut registry) = setup();
        let reference = declare(
            &mut world,
            &mut registry,
            "crusher.json",
            r#"{
                "type":"WallCrafter", "hasLiquidBooster":false,
                "itemConsumer":{"type":"ConsumeItems","items":["sand/3"]},
                "consumes":{"liquid":{"liquid":"water","amount":0.2,"booster":true}}
            }"#,
        );
        let definition = world.production.blocks[&reference.object_id()].borrow();
        let ProductionBlock::WallCrafter(config) = &*definition else {
            unreachable!()
        };
        assert!(config.has_liquid_booster);
        let item = config.item_consumer.as_ref().unwrap();
        assert!(!world.resolve_block(&reference).has_consumer(item));
        let consumer = item.borrow();
        let Consumer::Items(input) = &*consumer else {
            unreachable!()
        };
        assert_eq!(
            *input.items.borrow()[0].borrow(),
            ItemStack::new(Items::SAND, 3)
        );
    }

    #[test]
    fn separator_requires_results_and_captures_the_first_live_consumer() {
        let (mut world, mut registry) = setup();
        let id = registry.register(ContentType::Block, "separator").unwrap();
        let reference = install(&mut world, BlockClass::Separator, id, "separator").unwrap();
        registry.bind_block(reference.clone());
        let err = read_fields(&mut world, &reference, &[], &registry, None).unwrap_err();
        assert!(err.contains("results cannot be null"));
        let Jval::Object(fields) = parse_document(
            r#"{
            "results":[], "consItems":{"items":["sand/3"]},
            "consumes":{"items":["copper/2"], "itemsBoost":["lead/1"]}
        }"#,
        )
        .unwrap() else {
            unreachable!()
        };
        assert!(
            read_fields(&mut world, &reference, &fields, &registry, None)
                .unwrap()
                .is_empty()
        );
        initialize(&mut world, &reference).unwrap();
        let definition = world.production.blocks[&reference.object_id()].borrow();
        let ProductionBlock::Separator(config) = &*definition else {
            unreachable!()
        };
        let base = world.resolve_block(&reference);
        assert!(
            config
                .consumed_items
                .as_ref()
                .unwrap()
                .ptr_eq(&base.consumers[0])
        );
        let mut building = Building::new(base, 1, (world.item_count, world.liquid_count), 0);
        building
            .items
            .as_mut()
            .unwrap()
            .set(Items::COPPER, base.item_capacity);
        assert!(config.should_consume(&building, base));
        {
            let mut consumer = base.consumers[0].borrow_mut();
            let Consumer::Items(items) = &mut *consumer else {
                unreachable!()
            };
            items.items = vec![ItemStack::new(Items::SAND, 1)].into();
        }
        assert!(!config.should_consume(&building, base));
    }

    #[test]
    fn single_block_producer_uses_the_payload_owner_and_inherited_fields() {
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let reference = declare(
            &mut world,
            &mut loader.registry,
            "producer.json",
            r#"{
            "type":"SingleBlockProducer", "category":"units", "result":"graphite-press",
            "buildSpeed":1.5, "payloadSpeed":3, "consumes":{"remove":"itemDynamic"}
        }"#,
        );
        assert!(!world.resolve_block(&reference).accepts_items);
        assert!(!world.production.blocks.contains_key(&reference.object_id()));
        assert!(matches!(
            world.payloads.create_payload_state(&reference, 0),
            Some(PayloadState::Producer(_))
        ));
        let definition = world.payloads.definitions[&reference.object_id()].borrow();
        let PayloadDefinition::SingleBlockProducer(config) = &*definition else {
            unreachable!()
        };
        assert_eq!(config.recipe(), world.block_ref(Blocks::GRAPHITE_PRESS));
        assert_eq!(config.producer.build_speed, 1.5);
        assert_eq!(config.producer.payload.payload_speed, 3.0);
    }
}
