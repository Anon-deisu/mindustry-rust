// Source: core/src/mindustry/mod/ContentParser.java (Consume, ConsumeLiquidBase, readBlockConsumers)
// Source: core/src/mindustry/world/consumers/*.java
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    modding::{
        block_content_fields::assign_declared,
        patch_fields::{Field, PatchObject, content, item_stack, liquid_stack, number, string},
    },
    type_::ItemStack,
    world::{Block, blocks::defense::turrets::TurretCoolant, consumers::*},
};

/// Both declarations and DataPatcher edit the live builder in document order.
/// Block.init / reinitializeConsumers, not the reader, publishes its arrays.
pub(in crate::modding) fn read(
    world: &mut World,
    reference: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let Jval::Object(entries) = value else {
        return Err("consumes must be an object".into());
    };
    let block = world.resolve_block_mut(reference);
    for (name, value) in entries {
        let mut consumer = match (name.as_str(), value) {
            ("remove", _) => {
                let kinds = match value {
                    Jval::String(_) => std::slice::from_ref(value),
                    Jval::Array(values) => values.as_slice(),
                    _ => return Err("consumes.remove requires a string or an array".into()),
                };
                for kind in kinds {
                    remove(block, &string(kind)?, registry, warnings);
                }
                continue;
            }
            ("item", _) => {
                // find() checks vanilla first, unlike ItemStack.item.
                let name = string(value)?;
                let item = registry
                    .id(ContentType::Item, &name)
                    .or_else(|| registry.id(ContentType::Item, &registry.transform_name(&name)))
                    .ok_or_else(|| format!("No item found with name '{name}'"))?;
                Consumer::Items(ConsumeItems::new(vec![ItemStack::new(item, 1)]))
            }
            ("items" | "itemsBoost", Jval::Array(items)) => Consumer::Items(ConsumeItems::new(
                items
                    .iter()
                    .map(|v| item_stack(v, registry))
                    .collect::<Result<_, _>>()?,
            )),
            ("items", Jval::String(_)) => {
                Consumer::Items(ConsumeItems::new(vec![item_stack(value, registry)?]))
            }
            ("liquid", Jval::String(_)) => {
                let stack = liquid_stack(value, registry)?;
                Consumer::Liquid(ConsumeLiquid::new(stack.liquid, stack.amount))
            }
            ("liquids" | "liquidsBoost", Jval::Array(liquids)) => {
                Consumer::Liquids(ConsumeLiquids::new(
                    liquids
                        .iter()
                        .map(|v| liquid_stack(v, registry))
                        .collect::<Result<_, _>>()?,
                ))
            }
            ("power", Jval::Number(_)) => {
                Consumer::Power(ConsumePower::new(number(value)? as f32, 0.0, false))
            }
            ("powerBuffered", _) => {
                Consumer::Power(ConsumePower::new(0.0, number(value)? as f32, true))
            }
            (name, _) => {
                let class = match name {
                    "itemCharged" => "ConsumeItemCharged",
                    "itemFlammable" => "ConsumeItemFlammable",
                    "itemRadioactive" => "ConsumeItemRadioactive",
                    "itemExplosive" => "ConsumeItemExplosive",
                    "itemList" => "ConsumeItemList",
                    "itemExplode" => "ConsumeItemExplode",
                    "items" | "itemsBoost" => "ConsumeItems",
                    "liquidFlammable" => "ConsumeLiquidFlammable",
                    "liquid" => "ConsumeLiquid",
                    "liquids" | "liquidsBoost" => "ConsumeLiquids",
                    "coolant" => "ConsumeCoolant",
                    "power" => "ConsumePower",
                    _ => {
                        return Err(format!(
                            "Unknown consumption type: '{name}' for block '{}'.",
                            block.name
                        ));
                    }
                };
                read_object(class, value, registry, warnings)?
            }
        };
        if matches!(name.as_str(), "itemsBoost" | "liquidsBoost") {
            let base = consumer.base_mut();
            base.optional = true;
            base.booster = true;
        }
        block.add_consumer(consumer);
    }
    Ok(())
}

