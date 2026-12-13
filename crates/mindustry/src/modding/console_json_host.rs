// Source: Arc/arc-core/src/arc/util/serialization/Json.java
// Source: Arc/arc-core/src/arc/util/serialization/JsonWriter.java
// Source: core/src/mindustry/type/ItemSeq.java
//! Stateful Json/JsonWriter receivers. Text is produced only at serialization boundaries.
use super::{
    console_host::{CanonicalRuntime, HostObject, boolean, error, number, object, string},
    console_item_seq_host::SharedItemSeq,
    console_json_value::SharedJsonValue,
    script_host::{HostError, HostValue},
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonOutputType {
    Json,
    Javascript,
    Minimal,
}

impl JsonOutputType {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Javascript => "javascript",
            Self::Minimal => "minimal",
        }
    }
    pub(super) fn ordinal(self) -> usize {
        match self {
            Self::Json => 0,
            Self::Javascript => 1,
            Self::Minimal => 2,
        }
    }
    pub(super) fn quote_name(self, value: &str) -> String {
        let escaped = escape_controls(value);
        let javascript = escaped.bytes().enumerate().all(|(index, c)| {
            c.is_ascii_alphabetic() || c == b'_' || c == b'$' || (index != 0 && c.is_ascii_digit())
        }) && !escaped.is_empty();
        let minimal = !value.contains("//")
            && !value.contains("/*")
            && escaped
                .chars()
                .next()
                .is_some_and(|c| !"\":,}/ ".contains(c))
            && !escaped.contains(':');
        if (self == Self::Minimal && minimal) || (self != Self::Json && javascript) {
            escaped
        } else {
            quote_escaped(&escaped)
        }
    }
    pub(super) fn quote_string(self, value: &str) -> String {
        let escaped = escape_controls(value);
        let minimal = !matches!(value, "true" | "false" | "null")
            && !value.contains("//")
            && !value.contains("/*")
            && escaped
                .chars()
                .next()
                .is_some_and(|c| !"\":,{[]/ ".contains(c))
            && !escaped.ends_with(' ')
            && !escaped.chars().any(|c| "}],".contains(c));
        if self == Self::Minimal && minimal {
            escaped
        } else {
            quote_escaped(&escaped)
        }
    }
}

fn escape_controls(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}
fn quote_escaped(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\\\""))
}

#[derive(Clone, Debug)]
pub struct SharedStringWriter(Rc<RefCell<String>>);

impl SharedStringWriter {
    pub(super) fn new() -> Self {
        Self(Rc::new(RefCell::new(String::new())))
    }
    pub(super) fn identity_key(&self) -> String {
        format!("stringwriter:{}", Rc::as_ptr(&self.0) as usize)
    }
    pub(super) fn class_name(&self) -> &'static str {
        "java.io.StringWriter"
    }
    pub(super) fn fields(&self) -> &'static [&'static str] {
        &[]
    }
    pub(super) fn methods(&self) -> &'static [&'static str] {
        &["write", "append", "toString", "flush", "close"]
    }
    pub(super) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        Err(error(format!("StringWriter has no field '{name}'")))
    }
    pub(super) fn set(&self, name: &str, _: HostValue) -> Result<(), HostError> {
        Err(error(format!("StringWriter has no field '{name}'")))
    }
    fn append_text(&self, text: &str) {
        self.0.borrow_mut().push_str(text);
    }
    pub(super) fn text(&self) -> String {
        self.0.borrow().clone()
    }
    pub(super) fn call(
        &self,
        _: &mut CanonicalRuntime<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        Ok(match (name, args) {
            ("write", [HostValue::String(text)]) => {
                self.append_text(text);
                HostValue::Undefined
            }
            ("append", [HostValue::String(text)]) => {
                self.append_text(text);
                object(HostObject::StringWriter(self.clone()))
            }
            ("append", [HostValue::Null]) => {
                self.append_text("null");
                object(HostObject::StringWriter(self.clone()))
            }
            ("toString", []) => HostValue::String(self.text()),
            ("flush" | "close", []) => HostValue::Undefined,
            _ => {
                return Err(error(format!(
                    "No StringWriter.{name} overload for {} arguments",
                    args.len()
                )));
            }
        })
    }
}

