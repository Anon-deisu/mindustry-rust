// Source: Arc/arc-core/src/arc/util/serialization/JsonValue.java
// Source: Arc/arc-core/src/arc/util/serialization/JsonReader.java
//! Mutable native JsonValue nodes. Handles retain the complete linked owner
//! group; node links do not form Rc cycles. Linking separately created trees
//! merges their owner groups without replacing any node allocation.
use super::{
    console_host::{error, number, object, HostObject},
    script_host::{HostError, HostValue},
};
use crate::io::json_reader::{self, Jval};
use std::{cell::RefCell, collections::HashMap, fmt, rc::{Rc, Weak}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonValueType { Object, Array, String, Double, Long, Boolean, Null }
impl JsonValueType {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Object => "object", Self::Array => "array", Self::String => "stringValue",
            Self::Double => "doubleValue", Self::Long => "longValue",
            Self::Boolean => "booleanValue", Self::Null => "nullValue",
        }
    }
    pub(super) fn identity_key(self) -> String { format!("jsonvaluetype:{}", self.name()) }
    pub(super) fn class_name(self) -> &'static str { "arc.util.serialization.JsonValue.ValueType" }
    pub(super) fn fields(self) -> &'static [&'static str] { &[] }
    pub(super) fn methods(self) -> &'static [&'static str] { &["name", "ordinal", "toString"] }
    pub(super) fn call(self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        match (name, args) {
            ("name" | "toString", []) => Ok(HostValue::String(self.name().into())),
            ("ordinal", []) => Ok(HostValue::Number(self as u8 as f64)),
            _ => Err(error(format!("No JsonValue.ValueType.{name} overload"))),
        }
    }
}

type Node = Rc<RefCell<JsonNode>>;
type Link = Option<Weak<RefCell<JsonNode>>>;
type Graph = Rc<RefCell<JsonGraph>>;
#[derive(Default)]
struct JsonGraph { nodes: Vec<Node>, redirect: Option<Graph>, changed_links: bool }
struct JsonNode {
    owner: Weak<RefCell<JsonGraph>>,
    name: Option<String>, child: Link, next: Link, prev: Link, parent: Link,
    size: i32, kind: JsonValueType, string: Option<String>, double: f64, long: i64,
}

#[derive(Clone)]
pub struct SharedJsonValue { node: Node, graph: Graph }
impl fmt::Debug for SharedJsonValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JsonValue").field("allocation", &self.allocation_id())
            .field("type", &self.node.borrow().kind).finish()
    }
}
impl Drop for SharedJsonValue {
    fn drop(&mut self) {
        let graph = Self::root_graph(&self.graph);
        if !graph.borrow().changed_links || Rc::strong_count(&self.node) > 2 { return; }
        let mut graph = graph.borrow_mut();
        let positions: HashMap<usize,usize> = graph.nodes.iter().enumerate()
            .map(|(index,node)| (Rc::as_ptr(node) as usize,index)).collect();
        let mut live = vec![false; graph.nodes.len()];
        let mut pending = Vec::new();
        // One strong count belongs to Graph.nodes. Exclude the handle currently
        // being destroyed, then retain every allocation reached from another
        // genuine external handle through Java's public link fields.
        for (index,node) in graph.nodes.iter().enumerate() {
            let owned = 1 + usize::from(Rc::ptr_eq(node, &self.node));
            if Rc::strong_count(node) > owned { pending.push(index); }
        }
        while let Some(index) = pending.pop() {
            if live[index] { continue; }
            live[index] = true;
            let node = graph.nodes[index].borrow();
            for link in [&node.child,&node.next,&node.prev,&node.parent] {
                if let Some(link) = link {
                    let next = link.upgrade().unwrap();
                    pending.push(positions[&(Rc::as_ptr(&next) as usize)]);
                }
            }
        }
        let mut index = 0;
        graph.nodes.retain(|_| { let keep = live[index]; index += 1; keep });
    }
}