/// Reflective assignment is distinct from Block.consume(). In particular,
/// writing consPower or a subclass field does not append a second consumer.
pub(in crate::modding) fn read_field(
    block: &mut Block,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let target = match name {
        "consPower" => {
            block.cons_power = match value {
                Jval::Null => None,
                _ => Some(ConsumerRef::new(read_object(
                    "ConsumePower",
                    value,
                    registry,
                    warnings,
                )?)),
            };
            return Ok(true);
        }
        "consumeBuilder" => &mut block.consume_builder,
        "consumers" => &mut block.consumers,
        "optionalConsumers" => &mut block.optional_consumers,
        "nonOptionalConsumers" => &mut block.non_optional_consumers,
        "updateConsumers" => &mut block.update_consumers,
        _ => return Ok(false),
    };
    // Only consumeBuilder is a Seq. The remaining fields are Consume[].
    let add = match (name, value) {
        ("consumeBuilder", Jval::Object(fields)) => property(fields, "add"),
        _ => None,
    };
    let Jval::Array(values) = add.unwrap_or(value) else {
        return Err(format!("{name} requires a consumer array"));
    };
    let consumers = values
        .iter()
        .map(|value| read_object("Consume", value, registry, warnings).map(ConsumerRef::new))
        .collect::<Result<Vec<_>, _>>()?;
    if add.is_some() {
        target.extend(consumers);
    } else {
        *target = consumers;
    }
    Ok(true)
}

pub(super) fn read_consumer(value: &Jval, registry: &ContentRegistry) -> Result<Consumer, String> {
    read_concrete("Consume", value, registry)
}

pub(in crate::modding) fn read_coolant(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<TurretCoolant, String> {
    let consumer = read_concrete("ConsumeLiquidBase", value, registry)?;
    Ok(TurretCoolant::from_consumer(ConsumerRef::new(consumer)))
}

pub(in crate::modding) fn read_concrete(
    class: &'static str,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Consumer, String> {
    let mut warnings = Vec::new();
    let result = read_object(class, value, registry, &mut warnings);
    for warning in warnings {
        crate::arc::util::log::warn!("{warning}");
    }
    result
}

fn property<'a>(fields: &'a [(String, Jval)], name: &str) -> Option<&'a Jval> {
    fields.iter().find(|(key, _)| key == name).map(|(_, v)| v)
}