#[derive(Debug)]
struct JsonScope {
    array: bool,
    needs_comma: bool,
}
#[derive(Debug)]
struct WriterState {
    destination: SharedStringWriter,
    stack: Vec<JsonScope>,
    named: bool,
    output_type: JsonOutputType,
    quote_long_values: bool,
}
#[derive(Clone, Debug)]
pub struct SharedJsonWriter(Rc<RefCell<WriterState>>);

impl WriterState {
    fn name(&mut self, name: &str) -> Result<(), HostError> {
        let current = self
            .stack
            .last_mut()
            .ok_or_else(|| error("IllegalStateException: Current item must be an object."))?;
        if current.array {
            return Err(error(
                "IllegalStateException: Current item must be an object.",
            ));
        }
        if current.needs_comma {
            self.destination.append_text(",");
        } else {
            current.needs_comma = true;
        }
        self.destination
            .append_text(&self.output_type.quote_name(name));
        self.destination.append_text(":");
        self.named = true;
        Ok(())
    }
    fn before_value(&mut self) -> Result<(), HostError> {
        if let Some(current) = self.stack.last_mut() {
            if current.array {
                if current.needs_comma {
                    self.destination.append_text(",");
                } else {
                    current.needs_comma = true;
                }
            } else {
                if !self.named {
                    return Err(error("IllegalStateException: Name must be set."));
                }
                self.named = false;
            }
        }
        Ok(())
    }
    fn start(&mut self, array: bool) -> Result<(), HostError> {
        self.before_value()?;
        self.destination.append_text(if array { "[" } else { "{" });
        self.stack.push(JsonScope {
            array,
            needs_comma: false,
        });
        Ok(())
    }
    fn pop(&mut self) -> Result<(), HostError> {
        if self.named {
            return Err(error(
                "IllegalStateException: Expected an object, array, or value since a name was set.",
            ));
        }
        let current = self
            .stack
            .pop()
            .ok_or_else(|| error("IllegalStateException: Array is empty."))?;
        self.destination
            .append_text(if current.array { "]" } else { "}" });
        Ok(())
    }
    fn scalar(&mut self, value: &HostValue, integer: bool) -> Result<(), HostError> {
        let text = match value {
            HostValue::Null => "null".to_owned(),
            HostValue::Bool(value) => value.to_string(),
            HostValue::String(value) => self.output_type.quote_string(value),
            HostValue::Number(value) => {
                let long = *value as i64;
                let formatted = if !self.quote_long_values || integer {
                    if *value == long as f64 {
                        long.to_string()
                    } else {
                        crate::arc::util::floating_decimal::double_to_java_string(*value)
                    }
                } else {
                    crate::arc::util::floating_decimal::double_to_java_string(*value)
                };
                if self.quote_long_values && !integer {
                    self.output_type.quote_string(&formatted)
                } else {
                    formatted
                }
            }
            _ => return Err(error("JsonWriter.value requires a bound scalar value")),
        };
        self.before_value()?;
        self.destination.append_text(&text);
        Ok(())
    }
}

