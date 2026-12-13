// Source: core/src/mindustry/logic/GlobalVars.java
// Source: core/src/mindustry/logic/LVar.java
//! Global variables are resolved in the current runtime; LVars retain their actual Rc.
use super::{
    console_global_entries::EntryObject,
    console_host::{CanonicalRuntime, HostObject, boolean, error, number, object, string},
    script_host::{HostError, HostRuntime, HostValue},
};
use crate::{
    arc::util::floating_decimal::double_to_java_string,
    ctype::{ContentKey, ContentType, ContentValue},
    io::type_io::Object,
    logic::{LAccess, LVar, LogicObject, VarRef, l_var::LogicData},
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug)]
pub enum GlobalObject {
    GlobalsClass,
    Globals,
    VarClass,
    Var(VarRef),
    Access(LAccess),
}

impl GlobalObject {
    pub(super) fn identity_key(&self) -> String {
        match self {
            Self::GlobalsClass => "globalvars-class".into(),
            Self::Globals => "globalvars".into(),
            Self::VarClass => "lvar-class".into(),
            Self::Var(value) => format!("lvar:{}", Rc::as_ptr(value) as usize),
            Self::Access(value) => format!("laccess:{}", *value as u8),
        }
    }

    pub(super) fn class_name(&self) -> &'static str {
        match self {
            Self::GlobalsClass | Self::Globals => "mindustry.logic.GlobalVars",
            Self::VarClass | Self::Var(_) => "mindustry.logic.LVar",
            Self::Access(_) => "mindustry.logic.LAccess",
        }
    }

    pub(super) fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::GlobalsClass | Self::Globals => &["ctrlProcessor", "ctrlPlayer", "ctrlCommand", "VarEntry"],
            Self::Var(_) => &["name", "id", "isobj", "constant", "objval", "numval", "syncTime"],
            // LAccess's mutable public fields are a separate content-binding scope.
            Self::VarClass | Self::Access(_) => &[],
        }
    }

    pub(super) fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::GlobalsClass => &[],
            Self::Globals => &[
                "get", "getEntries", "waitVar", "set", "put", "putEntry", "putEntryOnly",
                "remove", "lookupContent", "lookupLogicId",
            ],
            Self::VarClass => &["<init>", "invalid"],
            Self::Var(_) => &[
                "building", "obj", "team", "bool", "num", "numOrNan", "numf", "numfWorld",
                "numfOrNan", "numi", "setbool", "setnum", "setobj", "setconst", "setlink",
                "set", "toString",
            ],
            Self::Access(_) => &["name", "ordinal", "toString"],
        }
    }

    pub(super) fn get(
        &self,
        _runtime: &mut CanonicalRuntime<'_>,
        name: &str,
    ) -> Result<HostValue, HostError> {
        match self {
            Self::GlobalsClass | Self::Globals => if name == "VarEntry" {
                Ok(object(HostObject::LogicEntries(EntryObject::EntryClass)))
            } else { Ok(HostValue::Number(match name {
                "ctrlProcessor" => crate::logic::GlobalVars::CTRL_PROCESSOR as f64,
                "ctrlPlayer" => crate::logic::GlobalVars::CTRL_PLAYER as f64,
                "ctrlCommand" => crate::logic::GlobalVars::CTRL_COMMAND as f64,
                _ => return Err(self.missing(name)),
            })) },
            Self::Var(reference) => {
                let value = reference.borrow();
                Ok(match name {
                    "name" => HostValue::String(value.name.clone()),
                    "id" => HostValue::Number(value.id as f64),
                    "isobj" => HostValue::Bool(value.isobj),
                    "constant" => HostValue::Bool(value.constant),
                    "objval" => from_logic(value.objval.as_ref())?,
                    "numval" => HostValue::Number(value.numval),
                    "syncTime" => HostValue::Number(value.sync_time as f64),
                    _ => return Err(self.missing(name)),
                })
            }
            _ => Err(self.missing(name)),
        }
    }

    pub(super) fn set(
        &self,
        _runtime: &mut CanonicalRuntime<'_>,
        name: &str,
        next: HostValue,
    ) -> Result<(), HostError> {
        let Self::Var(reference) = self else { return Err(self.missing(name)); };
        let mut value = reference.borrow_mut();
        match name {
            // The source field name is final; direct writes to the remaining
            // public fields do not obey setnum/setobj's constant policy.
            "id" => value.id = number(&next)? as i32,
            "isobj" => value.isobj = boolean(&next)?,
            "constant" => value.constant = boolean(&next)?,
            "objval" => value.objval = to_logic(&next)?,
            "numval" => value.numval = number(&next)?,
            "syncTime" => value.sync_time = number(&next)? as i64,
            _ => return Err(self.missing(name)),
        }
        Ok(())
    }

    pub(super) fn call(
        &self,
        runtime: &mut CanonicalRuntime<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match self {
            Self::GlobalsClass => Err(overload(self.class_name(), name, args.len())),
            Self::Globals => globals_call(runtime, name, args),
            Self::VarClass => match (name, args) {
                ("invalid", [value]) => Ok(HostValue::Bool(LVar::invalid(number(value)?))),
                ("<init>", [name]) => Ok(var_object(Rc::new(RefCell::new(LVar::new(string(name)?))))),
                ("<init>", [name, id]) | ("<init>", [name, id, _]) => {
                    let mut var = LVar::new(string(name)?);
                    var.id = number(id)? as i32;
                    if args.len() == 3 { var.constant = boolean(&args[2])?; }
                    Ok(var_object(Rc::new(RefCell::new(var))))
                }
                _ => Err(overload(self.class_name(), name, args.len())),
            },
            Self::Access(value) => match (name, args) {
                ("name" | "toString", []) => Ok(HostValue::String(value.name().into())),
                ("ordinal", []) => Ok(HostValue::Number(*value as u8 as f64)),
                _ => Err(overload(self.class_name(), name, args.len())),
            },
            Self::Var(reference) => var_call(runtime, reference, name, args),
        }
    }

    fn missing(&self, name: &str) -> HostError {
        error(format!("{} has no writable or readable field '{name}'", self.class_name()))
    }

    pub(super) fn display_string(&self, runtime: &mut CanonicalRuntime<'_>) -> Result<String, HostError> {
        Ok(match self {
            Self::GlobalsClass | Self::VarClass => format!("class {}", self.class_name()),
            Self::Globals => format!("{}@{:x}", self.class_name(),
                &runtime.logic.world.processors.globals as *const crate::logic::GlobalVars as usize as u32),
            Self::Access(value) => value.name().into(),
            Self::Var(reference) => {
                let value = reference.borrow().clone();
                let rendered = if value.isobj { object_string(runtime, value.objval.as_ref())? }
                    else { double_to_java_string(value.numval) };
                format!("{}: {}{}", value.name, rendered, if value.constant { " [const]" } else { "" })
            }
        })
    }
}

