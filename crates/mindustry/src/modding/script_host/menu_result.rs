// Source: core/src/mindustry/ui/builder/MenuResult.java
// Source: arc-core/src/arc/struct/ObjectMap.java
use super::{HostError, HostHandle, HostReference, HostValue, number_value, string_arg};
use crate::ui::menu_builder::{MenuResult, MenuValue};
use std::{cell::RefCell, rc::Rc};

type SharedResult = Rc<RefCell<MenuResult>>;

pub(super) fn result_handle(result: &SharedResult) -> HostValue {
    HostHandle::new(
        "mindustry.ui.builder.MenuResult",
        format!("menu-result:{:p}", Rc::as_ptr(result)),
    )
    .retaining(HostReference::MenuResult(result.clone()))
}

pub(super) fn get(
    result: &SharedResult,
    class: &str,
    name: &str,
) -> Result<HostValue, HostError> {
    if class == "arc.struct.ObjectMap" {
        return match name {
            "size" => Ok(HostValue::Number(result.borrow().values.size as f64)),
            _ => Err(HostError::new(format!("Unknown ObjectMap field '{name}'"))),
        };
    }
    Ok(match name {
        "token" => HostValue::Number(result.borrow().token as f64),
        "result" => result.borrow().result.clone().map_or(HostValue::Null, HostValue::String),
        "values" => HostHandle::new(
            "arc.struct.ObjectMap",
            format!("menu-values:{:p}", Rc::as_ptr(result)),
        )
        .retaining(HostReference::MenuResult(result.clone())),
        "maxResultLen" => HostValue::Number(MenuResult::MAX_RESULT_LEN as f64),
        "maxValueLen" => HostValue::Number(MenuResult::MAX_VALUE_LEN as f64),
        "maxTotalStringLen" => HostValue::Number(MenuResult::MAX_TOTAL_STRING_LEN as f64),
        "maxTotalValues" => HostValue::Number(MenuResult::MAX_TOTAL_VALUES as f64),
        _ => return Err(HostError::new(format!("Unknown MenuResult field '{name}'"))),
    })
}

pub(super) fn set(
    result: &SharedResult,
    name: &str,
    value: HostValue,
) -> Result<(), HostError> {
    match (name, value) {
        ("token", value) => result.borrow_mut().token = number_value(value)? as i64,
        ("result", HostValue::String(value)) => result.borrow_mut().result = Some(value),
        ("result", HostValue::Null) => result.borrow_mut().result = None,
        _ => return Err(HostError::new(format!("Invalid MenuResult assignment to '{name}'"))),
    }
    Ok(())
}

pub(super) fn call(
    result: &SharedResult,
    class: &str,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    if class == "arc.struct.ObjectMap" {
        return values_method(&mut result.borrow_mut(), name, args);
    }
    let result = result.borrow();
    Ok(match (name, args) {
        ("wasCancelled", []) => HostValue::Bool(result.was_cancelled()),
        ("is", [HostValue::Null]) => HostValue::Bool(result.is(None)),
        ("is", [HostValue::String(value)]) => HostValue::Bool(result.is(Some(value))),
        ("getString", [HostValue::String(id)])
        | ("getString", [HostValue::String(id), HostValue::Null | HostValue::String(_)]) => {
            match result.get_string(id) {
                Some(value) => HostValue::String(value.to_owned()),
                None => args.get(1).cloned().unwrap_or(HostValue::Null),
            }
        }
        ("getFloat", [HostValue::String(id)]) => HostValue::Number(result.get_float(id, 0.0) as f64),
        ("getFloat", [HostValue::String(id), HostValue::Number(default)]) => {
            HostValue::Number(result.get_float(id, *default as f32) as f64)
        }
        ("getBool", [HostValue::String(id)]) => HostValue::Bool(result.get_bool(id, false)),
        ("getBool", [HostValue::String(id), HostValue::Bool(default)]) => {
            HostValue::Bool(result.get_bool(id, *default))
        }
        ("toString", []) => HostValue::String(result.to_string()),
        _ => return Err(HostError::new(format!("Invalid MenuResult call '{name}'"))),
    })
}

fn to_host(value: Option<&MenuValue>) -> HostValue {
    match value {
        Some(MenuValue::Float(number)) => HostValue::Number(*number as f64),
        Some(MenuValue::Bool(value)) => HostValue::Bool(*value),
        Some(MenuValue::String(text)) => HostValue::String(text.clone()),
        None => HostValue::Null,
    }
}

fn from_host(value: &HostValue) -> Result<Option<MenuValue>, HostError> {
    Ok(match value {
        HostValue::Number(number) => Some(MenuValue::Float(*number as f32)),
        HostValue::Bool(value) => Some(MenuValue::Bool(*value)),
        HostValue::String(text) => Some(MenuValue::String(text.clone())),
        HostValue::Null => None,
        _ => return Err(HostError::new("Invalid MenuResult value")),
    })
}

fn values_method(
    result: &mut MenuResult,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    let values = &mut result.values;
    Ok(match (name, args) {
        ("get", [HostValue::String(key)]) => to_host(values.get(key)),
        ("get", [HostValue::Null, default]) => default.clone(),
        ("get", [HostValue::String(key), default]) => {
            if values.contains_key(key) { to_host(values.get(key)) } else { default.clone() }
        }
        ("put", [_, value]) => {
            let old = values.put_nullable(string_arg(args, 0)?.to_owned(), from_host(value)?);
            to_host(old.as_ref())
        }
        ("putMissing", [_, value]) => {
            to_host(values.put_missing_nullable(string_arg(args, 0)?.to_owned(), from_host(value)?))
        }
        ("remove", [HostValue::String(key)]) => to_host(values.remove(key).as_ref()),
        ("containsKey", [HostValue::String(key)]) => HostValue::Bool(values.contains_key(key)),
        ("containsValue", [value]) => HostValue::Bool(values.contains_value(from_host(value)?.as_ref())),
        ("isEmpty", []) => HostValue::Bool(values.is_empty()),
        ("notEmpty", []) => HostValue::Bool(values.not_empty()),
        ("clear", []) => {
            values.clear();
            HostValue::Undefined
        }
        ("clear", [HostValue::Number(capacity)]) => {
            values.clear_with_capacity(*capacity as i32);
            HostValue::Undefined
        }
        ("toString", []) => HostValue::String(values.to_string()),
        ("toString", [HostValue::String(separator)]) => {
            HostValue::String(values.to_string_with_separator(separator))
        }
        ("toString", [HostValue::String(separator), HostValue::Bool(braces)]) => {
            HostValue::String(values.to_string_with_braces(separator, *braces))
        }
        ("__entries", []) => HostValue::Array(
            values.iter().map(|(key, value)| {
                HostValue::Array(vec![HostValue::String(key.clone()), to_host(value)])
            }).collect(),
        ),
        _ => return Err(HostError::new(format!("Invalid ObjectMap call '{name}'"))),
    })
}
