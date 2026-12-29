// Source: core/src/mindustry/mod/ContentParser.java (Block parser / resolve)
pub(super) mod consumers;
mod defense;
pub(crate) mod draw_part;
pub(super) mod environment;
mod logic;
pub(super) mod logistics;
mod payloads;
mod power;
pub(super) mod production;
mod storage;
#[cfg(test)]
mod tests;
mod turrets;
pub(super) mod units;

use super::block_content_init::{self, Family};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    entities::{CombatWorld, UnitWorld},
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::{campaign, distribution::runtime::LogisticsBlock, legacy::LegacyDefinition},
    },
};

fn mapped_type(name: &str, allow_qualified: bool) -> Option<(&'static str, &'static str)> {
    let mut chars = name.chars();
    let capitalized;
    let simple = match chars.next() {
        Some(first) if first.is_lowercase() => {
            capitalized = first.to_uppercase().collect::<String>() + chars.as_str();
            &capitalized
        }
        _ => name,
    };
    super::block_class_map::CLASSES
        .iter()
        .copied()
        .find(|&(short, qualified)| short == simple || (allow_qualified && qualified == name))
}

// An empty default is resolve(name) without a default; callers report the
// missing type rather than creating an unrelated object.
pub(super) fn resolve_nested(
    name: &str,
    default: &'static str,
    warnings: &mut Vec<String>,
    registry: &ContentRegistry,
) -> &'static str {
    if name.is_empty() {
        return default;
    }
    if let Some((simple, _)) = mapped_type(name, !registry.is_data_patch()) {
        return simple;
    }
    if !default.is_empty() {
        warnings.push(format!(
            "No type '{name}' found, defaulting to type '{default}'"
        ));
    }
    default
}

pub(crate) fn resolve_class(
    type_name: Option<&str>,
    allow_patching: bool,
    warnings: &mut Vec<String>,
) -> Result<BlockClass, String> {
    let name = type_name.unwrap_or("Block");
    let class = match mapped_type(name, allow_patching) {
        Some((simple, qualified)) => BlockClass::from_java_name(qualified)
            .ok_or_else(|| format!("Class '{simple}' is not a Block"))?,
        // Legacy classes have no ClassMap entry but can be resolved by their
        // fully qualified name from a mod, never from a data patch.
        None if allow_patching => match BlockClass::from_java_name(name) {
            Some(class) => class,
            None => {
                if !name.is_empty() {
                    warnings.push(format!(
                        "No type '{name}' found, defaulting to type 'Block'"
                    ));
                }
                BlockClass::Block
            }
        },
        None => return Err(format!("Type not found: {name}")),
    };
    // ContentParser.make requires a non-abstract type with a String constructor.
    match class {
        BlockClass::ConstructBlock => Err("ConstructBlock has no String constructor".into()),
        BlockClass::BlockProducer => Err("BlockProducer is abstract".into()),
        _ => Ok(class),
    }
}

fn base(class: BlockClass, id: ContentId, name: &str) -> Block {
    let mut block = Block::new(id, name);
    block.subclass = Some(
        class
            .java_name()
            .unwrap()
            .rsplit('.')
            .next()
            .unwrap()
            .into(),
    );
    block
}

fn install_logistics(
    world: &mut World,
    class: BlockClass,
    base: Block,
    definition: LogisticsBlock,
) -> ContentRef {
    let reference = world.blocks.declare(base, class);
    world.logistics.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), definition),
    );
    reference
}

