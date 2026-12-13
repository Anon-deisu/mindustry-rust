// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/Constructor.java
use super::{PayloadRef, PayloadBlockState, PayloadContent, PayloadDefinition, PayloadRuntime, PayloadState};
use crate::{
    arc::math::Vec2,
    io::data::Reads,
    ctype::{ContentRef, ContentType},
    world::{blocks::units::runtime::UnitState, command_building::CommandPositionRef},
    ContentId, EntityId,
};
use std::io::{self, Read, Write};

pub trait PayloadReadContext {
    fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<PayloadRef>>;
    fn map_content(&mut self, kind: ContentType, id: ContentId) -> Option<PayloadContent>;
    fn payload_content(&mut self, payload: &PayloadRef) -> PayloadContent;
}
/// Each closure resolves the same original state in its current owner. No state
/// borrow crosses a nested payload read or a content-resolution callback.
pub trait PayloadStateReadContext: PayloadReadContext {
    fn with_state<R>(&mut self, op: impl FnOnce(&mut PayloadState) -> R) -> R;
}
struct LocalPayloadStateReadContext<'a> {
    state: PayloadState,
    context: &'a mut dyn PayloadReadContext,
}
impl PayloadReadContext for LocalPayloadStateReadContext<'_> {
    fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<PayloadRef>> {
        self.context.read_payload(input)
    }
    fn map_content(&mut self, kind: ContentType, id: ContentId) -> Option<PayloadContent> {
        self.context.map_content(kind, id)
    }
    fn payload_content(&mut self, payload: &PayloadRef) -> PayloadContent {
        self.context.payload_content(payload)
    }
}
impl PayloadStateReadContext for LocalPayloadStateReadContext<'_> {
    fn with_state<R>(&mut self, op: impl FnOnce(&mut PayloadState) -> R) -> R {
        op(&mut self.state)
    }
}
#[derive(Clone, Copy)]
enum PayloadReadKind {
    Block,
    Conveyor,
    Router,
    Producer,
    Loader,
    Unloader,
    Extra,
    Units,
}
#[derive(Clone, Copy)]
enum UnitPayloadReadKind {
    Factory,
    Reconstructor,
    Assembler,
    AssemblerModule,
}
struct PayloadReadCallbacks<'a> {
    payload: &'a mut dyn FnMut(&mut dyn Read) -> io::Result<Option<PayloadRef>>,
    content: &'a mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    payload_content: &'a mut dyn FnMut(&PayloadRef) -> PayloadContent,
}
impl PayloadReadContext for PayloadReadCallbacks<'_> {
    fn read_payload(&mut self, input: &mut dyn Read) -> io::Result<Option<PayloadRef>> { (self.payload)(input) }
    fn map_content(&mut self, kind: ContentType, id: ContentId) -> Option<PayloadContent> { (self.content)(kind, id) }
    fn payload_content(&mut self, payload: &PayloadRef) -> PayloadContent { (self.payload_content)(payload) }
}

