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
        Ok(Self::point_config_replacement(config, transformer)?.unwrap_or_else(|| config.clone()))
    }

    /// Preserve the original object when the Java pointConfig returns its input.
    pub fn point_config_shared(
        config: &std::rc::Rc<Object>,
        transformer: &mut dyn FnMut(&mut Point2),
    ) -> Result<std::rc::Rc<Object>, LogicConfigError> {
        Ok(match Self::point_config_replacement(config, transformer)? {
            Some(value) => std::rc::Rc::new(value),
            None => config.clone(),
        })
    }

    fn point_config_replacement(
        config: &Object,
        transformer: &mut dyn FnMut(&mut Point2),
    ) -> Result<Option<Object>, LogicConfigError> {
        let Object::Bytes(data) = config else {
            return Ok(None);
        };
        if data.len() > Self::MAX_COMPRESSED_LEN {
            return Ok(None);
        }
        match read_point_config(&data.borrow(), transformer) {
            Ok((bytes, links)) => Self::compress(&bytes, &links)
                .map(|data| Some(Object::Bytes(data.into())))
                .map_err(LogicConfigError::Compression),
            // Java pointConfig catches only IOException; invalid array lengths
            // and the explicit maximum-length RuntimeException still escape.
            Err(ConfigReadError::Io(_error)) => Ok(None),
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
    /// The same configured handlers for a building owned by a payload/retired
    /// bundle. The caller resolves configuration copying before this dispatch.
    pub fn configure_payload(
        payload: &mut crate::world::blocks::payloads::BuildingOwnedState,
        value: &Object,
        world: &mut World,
        rules: &Rules,
        playtesting: bool,
    ) -> Result<bool, AssembleError> {
        let base = &mut payload.build;
        let block = world.blocks.resolve(&base.block);
        if block.subclass.as_deref() == Some("SwitchBlock") {
            if let Object::Boolean(enabled) = value {
                base.enabled = *enabled;
                return Ok(true);
            }
            return Ok(false);
        }
        let Some(definition) = world.processors.definitions.get(&base.block.object_id()) else {
            return Ok(false);
        };
        let state = payload.logic.as_deref_mut().unwrap();
        let definition = definition.clone();
        let definition = definition.borrow();
        match (&*definition, state, value) {
            (
                LogicDefinition::Message(definition),
                LogicState::Message(message),
                Object::StringUtf16(text),
            ) => {
                message.configure(text, definition, block, rules);
                Ok(true)
            }
            (LogicDefinition::Canvas(_), LogicState::Canvas(canvas), Object::Bytes(data)) => {
                canvas.configure(data);
                Ok(true)
            }
            (LogicDefinition::Light(_), LogicState::Light(light), Object::Integer(color)) => {
                light.configure(*color);
                Ok(true)
            }
            (
                LogicDefinition::Message(definition),
                LogicState::Message(message),
                Object::String(text),
            ) => {
                message.configure(
                    &text.encode_utf16().collect::<Vec<_>>(),
                    definition,
                    block,
                    rules,
                );
                Ok(true)
            }
            (
                LogicDefinition::Processor(_),
                LogicState::Processor(processor),
                Object::String(tag),
            ) => {
                if LogicBlock::accessible(block, rules, playtesting)
                    && block.privileged
                    && tag.encode_utf16().count() < LogicBlock::MAX_NAME_LENGTH
                {
                    processor.tag = Some(tag.clone());
                }
                Ok(true)
            }
            (
                LogicDefinition::Processor(definition),
                LogicState::Processor(processor),
                Object::Bytes(data),
            ) => {
                if !LogicBlock::accessible(block, rules, playtesting) {
                    return Ok(true);
                }
                let (code, links) = read_compressed_links(world, base, &data.borrow(), true);
                if let Some(links) = links {
                    processor.links = links;
                }
                if let Ok(code) = code {
                    processor.update_code(
                        &code,
                        false,
                        definition,
                        base,
                        world,
                        rules,
                        &world.processors.globals,
                    )?;
                }
                Ok(true)
            }
            (
                LogicDefinition::Processor(definition),
                LogicState::Processor(processor),
                Object::Integer(position),
            ) => {
                if !LogicBlock::accessible(block, rules, playtesting) {
                    return Ok(true);
                }
                let target = world.build_at(*position);
                if !definition.valid_link(base, world, target, rules) {
                    return Ok(true);
                }
                let target = target.unwrap();
                let (id, reference, x, y, block_id) = (
                    target.id,
                    target.object_ref(),
                    target.tile_x(),
                    target.tile_y(),
                    target.block.clone(),
                );
                let auto_reset = world.blocks.resolve(&block_id).auto_reset_enabled;
                let before = processor.links.len();
                processor.links.retain_mut(|link| {
                    let remove = world
                        .build(link.x, link.y)
                        .is_some_and(|building| building.object_ref() == reference);
                    if remove {
                        link.try_set(&processor.executor, None);
                    }
                    !remove
                });
                if processor.links.len() < before {
                    if auto_reset {
                        let target = world.buildings.get_mut(&id).unwrap();
                        if target.last_disabler == Some(base.tile) {
                            target.enabled = true;
                        }
                    }
                } else {
                    let mut link =
                        LogicLink::new(x, y, processor.find_link_name(world.blocks.resolve(&block_id)), true);
                    link.try_set(&processor.executor, Some(reference));
                    processor.links.push(link);
                }
                processor.update_links(world);
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    pub fn processor_links_for_reference(
        world: &World,
        units: &crate::entities::UnitWorld,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> Vec<LogicLink> {
        let parts = world.building_ref_parts(units);
        let (building, state) = if let Some(payload) = parts.find_payload(reference) {
            (&payload.build, payload.logic.as_deref().unwrap())
        } else {
            let building = parts.resolve(reference, &[], &[], &[]);
            (building, &world.processors.states[&building.id])
        };
        let LogicState::Processor(processor) = state else {
            unreachable!("LogicDialog owns a LogicBuild reference")
        };
        processor.relative_connections(building)
    }
    /// LogicDialog's name callback writes the captured LogicBuild after the
    /// configure RPC returns, even if that same building moved out of the map.
    pub fn set_tag_for_reference(
        reference: &crate::world::building_ref::BuildingRef,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        tag: String,
    ) {
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
        with_building_ref(world, units, reference, |target, world, _units| {
            let state = match target {
                BuildingRefTarget::Live(id) => world.processors.states.get_mut(&id).unwrap(),
                BuildingRefTarget::Payload(payload) => payload.logic.as_deref_mut().unwrap(),
            };
            let LogicState::Processor(processor) = state else {
                unreachable!("LogicDialog owns a LogicBuild reference")
            };
            processor.tag = Some(tag);
        });
    }
    /// Building.configured dispatches the registered value type against the
    /// canonical building. No runtime or processor is removed while compiling.
    pub fn configure(
        id: EntityId,
        value: &Object,
        world: &mut World,
        rules: &Rules,
        playtesting: bool,
    ) -> Result<bool, AssembleError> {
        let base = &world.buildings[&id];
        let block = world.blocks.resolve(&base.block);
        if block.subclass.as_deref() == Some("SwitchBlock") {
            if let Object::Boolean(enabled) = value {
                world.buildings.get_mut(&id).unwrap().enabled = *enabled;
                return Ok(true);
            }
            return Ok(false);
        }
        let reference = base.block.clone();
        let Some(definition) = world.processors.definitions.get(&reference.object_id()).cloned() else {
            return Ok(false);
        };
        enum ConfigKind { Message, Canvas, Light, Processor, Other }
        let kind = match &*definition.borrow() {
            LogicDefinition::Message(_) => ConfigKind::Message,
            LogicDefinition::Canvas(_) => ConfigKind::Canvas,
            LogicDefinition::Light(_) => ConfigKind::Light,
            LogicDefinition::Processor(_) => ConfigKind::Processor,
            _ => ConfigKind::Other,
        };
        match (kind, value) {
            (ConfigKind::Message, Object::StringUtf16(text)) => {
                let definition = definition.borrow();
                let LogicDefinition::Message(definition) = &*definition else { unreachable!() };
                let block = world.blocks.resolve(&reference);
                let LogicState::Message(message) = world.processors.states.get_mut(&id).unwrap() else { unreachable!() };
                message.configure(text, definition, block, rules);
                Ok(true)
            }
            (ConfigKind::Message, Object::String(text)) => {
                let definition = definition.borrow();
                let LogicDefinition::Message(definition) = &*definition else { unreachable!() };
                let block = world.blocks.resolve(&reference);
                let LogicState::Message(message) = world.processors.states.get_mut(&id).unwrap() else { unreachable!() };
                message.configure(&text.encode_utf16().collect::<Vec<_>>(), definition, block, rules);
                Ok(true)
            }
            (ConfigKind::Canvas, Object::Bytes(data)) => {
                let LogicState::Canvas(canvas) = world.processors.states.get_mut(&id).unwrap() else { unreachable!() };
                canvas.configure(data);
                Ok(true)
            }
            (ConfigKind::Light, Object::Integer(color)) => {
                let LogicState::Light(light) = world.processors.states.get_mut(&id).unwrap() else { unreachable!() };
                light.configure(*color);
                Ok(true)
            }
            (ConfigKind::Processor, Object::Bytes(data)) => {
                if LogicBlock::accessible(world.blocks.resolve(&reference), rules, playtesting) {
                    configure_compressed(world, id, &data.borrow(), rules)?;
                }
                Ok(true)
            }
            (ConfigKind::Processor, Object::String(tag)) => {
                let block = world.blocks.resolve(&reference);
                if LogicBlock::accessible(block, rules, playtesting) && block.privileged
                    && tag.encode_utf16().count() < LogicBlock::MAX_NAME_LENGTH
                {
                    let LogicState::Processor(processor) = world.processors.states.get_mut(&id).unwrap() else { unreachable!() };
                    processor.tag = Some(tag.clone());
                }
                Ok(true)
            }
            (ConfigKind::Processor, Object::Integer(position)) => {
                if LogicBlock::accessible(world.blocks.resolve(&reference), rules, playtesting) {
                    configure_link(world, id, *position, rules);
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub fn configuration(world: &World, id: EntityId) -> io::Result<Option<Object>> {
        let building = &world.buildings[&id];
        if world.blocks.resolve(&building.block).subclass.as_deref() == Some("SwitchBlock") {
            return Ok(Some(Object::Boolean(building.enabled)));
        }
        match world.processors.states.get(&id) {
            Some(LogicState::Canvas(canvas)) => Ok(Some(Object::Bytes(canvas.config()))),
            Some(LogicState::Light(light)) => Ok(Some(Object::Integer(light.config()))),
            Some(LogicState::Processor(processor)) => {
                processor.config(building).map(|bytes| Object::Bytes(bytes.into())).map(Some)
            }
            Some(LogicState::Message(message)) => {
                Ok(Some(Object::from_utf16(message.message.clone())))
            }
            _ => Ok(None),
        }
    }
    pub fn configuration_for_reference(
        world: &World,
        units: &crate::entities::UnitWorld,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> io::Result<Option<Object>> {
        Self::configuration_for_reference_detached(world, units, reference, &[], &[])
    }
    pub fn configuration_for_reference_detached(
        world: &World,
        units: &crate::entities::UnitWorld,
        reference: &crate::world::building_ref::BuildingRef,
        detached_buildings: &[&crate::world::Building],
        detached_units: &[&crate::entities::Unit],
    ) -> io::Result<Option<Object>> {
        let parts = world.building_ref_parts(units);
        let payload = world.building_owned_state(reference);
        let building = parts.resolve(reference, detached_buildings, detached_units, &[]);
        if world.blocks.resolve(&building.block).subclass.as_deref() == Some("SwitchBlock") {
            return Ok(Some(Object::Boolean(building.enabled)));
        }
        let state = match payload {
            Some(payload) => payload.logic.as_deref(),
            None => world.processors.states.get(&building.id),
        };
        match state {
            Some(LogicState::Processor(processor)) => processor.config(building).map(|bytes| Object::Bytes(bytes.into())).map(Some),
            Some(LogicState::Message(message)) => Ok(Some(Object::from_utf16(message.message.clone()))),
            Some(LogicState::Canvas(canvas)) => Ok(Some(Object::Bytes(canvas.config()))),
            Some(LogicState::Light(light)) => Ok(Some(Object::Integer(light.config()))),
            _ => Ok(None),
        }
    }

}

pub(super) fn read_compressed_links(
    world: &World,
    base: &crate::world::Building,
    data: &[u8],
    relative: bool,
) -> (io::Result<String>, Option<Vec<LogicLink>>) {
    let mut used = HashSet::new();
    decode_compressed(data, |links, mut name, mut x, mut y| {
        if relative {
            x = x.wrapping_add(base.tile_x() as i16);
            y = y.wrapping_add(base.tile_y() as i16);
        }
        if let Some(building) = world.build(x as i32, y as i32) {
            if !used.insert(building.id) {
                return;
            }
            let block = world.blocks.resolve(&building.block);
            if !name.starts_with(LogicBlock::link_name(block)) {
                name = LogicBuild::find_link_name_in(links, block);
            }
        }
        links.push(LogicLink::new(x as i32, y as i32, name, false));
    })
}

pub(super) fn decode_compressed(
    data: &[u8],
    mut add_link: impl FnMut(&mut Vec<LogicLink>, String, i16, i16),
) -> (io::Result<String>, Option<Vec<LogicLink>>) {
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
        for _ in 0..total {
            if version == 0 {
                input.read_i32()?;
            } else {
                add_link(current, input.read_utf()?, input.read_i16()?, input.read_i16()?);
            }
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })();
    (code, links)
}

fn configure_compressed(
    world: &mut World,
    id: EntityId,
    data: &[u8],
    rules: &Rules,
) -> Result<(), AssembleError> {
    world
        .processors
        .globals
        .register_sound_constants(&world.declared_sounds);
    let base = &world.buildings[&id];
    let (code, links) = read_compressed_links(world, base, data, true);
    match code {
        Ok(code) => {
            let mut links = links.unwrap();
            let LogicDefinition::Processor(definition) = &*world.processors.definitions[&base.block.object_id()].borrow()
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
            processor.apply_code(prepared)?;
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
    let LogicDefinition::Processor(definition) = &*world.processors.definitions[&base.block.object_id()].borrow() else {
        unreachable!()
    };
    let target = world.build_at(position);
    if !definition.valid_link(base, world, target, rules) {
        return;
    }
    let target = target.unwrap();
    let (target_id, target_reference, target_x, target_y, target_block, base_position) = (
        target.id,
        target.object_ref(),
        target.tile_x(),
        target.tile_y(),
        target.block.clone(),
        base.tile,
    );
    let auto_reset = world.blocks.resolve(&target.block).auto_reset_enabled;
    let LogicState::Processor(processor) = &world.processors.states[&id] else {
        unreachable!()
    };
    let remove: Vec<_> = processor
        .links
        .iter()
        .map(|link| {
            world
                .build(link.x, link.y)
                .is_some_and(|building| building.object_ref() == target_reference)
        })
        .collect();
    let name = processor.find_link_name(world.blocks.resolve(&target_block));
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
        link.try_set(&processor.executor, Some(target_reference));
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
            .map(|link| world.build(link.x, link.y).map(crate::world::Building::object_ref))
            .collect();
        variable.borrow_mut().numval = connections.len() as f64;
        let LogicState::Processor(processor) = world.processors.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        processor.executor.links = connections;
    }
}
