// Source: core/src/mindustry/logic/GlobalVars.java
// Source: core/src/mindustry/logic/LVar.java
// Source: core/src/mindustry/logic/LAccess.java
//! Script access to the same symbol table and documentation sequence used by
//! processors and the logic editor. LVar identity survives removal by name.
use super::{
    GameHost, HostError, HostHandle, HostReference, HostValue, bool_value, content_type_arg,
    number_arg, number_value, string_arg, string_value,
};
use crate::{
    ctype::ContentType,
    logic::{GlobalValue, GlobalVars, LAccess, LVar, LogicObject, VarEntry, VarRef},
};
use std::{cell::RefCell, rc::Rc};

type Entries = Rc<RefCell<Vec<VarEntry>>>;

#[derive(Clone, Debug)]
pub(super) enum LogicBinding {
    Variable(VarRef),
    Entries(Entries),
    Entry(Entries, usize),
    Access(LAccess),
}

impl HostHandle {
    pub(super) fn block(&self) -> Result<&crate::ctype::ContentRef, HostError> {
        match &self.reference {
            Some(HostReference::Block(block)) => Ok(block),
            _ => Err(HostError::new("Expected Block")),
        }
    }

    pub(super) fn access(&self) -> Result<LAccess, HostError> {
        match self.logic()? {
            LogicBinding::Access(value) => Ok(*value),
            _ => Err(HostError::new("Expected LAccess")),
        }
    }

    fn logic(&self) -> Result<&LogicBinding, HostError> {
        match &self.reference {
            Some(HostReference::Logic(binding)) => Ok(binding),
            _ => Err(HostError::new("Expected a logic object")),
        }
    }

    fn variable(&self) -> Result<&VarRef, HostError> {
        match self.logic()? {
            LogicBinding::Variable(value) => Ok(value),
            _ => Err(HostError::new("Expected LVar")),
        }
    }
}

fn variable(value: VarRef) -> HostValue {
    HostHandle::new(
        "mindustry.logic.LVar",
        format!("logic:var:{:p}", Rc::as_ptr(&value)),
    )
    .retaining(HostReference::Logic(LogicBinding::Variable(value)))
}

pub(super) fn access(value: LAccess) -> HostValue {
    HostHandle::new(
        "mindustry.logic.LAccess",
        format!("logic:access:{}", value.name()),
    )
    .retaining(HostReference::Logic(LogicBinding::Access(value)))
}

fn entry(entries: &Entries, index: usize) -> HostValue {
    HostHandle::new(
        "mindustry.logic.GlobalVars.VarEntry",
        format!("logic:entry:{:p}:{index}", Rc::as_ptr(entries)),
    )
    .retaining(HostReference::Logic(LogicBinding::Entry(
        entries.clone(),
        index,
    )))
}

fn optional_bool(args: &[HostValue], index: usize, default: bool) -> Result<bool, HostError> {
    match args.get(index) {
        None => Ok(default),
        Some(value) => bool_value(value.clone()),
    }
}

