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
    if let Some(floor) = world.floors.get_mut(&id) {
        return floor.field(name);
    }
    let canonical = &mut world.blocks[id as usize];
    if let Some(definition) = world.production.blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.defense.turrets.blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.defense.turrets.point_blocks.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    if let Some(definition) = world.logistics.definitions.get_mut(&id) {
        return definition.block_field(canonical, name);
    }
    canonical.field(name)
}