fn var_object(reference: VarRef) -> HostValue {
    object(HostObject::LogicGlobals(GlobalObject::Var(reference)))
}

fn globals_call(
    runtime: &mut CanonicalRuntime<'_>,
    method: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    let globals = &mut runtime.logic.world.processors.globals;
    Ok(match (method, args) {
        ("get", [name]) => globals.vars.get(string(name)?).cloned().map_or(HostValue::Null, var_object),
        ("get", [name, privileged]) => globals.get(string(name)?, boolean(privileged)?)
            .map_or(HostValue::Null, var_object),
        ("waitVar", []) => var_object(globals.wait_var()),
        ("getEntries", []) => object(HostObject::LogicEntries(EntryObject::Entries(globals.get_entries()))),
        ("set", [name, next]) => {
            let var = globals.get(string(name)?, true)
                .ok_or_else(|| error("NullPointerException: GlobalVars.set variable"))?;
            var.borrow_mut().numval = number(next)?;
            HostValue::Undefined
        }
        ("put" | "putEntry", [name, next])
        | ("put" | "putEntry", [name, next, _])
        | ("put", [name, next, _, _]) => {
            let name = string(name)?;
            let privileged = if args.len() >= 3 { boolean(&args[2])? } else { false };
            let hidden = if args.len() == 4 { boolean(&args[3])? } else { method == "put" };
            if let Some(existing) = globals.vars.get(name) {
                return Ok(var_object(existing.clone()));
            }
            let reference = match next {
                HostValue::Number(value) => globals.put_number_visible(name, *value, privileged, hidden),
                value => globals.put_object_visible(name, to_logic(value)?, privileged, hidden),
            };
            var_object(reference)
        }
        ("putEntryOnly", [name]) => {
            globals.put_entry_only(string(name)?);
            HostValue::Undefined
        }
        ("remove", [HostValue::String(name)]) => {
            globals.vars.remove(name);
            HostValue::Undefined
        }
        ("remove", [HostValue::Object(HostObject::LogicGlobals(GlobalObject::Var(reference)))]) => {
            let name = reference.borrow().name.clone();
            if globals.vars.get(&name).is_some_and(|current| Rc::ptr_eq(current, reference)) {
                globals.vars.remove(&name);
            }
            HostValue::Undefined
        }
        ("lookupContent", [HostValue::Object(HostObject::ContentType(kind)), id]) => {
            from_logic(globals.lookup_content(*kind as u8, number(id)? as i32).as_ref())?
        }
        ("lookupLogicId", [HostValue::Object(HostObject::Content(content))]) => {
            let key = content.public_key();
            HostValue::Number(globals.lookup_logic_id(key.content_type as u8, key.id) as f64)
        }
        _ => return Err(overload("GlobalVars", method, args.len())),
    })
}

