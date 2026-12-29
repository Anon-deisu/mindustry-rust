// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/versions/LegacySaveVersion.java
// Source: core/src/mindustry/io/versions/LegacySaveVersion2.java
// Source: core/src/mindustry/io/versions/ShortChunkSaveVersion.java
// Source: core/src/mindustry/io/versions/Save1.java
// Source: core/src/mindustry/io/versions/Save2.java
// Source: core/src/mindustry/io/versions/Save3.java
// Source: core/src/mindustry/io/versions/Save4.java
// Source: core/src/mindustry/io/versions/Save5.java
// Source: core/src/mindustry/io/versions/Save6.java
// Source: core/src/mindustry/io/versions/Save7.java
// Source: core/src/mindustry/io/versions/Save8.java
// Source: core/src/mindustry/io/versions/Save9.java
// Source: core/src/mindustry/io/versions/Save10.java
// Source: core/src/mindustry/io/versions/Save11.java
// Source: core/src/mindustry/io/versions/Save12.java
// Source: core/src/mindustry/io/versions/Save13.java
use super::{
    data::Reads,
    save_file_reader::skip_legacy_short_chunk,
    save_version::{self, ContentHeader},
    world_entity_io,
};
use crate::{
    content::ContentRegistry,
    core::{Logic, runtime_context::RuntimeServices},
    world::BuildingRef,
};
use std::{
    collections::BTreeMap,
    io::{self, Read},
};

/// The provider, plan and entity phases all consume the same live input.
/// A later malformed record does not erase the side effects of earlier reads.
pub fn read_entities<R: Read>(
    input: &mut Reads<R>,
    version: i32,
    logic: &mut Logic,
    registry: &ContentRegistry,
    header: &ContentHeader,
    read_buildings: &[BuildingRef],
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let mapping = if version >= 5 {
        save_version::read_entity_mapping(input)?
    } else {
        BTreeMap::new()
    };
    if version >= 3 {
        save_version::read_team_blocks(input, logic, registry, header, version == 3, services)?;
    }
    if version <= 3 {
        return skip_legacy_entities(input);
    }
    world_entity_io::read_world_entities(
        input, version, &mapping, logic, registry, header, read_buildings, services,
    )
}

fn skip_legacy_entities<R: Read>(input: &mut Reads<R>) -> io::Result<()> {
    let groups = input.read_i8()?;
    for _ in 0..groups {
        let amount = input.read_i32()?;
        for _ in 0..amount {
            skip_legacy_short_chunk(input)?;
        }
    }
    Ok(())
}