impl GameHost<'_> {
    fn logic_object(&self, value: &HostValue) -> Result<Option<LogicObject>, HostError> {
        Ok(Some(match value {
            HostValue::Null => return Ok(None),
            HostValue::Bool(value) => LogicObject::Boolean(*value),
            HostValue::Number(value) => LogicObject::Data(Rc::new(crate::logic::l_var::LogicData(
                crate::io::type_io::Object::Double(*value),
            ))),
            HostValue::String(value) => LogicObject::string(value),
            HostValue::Utf16(value) => LogicObject::String(value.as_slice().into()),
            HostValue::Object(handle) if handle.key().starts_with("content:") => {
                let (kind, id) = Self::parse_content(handle)?;
                match kind {
                    ContentType::Block => LogicObject::Block(handle.block()?.clone()),
                    ContentType::Item | ContentType::Liquid => {
                        LogicObject::Resource(handle.resource()?.clone())
                    }
                    _ => LogicObject::Content {
                        kind: kind as u8,
                        id,
                    },
                }
            }
            HostValue::Object(handle) => match handle.class() {
                "mindustry.game.Team" => LogicObject::Team(handle.team()?.id),
                "mindustry.gen.Unit" => LogicObject::Unit(handle.unit()?.clone()),
                "mindustry.world.Building" => LogicObject::Building(handle.building()?.clone()),
                "mindustry.logic.LAccess" => match handle.logic()? {
                    LogicBinding::Access(value) => LogicObject::Access(*value),
                    _ => return Err(HostError::new("Expected LAccess")),
                },
                class => {
                    return Err(HostError::new(format!(
                        "Cannot use {class} as a logic value"
                    )));
                }
            },
            _ => return Err(HostError::new("Expected a logic value")),
        }))
    }

    pub(super) fn script_value(&self, object: Option<&LogicObject>) -> Result<HostValue, HostError> {
        use crate::io::type_io::Object;
        Ok(match object {
            None => HostValue::Null,
            Some(LogicObject::String(text)) => HostValue::Utf16(text.to_vec()),
            Some(LogicObject::Boolean(value)) => HostValue::Bool(*value),
            Some(LogicObject::Team(id)) => Self::team_value(*id),
            Some(LogicObject::Unit(unit)) => Self::unit_value(unit),
            Some(LogicObject::Building(building)) => Self::building_value(building),
            Some(LogicObject::Block(block)) => Self::block_value(block),
            Some(LogicObject::Resource(reference)) => Self::resource_value(reference.clone()),
            Some(LogicObject::Content { kind, id }) => {
                self.catalog_value(ContentType::ALL[*kind as usize], *id)
            }
            Some(LogicObject::Access(value)) => access(*value),
            Some(LogicObject::Data(data)) => match &data.0 {
                Object::Integer(value) => HostValue::Number((*value).into()),
                Object::Float(value) => HostValue::Number((*value).into()),
                Object::Double(value) => HostValue::Number(*value),
                Object::Long(value) => HostValue::Number(*value as f64),
                _ => return Err(HostError::new("No script binding for boxed logic data")),
            },
            _ => return Err(HostError::new("No script binding for this logic value")),
        })
    }

    pub(super) fn global_field(&self, name: &str) -> Result<HostValue, HostError> {
        Ok(match name {
            "ctrlProcessor" => HostValue::Number(GlobalVars::CTRL_PROCESSOR.into()),
            "ctrlPlayer" => HostValue::Number(GlobalVars::CTRL_PLAYER.into()),
            "ctrlCommand" => HostValue::Number(GlobalVars::CTRL_COMMAND.into()),
            "lookableContent" => HostValue::Array(
                GlobalVars::LOOKABLE_CONTENT
                    .into_iter()
                    .map(Self::content_type)
                    .collect(),
            ),
            "writableLookableContent" => HostValue::Array(
                GlobalVars::WRITABLE_LOOKABLE_CONTENT
                    .into_iter()
                    .map(Self::content_type)
                    .collect(),
            ),
            _ => return Err(HostError::new(format!("Unknown GlobalVars field '{name}'"))),
        })
    }

    pub(super) fn access_field(name: &str) -> Result<HostValue, HostError> {
        Ok(match name {
            "all" => HostValue::Array(LAccess::ALL.iter().copied().map(access).collect()),
            "senseable" => HostValue::Array(LAccess::senseable(false).map(access).collect()),
            "senseablePrivileged" => {
                HostValue::Array(LAccess::senseable(true).map(access).collect())
            }
            "controls" => HostValue::Array(LAccess::controls().map(access).collect()),
            "settable" => HostValue::Array(LAccess::SETTABLE.iter().copied().map(access).collect()),
            _ => access(
                LAccess::from_name(name)
                    .ok_or_else(|| HostError::new(format!("Unknown LAccess '{name}'")))?,
            ),
        })
    }

    pub(super) fn global_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match (name, args) {
            ("getEntries", []) => {
                let entries = self.logic.world.processors.globals.entries.clone();
                Ok(HostHandle::new(
                    "arc.struct.Seq",
                    format!("logic:entries:{:p}", Rc::as_ptr(&entries)),
                )
                .retaining(HostReference::Logic(LogicBinding::Entries(entries))))
            }
            ("waitVar", []) => Ok(variable(self.logic.world.processors.globals.wait_var())),
            ("lookupContent", [_, HostValue::Number(id)]) => {
                let kind = content_type_arg(args, 0)?;
                let object = self
                    .logic
                    .world
                    .processors
                    .globals
                    .lookup_content(kind as u8, *id as i32);
                self.script_value(object.as_ref())
            }
            ("lookupLogicId", [HostValue::Object(content)]) => {
                let (kind, id) = Self::parse_content(content)?;
                Ok(HostValue::Number(
                    self.logic
                        .world
                        .processors
                        .globals
                        .lookup_logic_id(kind as u8, id)
                        .into(),
                ))
            }
            ("get", [HostValue::String(key)] | [HostValue::String(key), _]) => {
                // The single-argument overload returns the actual variable,
                // including privileged entries. Only get(name, false) hides it.
                let privileged = optional_bool(args, 1, true)?;
                Ok(self
                    .logic
                    .world
                    .processors
                    .globals
                    .get(key, privileged)
                    .map_or(HostValue::Null, variable))
            }
            ("set", [HostValue::String(key), HostValue::Number(value)]) => {
                let globals = &self.logic.world.processors.globals;
                let var = globals
                    .get(key, true)
                    .ok_or_else(|| HostError::new(format!("Unknown variable '{key}'")))?;
                var.borrow_mut().numval = *value;
                Ok(HostValue::Undefined)
            }
            ("putEntryOnly", [HostValue::String(key)]) => {
                self.logic.world.processors.globals.put_entry_only(key);
                Ok(HostValue::Undefined)
            }
            ("put" | "putEntry", [HostValue::String(key), value, ..]) => {
                let value = match value {
                    HostValue::Number(value) => GlobalValue::Number(*value),
                    value => GlobalValue::Object(self.logic_object(value)?),
                };
                let privileged = optional_bool(args, 2, false)?;
                let globals = &mut self.logic.world.processors.globals;
                let var = if name == "putEntry" {
                    globals.put_entry(key, value, privileged)
                } else {
                    globals.put(key, value, privileged, optional_bool(args, 3, true)?)
                };
                Ok(variable(var))
            }
            ("remove", [HostValue::String(key)]) => {
                self.logic.world.processors.globals.remove(key);
                Ok(HostValue::Undefined)
            }
            ("remove", [HostValue::Object(var)]) => {
                self.logic
                    .world
                    .processors
                    .globals
                    .remove_var(var.variable()?);
                Ok(HostValue::Undefined)
            }
            ("__newLVar", _) => {
                let mut var = LVar::new(string_arg(args, 0)?);
                if args.len() >= 2 {
                    var.id = number_arg(args, 1)? as i32;
                }
                var.constant = optional_bool(args, 2, false)?;
                Ok(variable(Rc::new(RefCell::new(var))))
            }
            ("__invalid", [HostValue::Number(number)]) => {
                Ok(HostValue::Bool(LVar::invalid(*number)))
            }
            _ => Err(HostError::new(format!(
                "No matching GlobalVars method '{name}'"
            ))),
        }
    }

    pub(super) fn logic_field(&self, object: &HostHandle, name: &str) -> Result<HostValue, HostError> {
        Ok(match object.logic()? {
            LogicBinding::Access(value) => match name {
                "isObj" => HostValue::Bool(value.is_object()),
                "privileged" => HostValue::Bool(value.privileged()),
                "params" => HostValue::Array(
                    value
                        .params()
                        .iter()
                        .map(|name| HostValue::String((*name).into()))
                        .collect(),
                ),
                _ => return Err(HostError::new(format!("Unknown LAccess field '{name}'"))),
            },
            LogicBinding::Variable(var) => {
                let var = var.borrow();
                match name {
                    "name" => HostValue::String(var.name.clone()),
                    "id" => HostValue::Number(var.id.into()),
                    "isobj" => HostValue::Bool(var.isobj),
                    "constant" => HostValue::Bool(var.constant),
                    "objval" => self.script_value(var.objval.as_ref())?,
                    "numval" => HostValue::Number(var.numval),
                    "syncTime" => HostValue::Number(var.sync_time as f64),
                    _ => return Err(HostError::new(format!("Unknown LVar field '{name}'"))),
                }
            }
            LogicBinding::Entries(entries) if name == "size" => {
                HostValue::Number(entries.borrow().len() as f64)
            }
            LogicBinding::Entries(_) => {
                return Err(HostError::new(format!("Unknown Seq field '{name}'")));
            }
            LogicBinding::Entry(entries, index) => {
                let entry = &entries.borrow()[*index];
                match name {
                    "name" => HostValue::String(entry.name.clone()),
                    "description" => HostValue::String(entry.description.clone()),
                    "icon" => HostValue::String(entry.icon.clone()),
                    "privileged" => HostValue::Bool(entry.privileged),
                    _ => return Err(HostError::new(format!("Unknown VarEntry field '{name}'"))),
                }
            }
        })
    }

    pub(super) fn set_logic_field(
        &self,
        object: &HostHandle,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        match object.logic()? {
            LogicBinding::Variable(var) => {
                let mut var = var.borrow_mut();
                match name {
                    "id" => var.id = number_value(value)? as i32,
                    "isobj" => var.isobj = bool_value(value)?,
                    "constant" => var.constant = bool_value(value)?,
                    "objval" => var.objval = self.logic_object(&value)?,
                    "numval" => var.numval = number_value(value)?,
                    "syncTime" => var.sync_time = number_value(value)? as i64,
                    _ => return Err(HostError::new(format!("Cannot write LVar field '{name}'"))),
                }
            }
            LogicBinding::Entry(entries, index) => {
                let entry = &mut entries.borrow_mut()[*index];
                match name {
                    "name" => entry.name = string_value(value)?,
                    "description" => entry.description = string_value(value)?,
                    "icon" => entry.icon = string_value(value)?,
                    "privileged" => entry.privileged = bool_value(value)?,
                    _ => {
                        return Err(HostError::new(format!(
                            "Cannot write VarEntry field '{name}'"
                        )));
                    }
                }
            }
            _ => return Err(HostError::new(format!("Cannot write logic field '{name}'"))),
        }
        Ok(())
    }

    pub(super) fn logic_method(
        &self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match object.logic()? {
            LogicBinding::Access(value) => match name {
                "name" | "toString" => Ok(HostValue::String(value.name().into())),
                "ordinal" => Ok(HostValue::Number((*value as u8).into())),
                _ => Err(HostError::new(format!("Unknown LAccess method '{name}'"))),
            },
            LogicBinding::Entries(entries) => {
                let len = entries.borrow().len();
                let index = match name {
                    "isEmpty" => return Ok(HostValue::Bool(len == 0)),
                    "any" => return Ok(HostValue::Bool(len > 0)),
                    "toArray" => {
                        return Ok(HostValue::Array(
                            (0..len).map(|i| entry(entries, i)).collect(),
                        ));
                    }
                    "get" => number_arg(args, 0)? as i32,
                    "first" => 0,
                    "peek" => len as i32 - 1,
                    _ => return Err(HostError::new(format!("Unknown Seq method '{name}'"))),
                };
                if index < 0 || index as usize >= len {
                    return Err(HostError::new(format!("Seq index {index} out of bounds")));
                }
                Ok(entry(entries, index as usize))
            }
            LogicBinding::Variable(var) => {
                match (name, args) {
                    ("building", []) => {
                        return Ok(var
                            .borrow()
                            .building()
                            .as_ref()
                            .map_or(HostValue::Null, Self::building_value));
                    }
                    ("obj", []) => return self.script_value(var.borrow().obj()),
                    ("team", []) => {
                        return Ok(var
                            .borrow()
                            .team()
                            .map_or(HostValue::Null, Self::team_value));
                    }
                    ("bool", []) => return Ok(HostValue::Bool(var.borrow().bool())),
                    ("num", []) => return Ok(HostValue::Number(var.borrow().num())),
                    ("numOrNan", []) => return Ok(HostValue::Number(var.borrow().num_or_nan())),
                    ("numf", []) => return Ok(HostValue::Number(var.borrow().numf().into())),
                    ("numfWorld", []) => {
                        return Ok(HostValue::Number(var.borrow().numf_world().into()));
                    }
                    ("numfOrNan", []) => {
                        return Ok(HostValue::Number(var.borrow().numf_or_nan().into()));
                    }
                    ("numi", []) => return Ok(HostValue::Number(var.borrow().numi().into())),
                    ("__numberText", []) => {
                        return Ok(HostValue::String(
                            crate::logic::logic_op::java_double_string(var.borrow().numval),
                        ));
                    }
                    ("setbool", [HostValue::Bool(value)]) => var.borrow_mut().setbool(*value),
                    ("setnum", [HostValue::Number(value)]) => var.borrow_mut().setnum(*value),
                    ("setobj", [value]) => var.borrow_mut().setobj(self.logic_object(value)?),
                    ("setconst", [value]) => var.borrow_mut().setconst(self.logic_object(value)?),
                    ("setlink", [value]) => var.borrow_mut().setlink(self.logic_object(value)?),
                    ("set", [HostValue::Object(other)]) => {
                        let other = other.variable()?.borrow().clone();
                        var.borrow_mut().set(&other);
                    }
                    _ => return Err(HostError::new(format!("No matching LVar method '{name}'"))),
                }
                Ok(HostValue::Undefined)
            }
            LogicBinding::Entry(_, _) => {
                Err(HostError::new(format!("Unknown VarEntry method '{name}'")))
            }
        }
    }
}
