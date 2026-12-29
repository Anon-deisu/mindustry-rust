// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/Constructor.java
use super::{
    Payload, PayloadBlockState, PayloadContent, PayloadDefinition, PayloadRuntime, PayloadState,
};
use crate::{
    ContentId, EntityId,
    ctype::{ContentRef, ContentType},
};
use std::io::{self, Read, Write};

impl PayloadRuntime {
    pub fn write_state(
        &self,
        id: EntityId,
        block: &ContentRef,
        output: &mut dyn Write,
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&Payload>) -> io::Result<()>,
    ) -> io::Result<bool> {
        if !self.definitions.contains_key(&block.object_id()) {
            return Ok(false);
        }
        self.write_payload_state(block, &self.states[&id], output, write_payload)
    }
    pub fn write_payload_state(
        &self,
        block: &ContentRef,
        state: &PayloadState,
        output: &mut dyn Write,
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&Payload>) -> io::Result<()>,
    ) -> io::Result<bool> {
        let Some(handle) = self.definitions.get(&block.object_id()) else {
            return Ok(false);
        };
        let is_constructor = matches!(&*handle.borrow(), PayloadDefinition::Constructor(_));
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
                let (kind, id) = state.sorted.as_ref().map_or((-1_i8, -1_i16), |content| {
                    (content.content_type() as i8, content.wire_id())
                });
                output.write_all(&[kind as u8])?;
                output.write_all(&id.to_be_bytes())?;
                output.write_all(&[state.rec_dir as u8])?;
            }
            PayloadState::Producer(state) => {
                write_block(&state.payload, output, write_payload)?;
                write_f32(output, state.progress)?;
                if is_constructor {
                    output.write_all(
                        &state
                            .recipe
                            .as_ref()
                            .map_or(-1, ContentRef::id)
                            .to_be_bytes(),
                    )?;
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
        block: &ContentRef,
        rotation: i32,
        input: &mut dyn Read,
        revision: i8,
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<Payload>>,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    ) -> io::Result<bool> {
        if !self.states.contains_key(&id) {
            self.install_new_state(id, block, rotation);
        }
        let Some(handle) = self.definitions.get(&block.object_id()) else {
            return Ok(false);
        };
        self.states.get_mut(&id).unwrap().read_fields(
            handle,
            input,
            revision,
            read_payload,
            map_content,
        )?;
        Ok(true)
    }
    pub fn read_payload_state(
        &self,
        block: &ContentRef,
        rotation: i32,
        input: &mut dyn Read,
        revision: i8,
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<Payload>>,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    ) -> io::Result<Option<PayloadState>> {
        let Some(mut state) = self.create_payload_state(block, rotation) else {
            return Ok(None);
        };
        state.read_fields(
            &self.definitions[&block.object_id()],
            input,
            revision,
            read_payload,
            map_content,
        )?;
        Ok(Some(state))
    }
}

impl PayloadState {
    /// Building.readAll updates the existing receiver. Keep nonserialized
    /// references, interpolation, timers and fields omitted by older revisions.
    pub(crate) fn read_fields(
        &mut self,
        handle: &crate::world::Definition<PayloadDefinition>,
        input: &mut dyn Read,
        revision: i8,
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<Payload>>,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    ) -> io::Result<()> {
        let is_constructor = matches!(&*handle.borrow(), PayloadDefinition::Constructor(_));
        match self {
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
                        map_content(kind, id)
                    };
                    state.rec_dir = read_i8(input)? as i32;
                    let guard = handle.borrow();
                    let PayloadDefinition::Router(config) = &*guard else {
                        unreachable!()
                    };
                    state.check_match(config);
                }
            }
            PayloadState::Producer(state) => {
                read_block(&mut state.payload, input, read_payload)?;
                state.progress = read_f32(input)?;
                if is_constructor {
                    let id = read_i16(input)?;
                    state.recipe = if id == -1 {
                        None
                    } else {
                        map_content(ContentType::Block, id).map(|content| match content {
                            PayloadContent::Block(reference) => reference,
                            _ => unreachable!("decoded block has its canonical reference"),
                        })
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
        Ok(())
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