impl SharedJsonValue {
    pub(super) fn new(kind: JsonValueType) -> Self {
        let graph = Rc::new(RefCell::new(JsonGraph::default()));
        let node = Rc::new(RefCell::new(JsonNode {
            owner: Rc::downgrade(&graph), name: None, child: None, next: None,
            prev: None, parent: None, size: 0, kind, string: None, double: 0.0, long: 0,
        }));
        graph.borrow_mut().nodes.push(node.clone());
        Self { node, graph }
    }
    pub(super) fn object() -> Self { Self::new(JsonValueType::Object) }
    pub(super) fn array() -> Self { Self::new(JsonValueType::Array) }
    pub(super) fn from_string(value: Option<String>) -> Self {
        let out = Self::new(JsonValueType::Null); out.set_string(value); out
    }
    pub(super) fn from_number(value: f64) -> Self {
        let out = Self::new(JsonValueType::Double); out.set_number(value, None); out
    }
    pub(super) fn from_long(value: i64) -> Self {
        let out = Self::new(JsonValueType::Long); out.set_long(value, None); out
    }
    pub(super) fn from_bool(value: bool) -> Self {
        let out = Self::new(JsonValueType::Boolean); out.set_bool(value); out
    }
    pub(super) fn allocation_id(&self) -> usize { Rc::as_ptr(&self.node) as usize }
    pub(super) fn identity_key(&self) -> String { format!("jsonvalue:{}", self.allocation_id()) }
    pub(super) fn class_name(&self) -> &'static str { "arc.util.serialization.JsonValue" }
    pub(super) fn fields(&self) -> &'static [&'static str] { &["name", "child", "next", "prev", "parent", "size"] }
    pub(super) fn methods(&self) -> &'static [&'static str] {
        &["get", "require", "has", "getChild", "remove", "addChild", "set", "setType",
          "setName", "setNext", "setPrev", "type", "isArray", "isObject", "isString", "isNumber",
          "isDouble", "isLong", "isBoolean", "isNull", "isValue", "asInt", "asLong", "asDouble",
          "asFloat", "asBoolean", "asString", "getInt", "getLong", "getDouble", "getFloat",
          "getBoolean", "getString", "iterator", "toJson", "prettyPrint", "equals", "hashCode", "toString"]
    }
    fn root_graph(graph: &Graph) -> Graph {
        let mut root = graph.clone();
        loop {
            let next = root.borrow().redirect.clone();
            match next { Some(next) => root = next, None => return root }
        }
    }
    fn join(&self, other: &Self) {
        let mut root = Self::root_graph(&self.graph);
        let mut old = Self::root_graph(&other.graph);
        if Rc::ptr_eq(&root, &old) { return; }
        if root.borrow().nodes.len() < old.borrow().nodes.len() { std::mem::swap(&mut root, &mut old); }
        let changed_links = old.borrow().changed_links;
        let nodes = std::mem::take(&mut old.borrow_mut().nodes);
        for node in &nodes { node.borrow_mut().owner = Rc::downgrade(&root); }
        root.borrow_mut().nodes.extend(nodes);
        root.borrow_mut().changed_links |= changed_links;
        old.borrow_mut().redirect = Some(root);
    }
    fn from_link(link: &Link) -> Option<Self> {
        link.as_ref().map(|link| {
            let node = link.upgrade().unwrap();
            let graph = node.borrow().owner.upgrade().unwrap();
            Self { node, graph }
        })
    }
    fn link(&self, name: &str) -> Option<Self> {
        let node = self.node.borrow();
        Self::from_link(match name {
            "child" => &node.child, "next" => &node.next, "prev" => &node.prev,
            "parent" => &node.parent, _ => unreachable!(),
        })
    }
    fn set_link(&self, name: &str, other: Option<&Self>) {
        if let Some(other) = other { self.join(other); }
        Self::root_graph(&self.graph).borrow_mut().changed_links = true;
        let link = other.map(|other| Rc::downgrade(&other.node));
        let mut node = self.node.borrow_mut();
        match name {
            "child" => node.child = link, "next" => node.next = link,
            "prev" => node.prev = link, "parent" => node.parent = link, _ => unreachable!(),
        }
    }
    pub(super) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        Ok(match name {
            "name" => string_value(self.node.borrow().name.clone()),
            "size" => HostValue::Number(self.node.borrow().size as f64),
            "child" | "next" | "prev" | "parent" => node_value(self.link(name)),
            _ => return Err(error(format!("JsonValue has no field '{name}'"))),
        })
    }
    pub(super) fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        match name {
            "name" => self.node.borrow_mut().name = nullable_string(&value)?,
            "size" => self.node.borrow_mut().size = number(&value)? as i32,
            "child" | "next" | "prev" | "parent" => {
                let value = nullable_node(&value)?; self.set_link(name, value.as_ref());
            }
            _ => return Err(error(format!("JsonValue has no field '{name}'"))),
        }
        Ok(())
    }
    pub(super) fn get_named(&self, name: &str) -> Option<Self> {
        let mut child = self.link("child");
        while let Some(current) = child {
            let matches = current.node.borrow().name.as_ref().is_some_and(|v| java_case_equal(v, name));
            if matches { return Some(current); }
            child = current.link("next");
        }
        None
    }
    fn get_index(&self, mut index: i32) -> Option<Self> {
        let mut child = self.link("child");
        while index > 0 {
            child = child.and_then(|current| current.link("next"));
            index -= 1;
            if child.is_none() { break; }
        }
        child
    }
    fn get_argument(&self, arg: &HostValue) -> Result<Option<Self>, HostError> {
        match arg {
            HostValue::String(name) => Ok(self.get_named(name)),
            HostValue::Number(index) => Ok(self.get_index(*index as i32)),
            _ => Err(error("Expected JsonValue child name or index")),
        }
    }
    pub(super) fn add_child(&self, name: Option<String>, value: &Self) {
        value.node.borrow_mut().name = name;
        self.append(value);
    }
    fn append(&self, value: &Self) {
        let own_graph = Self::root_graph(&self.graph);
        let child_graph = Self::root_graph(&value.graph);
        let connected_insert = !Rc::ptr_eq(&own_graph,&child_graph)
            && !own_graph.borrow().changed_links && !child_graph.borrow().changed_links
            && { let node = value.node.borrow(); node.parent.is_none() && node.prev.is_none() && node.next.is_none() };
        value.set_link("parent", Some(self));
        let Some(mut last) = self.link("child") else {
            self.set_link("child", Some(value));
            if connected_insert { Self::root_graph(&self.graph).borrow_mut().changed_links = false; }
            return;
        };
        loop {
            match last.link("next") {
                Some(next) => last = next,
                None => {
                    last.set_link("next", Some(value)); value.set_link("prev", Some(&last));
                    if connected_insert { Self::root_graph(&self.graph).borrow_mut().changed_links = false; }
                    return;
                }
            }
        }
    }
    fn unlink_child(&self, child: &Self) {
        let previous = child.link("prev");
        let next = child.link("next");
        match previous {
            None => {
                self.set_link("child", next.as_ref());
                if let Some(next) = next { next.set_link("prev", None); }
            }
            Some(previous) => {
                previous.set_link("next", next.as_ref());
                if let Some(next) = next { next.set_link("prev", Some(&previous)); }
            }
        }
        let size = self.node.borrow().size.wrapping_sub(1);
        self.node.borrow_mut().size = size;
        // Arc remove does not clear the removed node's parent/prev/next fields.
    }
    fn set_string(&self, value: Option<String>) {
        let mut node = self.node.borrow_mut();
        node.kind = if value.is_some() { JsonValueType::String } else { JsonValueType::Null };
        node.string = value;
    }
    fn set_number(&self, value: f64, string: Option<String>) {
        let mut node = self.node.borrow_mut();
        node.double = value; node.long = value as i64; node.string = string; node.kind = JsonValueType::Double;
    }
    fn set_long(&self, value: i64, string: Option<String>) {
        let mut node = self.node.borrow_mut();
        node.long = value; node.double = value as f64; node.string = string; node.kind = JsonValueType::Long;
    }
    fn set_bool(&self, value: bool) {
        let mut node = self.node.borrow_mut(); node.long = i64::from(value); node.kind = JsonValueType::Boolean;
    }
    fn kind(&self) -> JsonValueType { self.node.borrow().kind }
    fn is_value(&self) -> bool { !matches!(self.kind(), JsonValueType::Object | JsonValueType::Array) }
    fn mismatch(&self, name: &str) -> HostError { error(format!("Value cannot be converted to {name}: {}", self.kind().name())) }
    pub(super) fn as_int(&self) -> Result<i32, HostError> {
        let n = self.node.borrow();
        match n.kind {
            JsonValueType::String => n.string.as_ref().ok_or_else(|| error("NumberFormatException: null"))?.parse().map_err(|_| error("NumberFormatException: int")),
            JsonValueType::Double => Ok(n.double as i32), JsonValueType::Long => Ok(n.long as i32),
            JsonValueType::Boolean => Ok(i32::from(n.long != 0)), _ => Err(self.mismatch("int")),
        }
    }
    fn as_long(&self) -> Result<i64, HostError> {
        let n = self.node.borrow();
        match n.kind {
            JsonValueType::String => n.string.as_ref().ok_or_else(|| error("NumberFormatException: null"))?.parse().map_err(|_| error("NumberFormatException: long")),
            JsonValueType::Double => Ok(n.double as i64), JsonValueType::Long => Ok(n.long),
            JsonValueType::Boolean => Ok(i64::from(n.long != 0)), _ => Err(self.mismatch("long")),
        }
    }
    fn as_double(&self) -> Result<f64, HostError> {
        let n = self.node.borrow();
        match n.kind {
            JsonValueType::String => n.string.as_ref().ok_or_else(|| error("NullPointerException: stringValue"))?.trim_matches(|c: char| c <= '\u{20}').parse().map_err(|_| error("NumberFormatException: double")),
            JsonValueType::Double => Ok(n.double), JsonValueType::Long => Ok(n.long as f64),
            JsonValueType::Boolean => Ok(if n.long != 0 { 1.0 } else { 0.0 }), _ => Err(self.mismatch("double")),
        }
    }
    fn as_float(&self) -> Result<f32, HostError> {
        let n = self.node.borrow();
        match n.kind {
            JsonValueType::String => n.string.as_ref().ok_or_else(|| error("NullPointerException: stringValue"))?.trim_matches(|c: char| c <= '\u{20}').parse().map_err(|_| error("NumberFormatException: float")),
            JsonValueType::Double => Ok(n.double as f32), JsonValueType::Long => Ok(n.long as f32),
            JsonValueType::Boolean => Ok(if n.long != 0 { 1.0 } else { 0.0 }), _ => Err(self.mismatch("float")),
        }
    }
    fn as_bool(&self) -> Result<bool, HostError> {
        let n = self.node.borrow();
        match n.kind {
            JsonValueType::String => Ok(n.string.as_ref().ok_or_else(|| error("NullPointerException: stringValue"))?.eq_ignore_ascii_case("true")),
            JsonValueType::Double => Ok(n.double != 0.0), JsonValueType::Long | JsonValueType::Boolean => Ok(n.long != 0),
            _ => Err(self.mismatch("boolean")),
        }
    }
    pub(super) fn as_string(&self) -> Result<Option<String>, HostError> {
        let n = self.node.borrow();
        Ok(match n.kind {
            JsonValueType::String => n.string.clone(),
            JsonValueType::Double => Some(n.string.clone().unwrap_or_else(|| crate::arc::util::floating_decimal::double_to_java_string(n.double))),
            JsonValueType::Long => Some(n.string.clone().unwrap_or_else(|| n.long.to_string())),
            JsonValueType::Boolean => Some((n.long != 0).to_string()), JsonValueType::Null => None,
            _ => return Err(self.mismatch("string")),
        })
    }
    pub(super) fn get_int(&self, name: &str, default: i32) -> Result<i32, HostError> {
        match self.get_named(name) {
            Some(child) if child.is_value() && child.kind() != JsonValueType::Null => child.as_int(),
            _ => Ok(default),
        }
    }
    pub(super) fn get_string(&self, name: &str, default: Option<&str>) -> Result<Option<String>, HostError> {
        match self.get_named(name) {
            Some(child) if child.is_value() && child.kind() != JsonValueType::Null => child.as_string(),
            _ => Ok(default.map(str::to_owned)),
        }
    }
    pub(super) fn is_object(&self) -> bool { self.kind() == JsonValueType::Object }
    pub(super) fn parse(text: &str) -> Result<Self, HostError> {
        json_reader::parse_document(text).map(Self::from_parsed).map_err(|e| error(e.to_string()))
    }
    fn from_parsed(value: Jval) -> Self {
        match value {
            Jval::Null => Self::new(JsonValueType::Null), Jval::Bool(v) => Self::from_bool(v),
            Jval::String(v) => Self::from_string(Some(v)),
            Jval::Number(v) => {
                if let Some(v) = v.as_i64() { Self::from_long(v) } else { Self::from_number(v.as_f64().unwrap()) }
            }
            Jval::Array(values) => {
                let result = Self::array();
                for value in values { result.add_child(None, &Self::from_parsed(value)); result.node.borrow_mut().size += 1; }
                result
            }
            Jval::Object(values) => {
                let result = Self::object();
                for (name, value) in values { result.add_child(Some(name), &Self::from_parsed(value)); result.node.borrow_mut().size += 1; }
                result
            }
        }
    }

    pub(super) fn to_json(&self, output: super::console_json_host::JsonOutputType) -> Result<Option<String>, HostError> {
        if self.is_value() { self.as_string() } else { self.write_json(output).map(Some) }
    }
    pub(super) fn write_json(&self, output: super::console_json_host::JsonOutputType) -> Result<String, HostError> {
        let mut text = String::new(); self.append_json(output, &mut text)?; Ok(text)
    }
    fn append_json(&self, output: super::console_json_host::JsonOutputType, text: &mut String) -> Result<(), HostError> {
        match self.kind() {
            JsonValueType::Object | JsonValueType::Array => {
                let object = self.kind() == JsonValueType::Object;
                text.push(if object { '{' } else { '[' });
                let mut child = self.link("child");
                while let Some(value) = child {
                    if object {
                        let name = value.node.borrow().name.clone().ok_or_else(|| error("NullPointerException: JsonValue.name"))?;
                        text.push_str(&output.quote_name(&name)); text.push(':');
                    }
                    value.append_json(output, text)?;
                    child = value.link("next");
                    if child.is_some() { text.push(','); }
                }
                text.push(if object { '}' } else { ']' });
            }
            JsonValueType::String => match &self.node.borrow().string {
                Some(value) => text.push_str(&output.quote_string(value)), None => text.push_str("null"),
            },
            JsonValueType::Double => text.push_str(&crate::arc::util::floating_decimal::double_to_java_string(self.node.borrow().double)),
            JsonValueType::Long => text.push_str(&self.node.borrow().long.to_string()),
            JsonValueType::Boolean => text.push_str(if self.node.borrow().long != 0 { "true" } else { "false" }),
            JsonValueType::Null => text.push_str("null"),
        }
        Ok(())
    }
    fn pretty_print(&self, output: super::console_json_host::JsonOutputType, columns: i32) -> Result<String, HostError> {
        let mut text = String::new(); self.append_pretty(output, columns, 0, &mut text)?; Ok(text)
    }
    fn append_pretty(&self, output: super::console_json_host::JsonOutputType, columns: i32, indent: usize, text: &mut String) -> Result<(), HostError> {
        let kind = self.kind();
        if !matches!(kind, JsonValueType::Object | JsonValueType::Array) { return self.append_json(output, text); }
        let object = kind == JsonValueType::Object;
        let Some(first) = self.link("child") else { text.push_str(if object { "{}" } else { "[]" }); return Ok(()); };
        let mut new_lines = false;
        let mut numeric = true;
        let mut child = Some(first.clone());
        while let Some(value) = child {
            if matches!(value.kind(), JsonValueType::Object | JsonValueType::Array) { new_lines = true; }
            if !matches!(value.kind(), JsonValueType::Double | JsonValueType::Long) { numeric = false; }
            child = value.link("next");
        }
        let wrap = object || !numeric;
        let start = text.len();
        'layout: loop {
            text.push(if object { '{' } else { '[' });
            text.push(if new_lines { '\n' } else { ' ' });
            let mut child = Some(first.clone());
            while let Some(value) = child {
                if new_lines { for _ in 0..indent { text.push('\t'); } }
                if object {
                    let name = value.node.borrow().name.clone().ok_or_else(|| error("NullPointerException: JsonValue.name"))?;
                    text.push_str(&output.quote_name(&name)); text.push_str(": ");
                }
                value.append_pretty(output, columns, indent + 1, text)?;
                child = value.link("next");
                if (!new_lines || output != super::console_json_host::JsonOutputType::Minimal) && child.is_some() { text.push(','); }
                text.push(if new_lines { '\n' } else { ' ' });
                // Java's StringBuilder.length counts UTF-16 code units.
                if wrap && !new_lines && text[start..].encode_utf16().count() as i64 > i64::from(columns) {
                    text.truncate(start); new_lines = true; continue 'layout;
                }
            }
            break;
        }
        if new_lines { for _ in 1..indent { text.push('\t'); } }
        text.push(if object { '}' } else { ']' });
        Ok(())
    }
    fn convert(&self, method: &str) -> Result<HostValue, HostError> {
        Ok(match method {
            "asInt" | "getInt" => HostValue::Number(self.as_int()? as f64),
            "asLong" | "getLong" => HostValue::Number(self.as_long()? as f64),
            "asDouble" | "getDouble" => HostValue::Number(self.as_double()?),
            "asFloat" | "getFloat" => HostValue::Number(self.as_float()? as f64),
            "asBoolean" | "getBoolean" => HostValue::Bool(self.as_bool()?),
            "asString" | "getString" => string_value(self.as_string()?),
            _ => unreachable!(),
        })
    }
    pub(super) fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match (name, args) {
            ("get", [arg]) => node_value(self.get_argument(arg)?),
            ("require", [arg]) => node_value(Some(self.get_argument(arg)?.ok_or_else(|| error("Child not found"))?)),
            ("has", [HostValue::String(name)]) => HostValue::Bool(self.get_named(name).is_some()),
            ("getChild", [HostValue::String(name)]) => node_value(self.get_named(name).and_then(|n| n.link("child"))),
            ("remove", [arg]) => {
                let value = self.get_argument(arg)?;
                if let Some(value) = &value { self.unlink_child(value); }
                node_value(value)
            }
            ("addChild", [HostValue::Object(HostObject::JsonValue(child))]) => {
                self.append(child); HostValue::Undefined
            }
            ("addChild", [name, HostValue::Object(HostObject::JsonValue(child))]) => {
                self.add_child(nullable_string(name)?, child); HostValue::Undefined
            }
            ("setName", [name]) => { self.set("name", name.clone())?; HostValue::Undefined }
            ("setNext", [value]) => { self.set("next", value.clone())?; HostValue::Undefined }
            ("setPrev", [value]) => { self.set("prev", value.clone())?; HostValue::Undefined }
            ("set", [HostValue::String(v)]) => { self.set_string(Some(v.clone())); HostValue::Undefined }
            ("set", [HostValue::Null]) => { self.set_string(None); HostValue::Undefined }
            ("set", [HostValue::Bool(v)]) => { self.set_bool(*v); HostValue::Undefined }
            ("set", [HostValue::Number(v), text]) => {
                self.set_number(*v, nullable_string(text)?); HostValue::Undefined
            }
            ("setType", [HostValue::Object(HostObject::JsonValueType(v))]) => {
                self.node.borrow_mut().kind = *v; HostValue::Undefined
            }
            ("type", []) => object(HostObject::JsonValueType(self.kind())),
            ("isArray", []) => HostValue::Bool(self.kind() == JsonValueType::Array),
            ("isObject", []) => HostValue::Bool(self.kind() == JsonValueType::Object),
            ("isString", []) => HostValue::Bool(self.kind() == JsonValueType::String),
            ("isNumber", []) => HostValue::Bool(matches!(self.kind(), JsonValueType::Double | JsonValueType::Long)),
            ("isDouble", []) => HostValue::Bool(self.kind() == JsonValueType::Double),
            ("isLong", []) => HostValue::Bool(self.kind() == JsonValueType::Long),
            ("isBoolean", []) => HostValue::Bool(self.kind() == JsonValueType::Boolean),
            ("isNull", []) => HostValue::Bool(self.kind() == JsonValueType::Null),
            ("isValue", []) => HostValue::Bool(self.is_value()),
            ("asInt" | "asLong" | "asDouble" | "asFloat" | "asBoolean" | "asString", []) => self.convert(name)?,
            ("getInt" | "getLong" | "getDouble" | "getFloat" | "getBoolean" | "getString", [arg]) => {
                self.get_argument(arg)?.ok_or_else(|| error("Named or indexed value not found"))?.convert(name)?
            }
            ("getInt" | "getLong" | "getDouble" | "getFloat" | "getBoolean" | "getString", [HostValue::String(child_name), default]) => {
                match self.get_named(child_name) {
                    Some(child) if child.is_value() && child.kind() != JsonValueType::Null => child.convert(name)?,
                    _ => match name {
                        "getInt" => HostValue::Number(number(default)? as i32 as f64),
                        "getLong" => HostValue::Number(number(default)? as i64 as f64),
                        "getDouble" => HostValue::Number(number(default)?),
                        "getFloat" => HostValue::Number(number(default)? as f32 as f64),
                        "getString" => string_value(nullable_string(default)?),
                        "getBoolean" => match default { HostValue::Bool(v) => HostValue::Bool(*v), _ => return Err(error("Expected boolean")) },
                        _ => unreachable!(),
                    },
                }
            }
            ("iterator", []) => object(HostObject::JsonValueIterator(SharedJsonIterator::new(self.clone()))),
            ("toJson", [HostValue::Object(HostObject::JsonOutputType(output))]) => string_value(self.to_json(*output)?),
            ("prettyPrint", [HostValue::Object(HostObject::JsonOutputType(output)), columns]) => HostValue::String(self.pretty_print(*output, number(columns)? as i32)?),
            ("equals", [other]) => HostValue::Bool(matches!(other, HostValue::Object(HostObject::JsonValue(other)) if Rc::ptr_eq(&self.node,&other.node))),
            ("hashCode", []) => HostValue::Number(self.allocation_id() as i32 as f64),
            ("toString", []) => {
                let name = self.node.borrow().name.clone();
                if self.is_value() {
                    match name {
                        None => string_value(self.as_string()?),
                        Some(name) => HostValue::String(format!("{name}: {}", self.as_string()?.unwrap_or_else(|| "null".into()))),
                    }
                } else {
                    let prefix = name.map(|v| format!("{v}: ")).unwrap_or_default();
                    HostValue::String(format!("{prefix}{}", self.pretty_print(super::console_json_host::JsonOutputType::Minimal, 0)?))
                }
            }
            _ => return Err(error(format!("No JsonValue.{name} overload for {} arguments", args.len()))),
        })
    }
}