fn var_call(
    runtime: &mut CanonicalRuntime<'_>,
    reference: &VarRef,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    Ok(match (name, args) {
        ("building", []) => reference.borrow().building()
            .map_or(HostValue::Null, |value| object(HostObject::Building(value))),
        ("obj", []) => from_logic(reference.borrow().obj())?,
        ("team", []) => reference.borrow().team()
            .map_or(HostValue::Null, |value| object(HostObject::Team(value))),
        ("bool", []) => HostValue::Bool(reference.borrow().bool()),
        ("num", []) => HostValue::Number(reference.borrow().num()),
        ("numOrNan", []) => HostValue::Number(reference.borrow().num_or_nan()),
        ("numf", []) => HostValue::Number(reference.borrow().numf() as f64),
        ("numfWorld", []) => HostValue::Number(reference.borrow().numf_world() as f64),
        ("numfOrNan", []) => HostValue::Number(reference.borrow().numf_or_nan() as f64),
        ("numi", []) => HostValue::Number(reference.borrow().numi() as f64),
        ("setbool", [value]) => { reference.borrow_mut().setbool(boolean(value)?); HostValue::Undefined }
        ("setnum", [value]) => { reference.borrow_mut().setnum(number(value)?); HostValue::Undefined }
        ("setobj", [value]) => { reference.borrow_mut().setobj(to_logic(value)?); HostValue::Undefined }
        ("setconst", [value]) => { reference.borrow_mut().setconst(to_logic(value)?); HostValue::Undefined }
        ("setlink", [value]) => { reference.borrow_mut().setlink(to_logic(value)?); HostValue::Undefined }
        ("set", [HostValue::Object(HostObject::LogicGlobals(GlobalObject::Var(other)))]) => {
            // No borrow survives taking the destination, including x.set(x).
            let other = other.borrow().clone();
            reference.borrow_mut().set(&other);
            HostValue::Undefined
        }
        ("toString", []) => {
            HostValue::String(GlobalObject::Var(reference.clone()).display_string(runtime)?)
        }
        _ => return Err(overload("LVar", name, args.len())),
    })
}

