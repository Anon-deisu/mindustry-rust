// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/environment/{Floor,OverlayFloor,OreBlock}.java
use super::{
    content_parser::{PendingContent, weather_content::{ReadSource, StatusContext}},
    declared_assets::DeclaredReadAssets,
};
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::World,
    ctype::ContentRef,
    entities::UnitWorld,
    graphics::cache_layer::CacheLayer,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{EnvironmentBlock, Floor, OreBlock, OverlayFloor},
    },
};

pub(super) fn construct(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
    registry: &ContentRegistry,
) -> ContentRef {
    let mut base = Block::new(id, name);
    let air = registry.block_builtin_reference(Blocks::AIR);
    let (subclass, value) = match class {
        BlockClass::Floor => ("Floor", EnvironmentBlock::Floor(Floor::new(&mut base, &air, registry))),
        BlockClass::OverlayFloor => (
            "OverlayFloor",
            EnvironmentBlock::OverlayFloor(OverlayFloor::new(&mut base, &air, registry)),
        ),
        BlockClass::OreBlock => (
            "OreBlock",
            EnvironmentBlock::OreBlock(OreBlock::from_name(&mut base, &air, registry)),
        ),
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.environment.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), value),
    );
    reference
}

// A no-type override may name an anonymous builtin with the same concrete
// environment body. Other subclasses own their own init methods.
pub(super) fn is_floor_definition(world: &World, reference: &ContentRef) -> bool {
    world.environment.definitions.get(&reference.object_id()).is_some_and(|definition| {
        matches!(&*definition.borrow(),
            EnvironmentBlock::Floor(_) | EnvironmentBlock::OverlayFloor(_) | EnvironmentBlock::OreBlock(_))
    })
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
    let mut definition = world.environment.definitions[&reference.object_id()].borrow_mut();
    let air = world.block_ref(Blocks::AIR);
    // DataPatcher publishes its new processor registry only after init. Look up
    // inferred walls and boulders in the current, already declared membership.
    definition.floor_mut().unwrap().init(
        world.blocks.resolve(reference),
        &air,
        |name| world.blocks.active().find(|block| block.reference().declared_name() == name)
            .map(|block| block.reference()),
        ContentRef::id,
    );
    if let EnvironmentBlock::OreBlock(ore) = &mut *definition {
        let block = world.blocks.resolve_mut(reference);
        let drop = block.item_drop.clone().ok_or_else(|| format!("{} must have an item drop!", block.name))?;
        let item = world.items.resolve(&drop);
        // Arc I18NBundle.get returns ???key??? with the empty headless bundle.
        let suffix = world.environment.wall_ore_suffix.as_deref().unwrap_or("???wallore???");
        ore.setup(block, drop, &item.localized_name, item.color, suffix);
    }
    Ok(())
}

pub(super) type StatusReader<'a, 'b> = (Option<&'a mut UnitWorld>, ReadSource<'b>);

pub(super) fn finish_mod(
    pending: &PendingContent,
    world: &mut World,
    units: Option<&mut UnitWorld>,
    registry: &mut ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    context: StatusContext<'_>,
) -> Result<Vec<String>, String> {
    let super::data_patcher::PatchTarget::Block(reference) = &pending.target else { unreachable!() };
    registry.set_current_mod(Some(context.run.mod_name.clone()));
    let result = super::block_content_fields::read_fields(
        world, reference, &pending.fields, registry, assets, Some((units, ReadSource::Mod(context))),
    );
    registry.set_current_mod(None);
    result
}

// The name form goes through Floor.block_field. The object form constructs
// real status content at this field's position, without a live Floor borrow.
pub(super) fn inline_status(
    value: &Jval,
    reader: Option<&mut StatusReader<'_, '_>>,
    registry: &mut ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<ContentRef, String> {
    let Jval::Object(fields) = value else {
        return Err("Floor status must be a status name or an object".into());
    };
    let (units, source) = reader.ok_or("Missing declaring context for inline floor status")?;
    let units = units.as_deref_mut().ok_or("Inline floor status requires UnitWorld")?;
    source.declare_status(fields, &mut units.status_effects, registry, assets, warnings)
}

// ContentParser reads public static CacheLayer fields by name.
pub(super) fn cache_layer(name: &str) -> Result<i32, String> {
    Ok(match name {
        "water" => CacheLayer::WATER,
        "mud" => CacheLayer::MUD,
        "tar" => CacheLayer::TAR,
        "slag" => CacheLayer::SLAG,
        "arkycite" => CacheLayer::ARKYCITE,
        "cryofluid" => CacheLayer::CRYOFLUID,
        "space" => CacheLayer::SPACE,
        "normal" => CacheLayer::NORMAL,
        "walls" => CacheLayer::WALLS,
        _ => return Err(format!("CacheLayer: not found: '{name}'")),
    })
}