impl SharedJsonWriter {
    pub(super) fn new(destination: SharedStringWriter) -> Self {
        Self(Rc::new(RefCell::new(WriterState {
            destination,
            stack: Vec::new(),
            named: false,
            output_type: JsonOutputType::Json,
            quote_long_values: false,
        })))
    }
    pub(super) fn identity_key(&self) -> String {
        format!("jsonwriter:{}", Rc::as_ptr(&self.0) as usize)
    }
    pub(super) fn class_name(&self) -> &'static str {
        "arc.util.serialization.JsonWriter"
    }
    pub(super) fn display_string(&self) -> String {
        format!(
            "{}@{:x}",
            self.class_name(),
            Rc::as_ptr(&self.0) as usize as u32
        )
    }
    pub(super) fn fields(&self) -> &'static [&'static str] {
        &[]
    }
    pub(super) fn methods(&self) -> &'static [&'static str] {
        &[
            "getWriter",
            "setOutputType",
            "setQuoteLongValues",
            "name",
            "object",
            "array",
            "value",
            "set",
            "pop",
            "flush",
            "close",
        ]
    }
    pub(super) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        Err(error(format!("JsonWriter has no field '{name}'")))
    }
    pub(super) fn set(&self, name: &str, _: HostValue) -> Result<(), HostError> {
        Err(error(format!("JsonWriter has no field '{name}'")))
    }
    fn configure(&self, output_type: JsonOutputType, quote_long_values: bool) {
        let mut writer = self.0.borrow_mut();
        writer.output_type = output_type;
        writer.quote_long_values = quote_long_values;
    }
    fn name(&self, name: &str) -> Result<(), HostError> {
        self.0.borrow_mut().name(name)
    }
    fn start(&self, array: bool) -> Result<(), HostError> {
        self.0.borrow_mut().start(array)
    }
    fn pop(&self) -> Result<(), HostError> {
        self.0.borrow_mut().pop()
    }
    fn scalar(&self, value: &HostValue) -> Result<(), HostError> {
        self.0.borrow_mut().scalar(value, false)
    }
    fn integer(&self, value: i32) -> Result<(), HostError> {
        self.0
            .borrow_mut()
            .scalar(&HostValue::Number(value as f64), true)
    }
    fn close(&self) -> Result<(), HostError> {
        let mut writer = self.0.borrow_mut();
        while !writer.stack.is_empty() {
            writer.pop()?;
        }
        Ok(())
    }
    pub(super) fn call(
        &self,
        _: &mut CanonicalRuntime<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match (name, args) {
            ("getWriter", []) => {
                return Ok(object(HostObject::StringWriter(
                    self.0.borrow().destination.clone(),
                )));
            }
            ("setOutputType", [HostValue::Object(HostObject::JsonOutputType(value))]) => {
                self.0.borrow_mut().output_type = *value;
                return Ok(HostValue::Undefined);
            }
            ("setQuoteLongValues", [value]) => {
                self.0.borrow_mut().quote_long_values = boolean(value)?;
                return Ok(HostValue::Undefined);
            }
            ("name", [value]) => self.name(string(value)?)?,
            ("object", []) => self.start(false)?,
            ("object", [value]) => {
                self.name(string(value)?)?;
                self.start(false)?;
            }
            ("array", []) => self.start(true)?,
            ("array", [value]) => {
                self.name(string(value)?)?;
                self.start(true)?;
            }
            ("value", [value]) => self.scalar(value)?,
            ("set", [name, value]) => {
                self.name(string(name)?)?;
                self.scalar(value)?;
            }
            ("pop", []) => self.pop()?,
            ("flush", []) => return Ok(HostValue::Undefined),
            ("close", []) => {
                self.close()?;
                return Ok(HostValue::Undefined);
            }
            _ => {
                return Err(error(format!(
                    "No JsonWriter.{name} overload for {} arguments",
                    args.len()
                )));
            }
        }
        Ok(object(HostObject::JsonWriter(self.clone())))
    }
}

#[derive(Debug)]
struct JsonState {
    writer: Option<SharedJsonWriter>,
    output_type: JsonOutputType,
    quote_long_values: bool,
    type_name: Option<String>,
}
#[derive(Clone, Debug)]
pub struct SharedJson(Rc<RefCell<JsonState>>);