fn read_object(
    declared: &'static str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<Consumer, String> {
    let Jval::Object(fields) = value else {
        return Err(format!("{declared} requires an object"));
    };
    // Only the two class parsers use ContentParser's "type" selector.
    // Arc Json reads concrete classes directly, with "class" for a raw name.
    let polymorphic = matches!(declared, "Consume" | "ConsumeLiquidBase");
    let class = if polymorphic {
        let name = property(fields, "type")
            .map(string)
            .transpose()?
            .unwrap_or_default();
        super::resolve_nested(&name, declared, warnings, registry)
    } else if let Some(name) = property(fields, "class") {
        let name = string(name)?;
        if !name.starts_with("mindustry.world.consumers.") {
            return Err(format!("Unknown consumer class '{name}'"));
        }
        super::resolve_nested(&name, "Consume", warnings, registry)
    } else {
        declared
    };
    let mut consumer = match class {
        "ConsumeCoolant" => Consumer::Coolant(ConsumeCoolant::default()),
        "ConsumeItemCharged" => Consumer::ItemCharged(ConsumeItemCharged::default()),
        "ConsumeItemEfficiency" => Consumer::ItemEfficiency(ConsumeItemEfficiency::default()),
        "ConsumeItemExplode" => Consumer::ItemExplode(ConsumeItemExplode::default()),
        "ConsumeItemExplosive" => Consumer::ItemExplosive(ConsumeItemExplosive::default()),
        "ConsumeItemFilter" => Consumer::ItemFilter(ConsumeItemFilter::default()),
        "ConsumeItemFlammable" => Consumer::ItemFlammable(ConsumeItemFlammable::default()),
        "ConsumeItemList" => Consumer::ItemList(ConsumeItemList::default()),
        "ConsumeItemRadioactive" => Consumer::ItemRadioactive(ConsumeItemRadioactive::default()),
        "ConsumeItems" => Consumer::Items(ConsumeItems {
            base: Consume::default(),
            items: empty_item_requirements(),
        }),
        "ConsumeLiquid" => {
            let liquid = property(fields, "liquid").ok_or("ConsumeLiquid.liquid is required")?;
            Consumer::Liquid(ConsumeLiquid::new(
                content(liquid, ContentType::Liquid, registry)?,
                0.0,
            ))
        }
        // ConsumeLiquidFilter's no-arg constructor retains its l -> false field initializer.
        "ConsumeLiquidFilter" => Consumer::LiquidFilter(ConsumeLiquidFilter::new(|_| false, 0.0)),
        "ConsumeLiquidFlammable" => Consumer::LiquidFlammable(ConsumeLiquidFlammable::default()),
        "ConsumeLiquids" => Consumer::Liquids(ConsumeLiquids {
            base: Consume::default(),
            liquids: empty_liquid_requirements(),
        }),
        "ConsumePower" => Consumer::Power(ConsumePower::new(0.0, 0.0, false)),
        "Consume" | "ConsumeLiquidBase" => return Err(format!("{class} is abstract")),
        "ConsumeItemDynamic"
        | "ConsumeLiquidsDynamic"
        | "ConsumePayloadDynamic"
        | "ConsumePayloadFilter"
        | "ConsumePayloads"
        | "ConsumePowerCondition"
        | "ConsumePowerDynamic" => return Err(format!("{class} has no zero-argument constructor")),
        _ => return Err(format!("'{class}' is not a consumer class")),
    };
    if class != declared && !instance_of(&consumer, declared) {
        return Err(format!("{class} is not a {declared}"));
    }
    for (name, value) in fields {
        if matches!(name.as_str(), "type" | "research" | "class") {
            continue;
        }
        if name == "filter" && (consumer.is_item_filter() || consumer.is_liquid_filter()) {
            return Err(format!("{class}.filter requires a Boolf callback"));
        }
        let field = match consumer.field(name) {
            Ok(field) => field,
            Err(error) if name == "multiplier" => return Err(error),
            Err(_) => {
                if polymorphic {
                    warnings.push(format!("Unknown field '{name}' for class '{class}'"));
                }
                continue;
            }
        };
        let field = match field {
            Field::OptionalContentFloatMap(map, kind) if !matches!(value, Jval::Null) => {
                Field::ContentFloatMap(map.get_or_insert_with(Default::default), kind)
            }
            field => field,
        };
        assign_declared(field, value, registry, warnings)?;
    }
    Ok(consumer)
}

fn remove(block: &mut Block, kind: &str, registry: &ContentRegistry, warnings: &mut Vec<String>) {
    if kind == "all" {
        block.remove_consumers(|_| true);
        return;
    }
    let mut chars = kind.chars();
    let mut name = String::from("Consume");
    if let Some(first) = chars.next() {
        name.extend(first.to_uppercase());
        name.push_str(chars.as_str());
    }
    let class = super::resolve_nested(&name, "Consume", warnings, registry);
    if class == "Consume" {
        warnings.push(format!(
            "Unknown consumer type '{kind}' (Class: {name}) in consume: remove."
        ));
    } else {
        block.remove_consumers(|consumer| instance_of(consumer, class));
    }
}

