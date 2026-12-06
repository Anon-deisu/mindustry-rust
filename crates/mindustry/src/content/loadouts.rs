// Source: core/src/mindustry/content/Loadouts.java
use super::{ContentRegistry, TechNodeRef};
use crate::game::{SchematicBlockKind, SchematicHandle, Schematics};
use crate::{core::World, ctype::ContentKey, entities::UnitWorld, world::Building};
use std::{cell::RefCell, io, rc::Rc};

/// The source embeds complete msch files, including their tags and exact tile placement.
pub struct Loadouts {
    pub basic_shard: SchematicHandle,
    pub basic_foundation: SchematicHandle,
    pub basic_nucleus: SchematicHandle,
    pub basic_bastion: SchematicHandle,
}
impl Loadouts {
    pub fn load(
        registry: &ContentRegistry,
        world: &World,
        units: &UnitWorld,
        tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
    ) -> io::Result<Self> {
        let read = |encoded: &str| {
            // All four original files contain a CoreBlock, not a legacy block or v0 configuration.
            Schematics::read_base64(
                encoded, registry, &world.blocks, |_| SchematicBlockKind::Other,
                &|position| world.build_at(position).map(Building::object_ref),
                &|id| units.unit_ref(id),
                &world.team_entries,
                tech_node,
            )
                .map(|schematic| Rc::new(RefCell::new(schematic)))
        };
        Ok(Self {
            basic_shard: read(
                "bXNjaAF4nGNgZmBmZmDJS8xNZZDJKCkpKLbS16/MLy0p1UtK1XcNi/Q3cKwwyqkyYOBOSS1OLsosKMnMz2NgYGDLSUxKzSlmYIqOZWTgSs4vStUtzkgsSgFKMYIQkAAAhSEXTA==",
            )?,
            basic_foundation: read(
                "bXNjaAF4nGNgYWBhZmDJS8xNZWBNSk3MK2bgTkktTi7KLCjJzM9jYGBgy0lMSs0pZmCKjmVk4E/OL0rVTcsvzUtJhMozghCQAACx6RHB",
            )?,
            basic_nucleus: read(
                "bXNjaAF4nA3CwQ2AIBAEwAXFjxRBA1ZkfCDcgwh3BiTG7iUzMDATZvaFYGOK7pPuLpYXa6QWarqfJAxVsGR/Um7Q+6Fgg1TauIdMvQFQgB7wAza8E4M=",
            )?,
            basic_bastion: read(
                "bXNjaAF4nGNgYWBhZmDJS8xNZWBNzMsEUtwpqcXJRZkFJZn5eQyClfmlCin5Cnn5JQqpFZnFJVwMbDmJSak5xQxM0bGMDDzJ+UWpukmJxWDVDAyMIAQkACMdFqE=",
            )?,
        })
    }
    pub fn all(&self) -> [SchematicHandle; 4] {
        [
            Rc::clone(&self.basic_shard),
            Rc::clone(&self.basic_foundation),
            Rc::clone(&self.basic_nucleus),
            Rc::clone(&self.basic_bastion),
        ]
    }
}