impl PayloadRuntime {
    pub fn write_state(
        &self,
        id: EntityId,
        block: &ContentRef,
        output: &mut dyn Write,
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&PayloadRef>) -> io::Result<()>,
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
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&PayloadRef>) -> io::Result<()>,
    ) -> io::Result<bool> {
        let Some(handle) = self.definitions.get(&block.object_id()) else {
            return Ok(false);
        };
        let is_constructor = matches!(&*handle.borrow(), PayloadDefinition::Constructor(_));
        match state {
            // UnitBuild inherits PayloadBlockBuild.write/read without extra fields.
            PayloadState::UnitBlock(state) => write_block(&state.payload, output, write_payload)?,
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
                    .sorted.as_ref()
                    .map_or((-1_i8, -1_i16), |content| (content.content_type() as i8, content.wire_id()));
                output.write_all(&[kind as u8])?;
                output.write_all(&id.to_be_bytes())?;
                output.write_all(&[state.rec_dir as u8])?;
            }
            PayloadState::Producer(state) => {
                write_block(&state.payload, output, write_payload)?;
                write_f32(output, state.progress)?;
                if is_constructor {
                    output.write_all(&state.recipe.as_ref().map_or(-1, ContentRef::id).to_be_bytes())?;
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
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<PayloadRef>>,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
        payload_content: &mut dyn FnMut(&PayloadRef) -> PayloadContent,
    ) -> io::Result<bool> {
        let Some(state) =
            self.read_payload_state(block, rotation, input, revision, read_payload, map_content, payload_content)?
        else {
            return Ok(false);
        };
        self.states.insert(id, state);
        Ok(true)
    }
    pub fn read_payload_state(
        &self,
        block: &ContentRef,
        rotation: i32,
        input: &mut dyn Read,
        revision: i8,
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<PayloadRef>>,
        map_content: &mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
        payload_content: &mut dyn FnMut(&PayloadRef) -> PayloadContent,
    ) -> io::Result<Option<PayloadState>> {
        let Some(handle) = self.definitions.get(&block.object_id()) else {
            return Ok(None);
        };
        let state = self.create_payload_state(block, rotation).unwrap();
        let mut context = PayloadReadCallbacks { payload: read_payload, content: map_content, payload_content };
        Self::read_payload_state_fields(handle, state, input, revision, &mut context).map(Some)
    }
    /// For newly created, unpublished payloads; live owners use the cursor below.
    pub fn read_payload_state_fields(
        handle: &crate::world::Definition<PayloadDefinition>,
        state: PayloadState,
        input: &mut dyn Read,
        revision: i8,
        context: &mut dyn PayloadReadContext,
    ) -> io::Result<PayloadState> {
        let mut cursor = LocalPayloadStateReadContext { state, context };
        Self::read_payload_state_in_place(handle, input, revision, &mut cursor)?;
        Ok(cursor.state)
    }
    pub fn read_payload_state_in_place(
        handle: &crate::world::Definition<PayloadDefinition>,
        input: &mut dyn Read,
        revision: i8,
        context: &mut impl PayloadStateReadContext,
    ) -> io::Result<()> {
        let kind = context.with_state(|state| match state {
            PayloadState::UnitBlock(_) => PayloadReadKind::Block,
            PayloadState::Block(_) | PayloadState::Void(_) => PayloadReadKind::Block,
            PayloadState::Conveyor(_) => PayloadReadKind::Conveyor,
            PayloadState::Router(_) => PayloadReadKind::Router,
            PayloadState::Producer(_) => PayloadReadKind::Producer,
            PayloadState::Loader(_) => PayloadReadKind::Loader,
            PayloadState::Unloader(_) => PayloadReadKind::Unloader,
            PayloadState::Extra(_) => PayloadReadKind::Extra,
            PayloadState::Units(_) => PayloadReadKind::Units,
        });
        match kind {
            PayloadReadKind::Conveyor | PayloadReadKind::Router => {
                let progress = read_f32(input)?;
                context.with_state(|state| conveyor_state(state).progress = progress);
                let rotation = read_f32(input)?;
                context.with_state(|state| conveyor_state(state).item_rotation = rotation);
                let payload = context.read_payload(input)?;
                context.with_state(|state| conveyor_state(state).item = payload);
            }
            _ => read_block(input, context)?,
        }
        match kind {
            PayloadReadKind::Block | PayloadReadKind::Conveyor => {}
            PayloadReadKind::Router => {
                if revision >= 1 {
                    let kind = read_i8(input)?;
                    let id = read_i16(input)?;
                    let sorted = if kind == -1 {
                        None
                    } else {
                        context.map_content(ContentType::ALL[kind as usize], id)
                    };
                    context.with_state(|state| {
                        let PayloadState::Router(state) = state else { unreachable!() };
                        state.sorted = sorted;
                    });
                    let rec_dir = read_i8(input)? as i32;
                    let payload = context.with_state(|state| {
                        let PayloadState::Router(state) = state else { unreachable!() };
                        state.rec_dir = rec_dir;
                        state.conveyor.item.clone()
                    });
                    let content = payload.as_ref().map(|payload| context.payload_content(payload));
                    context.with_state(|state| {
                        let PayloadState::Router(state) = state else { unreachable!() };
                        let guard = handle.borrow();
                        let PayloadDefinition::Router(config) = &*guard else { unreachable!() };
                        let matches = content.as_ref().is_some_and(|content| state.sorted.as_ref() == Some(content));
                        state.matches = if config.invert { !matches } else { matches };
                    });
                }
            }
            PayloadReadKind::Producer => {
                let progress = read_f32(input)?;
                context.with_state(|state| {
                    let PayloadState::Producer(state) = state else { unreachable!() };
                    state.progress = progress;
                });
                if matches!(&*handle.borrow(), PayloadDefinition::Constructor(_)) {
                    let id = read_i16(input)?;
                    let recipe = if id == -1 {
                        None
                    } else {
                        context.map_content(ContentType::Block, id).map(|content| match content {
                            PayloadContent::Block(reference) => reference,
                            _ => unreachable!("decoded block has its canonical reference"),
                        })
                    };
                    context.with_state(|state| {
                        let PayloadState::Producer(state) = state else { unreachable!() };
                        state.recipe = recipe;
                    });
                }
            }
            PayloadReadKind::Loader | PayloadReadKind::Unloader => {
                if revision >= 1 {
                    let exporting = read_i8(input)? != 0;
                    context.with_state(|state| match state {
                        PayloadState::Loader(state) => state.exporting = exporting,
                        PayloadState::Unloader(state) => state.loader.exporting = exporting,
                        _ => unreachable!(),
                    });
                }
            }
            PayloadReadKind::Extra => {
                super::PayloadExtraState::read_extra_in_place(input, revision, context)?;
            }
            PayloadReadKind::Units => read_unit_extra(input, revision, context)?,
        }
        Ok(())
    }
}
fn write_block(
    state: &PayloadBlockState,
    output: &mut dyn Write,
    write_payload: &mut dyn FnMut(&mut dyn Write, Option<&PayloadRef>) -> io::Result<()>,
) -> io::Result<()> {
    write_f32(output, state.pay_vector.x)?;
    write_f32(output, state.pay_vector.y)?;
    write_f32(output, state.pay_rotation)?;
    write_payload(output, state.payload.as_ref())
}
fn read_block(
    input: &mut dyn Read,
    context: &mut impl PayloadStateReadContext,
) -> io::Result<()> {
    // Java Vec2.set evaluates both read arguments before mutating the vector.
    let x = read_f32(input)?;
    let y = read_f32(input)?;
    context.with_state(|state| { state.block_state_mut().pay_vector.set(x, y); });
    let rotation = read_f32(input)?;
    context.with_state(|state| state.block_state_mut().pay_rotation = rotation);
    let payload = context.read_payload(input)?;
    context.with_state(|state| state.block_state_mut().payload = payload);
    Ok(())
}
fn conveyor_state(state: &mut PayloadState) -> &mut super::PayloadConveyorState {
    match state {
        PayloadState::Conveyor(state) => state,
        PayloadState::Router(state) => &mut state.conveyor,
        _ => unreachable!(),
    }
}
fn unit_state(state: &mut PayloadState) -> &mut UnitState {
    let PayloadState::Units(state) = state else { unreachable!() };
    state
}
fn read_unit_extra(
    input: &mut dyn Read,
    revision: i8,
    context: &mut impl PayloadStateReadContext,
) -> io::Result<()> {
    let kind = context.with_state(|state| match unit_state(state) {
        UnitState::Factory(_) => UnitPayloadReadKind::Factory,
        UnitState::Reconstructor(_) => UnitPayloadReadKind::Reconstructor,
        UnitState::Assembler(_) => UnitPayloadReadKind::Assembler,
        UnitState::AssemblerModule(_) => UnitPayloadReadKind::AssemblerModule,
    });
    match kind {
        UnitPayloadReadKind::Factory | UnitPayloadReadKind::Reconstructor => {
            if matches!(kind, UnitPayloadReadKind::Factory) || revision >= 1 {
                let progress = read_f32(input)?;
                context.with_state(|state| match unit_state(state) {
                    UnitState::Factory(state) => state.unit.progress = progress,
                    UnitState::Reconstructor(state) => state.unit.progress = progress,
                    _ => unreachable!(),
                });
            }
            if matches!(kind, UnitPayloadReadKind::Factory) {
                let plan = read_i16(input)? as i32;
                context.with_state(|state| {
                    let UnitState::Factory(state) = unit_state(state) else { unreachable!() };
                    state.current_plan = plan;
                });
            }
            if revision >= 2 {
                let position = read_command_position(input)?;
                context.with_state(|state| match unit_state(state) {
                    UnitState::Factory(state) => state.command_position = position,
                    UnitState::Reconstructor(state) => state.command_position = position,
                    _ => unreachable!(),
                });
            }
            if revision >= 3 {
                let id = read_i8(input)? as u8;
                let command = if id == 255 {
                    None
                } else {
                    context.map_content(ContentType::UnitCommand, id as ContentId).map(|content| match content {
                        PayloadContent::Other(key) => key.id,
                        _ => unreachable!("UnitCommand is non-Block content"),
                    })
                };
                context.with_state(|state| match unit_state(state) {
                    UnitState::Factory(state) => state.command = command,
                    UnitState::Reconstructor(state) => state.command = command,
                    _ => unreachable!(),
                });
            }
        }
        UnitPayloadReadKind::Assembler => {
            let progress = read_f32(input)?;
            context.with_state(|state| {
                let UnitState::Assembler(state) = unit_state(state) else { unreachable!() };
                state.progress = progress;
            });
            let count = read_i8(input)?;
            context.with_state(|state| {
                let UnitState::Assembler(state) = unit_state(state) else { unreachable!() };
                state.read_units.clear();
            });
            for _ in 0..count {
                let id = read_i32(input)?;
                context.with_state(|state| {
                    let UnitState::Assembler(state) = unit_state(state) else { unreachable!() };
                    state.read_units.push(id);
                });
            }
            let mut blocks = context.with_state(|state| {
                let UnitState::Assembler(state) = unit_state(state) else { unreachable!() };
                state.when_synced_units.clear();
                // Clone only the original Seq handle, as Java captures the receiver.
                state.blocks.clone()
            });
            blocks.read(&mut Reads::new(&mut *input), |kind, id| context.map_content(kind, id))?;
            if revision >= 1 {
                let position = read_command_position(input)?;
                context.with_state(|state| {
                    let UnitState::Assembler(state) = unit_state(state) else { unreachable!() };
                    state.command_position = position;
                });
            }
        }
        UnitPayloadReadKind::AssemblerModule => {}
    }
    Ok(())
}
pub(super) fn read_command_position(input: &mut dyn Read) -> io::Result<Option<CommandPositionRef>> {
    let x = read_f32(input)?;
    let y = read_f32(input)?;
    Ok(if x.is_nan() || y.is_nan() {
        None
    } else {
        Some(CommandPositionRef::new(std::cell::RefCell::new(Vec2::new(x, y))))
    })
}
fn write_f32(output: &mut dyn Write, value: f32) -> io::Result<()> {
    output.write_all(&value.to_be_bytes())
}
pub(super) fn read_f32(input: &mut dyn Read) -> io::Result<f32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(f32::from_be_bytes(bytes))
}
pub(super) fn read_i16(input: &mut dyn Read) -> io::Result<i16> {
    let mut bytes = [0; 2];
    input.read_exact(&mut bytes)?;
    Ok(i16::from_be_bytes(bytes))
}
pub(super) fn read_i8(input: &mut dyn Read) -> io::Result<i8> {
    let mut byte = [0];
    input.read_exact(&mut byte)?;
    Ok(byte[0] as i8)
}
pub(super) fn read_i32(input: &mut dyn Read) -> io::Result<i32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(i32::from_be_bytes(bytes))
}
