// Source: core/src/mindustry/world/blocks/environment/*.java
// Source: core/src/mindustry/mod/ContentParser.java (deferred Block fields)
use crate::{
    ContentId,
    content::{Blocks, ContentRegistry},
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    modding::{
        block_content_fields::assign_declared,
        patch_blocks::BlockPatch,
        patch_fields::{Field, PatchObject},
    },
    ui::Bundle,
    world::{
        Block, BlockClass, Definition,
        blocks::environment::{self as env, EnvironmentBlock as E},
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    use BlockClass as C;

    let construct: fn(&mut Block, &ContentRef) -> E = match class {
        C::AirBlock => |block, air| {
            let mut config = env::AirBlock::new(block);
            // For an additional AirBlock, Floor.decoration initially refers
            // to Blocks.air. AirBlock.init later replaces it with this.
            config.floor.decoration = Some(air.clone());
            E::Air(config)
        },
        C::CharacterOverlay => |b, air| E::CharacterOverlay(env::CharacterOverlay::new(b, air)),
        C::Cliff => |b, _| E::Cliff(env::Cliff::new(b)),
        C::ColoredFloor => |b, air| E::ColoredFloor(env::ColoredFloor::new(b, air)),
        C::ColoredWall => |b, _| E::ColoredWall(env::ColoredWall::new(b)),
        C::EmptyFloor => |b, air| E::EmptyFloor(env::EmptyFloor::new(b, air)),
        C::Floor => |b, air| E::Floor(env::Floor::new(b, air)),
        C::OreBlock => |b, air| E::OreBlock(env::OreBlock::for_mod(b, air)),
        C::OverlayFloor => |b, air| E::OverlayFloor(env::OverlayFloor::new(b, air)),
        C::Prop => |b, _| E::Prop(env::Prop::new(b)),
        C::RemoveOre => |b, air| E::RemoveOre(env::RemoveOre::new(b, air)),
        C::RemoveWall => |b, _| E::RemoveWall(env::RemoveWall::new(b)),
        C::RuneOverlay => |b, air| E::RuneOverlay(env::RuneOverlay::new(b, air)),
        C::SeaBush => |b, _| E::SeaBush(env::SeaBush::new(b)),
        C::Seaweed => |b, _| E::Seaweed(env::Seaweed::new(b)),
        C::ShallowLiquid => |b, air| E::ShallowLiquid(env::ShallowLiquid::new(b, air)),
        C::SpawnBlock => |b, air| E::SpawnBlock(env::SpawnBlock::new(b, air)),
        C::StaticProp => |b, _| E::StaticProp(env::StaticProp::new(b)),
        C::StaticTree => |b, _| E::StaticTree(env::StaticTree::new(b)),
        C::StaticWall => |b, _| E::StaticWall(env::StaticWall::new(b)),
        C::SteamVent => |b, air| E::SteamVent(env::SteamVent::new(b, air)),
        C::TallBlock => |b, _| E::TallBlock(env::TallBlock::new(b)),
        C::TiledFloor => |b, air| E::TiledFloor(env::TiledFloor::new(b, air)),
        C::TiledWall => |b, _| E::TiledWall(env::TiledWall::new(b)),
        C::TreeBlock => |b, _| E::TreeBlock(env::TreeBlock::new(b)),
        C::WobbleProp => |b, _| E::WobbleProp(env::WobbleProp::new(b)),
        _ => return Err(format!("Not an environment block class: {class:?}")),
    };
    let mut block = super::base(class, id, name);
    let config = construct(&mut block, &world.block_ref(Blocks::AIR));
    let reference = world.blocks.declare(block, class);
    world.environment.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), config),
    );
    Ok(reference)
}

