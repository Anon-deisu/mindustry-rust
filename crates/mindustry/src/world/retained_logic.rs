//! Strong object edges owned by canonical logic building state.
// Source: core/src/mindustry/logic/LExecutor.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
use super::retained_objects::{Graph, Node};
use crate::{
    logic::{LExecutor, LInstruction, LogicObject, VarRef},
    world::blocks::logic::{memory_block::MemoryValue, runtime::LogicState},
};
use std::rc::Rc;

// These tags distinguish allocation types even if their addresses are reused.
const VARIABLE: u8 = 1;
const SEQUENCE: u8 = 2;
const DATA: u8 = 3;
const RADAR: u8 = 4;
const UNIT_LOCATE: u8 = 5;
const OBJECT_ARRAY: u8 = 16;

pub(crate) fn scan_logic(graph: &mut Graph, owner: Node, state: &LogicState) {
    match state {
        LogicState::Processor(processor) => {
            scan_executor(graph, owner, &processor.executor);
            if let Some(variable) = &processor.links_var {
                scan_variable(graph, owner, variable);
            }
            for link in &processor.links {
                if let Some(building) = &link.last_build {
                    graph.building(owner, building);
                }
                if let Some(variable) = &link.logic_var {
                    scan_variable(graph, owner, variable);
                }
            }
            if let Some(pending) = &processor.pending_load {
                for (_, value) in &pending.variables {
                    scan_saved_value(graph, owner, value);
                }
            }
        }
        LogicState::Memory(memory) => {
            for value in &memory.memory {
                match value {
                    MemoryValue::Object(Some(object)) => scan_object(graph, owner, object),
                    MemoryValue::Number(_) | MemoryValue::Object(None) => {}
                }
            }
            for (_, value) in &memory.pending_load {
                scan_saved_value(graph, owner, value);
            }
        }
        LogicState::Display(display) => graph.building(owner, &display.root),
        LogicState::TileableDisplay(display) => graph.building(owner, &display.display.root),
        LogicState::Canvas(_)
        | LogicState::Light(_)
        | LogicState::Message(_) => {}
    }
}

fn scan_saved_value(
    graph: &mut Graph,
    owner: Node,
    value: &crate::logic::value_io::SavedValue,
) {
    if let crate::logic::value_io::SavedValue::Object(object) = value {
        super::retained_objects::scan_saved_type_io_object(graph, owner, object);
    }
}

fn scan_executor(graph: &mut Graph, owner: Node, executor: &LExecutor) {
    // The processor and every array slot are distinct Java Building references,
    // including a link that also occurs in a variable or in another link slot.
    if let Some(processor) = &executor.processor {
        graph.building(owner, processor);
    }
    for building in executor.links.iter().flatten() {
        graph.building(owner, building);
    }
    for variable in &executor.vars {
        scan_variable(graph, owner, variable);
    }
    for variable in [
        &executor.counter,
        &executor.unit,
        &executor.thisv,
        &executor.ipt,
    ] {
        scan_variable(graph, owner, variable);
    }
    if let Some(variable) = &executor.query_result {
        scan_variable(graph, owner, variable);
    }
    for instruction in &executor.instructions {
        scan_instruction(graph, owner, instruction);
    }
}

fn scan_variable(graph: &mut Graph, owner: Node, variable: &VarRef) {
    let node = Node::Shared(VARIABLE, Rc::as_ptr(variable) as usize);
    if graph.shared(owner, node, Rc::strong_count(variable)) {
        // objval remains a Rust strong owner even while isobj is false.
        if let Some(object) = &variable.borrow().objval {
            scan_object(graph, node, object);
        }
    }
}

