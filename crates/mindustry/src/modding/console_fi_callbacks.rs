// Source: Arc/arc-core/src/arc/files/Fi.java (walk/findAll/list callbacks)
//! Synchronous file callbacks run in the caller's current application runtime.
//! The native Fi implementation owns traversal and listing order; JS only
//! supplies the original visitor or predicate through its existing realm.
use super::{
    console_event_host::ScriptEventRegistry,
    console_fi_collections::FiCollection,
    console_host::{HostObject, error, number, object},
    script_host::{HostError, HostRuntime, HostValue},
};
use crate::arc::files::Fi;
use std::io;

pub(super) const METHODS: &[&str] = &[
    "__walk", "__findAll", "__listFileFilter", "__listFilenameFilter",
];

fn file_value(file: &Fi) -> HostValue {
    object(HostObject::Fi(file.clone()))
}

fn array(files: Vec<Fi>) -> HostValue {
    HostValue::Array(files.into_iter().map(|file| object(HostObject::Fi(file))).collect())
}

/// Only a temporary callback lease and owned file handles cross callback entry.
/// No world, collection, or script registry borrow is held while JS executes.
pub(super) fn call(
    file: &Fi,
    events: &ScriptEventRegistry,
    name: &str,
    args: &[HostValue],
    runtime: &mut dyn HostRuntime,
) -> Result<HostValue, HostError> {
    let [callback] = args else {
        return Err(error(format!("Fi.{name} expects one callback token")));
    };
    let lease = events.callback_lease(number(callback)? as u64);
    let result = match name {
        "__walk" => file.walk(|file| {
            lease.dispatch(file_value(file), runtime).map_err(io::Error::other)
        }).map(|()| HostValue::Undefined),
        "__findAll" => file.find_all_matching(|file| {
            lease.dispatch_bool(file_value(file), runtime).map_err(io::Error::other)
        }).map(|files| object(HostObject::FiCollection(FiCollection::from_files(files)))),
        "__listFileFilter" => file.list_matching(|path| {
            let file = object(HostObject::FiCollection(FiCollection::from_path(path)));
            lease.dispatch_bool(file, runtime).map_err(io::Error::other)
        }).map(array),
        "__listFilenameFilter" => {
            // java.io.FilenameFilter receives the same parent File allocation
            // across calls on this same Fi, and for every relative name here.
            let mut parent = None;
            file.list_name_matching(|_, name| {
                let parent = parent.get_or_insert_with(|| FiCollection::from_fi(file)).clone();
                let arguments = HostValue::Array(vec![
                    object(HostObject::FiCollection(parent)),
                    HostValue::String(name.to_owned()),
                ]);
                lease.dispatch_bool(arguments, runtime).map_err(io::Error::other)
            }).map(array)
        }
        _ => return Err(error(format!("Fi has no callback method '{name}'"))),
    };
    // ScriptEngine has already preserved an original JS exception in the
    // active native exception frame; this error exits the native operation.
    result.map_err(|failure| error(failure.to_string()))
}
