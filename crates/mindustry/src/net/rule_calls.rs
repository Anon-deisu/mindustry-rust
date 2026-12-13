// Source: core/src/mindustry/core/NetClient.java (setRule/setObjectives)
use crate::{
    content::ContentRegistry,
    game::{MapObjectives, Rules},
    io::{json_io::JsonReadContext, json_reader},
};
use std::io;

/// Changes the actual current Rules field without copying or replacing Rules.
/// JsonReader.parse is used directly, as in NetClient.setRule, rather than the
/// JsonIO.read path's legacy-class-name rewrite.
pub fn set_rule(
    rules: &mut Rules,
    rule: &str,
    json_data: &str,
    registry: &ContentRegistry,
    read: &JsonReadContext<'_>,
) -> io::Result<()> {
    let value = json_reader::parse(json_data)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    rules.read_named_json_field(rule, &value, registry, read)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Replaces only the executor field on the current Rules object.
pub fn set_objectives(rules: &mut Rules, objectives: MapObjectives) {
    rules.objectives = objectives;
}
