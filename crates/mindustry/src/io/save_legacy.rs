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
use super::save_version::WireBlockPlan;
use super::{data::Reads, save_file_reader::skip_legacy_short_chunk, save_version, type_io};
use std::{
    collections::BTreeMap,
    io::{self, Read},
};

/// Wire records awaiting installation into the canonical entity groups.
#[derive(Clone, Debug)]
pub struct EntityRegion {
    pub version: i32,
    pub mapping: BTreeMap<i16, String>,
    pub teams: Vec<TeamPlanRow>,
    pub records: Vec<EntityRecord>,
}

#[derive(Clone, Debug)]
pub struct TeamPlanRow {
    pub team: i32,
    pub plans: Vec<WireBlockPlan>,
    /// Save3 appends; Save4 and later clear each listed team's queue first.
    pub clear: bool,
}

#[derive(Clone, Debug)]
pub struct EntityRecord {
    pub class: u8,
    /// The provider must be resolved before reading any other bytes, including
    /// the network ID present from version 6 onwards.
    pub data: Vec<u8>,
}

/// Reads the historical entity-region framing without decoding entity fields.
pub fn read_entities<R: Read>(input: &mut Reads<R>, version: i32) -> io::Result<EntityRegion> {
    match version {
        1..=3 => {
            let teams = if version == 3 {
                read_legacy_team_blocks(input)?
            } else {
                Vec::new()
            };
            skip_legacy_entities(input)?;
            Ok(EntityRegion {
                version,
                mapping: BTreeMap::new(),
                teams,
                records: Vec::new(),
            })
        }
        4..=13 => {
            let mapping = if version >= 5 {
                save_version::read_entity_mapping(input)?
            } else {
                BTreeMap::new()
            };
            let teams = save_version::read_team_blocks(input)?
                .into_iter()
                .map(|(team, plans)| TeamPlanRow {
                    team,
                    plans,
                    clear: true,
                })
                .collect();
            let amount = input.read_i32()?;
            let mut records = Vec::new();
            for _ in 0..amount {
                let length = if version <= 9 {
                    input.read_u16()? as usize
                } else {
                    type_io::array_length(input.read_i32()?)?
                };
                let bytes = input.read_bytes(length)?;
                let mut chunk = Reads::new(bytes.as_slice());
                let class = chunk.read_u8()?;
                records.push(EntityRecord {
                    class,
                    data: chunk.into_inner().to_vec(),
                });
            }
            Ok(EntityRegion {
                version,
                mapping,
                teams,
                records,
            })
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Unsupported save version: {version}"),
        )),
    }
}

fn read_legacy_team_blocks<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<TeamPlanRow>> {
    let amount = input.read_i32()?;
    let mut teams = Vec::new();
    for _ in 0..amount {
        let team = input.read_i32()?;
        let blocks = input.read_i32()?;
        let mut plans = Vec::new();
        for _ in 0..blocks {
            let x = input.read_i16()?;
            let y = input.read_i16()?;
            let rotation = input.read_i16()?;
            let block = input.read_i16()?;
            let config = type_io::WireObject::Integer(input.read_i32()?);
            plans.push(WireBlockPlan {
                x,
                y,
                rotation,
                block,
                config,
            });
        }
        teams.push(TeamPlanRow {
            team,
            plans,
            clear: false,
        });
    }
    Ok(teams)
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