// The bundle is available during readBundle, but the item and wallOre flag
// are resolved in the subsequent deferred field pass.
pub(in crate::modding) fn localize(world: &mut World, reference: &ContentRef, bundle: &Bundle) {
    let Some(definition) = world.environment.definitions.get(&reference.object_id()) else {
        return;
    };
    if let E::OreBlock(ore) = &mut *definition.borrow_mut() {
        ore.load_wall_ore_suffix(bundle);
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
    let mut definition = world.environment.definitions[&reference.object_id()].borrow_mut();
    // ContentParser.internalRead resolves Content references by name even
    // for an explicit JSON null. Omitting the field keeps its constructor value.
    if matches!(value, Jval::Null) {
        let kind = match (&*definition, name) {
            (E::SteamVent(_), "parent") => Some("block"),
            (v, "wall" | "decoration" | "blendGroup") if v.floor().is_some() => Some("block"),
            (v, "liquidDrop") if v.floor().is_some() => Some("liquid"),
            (v, "status") if v.floor().is_some() => {
                return Err("Named value not found: name".into());
            }
            _ => None,
        };
        if let Some(kind) = kind {
            return Err(format!("\"{name}\": No {kind} found with name 'null'."));
        }
    }
    let field = match (&mut *definition, name) {
        // Declarations normally handle Block.size before the patchable fields.
        // Cliff hides that field with its own float, not a tile footprint.
        (v @ E::Cliff(_), "size") => v.block_field(world.blocks.resolve_mut(reference), name)?,
        (E::ColoredFloor(v), "defaultColorRgba") => Field::I32(&mut v.default_color_rgba),
        (E::ColoredWall(v), "defaultColorRgba") => Field::I32(&mut v.default_color_rgba),
        (E::TiledFloor(v), "sizedRegions") => {
            return read_sized_regions(&mut v.sized_regions_declared, value);
        }
        (E::TiledWall(v), "sizedRegions") => {
            return read_sized_regions(&mut v.sized_regions_declared, value);
        }
        _ => return Ok(false),
    };
    assign_declared(field, value, registry, warnings)?;
    Ok(true)
}

impl BlockPatch for E {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match (self, name) {
            (E::Cliff(v), "size") => Field::F32(&mut v.size),
            (E::CharacterOverlay(v), "color") => Field::Color(&mut v.color),
            (E::RuneOverlay(v), "color") => Field::Color(&mut v.color),
            (E::ColoredFloor(v), "defaultColor") => Field::Color(&mut v.default_color),
            (E::ColoredWall(v), "defaultColor") => Field::Color(&mut v.default_color),
            (E::ColoredFloor(_) | E::ColoredWall(_), "defaultColorRgba") => {
                return Err(format!("Field '{name}' cannot be edited (protected)"));
            }
            (E::TiledFloor(v), "maxSize") => Field::I32(&mut v.max_size),
            (E::TiledWall(v), "maxSize") => Field::I32(&mut v.max_size),
            (E::SteamVent(v), "parent") => Field::Block(v.parent.as_mut().unwrap()),
            (E::SteamVent(v), "effect") => Field::EffectName(&mut v.effect),
            (E::SteamVent(v), "effectColor") => Field::Color(&mut v.effect_color),
            (E::SteamVent(v), "effectSpacing") => Field::F32(&mut v.effect_spacing),
            (E::ShallowLiquid(v), "liquidOpacity") => Field::F32(&mut v.liquid_opacity),
            (E::ShallowLiquid(v), "liquidBase") => Field::Floor(&mut v.liquid_base),
            (E::ShallowLiquid(v), "floorBase") => Field::Floor(&mut v.floor_base),
            (E::SeaBush(v), "lobesMin") => Field::I32(&mut v.lobes_min),
            (E::SeaBush(v), "lobesMax") => Field::I32(&mut v.lobes_max),
            (E::SeaBush(v), "botAngle") => Field::F32(&mut v.bot_angle),
            (E::SeaBush(v), "origin") => Field::F32(&mut v.origin),
            (E::SeaBush(v), "sclMin") => Field::F32(&mut v.scl_min),
            (E::SeaBush(v), "sclMax") => Field::F32(&mut v.scl_max),
            (E::SeaBush(v), "magMin") => Field::F32(&mut v.mag_min),
            (E::SeaBush(v), "magMax") => Field::F32(&mut v.mag_max),
            (E::SeaBush(v), "timeRange") => Field::F32(&mut v.time_range),
            (E::SeaBush(v), "spread") => Field::F32(&mut v.spread),
            (E::TallBlock(v), "shadowOffset") => Field::F32(&mut v.shadow_offset),
            (E::TallBlock(v), "layer") => Field::F32(&mut v.layer),
            (E::TallBlock(v), "shadowLayer") => Field::F32(&mut v.shadow_layer),
            (E::TallBlock(v), "rotationRand") => Field::F32(&mut v.rotation_rand),
            (E::TallBlock(v), "shadowAlpha") => Field::F32(&mut v.shadow_alpha),
            (E::TreeBlock(v), "shadowOffset") => Field::F32(&mut v.shadow_offset),
            (E::WobbleProp(v), "wscl") => Field::F32(&mut v.wscl),
            (E::WobbleProp(v), "wmag") => Field::F32(&mut v.wmag),
            (E::WobbleProp(v), "wtscl") => Field::F32(&mut v.wtscl),
            (E::WobbleProp(v), "wmag2") => Field::F32(&mut v.wmag2),
            (E::Prop(v), "layer") => Field::F32(&mut v.layer),
            (E::SeaBush(v), "layer") => Field::F32(&mut v.prop.layer),
            (E::Seaweed(v), "layer") => Field::F32(&mut v.prop.layer),
            (E::StaticProp(v), "layer") => Field::F32(&mut v.prop.layer),
            (E::WobbleProp(v), "layer") => Field::F32(&mut v.prop.layer),
            (E::CharacterOverlay(_) | E::RuneOverlay(_), "letterRegions")
            | (E::Cliff(_), "cliffs")
            | (E::TiledFloor(_) | E::TiledWall(_), "sizedRegions")
            | (E::SeaBush(_), "botRegion" | "centerRegion")
            | (E::TreeBlock(_), "shadow") => return Err(render_field_error(name)),
            (
                v,
                "tilingRegions"
                | "autotileRegions"
                | "autotileMidRegions"
                | "autotileVariantRegions"
                | "tilingSize"
                | "edges"
                | "blenders"
                | "blended"
                | "dirs"
                | "edgeRegion",
            ) if v.floor().is_some() => {
                return Err(format!("Field '{name}' cannot be edited (protected)"));
            }
            (v, _) if v.floor().is_some() => return v.floor_mut().unwrap().block_field(base, name),
            (v, _) => {
                let Some(wall) = v.static_wall_mut() else {
                    return base.field(name);
                };
                match name {
                    "layer" => Field::F32(&mut wall.prop.layer),
                    "autotile" => Field::Bool(&mut wall.autotile),
                    "autotileMidVariants" => Field::I32(&mut wall.autotile_mid_variants),
                    "large" | "split" => return Err(render_field_error(name)),
                    "autotileRegions" | "autotileMidRegions" => {
                        return Err(format!("Field '{name}' cannot be edited (protected)"));
                    }
                    _ => return base.field(name),
                }
            }
        })
    }
}

