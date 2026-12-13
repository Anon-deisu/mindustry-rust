// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/environment/{Floor,OverlayFloor,OreBlock}.java
// Source: core/src/mindustry/world/blocks/environment/{ShallowLiquid,SteamVent,TiledFloor}.java
use super::{
    content_parser::{PendingContent, weather_content::{ReadSource, StatusContext}},
    declared_assets::DeclaredReadAssets,
    patch_fields::Field,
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
        blocks::environment::{
            EnvironmentBlock, Floor, OreBlock, OverlayFloor, ShallowLiquid, SteamVent, TiledFloor,
        },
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
        BlockClass::ShallowLiquid => (
            "ShallowLiquid",
            EnvironmentBlock::ShallowLiquid(ShallowLiquid::new(&mut base, &air, registry)),
        ),
        BlockClass::SteamVent => (
            "SteamVent",
            EnvironmentBlock::SteamVent(SteamVent::new(&mut base, &air, registry)),
        ),
        BlockClass::TiledFloor => (
            "TiledFloor",
            EnvironmentBlock::TiledFloor(TiledFloor::new(&mut base, &air, registry)),
        ),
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
            EnvironmentBlock::EmptyFloor(_) | EnvironmentBlock::SpawnBlock(_) | EnvironmentBlock::RemoveOre(_)
            | EnvironmentBlock::ColoredFloor(_)
            | EnvironmentBlock::Floor(_) | EnvironmentBlock::OverlayFloor(_) | EnvironmentBlock::OreBlock(_)
            | EnvironmentBlock::ShallowLiquid(_) | EnvironmentBlock::SteamVent(_) | EnvironmentBlock::TiledFloor(_)
            | EnvironmentBlock::CharacterOverlay(_) | EnvironmentBlock::RuneOverlay(_))
    })
}

// ColoredFloor calls Floor.init before applying its color. ShallowLiquid.set is an explicit
// Java call in Blocks.load, not an initializer or a consequence of field reads.
pub(super) fn terrain_field<'a>(
    definition: &'a mut EnvironmentBlock,
    base: &'a mut Block,
    name: &str,
) -> Option<Field<'a>> {
    match definition {
        EnvironmentBlock::Air(_) | EnvironmentBlock::EmptyFloor(_) | EnvironmentBlock::SpawnBlock(_)
        | EnvironmentBlock::RemoveOre(_) | EnvironmentBlock::ColoredFloor(_) => {}
        EnvironmentBlock::ShallowLiquid(shallow) => match name {
            "liquidBase" => return Some(Field::FloorBase(&mut shallow.liquid_base)),
            "floorBase" => return Some(Field::FloorBase(&mut shallow.floor_base)),
            "liquidOpacity" => return Some(Field::F32(&mut shallow.liquid_opacity)),
            _ => {}
        },
        EnvironmentBlock::SteamVent(vent) => match name {
            "parent" => return Some(Field::Block(vent.parent.as_mut().unwrap())),
            "effect" => return Some(Field::EffectName(&mut vent.effect)),
            "effectColor" => return Some(Field::Color(&mut vent.effect_color)),
            "effectSpacing" => return Some(Field::F32(&mut vent.effect_spacing)),
            _ => {}
        },
        EnvironmentBlock::TiledFloor(tiled) => {
            if name == "maxSize" {
                return Some(Field::I32(&mut tiled.max_size));
            }
        }
        EnvironmentBlock::CharacterOverlay(overlay) => {
            if name == "color" {
                return Some(Field::Color(&mut overlay.color));
            }
        }
        EnvironmentBlock::RuneOverlay(overlay) => {
            if name == "color" {
                return Some(Field::Color(&mut overlay.color));
            }
        }
        _ => return None,
    }
    match name {
        "cacheLayer" => Some(Field::CacheLayer(&mut base.cache_layer)),
        "buildingCacheLayer" => Some(Field::BuildingCacheLayer(&mut base.building_cache_layer)),
        "breakEffect" => Some(Field::EffectName(&mut base.break_effect)),
        "placeEffect" => Some(Field::EffectName(&mut base.place_effect)),
        "destroyEffect" => Some(Field::EffectName(&mut base.destroy_effect)),
        _ => None,
    }
}

// Arc Json reads one array dimension at a time. Both tiled classes replace
// the entire field at load time. Retain the names for sprite diagnostics.
pub(super) fn read_sized_regions(
    world: &World,
    reference: &ContentRef,
    value: &Jval,
    headless: bool,
) -> Result<bool, String> {
    fn read(value: &Jval, depth: u8, headless: bool, names: &mut Vec<String>, class: &str) -> Result<(), String> {
        if depth == 0 {
            if !headless {
                let name = super::patch_fields::string(value)?;
                if name.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                    names.push(name);
                }
            }
        } else if let Jval::Array(children) = value {
            for child in children {
                read(child, depth - 1, headless, names, class)?;
            }
        } else if !matches!(value, Jval::Null) {
            return Err(format!("{class}.sizedRegions requires a four-dimensional region array"));
        }
        Ok(())
    }

    let Some(owner) = world.environment.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut definition = owner.borrow_mut();
    let (class, declared) = match &mut *definition {
        EnvironmentBlock::TiledFloor(tiled) => ("TiledFloor", &mut tiled.declared_regions),
        EnvironmentBlock::TiledWall(tiled) => ("TiledWall", &mut tiled.declared_regions),
        _ => return Ok(false),
    };
    if matches!(value, Jval::Null) {
        *declared = None;
    } else {
        let mut names = Vec::new();
        read(value, 4, headless, &mut names, class)?;
        *declared = Some(names);
    }
    Ok(true)
}

pub(super) fn check_sized_regions(world: &World, reference: &ContentRef) -> Result<(), String> {
    let owner = &world.environment.definitions[&reference.object_id()];
    // v160.8 ContentParser.implicitNullable stops at TextureRegion[][][].
    // The four-dimensional field is checked before load().
    let class = match &*owner.borrow() {
        EnvironmentBlock::TiledFloor(tiled) if tiled.declared_regions.is_none() => "TiledFloor",
        EnvironmentBlock::TiledWall(tiled) if tiled.declared_regions.is_none() => "TiledWall",
        _ => return Ok(()),
    };
    Err(format!(
        "'sizedRegions' in {class} is missing! {}.sizedRegions cannot be null.",
        reference.declared_name(),
    ))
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
    if let EnvironmentBlock::ColoredFloor(colored) = &mut *definition {
        colored.init(world.blocks.resolve_mut(reference));
    }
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