fn to_logic(value: &HostValue) -> Result<Option<LogicObject>, HostError> {
    Ok(Some(match value {
        HostValue::Null => return Ok(None),
        HostValue::String(value) => LogicObject::string(value),
        HostValue::Bool(value) => LogicObject::Boolean(*value),
        HostValue::Number(value) => LogicObject::Data(Rc::new(LogicData(Object::Double(*value)))),
        HostValue::Object(HostObject::Unit(value)) => LogicObject::Unit(value.clone()),
        HostValue::Object(HostObject::Building(value)) => LogicObject::Building(value.clone()),
        HostValue::Object(HostObject::Bullet(value)) => LogicObject::Bullet(value.clone()),
        HostValue::Object(HostObject::Team(value)) => LogicObject::Team(*value),
        HostValue::Object(HostObject::LogicGlobals(GlobalObject::Access(value))) => LogicObject::Access(*value),
        HostValue::Object(HostObject::Content(value)) => match value {
            ContentValue::Item(value) => LogicObject::Item(value.clone()),
            ContentValue::Liquid(value) => LogicObject::Liquid(value.clone()),
            ContentValue::Status(value) => LogicObject::Status(value.clone()),
            ContentValue::Block(value) => LogicObject::Block(value.clone()),
            ContentValue::Unit(value) => LogicObject::UnitType(value.clone()),
            ContentValue::Weather(value) => LogicObject::Weather(value.clone()),
            ContentValue::TeamEntry(value) => LogicObject::TeamEntry(value.clone()),
            ContentValue::Other(key) => LogicObject::Content { kind: key.content_type as u8, id: key.id },
        },
        _ => return Err(error("Logic object binding supports scalars, content, entities, teams and LAccess")),
    }))
}

fn from_logic(value: Option<&LogicObject>) -> Result<HostValue, HostError> {
    let Some(value) = value else { return Ok(HostValue::Null); };
    Ok(match value {
        LogicObject::String(value) => HostValue::String(String::from_utf16_lossy(value)),
        LogicObject::Boolean(value) => HostValue::Bool(*value),
        LogicObject::Unit(value) => object(HostObject::Unit(value.clone())),
        LogicObject::Building(value) => object(HostObject::Building(value.clone())),
        LogicObject::Bullet(value) => object(HostObject::Bullet(value.clone())),
        LogicObject::Team(value) => object(HostObject::Team(*value)),
        LogicObject::Access(value) => object(HostObject::LogicGlobals(GlobalObject::Access(*value))),
        LogicObject::Item(value) => object(HostObject::Content(ContentValue::Item(value.clone()))),
        LogicObject::Liquid(value) => object(HostObject::Content(ContentValue::Liquid(value.clone()))),
        LogicObject::Status(value) => object(HostObject::Content(ContentValue::Status(value.clone()))),
        LogicObject::Block(value) => object(HostObject::Content(ContentValue::Block(value.clone()))),
        LogicObject::UnitType(value) => object(HostObject::Content(ContentValue::Unit(value.clone()))),
        LogicObject::Weather(value) => object(HostObject::Content(ContentValue::Weather(value.clone()))),
        LogicObject::TeamEntry(value) => object(HostObject::Content(ContentValue::TeamEntry(value.clone()))),
        LogicObject::Content { kind, id } => object(HostObject::Content(ContentValue::Other(ContentKey {
            content_type: ContentType::ALL[*kind as usize], id: *id,
        }))),
        LogicObject::Data(value) => match &value.0 {
            Object::Integer(value) => HostValue::Number(*value as f64),
            Object::Long(value) => HostValue::Number(*value as f64),
            Object::Float(value) => HostValue::Number(*value as f64),
            Object::Double(value) => HostValue::Number(*value),
            _ => return Err(error("Composite boxed logic data has no script binding")),
        },
        LogicObject::Sequence(_) | LogicObject::Array(_) => return Err(error("Logic sequence/array has no retained script binding")),
    })
}

fn object_string(runtime: &mut CanonicalRuntime<'_>, value: Option<&LogicObject>) -> Result<String, HostError> {
    Ok(match from_logic(value)? {
        HostValue::Null => "null".into(),
        HostValue::String(value) => value,
        HostValue::Bool(value) => value.to_string(),
        HostValue::Number(value) => double_to_java_string(value),
        HostValue::Object(value) => match runtime.call(&value, "toString", &[])? {
            HostValue::String(value) => value,
            _ => unreachable!(),
        },
        _ => unreachable!(),
    })
}

fn overload(class: &str, name: &str, count: usize) -> HostError {
    error(format!("No {class}.{name} overload for {count} arguments"))
}