pub(crate) fn scan_object(graph: &mut Graph, owner: Node, object: &LogicObject) {
    match object {
        LogicObject::Block(reference) => graph.block(owner, reference),
        LogicObject::UnitType(reference) => graph.unit_type(owner, reference),
        LogicObject::TeamEntry(reference) => graph.team_entry(owner, reference),
        LogicObject::Building(reference) => graph.building(owner, reference),
        LogicObject::Unit(reference) => graph.unit(owner, reference),
        LogicObject::Sequence(sequence) => {
            let node = Node::Shared(SEQUENCE, Rc::as_ptr(sequence) as usize);
            if graph.shared(owner, node, Rc::strong_count(sequence)) {
                for object in sequence.items.borrow().iter().flatten() {
                    scan_object(graph, node, object);
                }
            }
        }
        LogicObject::Array(array) => {
            let node = Node::Shared(OBJECT_ARRAY, Rc::as_ptr(array) as usize);
            if graph.shared(owner, node, Rc::strong_count(array)) {
                for object in array.items.borrow().iter().flatten() {
                    scan_object(graph, node, object);
                }
            }
        }
        // The actual EntityHandle keeps its Bullet allocation in CombatWorld
        // live/retired/pool/overflow storage. It is not a Unit/Building edge.
        LogicObject::Bullet(_) => {}
        LogicObject::Data(data) => {
            let node = Node::Shared(DATA, Rc::as_ptr(data) as usize);
            if graph.shared(owner, node, Rc::strong_count(data)) {
                super::retained_objects::scan_boxed_type_io_object(graph, node, &data.0);
            }
        }
        // The remaining scalar/value objects contain no retained entity handle.
        // Boxed Data keeps nested BuildingBox positions; its Block handles are scanned above.
        // Weather content is held by its canonical content store and has no entity edges.
        LogicObject::Weather(_)
        | LogicObject::String(_)
        | LogicObject::Team(_)
        | LogicObject::Content { .. }
        | LogicObject::Access(_)
        | LogicObject::Boolean(_) => {}
    }
}

fn scan_variables<const N: usize>(graph: &mut Graph, owner: Node, variables: &[VarRef; N]) {
    for variable in variables {
        scan_variable(graph, owner, variable);
    }
}

