// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/{Wall,ShieldWall,Thruster}.java
use super::{
    declared_assets::DeclaredReadAssets,
    patch_fields::{Field, array, string},
};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass, Definition,
        blocks::defense::{ShieldWall, Wall, runtime::DefenseBlock, thruster::Thruster},
    },
};

pub(super) fn construct(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    let mut base = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::Wall => ("Wall", DefenseBlock::Wall(Wall::new(&mut base))),
        BlockClass::ShieldWall => ("ShieldWall", DefenseBlock::ShieldWall(ShieldWall::new(&mut base))),
        BlockClass::Thruster => ("Thruster", DefenseBlock::Thruster(Thruster::new(&mut base))),
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.defense.register(&reference, config);
    reference
}

// No-type overrides keep the anonymous Java class and the original defense body.
pub(super) fn begin_declaration(
    world: &mut World,
    reference: &ContentRef,
) -> Option<Definition<DefenseBlock>> {
    let handle = world.defense.blocks.get(&reference.object_id())?;
    let mut config = handle.borrow_mut();
    let wall = match &mut *config {
        DefenseBlock::Wall(wall) => wall,
        DefenseBlock::ShieldWall(shield) => &mut shield.wall,
        DefenseBlock::Thruster(thruster) => &mut thruster.wall,
        _ => return None,
    };
    // Built-in walls ran init before the mod pass. Reopen derived defaults
    // once so a later override also sees earlier explicit assignments.
    if let Some(dynamic) = wall.pre_init_draw_dynamic.take() {
        let base = world.blocks.resolve_mut(reference);
        base.draw_dynamic = dynamic;
        base.destroy_sound = "unset".into();
        base.destroy_sound_choices = Default::default();
        base.place_sound = "unset".into();
        base.break_sound = "unset".into();
    }
    Some(handle.clone())
}

// patch_defense reads inherited Wall fields on this same body.
pub(super) fn read_field(
    handle: &Definition<DefenseBlock>,
    base: &mut Block,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let field = match name {
        "cacheLayer" => Field::CacheLayer(&mut base.cache_layer),
        "buildingCacheLayer" => Field::BuildingCacheLayer(&mut base.building_cache_layer),
        "breakEffect" => Field::EffectName(&mut base.break_effect),
        "placeEffect" => Field::EffectName(&mut base.place_effect),
        "destroyEffect" => Field::EffectName(&mut base.destroy_effect),
        "autotileRegions" | "glowRegion" | "topRegion" | "region" | "customShadowRegion" | "teamRegion"
        | "teamRegions" | "variantRegions" | "variantShadowRegions" | "uiIcon" | "fullIcon" => {
            let mut config = handle.borrow_mut();
            let wall = match &mut *config {
                DefenseBlock::Wall(_) | DefenseBlock::Thruster(_) if name == "glowRegion" => {
                    return Ok(false);
                }
                DefenseBlock::Wall(_) | DefenseBlock::ShieldWall(_) if name == "topRegion" => {
                    return Ok(false);
                }
                DefenseBlock::Wall(wall) => wall,
                DefenseBlock::ShieldWall(shield) => &mut shield.wall,
                DefenseBlock::Thruster(thruster) => &mut thruster.wall,
                _ => unreachable!(),
            };
            // Arc reads array structure even without an atlas. Block.load,
            // ContentRegions and TileBitmask bind the actual sprites later.
            let values = if name.ends_with("Regions") {
                if matches!(value, Jval::Null) { return Ok(true); }
                array(value)?
            } else {
                std::slice::from_ref(value)
            };
            if !assets.headless {
                for entry in values {
                    let sprite = string(entry)?;
                    if sprite.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                        wall.declared_regions.push(sprite);
                    }
                }
            }
            return Ok(true);
        }
        _ => return Ok(false),
    };
    assets.assign(field, value, registry, warnings)?;
    Ok(true)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(handle) = world.defense.blocks.get(&reference.object_id()) else { return false };
    let mut config = handle.borrow_mut();
    let base = world.blocks.resolve_mut(reference);
    match &mut *config {
        DefenseBlock::Wall(wall) => wall.init(base),
        DefenseBlock::ShieldWall(shield) => shield.init(base),
        DefenseBlock::Thruster(thruster) => thruster.wall.init(base),
        _ => return false,
    }
    base.initialize_content(&world.items, &world.liquids, false);
    true
}
