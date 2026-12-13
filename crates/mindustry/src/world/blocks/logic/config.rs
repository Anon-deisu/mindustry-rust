// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java, pointConfig
use super::{
    LogicBlock, LogicBuild, LogicLink,
    runtime::{LogicDefinition, LogicRuntime, LogicState},
};
use crate::{
    EntityId,
    arc::math::geom::Point2,
    core::World,
    game::Rules,
    io::{data::Reads, type_io::Object},
    logic::AssembleError,
};
use std::collections::HashSet;
use std::io;

#[derive(Debug)]
pub enum LogicConfigError {
    CodeLength(i32),
    Compression(io::Error),
}
impl std::fmt::Display for LogicConfigError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CodeLength(length) => {
                write!(output, "Logic data too long or malformed! Length: {length}")
            }
            Self::Compression(error) => error.fmt(output),
        }
    }
}
impl std::error::Error for LogicConfigError {}

enum ConfigReadError {
    Io(io::Error),
    CodeLength(i32),
}
impl From<io::Error> for ConfigReadError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl LogicBlock {
    pub fn point_config(
        config: &Object,
        transformer: &mut dyn FnMut(&mut Point2),
    ) -> Result<Object, LogicConfigError> {
        let Object::Bytes(data) = config else {
            return Ok(config.clone());
        };
        if data.len() > Self::MAX_COMPRESSED_LEN {
            return Ok(config.clone());
        }
        match read_point_config(data, transformer) {
            Ok((bytes, links)) => Self::compress(&bytes, &links)
                .map(Object::Bytes)
                .map_err(LogicConfigError::Compression),
            // Java pointConfig catches only IOException; invalid array lengths
            // and the explicit maximum-length RuntimeException still escape.
            Err(ConfigReadError::Io(_error)) => Ok(config.clone()),
            Err(ConfigReadError::CodeLength(length)) => Err(LogicConfigError::CodeLength(length)),
        }
    }
}

fn read_point_config(
    data: &[u8],
    transformer: &mut dyn FnMut(&mut Point2),
) -> Result<(Vec<u8>, Vec<LogicLink>), ConfigReadError> {
    let mut input = Reads::new(flate2::read::ZlibDecoder::new(data));
    input.read_u8()?;
    let length = input.read_i32()?;
    if length < 0 || length > LogicBlock::MAX_BYTE_LEN as i32 {
        return Err(ConfigReadError::CodeLength(length));
    }
    let bytes = input.read_bytes(length as usize)?;
    let total = input.read_i32()?.min(LogicBlock::MAX_LINKS);
    let mut links = Vec::new();
    for _ in 0..total {
        let name = input.read_utf()?;
        let mut point = Point2::new(input.read_i16()? as i32, input.read_i16()? as i32);
        transformer(&mut point);
        links.push(LogicLink::new(point.x, point.y, name, true));
    }
    Ok((bytes, links))
}