#[derive(Clone, Debug)]
pub struct SharedJsonIterator(Rc<RefCell<JsonIteratorState>>);
#[derive(Debug)]
struct JsonIteratorState { owner: SharedJsonValue, entry: Option<SharedJsonValue>, current: Option<SharedJsonValue> }
impl SharedJsonIterator {
    fn new(owner: SharedJsonValue) -> Self {
        Self(Rc::new(RefCell::new(JsonIteratorState { entry: owner.link("child"), owner, current: None })))
    }
    pub(super) fn identity_key(&self) -> String { format!("jsoniterator:{}", Rc::as_ptr(&self.0) as usize) }
    pub(super) fn class_name(&self) -> &'static str { "arc.util.serialization.JsonValue.JsonIterator" }
    pub(super) fn display_string(&self) -> String { format!("arc.util.serialization.JsonValue$JsonIterator@{:x}", Rc::as_ptr(&self.0) as usize as i32) }
    pub(super) fn fields(&self) -> &'static [&'static str] { &[] }
    pub(super) fn methods(&self) -> &'static [&'static str] { &["hasNext", "next", "remove", "iterator"] }
    pub(super) fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match (name,args) {
            ("hasNext", []) => HostValue::Bool(self.0.borrow().entry.is_some()),
            ("next", []) => {
                let mut state = self.0.borrow_mut(); state.current = state.entry.clone();
                let current = state.current.clone().ok_or_else(|| error("NoSuchElementException"))?;
                state.entry = current.link("next"); node_value(Some(current))
            }
            ("remove", []) => {
                let state = self.0.borrow();
                state.owner.unlink_child(state.current.as_ref().ok_or_else(|| error("NullPointerException: current"))?);
                HostValue::Undefined
            }
            ("iterator", []) => object(HostObject::JsonValueIterator(self.clone())),
            _ => return Err(error(format!("No JsonIterator.{name} overload"))),
        })
    }
}

