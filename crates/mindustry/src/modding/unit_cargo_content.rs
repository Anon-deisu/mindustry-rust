// Source: core/src/mindustry/world/blocks/units/UnitCargoLoader.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
use super::patch_fields::Field;
use crate::{
    ContentId,
    content::{ContentRegistry, UnitTypes},
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockClass, Definition,
        blocks::units::{
            CargoDefinition, unit_cargo_loader::UnitCargoLoader,
            unit_cargo_unload_point::UnitCargoUnloadPoint,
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
    let (subclass, config) = match class {
        BlockClass::UnitCargoLoader => {
            let manifold = registry.unit_builtin_reference(UnitTypes::MANIFOLD);
            ("UnitCargoLoader", CargoDefinition::Loader(UnitCargoLoader::new(&mut base, manifold)))
        }
        BlockClass::UnitCargoUnloadPoint => (
            "UnitCargoUnloadPoint",
            CargoDefinition::UnloadPoint(UnitCargoUnloadPoint::new(&mut base)),
        ),
        _ => unreachable!("cargo constructor requires a cargo block class"),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    world.cargo.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), config),
    );
    reference
}

// Resolve unitType in the deferred field pass, after all units are registered.
// Both declaration and patch/undo operate on the definition used by CargoRuntime.
pub(super) fn field<'a>(definition: &'a mut CargoDefinition, name: &str) -> Option<Field<'a>> {
    match definition {
        CargoDefinition::Loader(loader) => match name {
            "unitType" => Some(Field::Unit(&mut loader.unit_type)),
            "unitBuildTime" => Some(Field::F32(&mut loader.unit_build_time)),
            "polyStroke" => Some(Field::F32(&mut loader.poly_stroke)),
            "polyRadius" => Some(Field::F32(&mut loader.poly_radius)),
            "polySides" => Some(Field::I32(&mut loader.poly_sides)),
            "polyRotateSpeed" => Some(Field::F32(&mut loader.poly_rotate_speed)),
            "polyColor" => Some(Field::Color(&mut loader.poly_color)),
            _ => None,
        },
        CargoDefinition::UnloadPoint(point) => match name {
            "staleTimeDuration" => Some(Field::F32(&mut point.stale_time_duration)),
            _ => None,
        },
    }
}
