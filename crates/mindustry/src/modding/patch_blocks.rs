// Source: core/src/mindustry/mod/DataPatcher.java
//! Borrow the original subclass only for a typed field operation. Guards end
//! before callbacks can reenter the same original content object.
use super::patch_fields::{Field, PatchObject};
use crate::{ctype::ContentRef, core::World, world::Block};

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
    if name == "bullet" && world.logistics.definitions.get(&object_id).is_some_and(|definition| {
        matches!(&*definition.borrow(), crate::world::blocks::distribution::runtime::LogisticsBlock::MassDriver(_))
    }) {
        return operation(Field::MassDriverBoltRef(
            world.logistics.mass_driver_bullets.get_mut(&object_id)
                .ok_or("MassDriver's canonical CombatWorld bullet has not been registered")?,
        ));
    }
    if let Some(handle) = world.payloads.definitions.get(&object_id) {
        let mut definition = handle.borrow_mut();
        if let Some(field) = super::assembler_content::field(&mut definition, name) {
            return operation(field);
        }
    }
    if let Some(handle) = world.cargo.definitions.get(&object_id) {
        let mut definition = handle.borrow_mut();
        if let Some(field) = super::unit_cargo_content::field(&mut definition, name) {
            return operation(field);
        }
    }
    if let Some(definition) = world.environment.definitions.get(&object_id).cloned() {
        let mut definition = definition.borrow_mut();
        if let Some(field) = super::ground_content::field(&mut definition, world.blocks.resolve_mut(reference), name) {
            return operation(field);
        }
        if let Some(field) = super::environment_content::field(&mut definition, name) {
            return operation(field);
        }
        if let Some(field) = super::floor_content::terrain_field(&mut definition, world.blocks.resolve_mut(reference), name) {
            return operation(field);
        }
        if let Some(floor) = definition.floor_mut() {
            return operation(floor.block_field(world.blocks.resolve_mut(reference), name)?);
        }
        if let Some(field) = super::tree_content::field(&mut definition, world.blocks.resolve_mut(reference), name) {
            return operation(field);
        }
        if let Some(field) = super::prop_content::field(&mut definition, world.blocks.resolve_mut(reference), name) {
            return operation(field);
        }
    }
    if let Some(mut factory) = super::unit_factory_content::factory_mut(&world.payloads, reference) {
        if let Some(field) = super::unit_factory_content::field(&mut factory, name) {
            return operation(field);
        }
    }
    if let Some(mut config) = super::reconstructor_content::config_mut(&world.payloads, reference) {
        if let Some(field) = super::reconstructor_content::field(&mut config, name) {
            return operation(field);
        }
    }
    if let Some(definition) = super::payload_content::definition(world, reference) {
        let mut definition = definition.borrow_mut();
        if let Some(field) = super::payload_content::field(&mut definition, name) {
            return operation(field);
        }
    }
    let canonical = world.blocks.resolve_mut(reference);
    if name == "replacement" && canonical.legacy.is_some() {
        return match &mut canonical.legacy {
            Some(crate::world::blocks::legacy::LegacyDefinition::UnitFactory { replacement }) => {
                operation(Field::OptionalBlock(replacement))
            }
            _ => Err(format!("Unknown or not-yet-mapped typed field '{name}'")),
        };
    }
    if name == "clickSound" {
        if let Some(switch) = &mut canonical.switch {
            return operation(Field::SoundName(&mut switch.click_sound));
        }
    }
    if matches!(name, "memoryCapacity" | "maxTextLength" | "maxNewlines"
        | "maxInstructionScale" | "instructionsPerTick" | "maxInstructionsPerTick" | "range"
        | "displaySize" | "maxSides" | "scaleFactor" | "backgroundColor"
        | "canvasSize" | "padding" | "palette" | "bitsPerPixel"
        | "brightness" | "radius"
        | "maxDisplayDimensions" | "frameSize")
    {
        if let Some(handle) = world.processors.definitions.get(&object_id) {
            let mut definition = handle.borrow_mut();
            if let Some(field) = super::logic_content::field(&mut definition, name)? {
                return operation(field);
            }
        }
    }
    if let Some(definition) = world.production.blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.turrets.blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.turrets.point_blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.turrets.tractor_blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.defense.blocks.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    if let Some(definition) = world.logistics.definitions.get(&object_id).cloned() {
        return operation(definition.borrow_mut().block_field(canonical, name)?);
    }
    operation(canonical.field(name)?)
}
