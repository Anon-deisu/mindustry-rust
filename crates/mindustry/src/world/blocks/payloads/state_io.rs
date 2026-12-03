// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/Constructor.java
use super::{Payload, PayloadBlockState, PayloadDefinition, PayloadRuntime, PayloadState};
use crate::{ctype::ContentType, ContentId, EntityId};
use std::io::{self, Read, Write};

impl PayloadRuntime {
    pub fn write_state(
        &self,
        id: EntityId,
        block: ContentId,
        output: &mut dyn Write,
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&Payload>) -> io::Result<()>,
    ) -> io::Result<bool> {
        if !self.definitions.contains_key(&block) {
            return Ok(false);
        }
        self.write_payload_state(block, &self.states[&id], output, write_payload)
    }
    pub fn write_payload_state(
        &self,
        block: ContentId,
        state: &PayloadState,
        output: &mut dyn Write,
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&Payload>) -> io::Result<()>,
    ) -> io::Result<bool> {
        let Some(definition) = self.definitions.get(&block) else {
            return Ok(false);
        };
        match state {
            PayloadState::Block(state) | PayloadState::Void(state) => {
                write_block(state, output, write_payload)?
            }
            PayloadState::Conveyor(state) => {
                write_f32(output, state.progress)?;
                write_f32(output, state.item_rotation)?;
                write_payload(output, state.item.as_ref())?;
            }
            PayloadState::Router(state) => {
                write_f32(output, state.conveyor.progress)?;
                write_f32(output, state.conveyor.item_rotation)?;
                write_payload(output, state.conveyor.item.as_ref())?;
                let (kind, id) = state
                    .sorted
                    .map_or((-1_i8, -1_i16), |(kind, id)| (kind as i8, id));
                output.write_all(&[kind as u8])?;
                output.write_all(&id.to_be_bytes())?;
                output.write_all(&[state.rec_dir as u8])?;
            }
            PayloadState::Producer(state) => {
                write_block(&state.payload, output, write_payload)?;
                write_f32(output, state.progress)?;
                if matches!(definition, PayloadDefinition::Constructor(_)) {
                    output.write_all(&state.recipe.unwrap_or(-1).to_be_bytes())?;
                }
            }
            PayloadState::Loader(state) => {
                write_block(&state.base, output, write_payload)?;
                output.write_all(&[state.exporting as u8])?;
            }
            PayloadState::Unloader(state) => {
                write_block(&state.loader.base, output, write_payload)?;
                output.write_all(&[state.loader.exporting as u8])?;
            }
            PayloadState::Extra(state) => {
                write_block(state.base(), output, write_payload)?;
                state.write_extra(output, write_payload)?;
            }
            PayloadState::Units(state) => {
                write_block(state.base(), output, write_payload)?;
                state.write_extra(output)?;
            }
        }
        Ok(true)
    }
    pub fn read_state(
        &mut self,
        id: EntityId,
        block: ContentId,
        rotation: i32,
        input: &mut dyn Read,
        revision: i8,
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<Payload>>,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<ContentId>,
    ) -> io::Result<bool> {
        let Some(state) =
            self.read_payload_state(block, rotation, input, revision, read_payload, map_content)?
        else {
            return Ok(false);
        };
        self.states.insert(id, state);
        Ok(true)
    }
    pub fn read_payload_state(
        &self,
        block: ContentId,
        rotation: i32,
        input: &mut dyn Read,
        revision: i8,
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<Payload>>,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<ContentId>,
    ) -> io::Result<Option<PayloadState>> {
        let Some(definition) = self.definitions.get(&block) else {
            return Ok(None);
        };
        let mut state = match definition {
            PayloadDefinition::Block(_) => PayloadState::Block(PayloadBlockState::default()),
            PayloadDefinition::Void(_) => PayloadState::Void(PayloadBlockState::default()),
            PayloadDefinition::Conveyor(_) => {
                PayloadState::Conveyor(super::PayloadConveyorState::default())
            }
            PayloadDefinition::Router(_) => {
                PayloadState::Router(super::PayloadRouterState::new(rotation))
            }
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                PayloadState::Producer(super::BlockProducerState::default())
            }
            PayloadDefinition::Loader(_) => {
                PayloadState::Loader(super::payload_loader::PayloadLoaderState::default())
            }
            PayloadDefinition::Unloader(_) => {
                PayloadState::Unloader(super::payload_unloader::PayloadUnloaderState::default())
            }
            PayloadDefinition::Units(config) => PayloadState::Units(config.create_state()),
            PayloadDefinition::Extra(config) => PayloadState::Extra(config.create_state()),
        };
        match &mut state {
            PayloadState::Block(state) | PayloadState::Void(state) => {
                read_block(state, input, read_payload)?
            }
            PayloadState::Conveyor(state) => {
                state.progress = read_f32(input)?;
                state.item_rotation = read_f32(input)?;
                state.item = read_payload(input)?;
            }
            PayloadState::Router(state) => {
                state.conveyor.progress = read_f32(input)?;
                state.conveyor.item_rotation = read_f32(input)?;
                state.conveyor.item = read_payload(input)?;
                if revision >= 1 {
                    let kind = read_i8(input)?;
                    let id = read_i16(input)?;
                    state.sorted = if kind == -1 {
                        None
                    } else {
                        let kind = ContentType::ALL[kind as usize];
                        map_content(kind, id).map(|id| (kind, id))
                    };
                    state.rec_dir = read_i8(input)? as i32;
                    let PayloadDefinition::Router(block) = definition else {
                        unreachable!()
                    };
                    state.check_match(block);
                }
            }
            PayloadState::Producer(state) => {
                read_block(&mut state.payload, input, read_payload)?;
                state.progress = read_f32(input)?;
                if matches!(definition, PayloadDefinition::Constructor(_)) {
                    let id = read_i16(input)?;
                    state.recipe = if id == -1 {
                        None
                    } else {
                        map_content(ContentType::Block, id)
                    };
                }
            }
            PayloadState::Loader(state) => {
                read_block(&mut state.base, input, read_payload)?;
                if revision >= 1 {
                    state.exporting = read_i8(input)? != 0;
                }
            }
            PayloadState::Unloader(state) => {
                read_block(&mut state.loader.base, input, read_payload)?;
                if revision >= 1 {
                    state.loader.exporting = read_i8(input)? != 0;
                }
            }
            PayloadState::Extra(state) => {
                read_block(state.base_mut(), input, read_payload)?;
                state.read_extra(input, revision as u8, read_payload, map_content)?;
            }
            PayloadState::Units(state) => {
                read_block(state.base_mut(), input, read_payload)?;
                state.read_extra(input, revision as u8, map_content)?;
            }
        }
        Ok(Some(state))
    }
}
fn write_block(
    state: &PayloadBlockState,
    output: &mut dyn Write,
    write_payload: &mut dyn FnMut(&mut dyn Write, Option<&Payload>) -> io::Result<()>,
) -> io::Result<()> {
    write_f32(output, state.pay_vector.x)?;
    write_f32(output, state.pay_vector.y)?;
    write_f32(output, state.pay_rotation)?;
    write_payload(output, state.payload.as_ref())
}
fn read_block(
    state: &mut PayloadBlockState,
    input: &mut dyn Read,
    read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<Payload>>,
) -> io::Result<()> {
    state.pay_vector.x = read_f32(input)?;
    state.pay_vector.y = read_f32(input)?;
    state.pay_rotation = read_f32(input)?;
    state.payload = read_payload(input)?;
    Ok(())
}
fn write_f32(output: &mut dyn Write, value: f32) -> io::Result<()> {
    output.write_all(&value.to_be_bytes())
}
fn read_f32(input: &mut dyn Read) -> io::Result<f32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(f32::from_be_bytes(bytes))
}
fn read_i16(input: &mut dyn Read) -> io::Result<i16> {
    let mut bytes = [0; 2];
    input.read_exact(&mut bytes)?;
    Ok(i16::from_be_bytes(bytes))
}
fn read_i8(input: &mut dyn Read) -> io::Result<i8> {
    let mut byte = [0];
    input.read_exact(&mut byte)?;
    Ok(byte[0] as i8)
}