#[derive(Clone, Debug)]
pub struct SharedJsonReader(Rc<()>);
impl SharedJsonReader {
    pub(super) fn new() -> Self { Self(Rc::new(())) }
    pub(super) fn identity_key(&self) -> String { format!("jsonreader:{}", Rc::as_ptr(&self.0) as usize) }
    pub(super) fn class_name(&self) -> &'static str { "arc.util.serialization.JsonReader" }
    pub(super) fn display_string(&self) -> String { format!("arc.util.serialization.JsonReader@{:x}", Rc::as_ptr(&self.0) as usize as i32) }
    pub(super) fn fields(&self) -> &'static [&'static str] { &[] }
    pub(super) fn methods(&self) -> &'static [&'static str] { &["parse"] }
    pub(super) fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        match (name,args) {
            ("parse", [HostValue::String(text)]) => Ok(node_value(Some(SharedJsonValue::parse(text)?))),
            _ => Err(error(format!("No JsonReader.{name} overload"))),
        }
    }
}
pub(super) fn class_fields() -> &'static [&'static str] { &["ValueType"] }
pub(super) fn class_methods() -> &'static [&'static str] { &["<init>"] }
pub(super) fn class_get(name: &str) -> Result<HostValue, HostError> {
    match name { "ValueType" => Ok(object(HostObject::JsonValueTypeClass)), _ => Err(error(format!("JsonValue has no static field '{name}'"))) }
}
pub(super) fn class_call(name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    let value = match (name,args) {
        ("<init>", [HostValue::Object(HostObject::JsonValueType(kind))]) => SharedJsonValue::new(*kind),
        ("<init>", [HostValue::String(value)]) => SharedJsonValue::from_string(Some(value.clone())),
        ("<init>", [HostValue::Null]) => SharedJsonValue::from_string(None),
        ("<init>", [HostValue::Bool(value)]) => SharedJsonValue::from_bool(*value),
        ("<init>", [HostValue::Number(value)]) => SharedJsonValue::from_number(*value),
        ("<init>", [HostValue::Number(value), text]) => {
            let result = SharedJsonValue::from_number(*value); result.set_number(*value, nullable_string(text)?); result
        }
        _ => return Err(error(format!("No JsonValue.{name} overload"))),
    };
    Ok(node_value(Some(value)))
}
pub(super) fn reader_class_call(name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    match (name,args) { ("<init>",[]) => Ok(object(HostObject::JsonReader(SharedJsonReader::new()))), _ => Err(error("No JsonReader constructor overload")) }
}
pub(super) fn type_class_fields() -> &'static [&'static str] {
    &["object", "array", "stringValue", "doubleValue", "longValue", "booleanValue", "nullValue"]
}
pub(super) fn type_class_get(name: &str) -> Result<HostValue, HostError> {
    let kind = match name {
        "object" => JsonValueType::Object, "array" => JsonValueType::Array, "stringValue" => JsonValueType::String,
        "doubleValue" => JsonValueType::Double, "longValue" => JsonValueType::Long,
        "booleanValue" => JsonValueType::Boolean, "nullValue" => JsonValueType::Null,
        _ => return Err(error(format!("No JsonValue.ValueType '{name}'"))),
    };
    Ok(object(HostObject::JsonValueType(kind)))
}