impl SharedJson {
    pub(super) fn new(output_type: JsonOutputType) -> Self {
        Self(Rc::new(RefCell::new(JsonState {
            writer: None,
            output_type,
            quote_long_values: false,
            type_name: Some("class".into()),
        })))
    }
    pub(super) fn identity_key(&self) -> String {
        format!("json:{}", Rc::as_ptr(&self.0) as usize)
    }
    pub(super) fn class_name(&self) -> &'static str {
        "arc.util.serialization.Json"
    }
    pub(super) fn display_string(&self) -> String {
        format!(
            "{}@{:x}",
            self.class_name(),
            Rc::as_ptr(&self.0) as usize as u32
        )
    }
    pub(super) fn fields(&self) -> &'static [&'static str] {
        &[]
    }
    pub(super) fn methods(&self) -> &'static [&'static str] {
        &[
            "getWriter",
            "setWriter",
            "setOutputType",
            "setQuoteLongValues",
            "setTypeName",
            "toJson",
            "fromJson",
            "readValue",
            "writeValue",
            "writeObjectStart",
            "writeObjectEnd",
            "writeArrayStart",
            "writeArrayEnd",
        ]
    }
    pub(super) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        Err(error(format!("Json has no field '{name}'")))
    }
    pub(super) fn set(&self, name: &str, _: HostValue) -> Result<(), HostError> {
        Err(error(format!("Json has no field '{name}'")))
    }
    fn writer(&self) -> Result<SharedJsonWriter, HostError> {
        self.0
            .borrow()
            .writer
            .clone()
            .ok_or_else(|| error("NullPointerException: Json.writer"))
    }
    fn set_writer(&self, writer: SharedJsonWriter) {
        let mut json = self.0.borrow_mut();
        writer.configure(json.output_type, json.quote_long_values);
        json.writer = Some(writer);
    }
    pub(super) fn write_item_seq(
        &self,
        runtime: &CanonicalRuntime<'_>,
        sequence: &SharedItemSeq,
    ) -> Result<(), HostError> {
        let writer = self.writer()?;
        let sequence = sequence.borrow();
        for item in &runtime.logic.world.items {
            let amount = sequence.get(item.id());
            if amount != 0 {
                writer.name(&item.name)?;
                writer.integer(amount)?;
            }
        }
        Ok(())
    }
    fn write_value(
        &self,
        runtime: &CanonicalRuntime<'_>,
        value: &HostValue,
        explicit_unknown_type: bool,
    ) -> Result<(), HostError> {
        let writer = self.writer()?;
        match value {
            HostValue::Object(HostObject::ItemSeq(sequence)) => {
                writer.start(false)?;
                if explicit_unknown_type {
                    if let Some(name) = self.0.borrow().type_name.clone() {
                        writer.name(&name)?;
                        writer.scalar(&HostValue::String("mindustry.type.ItemSeq".into()))?;
                    }
                }
                self.write_item_seq(runtime, sequence)?;
                writer.pop()
            }
            HostValue::Array(values) => {
                writer.start(true)?;
                for value in values {
                    self.write_value(runtime, value, false)?;
                }
                writer.pop()
            }
            HostValue::Bool(_) | HostValue::Number(_) | HostValue::String(_)
                if explicit_unknown_type =>
            {
                writer.start(false)?;
                if let Some(name) = self.0.borrow().type_name.clone() {
                    let class = match value {
                        HostValue::Bool(_) => "java.lang.Boolean",
                        HostValue::Number(_) => "java.lang.Double",
                        HostValue::String(_) => "java.lang.String",
                        _ => unreachable!(),
                    };
                    writer.name(&name)?;
                    writer.scalar(&HostValue::String(class.into()))?;
                }
                writer.name("value")?;
                writer.scalar(value)?;
                writer.pop()
            }
            HostValue::Null | HostValue::Bool(_) | HostValue::Number(_) | HostValue::String(_) => {
                writer.scalar(value)
            }
            HostValue::Object(other) => Err(error(format!(
                "Json serializer for {} is not bound",
                other.class_name()
            ))),
            HostValue::Undefined => Err(error("Json cannot serialize undefined")),
        }
    }
    fn to_json(
        &self,
        runtime: &CanonicalRuntime<'_>,
        value: &HostValue,
        unknown_type: bool,
    ) -> Result<HostValue, HostError> {
        let text = SharedStringWriter::new();
        let writer = SharedJsonWriter::new(text.clone());
        self.set_writer(writer.clone());
        let result = self.write_value(runtime, value, unknown_type);
        // Json.toJson closes its actual writer and clears that field in finally.
        // Streams.close suppresses close failures while preserving write errors.
        let _ = writer.close();
        self.0.borrow_mut().writer = None;
        result?;
        Ok(HostValue::String(text.text()))
    }
    fn read_item_seq(
        &self,
        runtime: &CanonicalRuntime<'_>,
        data: &SharedJsonValue,
    ) -> Result<HostValue, HostError> {
        if data.is_object() {
            if let Some(type_name) = self.0.borrow().type_name.clone() {
                if let Some(class_name) = data.get_string(&type_name, None)? {
                    if class_name != "mindustry.type.ItemSeq" {
                        return Err(error(format!("Json class '{class_name}' is not bound")));
                    }
                }
            }
        }
        let sequence =
            SharedItemSeq::new(crate::type_::ItemSeq::new(runtime.logic.world.items.len()));
        sequence.read_json_value(runtime, data)?;
        Ok(object(HostObject::ItemSeq(sequence)))
    }
    pub(super) fn call(
        &self,
        runtime: &mut CanonicalRuntime<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match (name, args) {
            ("getWriter", []) => {
                return Ok(self
                    .0
                    .borrow()
                    .writer
                    .clone()
                    .map_or(HostValue::Null, |writer| {
                        object(HostObject::JsonWriter(writer))
                    }));
            }
            ("setWriter", [HostValue::Object(HostObject::JsonWriter(writer))]) => {
                self.set_writer(writer.clone())
            }
            ("setOutputType", [HostValue::Object(HostObject::JsonOutputType(value))]) => {
                self.0.borrow_mut().output_type = *value
            }
            ("setQuoteLongValues", [value]) => {
                self.0.borrow_mut().quote_long_values = boolean(value)?
            }
            ("setTypeName", [HostValue::Null]) => self.0.borrow_mut().type_name = None,
            ("setTypeName", [value]) => {
                self.0.borrow_mut().type_name = Some(string(value)?.to_owned())
            }
            ("toJson", [value]) => return self.to_json(runtime, value, false),
            (
                "toJson",
                [
                    value @ HostValue::Object(HostObject::ItemSeq(_)),
                    HostValue::Object(HostObject::ItemSeqClass),
                ],
            ) => return self.to_json(runtime, value, false),
            ("toJson", [value, HostValue::Null]) => return self.to_json(runtime, value, true),
            (
                "toJson",
                [
                    value @ HostValue::Object(HostObject::ItemSeq(_)),
                    HostValue::Object(HostObject::ItemSeqClass),
                    HostValue::Null,
                ],
            ) => return self.to_json(runtime, value, false),
            ("toJson", [value, HostValue::Null, HostValue::Null]) => {
                return self.to_json(runtime, value, true);
            }
            ("fromJson", [HostValue::Object(HostObject::ItemSeqClass), text]) => {
                let data = SharedJsonValue::parse(string(text)?)?;
                return self.read_item_seq(runtime, &data);
            }
            (
                "readValue",
                [
                    HostValue::Object(HostObject::ItemSeqClass),
                    HostValue::Object(HostObject::JsonValue(data)),
                ],
            ) => return self.read_item_seq(runtime, data),
            ("readValue", [HostValue::Object(HostObject::ItemSeqClass), HostValue::Null]) => {
                return Ok(HostValue::Null);
            }
            ("writeValue", [value]) => self.write_value(runtime, value, false)?,
            (
                "writeValue",
                [
                    value @ HostValue::Object(HostObject::ItemSeq(_)),
                    HostValue::Object(HostObject::ItemSeqClass),
                ],
            ) => self.write_value(runtime, value, false)?,
            ("writeValue", [HostValue::String(name), value]) => {
                self.writer()?.name(name)?;
                self.write_value(runtime, value, false)?;
            }
            ("writeObjectStart", []) => self.writer()?.start(false)?,
            ("writeObjectStart", [name]) => {
                let writer = self.writer()?;
                writer.name(string(name)?)?;
                writer.start(false)?;
            }
            ("writeArrayStart", []) => self.writer()?.start(true)?,
            ("writeArrayStart", [name]) => {
                let writer = self.writer()?;
                writer.name(string(name)?)?;
                writer.start(true)?;
            }
            ("writeObjectEnd" | "writeArrayEnd", []) => self.writer()?.pop()?,
            _ => {
                return Err(error(format!(
                    "No Json.{name} overload for {} arguments",
                    args.len()
                )));
            }
        }
        Ok(HostValue::Undefined)
    }
}