fn scan_instruction(graph: &mut Graph, owner: Node, instruction: &LInstruction) {
    match instruction {
        LInstruction::Cutscene { action: _, params } => scan_variables(graph, owner, params),
        LInstruction::SetRule { rule: _, value, params } => {
            scan_variable(graph, owner, value);
            scan_variables(graph, owner, params);
        }
        LInstruction::Query { shape: _, kind: _, team, x, y, width, height } => {
            for variable in [team, x, y, width, height] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::SetProp { property, of, value } => {
            for variable in [property, of, value] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::SpawnBullet {
            result, from, weapon, x, y, rotation, team, owner: bullet_owner, damage,
            velocity_scl, life_scl, aim_x, aim_y,
        } => {
            for variable in [
                result, from, weapon, x, y, rotation, team, bullet_owner, damage,
                velocity_scl, life_scl, aim_x, aim_y,
            ] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::WeatherSense { result, weather } => {
            scan_variable(graph, owner, result);
            scan_variable(graph, owner, weather);
        }
        LInstruction::WeatherSet { weather, state } => {
            scan_variable(graph, owner, weather);
            scan_variable(graph, owner, state);
        }
        LInstruction::Sync { variable } => scan_variable(graph, owner, variable),
        LInstruction::ClientData { channel, value, reliable } => {
            for variable in [channel, value, reliable] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::PlaySound { positional: _, id, volume, pitch, pan, x, y, limit } => {
            for variable in [id, volume, pitch, pan, x, y, limit] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::PlayMusic { name, interrupt } => {
            for variable in [name, interrupt] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Message { duration, success, .. } => {
            scan_variable(graph, owner, duration);
            scan_variable(graph, owner, success);
        }
        LInstruction::LocalePrint { name } => scan_variable(graph, owner, name),
        LInstruction::SetMarker { id, params, .. } => {
            scan_variable(graph, owner, id);
            scan_variables(graph, owner, params);
        }
        LInstruction::MakeMarker { id, x, y, replace, .. } => {
            for variable in [id, x, y, replace] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Effect {
            effect: _,
            x,
            y,
            rotation,
            color,
            data,
        } => {
            // EffectEntry contains metadata and a definition ID, no entity handles.
            for variable in [x, y, rotation, color, data] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Explosion { team, x, y, radius, damage, air, ground, pierce, effect } => {
            for variable in [team, x, y, radius, damage, air, ground, pierce, effect] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Spawn { unit_type, x, y, rotation, team, result, effect } => {
            for variable in [unit_type, x, y, rotation, team, result, effect] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::SpawnWave { natural, x, y } => {
            for variable in [natural, x, y] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Fetch { kind: _, result, team, index, extra } => {
            for variable in [result, team, index, extra] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Status { clear: _, effect, unit, duration } => {
            for variable in [effect, unit, duration] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::SetFlag { flag, value } => {
            scan_variable(graph, owner, flag);
            scan_variable(graph, owner, value);
        }
        LInstruction::UnitLocate(instruction) => {
            let node = Node::Shared(UNIT_LOCATE, Rc::as_ptr(instruction) as usize);
            if graph.shared(owner, node, Rc::strong_count(instruction)) {
                scan_variable(graph, node, &instruction.enemy);
                scan_variable(graph, node, &instruction.ore);
                scan_variables(graph, node, &instruction.outputs);
            }
        }
        LInstruction::GetFlag { result, flag } => {
            scan_variable(graph, owner, result);
            scan_variable(graph, owner, flag);
        }
        LInstruction::Radar(instruction) => {
            let node = Node::Shared(RADAR, Rc::as_ptr(instruction) as usize);
            if graph.shared(owner, node, Rc::strong_count(instruction)) {
                let instruction = instruction.borrow();
                scan_variable(graph, node, &instruction.radar);
                scan_variable(graph, node, &instruction.order);
                scan_variable(graph, node, &instruction.output);
                let (source, target) = instruction.retained_cache();
                if let Some(source) = source {
                    scan_object(graph, node, source);
                }
                if let Some(target) = target {
                    graph.unit(node, target);
                }
            }
        }
        LInstruction::SetRate { amount } => scan_variable(graph, owner, amount),
        LInstruction::UnitBind { kind } => scan_variable(graph, owner, kind),
        LInstruction::UnitControl { kind: _, params } => scan_variables(graph, owner, params),
        LInstruction::Control {
            access: _,
            target,
            params,
        } => {
            scan_variable(graph, owner, target);
            scan_variables(graph, owner, params);
        }
        LInstruction::GetBlock {
            layer: _,
            dest,
            x,
            y,
        } => {
            for variable in [dest, x, y] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::SetBlock {
            layer: _,
            block,
            x,
            y,
            team,
            rotation,
        } => {
            for variable in [block, x, y, team, rotation] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Draw { kind: _, values } => scan_variables(graph, owner, values),
        LInstruction::DrawFlush { target } | LInstruction::PrintFlush { target } => {
            scan_variable(graph, owner, target);
        }
        LInstruction::Noop | LInstruction::End | LInstruction::Stop => {}
        LInstruction::Set { to, from } => {
            scan_variable(graph, owner, to);
            scan_variable(graph, owner, from);
        }
        LInstruction::Op { op: _, dest, a, b } => {
            for variable in [dest, a, b] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Select {
            result,
            op: _,
            comp0,
            comp1,
            a,
            b,
        } => {
            for variable in [result, comp0, comp1, a, b] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Jump {
            address: _,
            op: _,
            a,
            b,
        } => {
            scan_variable(graph, owner, a);
            scan_variable(graph, owner, b);
        }
        LInstruction::Wait { value, cur_time: _ }
        | LInstruction::Print { value }
        | LInstruction::PrintChar { value }
        | LInstruction::Format { value } => scan_variable(graph, owner, value),
        LInstruction::GetLink { output, index } => {
            scan_variable(graph, owner, output);
            scan_variable(graph, owner, index);
        }
        LInstruction::Read {
            target,
            position,
            output,
        } => {
            for variable in [target, position, output] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Write {
            target,
            position,
            value,
        } => {
            for variable in [target, position, value] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Sense { from, to, sense } => {
            for variable in [from, to, sense] {
                scan_variable(graph, owner, variable);
            }
        }
        LInstruction::Lookup {
            dest,
            from,
            kind: _,
        } => {
            scan_variable(graph, owner, dest);
            scan_variable(graph, owner, from);
        }
        LInstruction::PackColor { result, rgba } => {
            scan_variable(graph, owner, result);
            scan_variables(graph, owner, rgba);
        }
        LInstruction::UnpackColor { rgba, value } => {
            scan_variables(graph, owner, rgba);
            scan_variable(graph, owner, value);
        }
    }
}
