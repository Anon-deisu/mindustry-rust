// Source: Arc/arc-core/src/arc/files/Fi.java
// Source: Arc/arc-core/src/arc/Files.java
//! File receivers retain the original Fi allocation, not a path-string proxy.
use super::{
    console_host::{HostObject, error, number, object, string},
    script_host::{HostError, HostValue},
};
use crate::arc::files::{Fi, FileType};

pub(super) const FILE_TYPE_FIELDS: &[&str] = &[
    "classpath", "internal", "external", "absolute", "local",
];
const FILE_TYPES: [FileType; 5] = [
    FileType::Classpath, FileType::Internal, FileType::External,
    FileType::Absolute, FileType::Local,
];
pub(super) const FI_METHODS: &[&str] = &[
    "path", "name", "extension", "extEquals", "nameWithoutExtension",
    "pathWithoutExtension", "absolutePath", "type", "child", "parent", "sibling",
    "exists", "isDirectory", "length", "lastModified", "readBytes", "readString",
    "writeBytes", "writeString", "mkdirs", "delete", "list", "copyTo", "moveTo",
    "equals", "compareTo", "toString",
    "walk", "findAll", "seq", "copyFilesTo",
    "__walk", "__findAll", "__listFileFilter", "__listFilenameFilter",
];

fn arity(args: &[HostValue], expected: usize) -> Result<(), HostError> {
    if args.len() == expected { Ok(()) }
    else { Err(error(format!("Expected {expected} arguments, got {}", args.len()))) }
}
fn file(value: &HostValue) -> Result<&Fi, HostError> {
    match value {
        HostValue::Object(HostObject::Fi(value)) => Ok(value),
        _ => Err(error("Expected Fi")),
    }
}
fn boolean(value: &HostValue) -> Result<bool, HostError> {
    match value {
        HostValue::Bool(value) => Ok(*value),
        _ => Err(error("Expected boolean")),
    }
}
fn io<T>(result: std::io::Result<T>) -> Result<T, HostError> {
    result.map_err(|cause| error(cause.to_string()))
}
fn handle(value: Fi) -> HostValue { object(HostObject::Fi(value)) }

pub(super) fn type_field(name: &str) -> Result<HostValue, HostError> {
    let value = FILE_TYPES.into_iter().find(|value| value.as_str() == name)
        .ok_or_else(|| error(format!("FileType has no constant '{name}'")))?;
    Ok(object(HostObject::FileType(value)))
}

pub(super) fn call(
    receiver: &HostObject, name: &str, args: &[HostValue],
) -> Result<HostValue, HostError> {
    Ok(match receiver {
        HostObject::FiClass => {
            arity(args, 1)?;
            match name {
                "<init>" | "get" => handle(Fi::new(string(&args[0])?)),
                _ => return Err(error(format!("Fi has no class method '{name}'"))),
            }
        }
        HostObject::FileTypeClass => match name {
            "values" => {
                arity(args, 0)?;
                HostValue::Array(FILE_TYPES.into_iter().map(|value| object(HostObject::FileType(value))).collect())
            }
            "valueOf" => { arity(args, 1)?; type_field(string(&args[0])?)? }
            _ => return Err(error(format!("FileType has no class method '{name}'"))),
        },
        HostObject::FileType(value) => {
            arity(args, 0)?;
            match name {
                "name" | "toString" => HostValue::String(value.as_str().into()),
                "ordinal" => HostValue::Number(value.ordinal() as f64),
                _ => return Err(error(format!("FileType has no method '{name}'"))),
            }
        }
        HostObject::Fi(value) => match name {
            "path" | "toString" => { arity(args, 0)?; HostValue::String(value.path_string()) }
            "name" => { arity(args, 0)?; HostValue::String(value.name()) }
            "extension" => { arity(args, 0)?; HostValue::String(value.extension()) }
            "extEquals" => { arity(args, 1)?; HostValue::Bool(value.ext_equals(string(&args[0])?)) }
            "nameWithoutExtension" => { arity(args, 0)?; HostValue::String(value.name_without_extension()) }
            "pathWithoutExtension" => { arity(args, 0)?; HostValue::String(value.path_without_extension()) }
            "absolutePath" => { arity(args, 0)?; HostValue::String(io(value.absolute_path())?) }
            "type" => { arity(args, 0)?; object(HostObject::FileType(value.file_type())) }
            "child" => { arity(args, 1)?; handle(value.child(string(&args[0])?)) }
            "parent" => { arity(args, 0)?; handle(value.parent()) }
            "sibling" => { arity(args, 1)?; handle(io(value.sibling(string(&args[0])?))?) }
            "exists" => { arity(args, 0)?; HostValue::Bool(io(value.exists())?) }
            "isDirectory" => { arity(args, 0)?; HostValue::Bool(io(value.is_directory())?) }
            "length" => { arity(args, 0)?; HostValue::Number(io(value.length())? as f64) }
            "lastModified" => { arity(args, 0)?; HostValue::Number(io(value.last_modified())? as f64) }
            "readBytes" => {
                arity(args, 0)?;
                HostValue::Array(io(value.read_bytes())?.into_iter()
                    .map(|byte| HostValue::Number((byte as i8) as f64)).collect())
            }
            "readString" => { arity(args, 0)?; HostValue::String(io(value.read_string())?) }
            "writeBytes" => {
                arity(args, 2)?;
                let HostValue::Array(values) = &args[0] else { return Err(error("Expected byte array")); };
                let bytes: Vec<u8> = values.iter().map(|value| number(value).map(|value| value as i32 as u8))
                    .collect::<Result<_, _>>()?;
                io(value.write_bytes(&bytes, boolean(&args[1])?))?;
                HostValue::Undefined
            }
            "writeString" => {
                arity(args, 2)?;
                io(value.write_string(string(&args[0])?, boolean(&args[1])?))?;
                HostValue::Undefined
            }
            "mkdirs" => { arity(args, 0)?; HostValue::Bool(io(value.mkdirs())?) }
            "delete" => { arity(args, 0)?; HostValue::Bool(io(value.delete())?) }
            "list" => {
                let files = match args {
                    [] => io(value.list())?,
                    [suffix] => io(value.list_suffix(string(suffix)?))?,
                    _ => return Err(error("Fi.list expects no arguments, a suffix or a filter")),
                };
                HostValue::Array(files.into_iter().map(handle).collect())
            }
            "findAll" | "seq" => {
                arity(args, 0)?;
                let files = io(if name == "seq" { value.seq() } else { value.find_all() })?;
                object(HostObject::FiCollection(
                    super::console_fi_collections::FiCollection::from_files(files),
                ))
            }
            "copyFilesTo" => {
                arity(args, 1)?; io(value.copy_files_to(file(&args[0])?))?; HostValue::Undefined
            }
            "copyTo" => {
                arity(args, 1)?; io(value.copy_to(file(&args[0])?))?; HostValue::Undefined
            }
            "moveTo" => {
                arity(args, 1)?; io(value.move_to(file(&args[0])?))?; HostValue::Undefined
            }
            "equals" => {
                arity(args, 1)?;
                HostValue::Bool(matches!(&args[0], HostValue::Object(HostObject::Fi(other)) if value == other))
            }
            "compareTo" => {
                arity(args, 1)?;
                HostValue::Number(value.compare_to(file(&args[0])?) as i8 as f64)
            }
            _ => return Err(error(format!("Fi has no method '{name}'"))),
        },
        _ => unreachable!(),
    })
}