pub(super) fn json_class_call(
    _: &mut CanonicalRuntime<'_>,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    let output_type = match (name, args) {
        ("<init>", []) => JsonOutputType::Minimal,
        ("<init>", [HostValue::Object(HostObject::JsonOutputType(value))]) => *value,
        _ => {
            return Err(error(format!(
                "No Json constructor overload for {} arguments",
                args.len()
            )));
        }
    };
    Ok(object(HostObject::Json(SharedJson::new(output_type))))
}
pub(super) fn writer_class_call(
    _: &mut CanonicalRuntime<'_>,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    match (name, args) {
        ("<init>", [HostValue::Object(HostObject::StringWriter(writer))]) => Ok(object(
            HostObject::JsonWriter(SharedJsonWriter::new(writer.clone())),
        )),
        _ => Err(error(format!(
            "No JsonWriter constructor overload for {} arguments",
            args.len()
        ))),
    }
}
pub(super) fn string_writer_class_call(
    _: &mut CanonicalRuntime<'_>,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    match (name, args) {
        ("<init>", []) => Ok(object(HostObject::StringWriter(SharedStringWriter::new()))),
        ("<init>", [capacity]) => {
            let capacity = number(capacity)? as i32;
            if capacity < 0 {
                return Err(error("IllegalArgumentException: Negative buffer size"));
            }
            Ok(object(HostObject::StringWriter(SharedStringWriter(
                Rc::new(RefCell::new(String::with_capacity(capacity as usize))),
            ))))
        }
        _ => Err(error(format!(
            "No StringWriter constructor overload for {} arguments",
            args.len()
        ))),
    }
}
pub(super) fn output_class_get(name: &str) -> Result<HostValue, HostError> {
    let output = match name {
        "json" => JsonOutputType::Json,
        "javascript" => JsonOutputType::Javascript,
        "minimal" => JsonOutputType::Minimal,
        _ => return Err(error(format!("OutputType has no field '{name}'"))),
    };
    Ok(object(HostObject::JsonOutputType(output)))
}
pub(super) fn output_call(
    output: JsonOutputType,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    Ok(match (name, args) {
        ("name" | "toString", []) => HostValue::String(output.name().into()),
        ("ordinal", []) => HostValue::Number(output.ordinal() as f64),
        ("quoteName", [value]) => HostValue::String(output.quote_name(string(value)?)),
        ("quoteValue", [HostValue::String(value)]) => HostValue::String(output.quote_string(value)),
        ("quoteValue", [HostValue::Null]) => HostValue::String("null".into()),
        ("quoteValue", [HostValue::Bool(value)]) => HostValue::String(value.to_string()),
        ("quoteValue", [HostValue::Number(value)]) => HostValue::String(
            crate::arc::util::floating_decimal::double_to_java_string(*value),
        ),
        _ => {
            return Err(error(format!(
                "No OutputType.{name} overload for {} arguments",
                args.len()
            )));
        }
    })
}