impl LogicRuntime {
    /// Building.configured dispatches the registered value type against the
    /// canonical building. No runtime or processor is removed while compiling.
    pub fn configure(
        id: EntityId,
        value: &Object,
        world: &mut World,
        rules: &Rules,
    ) -> Result<bool, AssembleError> {
        let base = &world.buildings[&id];
        let block = world.block(base.block);
        if block.subclass.as_deref() == Some("SwitchBlock") {
            if let Object::Boolean(enabled) = value {
                world.buildings.get_mut(&id).unwrap().enabled = *enabled;
                return Ok(true);
            }
            return Ok(false);
        }
        match (world.processors.definitions.get(&base.block), value) {
            (Some(LogicDefinition::Processor(_)), Object::Bytes(data)) => {
                if LogicBlock::accessible(block, rules) {
                    configure_compressed(world, id, data, rules)?;
                }
                Ok(true)
            }
            (Some(LogicDefinition::Processor(_)), Object::String(tag)) => {
                if LogicBlock::accessible(block, rules)
                    && block.privileged
                    && tag.encode_utf16().count() < LogicBlock::MAX_NAME_LENGTH
                {
                    let LogicState::Processor(processor) =
                        world.processors.states.get_mut(&id).unwrap()
                    else {
                        unreachable!()
                    };
                    processor.tag = Some(tag.clone());
                }
                Ok(true)
            }
            (Some(LogicDefinition::Processor(_)), Object::Integer(position)) => {
                if LogicBlock::accessible(block, rules) {
                    configure_link(world, id, *position, rules);
                }
                Ok(true)
            }
            (Some(LogicDefinition::Message(definition)), Object::String(text)) => {
                let definition = definition.clone();
                let block = block.clone();
                let LogicState::Message(message) = world.processors.states.get_mut(&id).unwrap()
                else {
                    unreachable!()
                };
                message.configure(
                    &text.encode_utf16().collect::<Vec<_>>(),
                    &definition,
                    &block,
                    rules,
                );
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub fn configuration(world: &World, id: EntityId) -> io::Result<Option<Object>> {
        let building = &world.buildings[&id];
        if world.block(building.block).subclass.as_deref() == Some("SwitchBlock") {
            return Ok(Some(Object::Boolean(building.enabled)));
        }
        match world.processors.states.get(&id) {
            Some(LogicState::Processor(processor)) => {
                processor.config(building).map(Object::Bytes).map(Some)
            }
            Some(LogicState::Message(message)) => Ok(Some(Object::String(
                String::from_utf16_lossy(&message.message),
            ))),
            _ => Ok(None),
        }
    }
}

fn configure_compressed(
    world: &mut World,
    id: EntityId,
    data: &[u8],
    rules: &Rules,
) -> Result<(), AssembleError> {
    let base = &world.buildings[&id];
    let mut links = None;
    let code = (|| -> io::Result<String> {
        let mut input = Reads::new(flate2::read::ZlibDecoder::new(data));
        let version = input.read_u8()?;
        let length = input.read_i32()?;
        if length < 0 || length > LogicBlock::MAX_BYTE_LEN as i32 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Malformed logic data! Length: {length}"),
            ));
        }
        let bytes = input.read_bytes(length as usize)?;
        let current = links.insert(Vec::new());
        let total = input.read_i32()?.min(LogicBlock::MAX_LINKS);
        let mut used = HashSet::new();
        for _ in 0..total {
            if version == 0 {
                input.read_i32()?;
            } else {
                let mut name = input.read_utf()?;
                let x = input.read_i16()?.wrapping_add(base.tile_x() as i16) as i32;
                let y = input.read_i16()?.wrapping_add(base.tile_y() as i16) as i32;
                if let Some(building) = world.build(x, y) {
                    if !used.insert(building.id) {
                        continue;
                    }
                    let block = world.block(building.block);
                    if !name.starts_with(LogicBlock::link_name(block)) {
                        name = LogicBuild::find_link_name_in(current, block);
                    }
                }
                current.push(LogicLink::new(x, y, name, false));
            }
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })();
    match code {
        Ok(code) => {
            let mut links = links.unwrap();
            let LogicDefinition::Processor(definition) = &world.processors.definitions[&base.block]
            else {
                unreachable!()
            };
            let LogicState::Processor(processor) = &world.processors.states[&id] else {
                unreachable!()
            };
            let prepared = LogicBuild::prepare_code(
                &code,
                false,
                definition,
                base,
                world,
                rules,
                &world.processors.globals,
                &processor.executor,
                &mut links,
            );
            let LogicState::Processor(processor) = world.processors.states.get_mut(&id).unwrap()
            else {
                unreachable!()
            };
            processor.links = links;
            processor.apply_code(prepared?);
        }
        // LogicBuild.readCompressed ignores malformed input, including the
        // partial links read before an IOException. Assembly errors above remain
        // distinct so an unported instruction never becomes an empty program.
        Err(_error) => {
            if let Some(links) = links {
                let LogicState::Processor(processor) =
                    world.processors.states.get_mut(&id).unwrap()
                else {
                    unreachable!()
                };
                processor.links = links;
            }
        }
    }
    Ok(())
}

fn configure_link(world: &mut World, id: EntityId, position: crate::TilePosition, rules: &Rules) {
    let base = &world.buildings[&id];
    let LogicDefinition::Processor(definition) = &world.processors.definitions[&base.block] else {
        unreachable!()
    };
    let target = world.build_at(position);
    if !definition.valid_link(base, world, target, rules) {
        return;
    }
    let target = target.unwrap();
    let (target_id, target_x, target_y, target_block, base_position) = (
        target.id,
        target.tile_x(),
        target.tile_y(),
        target.block,
        base.tile,
    );
    let auto_reset = world.block(target.block).auto_reset_enabled;
    let LogicState::Processor(processor) = &world.processors.states[&id] else {
        unreachable!()
    };
    let remove: Vec<_> = processor
        .links
        .iter()
        .map(|link| {
            world
                .build(link.x, link.y)
                .is_some_and(|building| building.id == target_id)
        })
        .collect();
    let name = processor.find_link_name(world.block(target_block));
    let removed = remove.iter().any(|remove| *remove);
    let LogicState::Processor(processor) = world.processors.states.get_mut(&id).unwrap() else {
        unreachable!()
    };
    let mut index = 0;
    processor.links.retain_mut(|link| {
        let remove = remove[index];
        index += 1;
        if remove {
            link.try_set(&processor.executor, None);
        }
        !remove
    });
    if !removed {
        let mut link = LogicLink::new(target_x, target_y, name, true);
        link.last_build = Some(target_id);
        link.last_block = Some(target_block);
        link.try_set(&processor.executor, Some(target_id));
        processor.links.push(link);
    } else if auto_reset {
        let target = world.buildings.get_mut(&target_id).unwrap();
        if target.last_disabler == Some(base_position) {
            target.enabled = true;
        }
    }
    let LogicState::Processor(processor) = &world.processors.states[&id] else {
        unreachable!()
    };
    if let Some(variable) = processor.links_var.clone() {
        let connections: Vec<_> = processor
            .links
            .iter()
            .filter(|link| link.valid)
            .map(|link| world.build(link.x, link.y).map(|building| building.id))
            .collect();
        variable.borrow_mut().numval = connections.len() as f64;
        let LogicState::Processor(processor) = world.processors.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        processor.executor.links = connections;
    }
}