/// Java Class.isAssignableFrom includes a block's anonymous filter subclasses.
fn instance_of(consumer: &Consumer, class: &str) -> bool {
    match class {
        "Consume" => true,
        "ConsumePower" => consumer.is_power(),
        "ConsumePowerCondition" => {
            matches!(consumer, Consumer::Power(power) if power.is_conditional())
        }
        "ConsumePowerDynamic" => matches!(consumer, Consumer::PowerDynamic(_)),
        "ConsumeItems" => matches!(consumer, Consumer::Items(_)),
        "ConsumeItemDynamic" => matches!(consumer, Consumer::ItemDynamic(_)),
        "ConsumeLiquidBase" => TurretCoolant::is_liquid_base(consumer),
        "ConsumeLiquid" => matches!(
            consumer,
            Consumer::Liquid(_) | Consumer::LandingPadLiquid(_)
        ),
        "ConsumeLiquids" => matches!(consumer, Consumer::Liquids(_)),
        "ConsumeLiquidsDynamic" => matches!(consumer, Consumer::LiquidsDynamic(_)),
        "ConsumePayloadDynamic" => matches!(consumer, Consumer::PayloadDynamic(_)),
        "ConsumePayloads" => matches!(consumer, Consumer::Payloads(_)),
        "ConsumePayloadFilter" => matches!(consumer, Consumer::PayloadFilter(_)),
        "ConsumeItemFilter" => consumer.is_item_filter(),
        "ConsumeItemEfficiency" => matches!(
            consumer,
            Consumer::ItemEfficiency(_)
                | Consumer::ItemFlammable(_)
                | Consumer::ItemExplosive(_)
                | Consumer::ItemRadioactive(_)
                | Consumer::ItemCharged(_)
        ),
        "ConsumeItemFlammable" => matches!(consumer, Consumer::ItemFlammable(_)),
        "ConsumeItemExplosive" => matches!(consumer, Consumer::ItemExplosive(_)),
        "ConsumeItemExplode" => matches!(consumer, Consumer::ItemExplode(_)),
        "ConsumeItemRadioactive" => matches!(consumer, Consumer::ItemRadioactive(_)),
        "ConsumeItemCharged" => matches!(consumer, Consumer::ItemCharged(_)),
        "ConsumeItemList" => matches!(consumer, Consumer::ItemList(_)),
        "ConsumeLiquidFilter" => consumer.is_liquid_filter(),
        "ConsumeLiquidFlammable" => matches!(consumer, Consumer::LiquidFlammable(_)),
        "ConsumeCoolant" => matches!(consumer, Consumer::Coolant(_)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::graphics::Color,
        entities::Unit,
        io::json_reader::parse_document,
        modding::{block_content, block_content_fields, patch_consumers},
        type_::{Item, Liquid, UnitType},
        world::{
            BlockClass, BlockStore, Building, Definition,
            blocks::{
                defense::runtime::DefenseState,
                distribution::runtime::requested_power_of,
                environment::{AirBlock, EnvironmentBlock},
                payloads::PayloadDefinition,
                units::repair_turret::RepairPointBuild,
            },
        },
    };

    fn declare(class: BlockClass, json: &str) -> (World, ContentRegistry, ContentRef) {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        let mut air_block = Block::new(air, "air");
        let air_definition = AirBlock::new(&mut air_block);
        let air_reference = blocks.declare(air_block, BlockClass::AirBlock);
        registry.bind_block(air_reference.clone());
        let mut world = World::new(blocks, 3, 1);
        world.environment.definitions.insert(
            air_reference.object_id(),
            Definition::new(air_reference, EnvironmentBlock::Air(air_definition)),
        );
        for name in ["ore", "test-ore", "catalyst"] {
            let id = registry.register(ContentType::Item, name).unwrap();
            world.items.push(Item::new(id, name, Color::WHITE));
        }
        let id = registry.register(ContentType::Liquid, "water").unwrap();
        world.liquids.push(Liquid::new(id, "water", Color::WHITE));
        registry.set_current_mod(Some("test".into()));
        let id = registry
            .register(ContentType::Block, "test-machine")
            .unwrap();
        let reference =
            block_content::install(&mut world, class, id, "test-machine", None).unwrap();
        registry.bind_block(reference.clone());
        let Jval::Object(fields) = parse_document(json).unwrap() else {
            unreachable!()
        };
        let warnings =
            block_content_fields::read_fields(&mut world, &reference, &fields, &registry, None)
                .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        block_content::initialize(&mut world, &reference, None, &mut registry, None).unwrap();
        (world, registry, reference)
    }

    #[test]
    fn deferred_builder_and_consumes_share_live_inputs_and_trigger_costs() {
        let (world, _, reference) = declare(
            BlockClass::Block,
            r#"{
                "consumeBuilder":{"add":[
                    {"type":"consumeItemList","optional":true,"itemMultipliers":{"add":true,"catalyst":1.5}},
                    {"type":"ConsumePower","usage":2.5}
                ]},
                "consPower":{"usage":1.25},
                "consumes":{"item":"ore","items":"ore/2","itemCharged":{},"itemFlammable":{},
                    "remove":"itemEfficiency","liquidsBoost":["water/0.5"]}
            }"#,
        );
        let block = world.resolve_block(&reference);
        assert_eq!(block.consumers, block.consume_builder);
        assert_eq!(block.non_optional_consumers.len(), 3);
        assert_eq!(block.cons_power.as_ref(), block.consume_builder.last());
        assert_eq!(block.cons_power.as_ref().unwrap().power().usage, 2.5);
        assert_eq!(block.optional_consumers.len(), 2);
        assert!(block.optional_consumers[0].base().booster);
        assert_eq!(block.item_filter, [true, true, true]);
        let content = ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        };
        let mut build = Building::new(block, 1, (3, 1), 0);
        build.power.as_mut().unwrap().status = 1.0;
        let inventory = build.items.as_mut().unwrap();
        inventory.add(0, 1);
        inventory.add(1, 2);
        inventory.add(2, 1);
        build.handle_liquid(0, 1.0);
        assert!(
            build
                .update_consumption(block, 1.0, ConsumptionState::base(&build), content)
                .is_none()
        );
        assert_eq!(build.efficiency, 1.0);
        assert_eq!(build.liquids.as_ref().unwrap().get(0), 0.5);
        assert_eq!(
            block.optional_consumers[1].efficiency_multiplier(&build, content),
            1.5
        );
        build.consume(block, content);
        assert_eq!(build.items.as_ref().unwrap().total(), 0);
    }

    #[test]
    fn replacing_and_restoring_a_repair_condition_changes_power_requests() {
        let (mut world, registry, reference) =
            declare(BlockClass::RepairTurret, r#"{"powerUse":4}"#);
        let mut building = Building::new(world.resolve_block(&reference), 1, (3, 1), 0);
        building.enabled = false;
        let unit = Unit::new(1, &UnitType::new(0, "repair-target"), 1);
        world.defense.states.insert(
            building.id,
            DefenseState::RepairTurret(RepairPointBuild {
                target: Some(unit.unit_ref()),
                ..Default::default()
            }),
        );
        assert_eq!(requested_power_of(&world, &building), 4.0);
        let snapshot = patch_consumers::snapshot(&world, &reference);
        let remove = parse_document(r#"{"remove":"powerCondition"}"#).unwrap();
        patch_consumers::apply(&mut world, &reference, &remove, &registry).unwrap();
        assert!(world.resolve_block(&reference).cons_power.is_none());
        let replacement = parse_document(r#"{"power":3,"remove":"powerCondition"}"#).unwrap();
        patch_consumers::apply(&mut world, &reference, &replacement, &registry).unwrap();
        assert_eq!(requested_power_of(&world, &building), 0.0);
        building.enabled = true;
        assert_eq!(requested_power_of(&world, &building), 3.0);
        patch_consumers::restore(&mut world, &reference, snapshot, &registry);
        assert_eq!(requested_power_of(&world, &building), 4.0);
    }

    #[test]
    fn dynamic_unloader_patch_and_reset_follow_the_installed_consumer() {
        let (mut world, registry, reference) = declare(
            BlockClass::PayloadUnloader,
            r#"{
            "loadPowerDynamic":true,"consumes":{"power":2}
        }"#,
        );
        let original = world.resolve_block(&reference).cons_power.clone().unwrap();
        let definition = world.payloads.definitions[&reference.object_id()].clone();
        let active = || {
            matches!(&*definition.borrow(),
            PayloadDefinition::Unloader(config) if config.loader.dynamic_power_active)
        };
        let snapshot = patch_consumers::snapshot(&world, &reference);
        let replacement = parse_document(r#"{"remove":"powerDynamic","power":3}"#).unwrap();
        patch_consumers::apply(&mut world, &reference, &replacement, &registry).unwrap();
        assert!(!active());
        patch_consumers::restore(&mut world, &reference, snapshot, &registry);
        assert!(active());
        assert!(world.resolve_block(&reference).has_consumer(&original));
    }

    #[test]
    fn coolant_member_edits_retain_the_receiver_and_constructors_replace_it() {
        use crate::{
            content::{Planets, SectorPresets},
            core::Logic,
            modding::{
                data::PatchAsset,
                data_patcher::{DataPatcher, PatchContext},
            },
        };
        let (world, mut registry, reference) = declare(
            BlockClass::BaseTurret,
            r#"{"coolant":{"type":"consumeLiquid","liquid":"water","amount":0.25}}"#,
        );
        let turret = world.defense.turrets.base_blocks[&reference.object_id()].clone();
        let coolant = || turret.borrow().coolant.clone().unwrap();
        let original = coolant();
        assert!(
            world
                .resolve_block(&reference)
                .has_consumer(original.consumer())
        );
        let mut logic = Logic::new(world, Vec::new(), 0);
        let mut planets = Planets { all: Vec::new() };
        let mut presets = SectorPresets {
            all: Vec::new(),
            submissions: Default::default(),
        };
        let mut context = PatchContext::from_logic(
            &mut logic,
            &mut registry,
            (&mut planets, &mut presets),
            true,
        );
        let mut patches = vec![PatchAsset::new(
            r#"{
                "block.test-machine.coolant.amount":0.5,
                "block.test-machine.coolant":{"type":"ConsumeCoolant","amount":0.75}
            }"#
            .into(),
            || "coolant".into(),
        )];
        let mut patcher = DataPatcher::default();
        let report = patcher.apply(&mut patches, &mut [], &mut context).unwrap();
        assert_eq!(report.assignments, 2, "{report:?}");
        assert_eq!(original.amount(), 0.5);
        assert_eq!(coolant().amount(), 0.75);
        patcher.unapply(&mut context).unwrap();
        assert!(coolant().consumer().ptr_eq(original.consumer()));
        assert_eq!(original.amount(), 0.25);
    }

    #[test]
    fn explosive_updates_resume_on_the_same_receiver_and_original_consumer_array()
    -> std::io::Result<()> {
        use crate::{
            arc::settings::Settings,
            core::{
                Logic,
                net_server::NetServer,
                runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
            },
            game::{Universe, event_type::Trigger, team::SHARDED},
            net::{Net, administration::Administration},
            service::AchievementContext,
            world::blocks::{
                payloads::{BuildPayload, Payload},
                production::runtime::ProductionState,
            },
        };
        use std::{cell::Cell, rc::Rc};

        for (class, live) in [
            (BlockClass::Block, true),
            (BlockClass::Block, false),
            (BlockClass::GenericCrafter, false),
            (BlockClass::ShieldWall, false),
            (BlockClass::ConsumeGenerator, false),
            (BlockClass::PowerGenerator, false),
            (BlockClass::SolarGenerator, false),
            (BlockClass::LongPowerNode, false),
        ] {
            let (mut world, registry, reference) = declare(
                class,
                r#"{"consumes":{"item":"ore","liquid":"water/0.25",
                    "itemExplode":{"damage":4,"baseChance":1},
                    "liquids":["water/0.5"]}}"#,
            );
            world.items[0].explosiveness = 1.5;
            let mut logic = Logic::new(world, Vec::new(), 0);
            logic.state.rules.reactor_explosions = true;
            logic.state.rules.unit_payload_update = true;
            let world = &mut logic.world;
            world.resize(1, 1);
            let in_unit = matches!(
                class,
                BlockClass::PowerGenerator | BlockClass::SolarGenerator
            );
            let lethal = class == BlockClass::PowerGenerator;
            if in_unit {
                world.resolve_block_mut(&reference).update_in_units = true;
            }
            let mut carried = BuildPayload::new(
                world.resolve_block(&reference),
                SHARDED,
                (world.items.len(), world.liquids.len()),
                0,
                world.empty_tile_ref(),
            );
            carried.initialize_state(world, &mut logic.units);
            carried.build.health = if lethal { 4.0 } else { 100.0 };
            carried.build.items.as_mut().unwrap().add(0, 1);
            carried.build.handle_liquid(0, 2.0);
            let receiver = carried.build.object_ref();
            let mut holder = Unit::new(23, &UnitType::new(0, "holder"), SHARDED);
            let holder_ref = holder.unit_ref();
            let mut settings = Settings::new();
            let mut services = RuntimeServices {
                announcements: None,
                announcement_text: None,
                events: Default::default(),
                script_runtime: None,
                script_bundle: None,
                net: &mut Net::default(),
                net_server: &mut NetServer::new(Administration::load(&settings)?, false),
                net_client: None,
                planets: &mut [],
                presets: &[],
                universe: &mut Universe::new(&settings, 0),
                registry: &registry,
                settings: &mut settings,
                service: None,
                achievement: AchievementContext {
                    console_shown: false,
                    username: "",
                },
                regions: None,
                blocks: None,
                fog_renderer: None,
                minimap: None,
                player_units: &mut RuntimePlayerUnitResolver::new(),
                local_player_id: None,
                command_selection: None,
                headless: true,
                effect_viewport: None,
            };
            let count = Rc::new(Cell::new(0));
            let observed = count.clone();
            let target = receiver.clone();
            services
                .events
                .run(Trigger::BlastGenerator, move |_, context| {
                    let build = context.building(&target);
                    assert_eq!(context.unit(&holder_ref).id, 23);
                    assert_eq!(
                        context.unit(&holder_ref).payloads.len(),
                        usize::from(in_unit)
                    );
                    assert_eq!(build.dead, lethal);
                    assert_eq!(
                        build.health,
                        if lethal {
                            0.0
                        } else if class == BlockClass::ShieldWall {
                            100.0
                        } else {
                            96.0
                        }
                    );
                    assert_eq!(build.liquids.as_ref().unwrap().get(0), 1.75);
                    // A synchronous listener can replace the published array and
                    // edit an original member before it runs.
                    let block = context.world.resolve_block_mut(&reference);
                    let next = block.update_consumers.last().unwrap().clone();
                    block.update_consumers.clear();
                    next.base_mut().multiplier = ConsumeMultiplier::Constant(2.0);
                    if live {
                        let original = context.world.buildings.remove(&target.id()).unwrap();
                        context.world.finish_removed_building(original);
                    }
                    if class == BlockClass::SolarGenerator {
                        context.state.rules.solar_multiplier = 2.0;
                        context.state.rules.lighting = false;
                    }
                    observed.set(observed.get() + 1);
                    Ok(())
                });
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services: &mut services,
            };
            let payload = if live {
                let id = carried.build.id;
                world.buildings.insert(id, carried.build);
                let build = world.buildings.get_mut(&id).unwrap();
                let pass = build
                    .update_consumption(
                        world.blocks.resolve(&build.block),
                        1.0,
                        ConsumptionState::base(build),
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    )
                    .unwrap();
                pass.finish(
                    world,
                    &mut logic.combat,
                    &mut crate::entities::UnitCombatAccess::new(&mut logic.units),
                    &mut frame,
                    Some(&mut holder),
                    None,
                )?;
                world
                    .retired_buildings
                    .remove(&receiver.object_id())
                    .unwrap()
            } else if in_unit {
                holder.payloads.push(Payload::Build(carried));
                let mut removed = holder
                    .update_carried_payloads(
                        world,
                        &mut logic.units,
                        &mut logic.combat,
                        &mut frame,
                        1.0,
                    )
                    .map_err(std::io::Error::other)?;
                assert_eq!(removed.len(), usize::from(lethal));
                let result = if lethal {
                    removed.pop().unwrap()
                } else {
                    holder.payloads.pop().unwrap()
                };
                let Payload::Build(payload) = result else {
                    unreachable!()
                };
                payload
            } else {
                let updated = Payload::Build(carried)
                    .update(
                        world,
                        &mut logic.units,
                        &mut logic.combat,
                        &mut frame,
                        Some(&mut holder),
                        None,
                        Some(5),
                        1.0,
                    )
                    .map_err(|(error, _)| std::io::Error::other(error))?;
                let Payload::Build(payload) = updated else {
                    unreachable!()
                };
                payload
            };
            assert_eq!(count.get(), 1, "{class:?}");
            assert_eq!(payload.build.object_ref(), receiver);
            assert_eq!(payload.build.liquids.as_ref().unwrap().get(0), 0.75);
            if class == BlockClass::GenericCrafter {
                assert!(
                    matches!(payload.production.unwrap().state, ProductionState::Crafter { progress, .. } if progress > 0.0)
                );
            }
            if class == BlockClass::ShieldWall {
                assert!(
                    matches!(payload.defense.unwrap().defense, Some(DefenseState::ShieldWall { shield, .. }) if shield == 898.0)
                );
            }
            if class == BlockClass::SolarGenerator {
                use crate::world::blocks::distribution::runtime::LogisticsState;
                assert!(
                    matches!(payload.logistics.as_deref(), Some(LogisticsState::SolarGenerator(generator)) if generator.production_efficiency == 2.0)
                );
            }
            assert!(world.buildings.is_empty() && world.retired_buildings.is_empty());
        }
        Ok(())
    }
}
