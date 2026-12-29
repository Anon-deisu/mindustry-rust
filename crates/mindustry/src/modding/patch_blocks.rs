// Source: core/src/mindustry/mod/DataPatcher.java
//! Borrow the original subclass only for a typed field operation. Guards end
//! before callbacks can reenter the same original content object.
use super::patch_fields::{Field, PatchObject};
use crate::{core::World, ctype::ContentRef, world::Block};

pub(crate) trait BlockPatch {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String>;
}

pub(crate) fn with_field<R>(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    operation: impl FnOnce(Field<'_>) -> Result<R, String>,
) -> Result<R, String> {
    let object_id = reference.object_id();
    if name == "consumes" {
        return operation(Field::Consumers(world, reference.clone()));
    }
    if name == "bullet"
        && world
            .logistics
            .definitions
            .get(&object_id)
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::distribution::runtime::LogisticsBlock::MassDriver(_)
                )
            })
    {
        return operation(Field::MassDriverBoltRef(
            world
                .logistics
                .mass_driver_bullets
                .get_mut(&object_id)
                .ok_or("MassDriver's canonical CombatWorld bullet has not been registered")?,
        ));
    }
    let canonical = world.blocks.resolve_mut(reference);
    if let Some(definition) = world.environment.definitions.get(&object_id) {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.payloads.definitions.get(&object_id) {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.cargo.definitions.get(&object_id) {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if name == "clickSound"
        && let Some(switch) = &mut canonical.switch
    {
        return operation(Field::SoundName(&mut switch.click_sound));
    }
    if name == "onRegion" && canonical.switch.is_some() {
        return Err("Unmapped SwitchBlock field 'onRegion'".into());
    }
    if name == "replacement" && canonical.legacy.is_some() {
        return match &mut canonical.legacy {
            Some(crate::world::blocks::legacy::LegacyDefinition::UnitFactory { replacement }) => {
                operation(Field::OptionalBlock(replacement))
            }
            _ => Err(format!("Unknown field '{name}'")),
        };
    }
    if let Some(definition) = world.production.blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.turrets.blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.turrets.base_blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.turrets.reload_blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.turrets.point_blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world
        .defense
        .turrets
        .tractor_blocks
        .get(&object_id)
        .cloned()
    {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.logistics.definitions.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.processors.definitions.get(&object_id).cloned() {
        use crate::world::blocks::logic::runtime::LogicDefinition as L;
        if matches!(
            (&*definition.borrow(), name),
            (L::Canvas(_), "colorToIndex" | "side1" | "side2" | "corner1" | "corner2")
                | (L::TileableDisplay(_), "tileRegion")
                | (L::Light(_), "topRegion")
        ) {
            return Err(format!("Unmapped logic block field '{name}'"));
        }
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    operation(canonical.field(name)?)
}