fn render_field_error(name: &str) -> String {
    format!(
        "Environment render field '{name}' is maintained by the renderer, not stored on the block"
    )
}

// TiledFloor.load and TiledWall.load replace every entry from the atlas.
// Only nullness survives between field reads and the pre-load null check.
fn read_sized_regions(declared: &mut bool, value: &Jval) -> Result<bool, String> {
    fn read_array(value: &Jval, dimensions: usize) -> Result<(), String> {
        match value {
            Jval::Null => Ok(()),
            Jval::Array(values) if dimensions > 0 => {
                for value in values {
                    read_array(value, dimensions - 1)?;
                }
                Ok(())
            }
            Jval::String(_) | Jval::Number(_) | Jval::Bool(_) if dimensions == 0 => Ok(()),
            _ => Err("Expected a TextureRegion[][][][] for sizedRegions".into()),
        }
    }
    read_array(value, 4)?;
    *declared = !matches!(value, Jval::Null);
    Ok(true)
}

// ContentParser.implicitNullable lists TextureRegion through three array
// dimensions only. The fourth dimension is checked before load() runs.
pub(super) fn check_null_fields(world: &World, reference: &ContentRef) -> Result<(), String> {
    let definition = &world.environment.definitions[&reference.object_id()];
    let class = match &*definition.borrow() {
        E::TiledFloor(v) if !v.sized_regions_declared => "TiledFloor",
        E::TiledWall(v) if !v.sized_regions_declared => "TiledWall",
        _ => return Ok(()),
    };
    let name = &world.blocks.resolve(reference).name;
    Err(format!(
        "'sizedRegions' in {class} is missing! {name}.sizedRegions cannot be null."
    ))
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let mut definition = world.environment.definitions[&reference.object_id()].borrow_mut();
    if let E::Air(air) = &mut *definition {
        // AirBlock.init deliberately skips both Floor.init and Block.init.
        air.init(world.blocks.resolve(reference));
        return Ok(());
    }
    world
        .blocks
        .resolve_mut(reference)
        .initialize_content(&world.items, &world.liquids, false);
    if let Some(floor) = definition.floor_mut() {
        let blocks = &world.blocks;
        floor.init(
            blocks.resolve(reference),
            &blocks.current_ref(Blocks::AIR),
            |name| {
                blocks
                    .active()
                    .find(|b| b.name == name)
                    .map(|b| b.reference())
            },
            |block| blocks.resolve(block).id,
        );
    }
    let block = world.blocks.resolve_mut(reference);
    match &mut *definition {
        E::ColoredFloor(v) => v.init(block),
        E::ColoredWall(v) => v.init(block),
        E::TallBlock(v) => v.init(block),
        E::OreBlock(ore) => {
            let id = block
                .item_drop
                .ok_or_else(|| format!("{} must have an item drop!", block.name))?;
            let item = &world.items[id as usize];
            ore.setup(block, id, &item.localized_name, item.color);
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::graphics::Color,
        ctype::ContentType,
        io::{json_reader::parse_document, type_io::Object},
        modding::block_content_fields::read_fields,
        type_::Item,
        world::{BlockKind, BlockStore},
    };

    fn world() -> World {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        World::new(blocks, 0, 0)
    }

    fn read(world: &mut World, reference: &ContentRef, registry: &ContentRegistry, json: &str) {
        let Jval::Object(fields) = parse_document(json).unwrap() else {
            unreachable!()
        };
        let warnings = read_fields(world, reference, &fields, registry, None).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn ore_init_resolves_a_later_item_and_wall_after_inherited_floor_fields() {
        let mut world = world();
        let mut registry = ContentRegistry::new();
        let ore = install(&mut world, BlockClass::OreBlock, 1, "cave").unwrap();
        assert_eq!(world.resolve_block(&ore).item_drop, None);
        let mut bundle = Bundle::default();
        bundle.put("wallore", "(Mur)");
        localize(&mut world, &ore, &bundle);
        let wall = install(&mut world, BlockClass::StaticWall, 2, "cave-wall").unwrap();
        let id = registry.register(ContentType::Item, "crystal").unwrap();
        let color = Color::rgba8888(0x15bbccff);
        let mut item = Item::new(id, "crystal", color);
        item.localized_name = "Cristal".into();
        world.items.push(item);
        read(
            &mut world,
            &ore,
            &registry,
            r#"{"itemDrop":"crystal","wallOre":true,"variants":5}"#,
        );
        world.resolve_block_mut(&ore).subclass = None;
        initialize(&mut world, &ore).unwrap();
        let block = world.resolve_block(&ore);
        assert_eq!(block.kind, BlockKind::OreBlock);
        assert_eq!(block.variants, 5);
        assert_eq!(block.localized_name, "Cristal (Mur)");
        assert_eq!(block.map_color.rgba(), color.rgba());
        let floor = world.floor(&ore).unwrap();
        assert_eq!(floor.blend_id, 1);
        assert_eq!(floor.wall.as_ref(), Some(&wall));
    }

    #[test]
    fn missing_ore_drop_fails_after_floor_init_but_air_skips_it() {
        let mut world = world();
        let ore = install(&mut world, BlockClass::OreBlock, 1, "ore").unwrap();
        assert_eq!(
            initialize(&mut world, &ore).unwrap_err(),
            "ore must have an item drop!"
        );
        assert_eq!(world.floor(&ore).unwrap().blend_id, 1);
        let air = install(&mut world, BlockClass::AirBlock, 2, "void").unwrap();
        initialize(&mut world, &air).unwrap();
        let floor = world.floor(&air).unwrap();
        assert_eq!(floor.blend_id, -1);
        assert_eq!(floor.decoration.as_ref(), Some(&air));
    }

    #[test]
    fn colored_floor_initializes_the_liquid_defaults_and_editor_color() {
        let mut world = world();
        let floor = install(&mut world, BlockClass::ColoredFloor, 1, "darksand").unwrap();
        let wall = install(&mut world, BlockClass::StaticWall, 2, "dune-wall").unwrap();
        read(
            &mut world,
            &floor,
            &ContentRegistry::new(),
            r#"{"isLiquid":true,"defaultColor":"3366ccff"}"#,
        );
        initialize(&mut world, &floor).unwrap();
        let config = world.floor(&floor).unwrap();
        assert_eq!(config.wall.as_ref(), Some(&wall));
        assert_eq!(config.walk_effect, "ripple");
        assert_eq!(config.walk_sound, "stepWater");
        assert!(matches!(
            world.resolve_block(&floor).last_config.as_deref(),
            Some(Object::Integer(0x3366ccff))
        ));
    }

    #[test]
    fn cliff_float_size_shadows_the_base_tile_footprint() {
        let mut world = world();
        let cliff = install(&mut world, BlockClass::Cliff, 1, "bluff").unwrap();
        read(
            &mut world,
            &cliff,
            &ContentRegistry::new(),
            r#"{"size":18.5}"#,
        );
        assert_eq!(world.resolve_block(&cliff).size, 1);
        let definition = world.environment.definitions[&cliff.object_id()].borrow();
        assert!(matches!(&*definition, E::Cliff(v) if v.size == 18.5));
    }

    #[test]
    fn block_references_resolve_local_names_but_floor_is_not_a_content_type() {
        let mut world = world();
        let mut registry = ContentRegistry::new();
        registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(world.block_ref(Blocks::AIR));
        let id = registry.register(ContentType::Block, "mod-water").unwrap();
        let water = install(&mut world, BlockClass::Floor, id, "mod-water").unwrap();
        registry.bind_block(water.clone());
        registry.set_current_mod(Some("mod".into()));
        let vent = install(&mut world, BlockClass::SteamVent, 2, "mod-vent").unwrap();
        read(&mut world, &vent, &registry, r#"{"parent":"water"}"#);
        assert!(matches!(
            &*world.environment.definitions[&vent.object_id()].borrow(),
            E::SteamVent(v) if v.parent.as_ref() == Some(&water)
        ));
        let shallow = install(&mut world, BlockClass::ShallowLiquid, 3, "mod-shallow").unwrap();
        let fields = [("liquidBase".into(), Jval::String("water".into()))];
        let error = read_fields(&mut world, &shallow, &fields, &registry, None).unwrap_err();
        assert!(error.contains("No content type for class: Floor"));
    }

    #[test]
    fn tiled_wall_checks_four_dimensional_regions_after_all_fields() {
        let mut world = world();
        let registry = ContentRegistry::new();
        let wall = install(&mut world, BlockClass::TiledWall, 1, "mosaic").unwrap();
        let missing = read_fields(&mut world, &wall, &[], &registry, None).unwrap_err();
        assert!(missing.contains("'sizedRegions' in TiledWall"));
        read(
            &mut world,
            &wall,
            &registry,
            r#"{"maxSize":4,"sizedRegions":[[[["tile"]]]]}"#,
        );
        read(
            &mut world,
            &wall,
            &registry,
            r#"{"autotile":true,"layer":12}"#,
        );
        let definition = world.environment.definitions[&wall.object_id()].borrow();
        let E::TiledWall(config) = &*definition else {
            unreachable!()
        };
        assert_eq!(config.max_size, 4);
        assert!(config.wall.autotile);
        assert_eq!(config.wall.prop.layer, 12.0);
    }
}
