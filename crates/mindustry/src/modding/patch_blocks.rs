// Source: core/src/mindustry/mod/DataPatcher.java
//! A Java Block has one inherited base. Runtime definitions borrow the canonical
//! base for inherited fields rather than mutating their cached Block copies.
use super::patch_fields::{Field, PatchObject};
use crate::{ContentId, core::World, world::Block};

pub(crate) trait BlockPatch {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String>;
}

pub(crate) fn field<'a>(
    world: &'a mut World,
    id: ContentId,
    name: &str,
) -> Result<Field<'a>, String> {
    if name == "consumes" {
        if world.defense.turrets.blocks.contains_key(&id)
            || world.defense.turrets.point_blocks.contains_key(&id)
            || world.defense.turrets.tractor_blocks.contains_key(&id)
        {
            return Err(
                "Turret reinitializeConsumers coolant identity provider is not implemented".into(),
            );
        }
        return Ok(Field::Consumers(world, id));
    }
    if name == "bullet"
        && matches!(
            world.logistics.definitions.get(&id),
            Some(crate::world::blocks::distribution::runtime::LogisticsBlock::MassDriver(_))
        )
    {
        return Ok(Field::MassDriverBoltRef(
            world
                .logistics
                .mass_driver_bullets
                .get_mut(&id)
                .ok_or("MassDriver's canonical CombatWorld bullet has not been registered")?,
        ));
    }
    if let Some(floor) = world.floors.get_mut(&id) {
        return floor.field(name);
    }
    let canonical = &mut world.blocks[id as usize];
    if name == "replacement" && canonical.legacy.is_some() {
        return match &mut canonical.legacy {
            Some(crate::world::blocks::legacy::LegacyDefinition::UnitFactory { replacement }) => {
                Ok(Field::OptionalContent(replacement, crate::ctype::ContentType::Block))
            }
            _ => Err(format!("Unknown or not-yet-mapped typed field '{name}'")),
        };
    }
    if let Some(definition) = world.production.blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.defense.turrets.blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.defense.turrets.point_blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.defense.turrets.tractor_blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.defense.blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.logistics.definitions.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    canonical.field(name)
}