pub(crate) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
    combat: Option<&mut CombatWorld>,
) -> Result<ContentRef, String> {
    match Family::named(class) {
        Family::Environment => environment::install(world, class, id, name),
        Family::Logistics => logistics::install(world, class, id, name, combat),
        Family::Production => production::install(world, class, id, name),
        Family::Power => power::install(world, class, id, name),
        Family::Storage => storage::install(world, class, id, name),
        Family::Defense => defense::install(world, class, id, name),
        Family::Turrets => turrets::install(world, class, id, name, combat.as_deref()),
        Family::Logic => logic::install(world, class, id, name),
        Family::Payloads => payloads::install(world, class, id, name),
        Family::Units => units::install(world, class, id, name),
        Family::Campaign => {
            let mut block = base(class, id, name);
            let definition = match class {
                BlockClass::LaunchPad => LogisticsBlock::LaunchPad(Default::default()),
                BlockClass::LandingPad => LogisticsBlock::LandingPad(Default::default()),
                BlockClass::Accelerator => LogisticsBlock::Accelerator(campaign::Accelerator::new(
                    world.block_ref(crate::content::Blocks::CORE_NUCLEUS),
                )),
                _ => unreachable!(),
            };
            definition.apply(&mut block);
            Ok(install_logistics(world, class, block, definition))
        }
        Family::Base => {
            let mut block = base(class, id, name);
            match class {
                BlockClass::Block => {}
                BlockClass::LegacyBlock => LegacyDefinition::Block.apply(&mut block),
                BlockClass::LegacyMechPad => LegacyDefinition::MechPad.apply(&mut block),
                BlockClass::LegacyCommandCenter => {
                    LegacyDefinition::CommandCenter.apply(&mut block)
                }
                BlockClass::LegacyUnitFactory => LegacyDefinition::UnitFactory {
                    replacement: Some(world.block_ref(crate::content::Blocks::AIR)),
                }
                .apply(&mut block),
                _ => return Err(format!("Cannot declare '{class:?}' by name")),
            }
            Ok(world.blocks.declare(block, class))
        }
    }
}

impl Family {
    /// A subclass may shadow a field on Block. Run its declared reader first,
    /// then let the inherited typed field path handle every unclaimed name.
    pub(super) fn read_field(
        self,
        world: &mut World,
        reference: &ContentRef,
        name: &str,
        value: &Jval,
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
        combat: Option<&mut CombatWorld>,
    ) -> Result<bool, String> {
        let reader = match self {
            Self::Environment => environment::read_field,
            Self::Production => production::read_field,
            Self::Power => power::read_field,
            Self::Storage => storage::read_field,
            Self::Defense => defense::read_field,
            Self::Turrets => turrets::read_field,
            Self::Logic => logic::read_field,
            Self::Payloads => payloads::read_field,
            Self::Units => units::read_field,
            Self::Logistics => {
                return logistics::read_field(
                    world, reference, name, value, registry, warnings, combat,
                );
            }
            Self::Campaign => super::block_content_fields::read_campaign_field,
            Self::Base => return Ok(false),
        };
        reader(world, reference, name, value, registry, warnings)
    }

    pub(super) fn check_null_fields(
        self,
        world: &World,
        reference: &ContentRef,
    ) -> Result<(), String> {
        match self {
            Self::Environment => environment::check_null_fields(world, reference),
            Self::Production => production::check_null_fields(world, reference),
            Self::Turrets => turrets::check_null_fields(world, reference),
            _ => Ok(()),
        }
    }
}

pub(super) fn initialize(
    world: &mut World,
    reference: &ContentRef,
    units: Option<&mut UnitWorld>,
    registry: &mut ContentRegistry,
    combat: Option<&CombatWorld>,
) -> Result<(), String> {
    match Family::of(world, reference)? {
        Family::Environment => environment::initialize(world, reference),
        Family::Logistics => logistics::initialize(world, reference),
        Family::Production => production::initialize(world, reference),
        Family::Power => power::initialize(world, reference),
        Family::Storage => storage::initialize(world, reference),
        Family::Turrets => turrets::initialize(world, reference, combat, units.as_deref()),
        Family::Logic => logic::initialize(world, reference),
        Family::Payloads => payloads::initialize(world, reference),
        Family::Units => units::initialize(world, reference),
        Family::Defense => {
            if block_content_init::init_build_turret(world, reference, units, registry)? {
                return Ok(());
            }
            defense::initialize(world, reference)
        }
        Family::Campaign => {
            campaign::content_init::initialize(world, reference);
            Ok(())
        }
        Family::Base => {
            world.blocks.resolve_mut(reference).initialize_content(
                &world.items,
                &world.liquids,
                false,
            );
            Ok(())
        }
    }
}

// DataPatcher runs postInit on newly declared objects. Normal mods use the
// global ContentLoader postInit pass in content/runtime_context.rs instead.
pub(super) fn post_init(
    world: &mut World,
    reference: &ContentRef,
    units: Option<&mut UnitWorld>,
) -> Result<(), String> {
    let block = world.blocks.resolve_mut(reference);
    if block.database_tag.as_deref().is_none_or(str::is_empty) {
        block.database_tag = Some(block.category.name().to_owned());
    }
    block.content.post_init();
    if Family::of(world, reference)? == Family::Storage {
        storage::post_init(world, reference, units)?;
    }
    Ok(())
}
