// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java
// Source: core/src/mindustry/world/blocks/production/AttributeCrafter.java
// Source: core/src/mindustry/world/blocks/production/HeatCrafter.java
use super::patch_fields::Field;
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    type_::ItemStackArrayRef,
    world::{
        Block, BlockClass, Definition,
        blocks::production::{AttributeCrafter, GenericCrafter, HeatCrafter, ProductionBlock},
    },
};

mod drawer;
pub(crate) use drawer::read as read_drawer;

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut base = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::GenericCrafter => (
            "GenericCrafter", ProductionBlock::Crafter(GenericCrafter::new(&mut base)),
        ),
        BlockClass::AttributeCrafter => (
            "AttributeCrafter", ProductionBlock::AttributeCrafter(AttributeCrafter::new(&mut base)),
        ),
        BlockClass::HeatCrafter => (
            "HeatCrafter", ProductionBlock::HeatCrafter(HeatCrafter::new(&mut base)),
        ),
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.production.blocks.insert(
        reference.object_id(),
        Definition::new(reference.clone(), config),
    );
    reference
}

// No-type overrides of anonymous vanilla blocks use their actual production
// owner. HeatProducer inherits the same output fields and GenericCrafter.init.
pub(super) fn accepts(config: &ProductionBlock) -> bool {
    matches!(config, ProductionBlock::Crafter(_) | ProductionBlock::AttributeCrafter(_)
        | ProductionBlock::HeatCrafter(_) | ProductionBlock::HeatProducer(_))
}

pub(super) fn base_mut(config: &mut ProductionBlock) -> Option<&mut GenericCrafter> {
    match config {
        ProductionBlock::Crafter(crafter) => Some(crafter),
        ProductionBlock::AttributeCrafter(block) => Some(&mut block.crafter),
        ProductionBlock::HeatCrafter(block) => Some(&mut block.crafter),
        ProductionBlock::HeatProducer(block) => Some(&mut block.crafter),
        _ => None,
    }
}

/// Built-ins ran init during construction, before a no-type mod override.
/// Reopen only arrays synthesized from a singular field. Explicit arrays,
/// including one-element and empty arrays, still win in either field order.
pub(super) fn begin_declaration(definition: &Definition<ProductionBlock>, fields: &[(String, Jval)]) {
    let mut config = definition.borrow_mut();
    let crafter = base_mut(&mut config).unwrap();
    if fields.iter().any(|(name, _)| name == "outputItem")
        && !crafter.output_items.is_null() && crafter.output_items.len() == 1
        && crafter.output_item.as_ref().is_some_and(|item| {
            crafter.output_items.get(0).is_some_and(|first| first.ptr_eq(item))
        })
    {
        crafter.output_items = ItemStackArrayRef::null();
    }
    if crafter.liquid_array_from_single
        && fields.iter().any(|(name, _)| matches!(name.as_str(), "outputLiquid" | "outputLiquids"))
    {
        crafter.output_liquid = crafter.output_liquids.take().unwrap().pop();
        crafter.liquid_array_from_single = false;
    }
}

/// The other crafter fields use the shared typed ProductionBlock reader,
/// including ItemStackRef arrays and the declaration's effect asset context.
pub(super) fn read_field(
    definition: &Definition<ProductionBlock>,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    allow_class_resolution: bool,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let mut config = definition.borrow_mut();
    let crafter = base_mut(&mut config).unwrap();
    match name {
        "outputLiquid" => Field::OptionalLiquidStack(&mut crafter.output_liquid).assign(value, registry)?,
        // @NoPatch applies to patch transactions, not declarations.
        "legacyReadWarmup" => Field::Bool(&mut crafter.legacy_read_warmup).assign(value, registry)?,
        "drawer" => crafter.drawer = read_drawer(value, registry, allow_class_resolution, warnings)?,
        _ => return Ok(false),
    }
    Ok(true)
}