fn node_value(value: Option<SharedJsonValue>) -> HostValue {
    value.map_or(HostValue::Null, |v| object(HostObject::JsonValue(v)))
}
fn string_value(value: Option<String>) -> HostValue { value.map_or(HostValue::Null, HostValue::String) }
fn nullable_string(value: &HostValue) -> Result<Option<String>, HostError> {
    match value { HostValue::Null => Ok(None), HostValue::String(v) => Ok(Some(v.clone())), _ => Err(error("Expected String")) }
}
fn nullable_node(value: &HostValue) -> Result<Option<SharedJsonValue>, HostError> {
    match value {
        HostValue::Null => Ok(None), HostValue::Object(HostObject::JsonValue(v)) => Ok(Some(v.clone())),
        _ => Err(error("Expected JsonValue")),
    }
}
fn java_case_equal(a: &str, b: &str) -> bool {
    // Java equalsIgnoreCase compares character case without locale-sensitive folds.
    a.chars().count() == b.chars().count() && a.chars().zip(b.chars()).all(|(a,b)| {
        fn simple_upper(c: char) -> char { let mut chars = c.to_uppercase(); let first = chars.next().unwrap(); if chars.next().is_none() { first } else { c } }
        fn simple_lower(c: char) -> char { let mut chars = c.to_lowercase(); let first = chars.next().unwrap(); if chars.next().is_none() { first } else { c } }
        a == b || simple_upper(a) == simple_upper(b) || simple_lower(simple_upper(a)) == simple_lower(simple_upper(b))
    })
}
