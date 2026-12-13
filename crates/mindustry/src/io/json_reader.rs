// Source: Arc/arc-core/src/arc/util/serialization/JsonReader.java
// Source: Arc/arc-core/src/arc/util/serialization/Jval.java
//! Arc's minimal JSON and Jval's HJSON are distinct input dialects.
use serde_json::{Number, Value as SerdeValue};
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}:{}", self.message, self.line, self.column)
    }
}
impl std::error::Error for ParseError {}

/// Jval's ArrayMap retains duplicate object entries as well as insertion order.
#[derive(Clone, Debug)]
pub enum Jval {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Jval>),
    Object(Vec<(String, Jval)>),
}
impl Jval {
    pub fn into_serde(self) -> SerdeValue {
        match self {
            Self::Null => SerdeValue::Null,
            Self::Bool(value) => SerdeValue::Bool(value),
            Self::Number(value) => SerdeValue::Number(value),
            Self::String(value) => SerdeValue::String(value),
            Self::Array(values) => {
                SerdeValue::Array(values.into_iter().map(Self::into_serde).collect())
            }
            Self::Object(values) => SerdeValue::Object(
                values
                    .into_iter()
                    .map(|(key, value)| (key, value.into_serde()))
                    .collect(),
            ),
        }
    }
    pub fn to_plain(&self) -> String {
        let mut output = String::new();
        self.write_plain(&mut output);
        output
    }
    fn write_plain(&self, output: &mut String) {
        match self {
            Self::Null => output.push_str("null"),
            Self::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
            Self::Number(value) => output.push_str(&number_plain(value)),
            Self::String(value) => write_string(value, output),
            Self::Array(values) => {
                output.push('[');
                for (index, value) in values.iter().enumerate() {
                    if index != 0 {
                        output.push(',');
                    }
                    value.write_plain(output);
                }
                output.push(']');
            }
            Self::Object(values) => {
                output.push('{');
                for (index, (key, value)) in values.iter().enumerate() {
                    if index != 0 {
                        output.push(',');
                    }
                    write_string(key, output);
                    output.push(':');
                    value.write_plain(output);
                }
                output.push('}');
            }
        }
    }
}
pub fn parse(text: &str) -> Result<SerdeValue, ParseError> {
    parse_document(text).map(Jval::into_serde)
}
pub fn parse_hjson(text: &str) -> Result<SerdeValue, ParseError> {
    parse_hjson_document(text).map(Jval::into_serde)
}
/// JsonReader.parse(...).asStringArray: scalar numbers and booleans are converted;
/// null stays null. The array conversion uses numeric values, not child lexemes.
pub fn parse_string_array(text: &str) -> Result<Vec<Option<String>>, ParseError> {
    string_array(text, false)
}

/// Json.readValue(String[].class) uses JsonValue.asString on each element.
/// Unlike asStringArray, that keeps the original spelling of numeric labels.
pub(crate) fn read_string_array(text: &str) -> Result<Vec<String>, ParseError> {
    Ok(string_array(text, true)?.into_iter().flatten().collect())
}

fn string_array(text: &str, preserve_number_text: bool) -> Result<Vec<Option<String>>, ParseError> {
    let mut parser = Parser::new(text, false);
    parser.space();
    if !parser.take('[') {
        return Err(parser.error("Value is not an array"));
    }
    parser.is_array = true;
    let mut values = Vec::new();
    parser.space();
    while !parser.take(']') {
        let start = parser.index;
        let quoted = parser.current() == Some('"');
        let value = parser.value()?;
        let converted = match value {
            Jval::Null => None,
            Jval::Bool(value) => Some(value.to_string()),
            Jval::Number(_) if preserve_number_text => {
                let raw: String = parser.chars[start..parser.index].iter().collect();
                Some(raw.trim_end().to_owned())
            }
            Jval::Number(value) => Some(if value.is_f64() {
                crate::arc::util::floating_decimal::double_to_java_string(value.as_f64().unwrap())
            } else {
                value.to_string()
            }),
            Jval::String(value) => {
                // JsonReader accepts overflowing Double.parseDouble numbers; serde Number cannot hold them.
                let raw: String = parser.chars[start..parser.index].iter().collect();
                if !preserve_number_text && !quoted
                    && raw.trim().contains(['.', 'e', 'E'])
                    && raw
                        .trim()
                        .chars()
                        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'))
                {
                    match raw.trim().parse::<f64>() {
                        Ok(number) if !number.is_finite() => Some(
                            if number.is_sign_negative() {
                                "-Infinity"
                            } else {
                                "Infinity"
                            }
                            .into(),
                        ),
                        _ => Some(value),
                    }
                } else {
                    Some(value)
                }
            }
            Jval::Array(_) | Jval::Object(_) => {
                return Err(parser.error("Value cannot be converted to string"));
            }
        };
        values.push(converted);
        parser.space();
        if parser.take(',') {
            parser.space();
        }
        if parser.current().is_none() {
            return Err(parser.error("End of input while parsing an array"));
        }
    }
    parser.end(Jval::Null)?;
    Ok(values)
}

pub fn normalize_hjson(text: &str) -> Result<String, ParseError> {
    Ok(parse_hjson_document(text)?.to_plain())
}

fn write_string(value: &str, output: &mut String) {
    output.push('"');
    for c in value.chars() {
        match c {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\t' => output.push_str("\\t"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\u{c}' => output.push_str("\\f"),
            '\u{8}' => output.push_str("\\b"),
            _ => output.push(c),
        }
    }
    output.push('"');
}
fn number_plain(number: &Number) -> String {
    if number.is_i64() || number.is_u64() {
        return number.to_string();
    }
    let value = number.as_f64().unwrap();
    if value == 0.0 || (0.001..10_000_000.0).contains(&value.abs()) {
        return value.to_string();
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap();
    format!(
        "{mantissa}{}e{exponent}",
        if mantissa.contains('.') { "" } else { ".0" }
    )
}

pub fn parse_document(text: &str) -> Result<Jval, ParseError> {
    parse_document_with_string_fields(text, &[])
}

/// Json.readValue(String.class) uses JsonValue.asString, which retains the
/// original numeric token. Only the requested fields of the root object use it.
pub(super) fn parse_document_with_string_fields(
    text: &str,
    string_fields: &[&str],
) -> Result<Jval, ParseError> {
    let mut parser = Parser::new(text, false);
    parser.space();
    let value = match parser.current() {
        Some('{') => parser.object(false, string_fields)?,
        _ => parser.value()?,
    };
    parser.end(value)
}
pub fn parse_hjson_document(text: &str) -> Result<Jval, ParseError> {
    let mut parser = Parser::new(text, true);
    parser.space();
    if matches!(parser.current(), Some('[' | '{')) {
        let value = parser.value()?;
        return parser.end(value);
    }
    // Hparser's root grammar permits either a braceless object or a single value.
    let root_start = parser.index;
    match parser.object(true, &[]).and_then(|v| parser.end(v)) {
        Ok(value) => Ok(value),
        Err(object_error) => {
            parser.index = root_start;
            match parser.value().and_then(|v| parser.end(v)) {
                Ok(value) => Ok(value),
                Err(_) => Err(object_error),
            }
        }
    }
}

struct Parser {
    chars: Vec<char>,
    index: usize,
    hjson: bool,
    is_array: bool,
}
impl Parser {
    fn new(text: &str, hjson: bool) -> Self {
        Self {
            chars: text.chars().collect(),
            index: 0,
            hjson,
            is_array: false,
        }
    }
    fn current(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }
    fn peek(&self) -> Option<char> {
        self.chars.get(self.index + 1).copied()
    }
    fn advance(&mut self) {
        self.index += usize::from(self.index < self.chars.len());
    }
    fn take(&mut self, c: char) -> bool {
        if self.current() == Some(c) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn error(&self, message: impl Into<String>) -> ParseError {
        let prefix = &self.chars[..self.index.min(self.chars.len())];
        let line = 1 + prefix.iter().filter(|&&c| c == '\n').count();
        let start = prefix.iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        ParseError {
            message: message.into(),
            offset: prefix.iter().map(|c| c.len_utf16()).sum(),
            line,
            column: prefix[start..].iter().map(|c| c.len_utf16()).sum(),
        }
    }
    fn end(&mut self, value: Jval) -> Result<Jval, ParseError> {
        self.space();
        if self.current().is_some() {
            return Err(self.error("Extra characters in input"));
        }
        Ok(value)
    }
    fn space(&mut self) {
        loop {
            while self
                .current()
                .is_some_and(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
            {
                self.advance();
            }
            if self.current() == Some('#') && self.hjson
                || self.current() == Some('/') && self.peek() == Some('/')
            {
                while self.current().is_some_and(|c| c != '\n') {
                    self.advance();
                }
            } else if self.current() == Some('/') && self.peek() == Some('*') {
                self.advance();
                self.advance();
                while self.current().is_some()
                    && !(self.current() == Some('*') && self.peek() == Some('/'))
                {
                    self.advance();
                }
                self.advance();
                self.advance();
            } else {
                break;
            }
        }
    }
    fn value(&mut self) -> Result<Jval, ParseError> {
        match self.current() {
            Some('"') => Ok(Jval::String(self.string(true)?)),
            Some('\'') if self.hjson => Ok(Jval::String(self.string(true)?)),
            Some('{') => self.object(false, &[]),
            Some('[') => self.array(),
            Some(_) => self.bare_value(),
            None => Err(self.error("Unexpected end of input")),
        }
    }
    fn object(&mut self, braceless: bool, string_fields: &[&str]) -> Result<Jval, ParseError> {
        if !braceless {
            self.advance();
        }
        let mut object = Vec::new();
        self.space();
        loop {
            if braceless && self.current().is_none() || !braceless && self.take('}') {
                break;
            }
            if self.current().is_none() {
                return Err(self.error("End of input while parsing an object"));
            }
            let key = self.name()?;
            self.space();
            if !self.take(':') {
                return Err(self.error("Expected ':'"));
            }
            self.space();
            let start = self.index;
            let mut value = self.value()?;
            if string_fields.contains(&key.as_str())
                && matches!(value, Jval::Number(_) | Jval::Bool(_))
            {
                let raw: String = self.chars[start..self.index].iter().collect();
                value = Jval::String(raw.trim_end().to_owned());
            }
            object.push((key, value));
            self.space();
            if self.take(',') {
                self.space();
            }
        }
        Ok(Jval::Object(object))
    }
    fn array(&mut self) -> Result<Jval, ParseError> {
        self.is_array = true;
        self.advance();
        self.space();
        let mut values = Vec::new();
        if self.take(']') {
            return Ok(Jval::Array(values));
        }
        loop {
            self.space();
            values.push(self.value()?);
            self.space();
            if self.take(',') {
                self.space();
            }
            if self.take(']') {
                break;
            }
            if self.current().is_none() {
                return Err(self.error("End of input while parsing an array"));
            }
        }
        self.is_array = false;
        Ok(Jval::Array(values))
    }
    fn name(&mut self) -> Result<String, ParseError> {
        if self.current() == Some('"') || self.hjson && self.current() == Some('\'') {
            return self.string(false);
        }
        let mut name = String::new();
        let mut space = None;
        while let Some(c) = self.current() {
            if c == ':' {
                if name.is_empty() {
                    return Err(self.error("Found ':' but no key name"));
                }
                if self.hjson && space.is_some_and(|position| position != name.len()) {
                    return Err(self.error("Found whitespace in key name"));
                }
                return if self.hjson {
                    Ok(name)
                } else {
                    self.unescape(name.trim_end()).map(|s| s.to_owned())
                };
            }
            if self.hjson {
                if matches!(c, ' ' | '\t' | '\r' | '\n') {
                    if space.is_none() {
                        space = Some(name.len());
                    }
                } else if c < ' ' {
                    return Err(self.error("Name is not closed"));
                } else if punctuator(c) {
                    return Err(self.error("Punctuator where key name was expected"));
                } else {
                    name.push(c);
                }
            } else {
                if matches!(c, '\r' | '\n') || c == '/' && matches!(self.peek(), Some('/' | '*')) {
                    break;
                }
                name.push(c);
            }
            self.advance();
        }
        Err(self.error("Name is not closed"))
    }
    fn bare_value(&mut self) -> Result<Jval, ParseError> {
        let first = self
            .current()
            .ok_or_else(|| self.error("Unexpected end of input"))?;
        if punctuator(first) {
            return Err(self.error("Punctuator where value was expected"));
        }
        let mut text = String::new();
        if !self.hjson {
            while let Some(c) = self.current() {
                if matches!(c, '}' | ']' | ',' | '\r' | '\n')
                    || c == '/' && matches!(self.peek(), Some('/' | '*'))
                {
                    break;
                }
                text.push(c);
                self.advance();
            }
            let text = self.unescape(text.trim_end())?;
            return Ok(minimal_scalar(&text).unwrap_or(Jval::String(text)));
        }
        text.push(first);
        self.advance();
        loop {
            let c = self.current();
            let comment =
                c == Some('#') || c == Some('/') && matches!(self.peek(), Some('/' | '*'));
            let eol = c.is_none()
                || matches!(c, Some('\r' | '\n' | ']' | '}'))
                || c == Some(',') && self.is_array
                || comment;
            let stop = eol
                || matches!(c, Some(',' | '}' | '#'))
                || c == Some('/') && matches!(self.peek(), Some('/' | '*'));
            if stop {
                if let Some(value) = hjson_scalar(text.trim_matches(|c| c <= ' ')) {
                    return Ok(value);
                }
                if eol {
                    if text.ends_with(',') {
                        text.pop();
                    }
                    return Ok(Jval::String(text.trim_matches(|c| c <= ' ').to_owned()));
                }
            }
            if let Some(c) = c {
                text.push(c);
                self.advance();
            }
        }
    }
    fn string(&mut self, multiline: bool) -> Result<String, ParseError> {
        let quote = self.current().unwrap();
        let opening = self.index;
        self.advance();
        if self.hjson
            && multiline
            && quote == '\''
            && self.current() == Some('\'')
            && self.peek() == Some('\'')
        {
            self.advance();
            self.advance();
            return self.multiline_string(opening);
        }
        let mut units = Vec::new();
        while let Some(c) = self.current() {
            self.advance();
            if c == quote {
                return String::from_utf16(&units)
                    .map_err(|_| self.error("Unpaired UTF-16 surrogate"));
            }
            if c == '\\' {
                self.escape(&mut units)?;
            } else {
                let mut buffer = [0; 2];
                units.extend_from_slice(c.encode_utf16(&mut buffer));
            }
        }
        if self.hjson {
            String::from_utf16(&units).map_err(|_| self.error("Unpaired UTF-16 surrogate"))
        } else {
            Err(self.error("Unclosed string"))
        }
    }
    fn escape(&mut self, units: &mut Vec<u16>) -> Result<(), ParseError> {
        let c = self
            .current()
            .ok_or_else(|| self.error("Unexpected end of escape"))?;
        self.advance();
        let decoded = match c {
            '"' | '/' | '\\' => c,
            '\'' | '#' if self.hjson => c,
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let mut unit = 0;
                for _ in 0..4 {
                    let digit = self
                        .current()
                        .and_then(|c| c.to_digit(16))
                        .ok_or_else(|| self.error("Expected hexadecimal digit"))?;
                    unit = (unit << 4) | digit as u16;
                    self.advance();
                }
                units.push(unit);
                return Ok(());
            }
            _ => return Err(self.error(format!("Illegal escaped character: \\{c}"))),
        };
        units.push(decoded as u16);
        Ok(())
    }
    fn unescape(&self, text: &str) -> Result<String, ParseError> {
        let mut parser = Parser::new(text, self.hjson);
        let mut units = Vec::new();
        while let Some(c) = parser.current() {
            parser.advance();
            if c == '\\' {
                if parser.current().is_none() {
                    break;
                }
                parser.escape(&mut units)?;
            } else {
                let mut buffer = [0; 2];
                units.extend_from_slice(c.encode_utf16(&mut buffer));
            }
        }
        String::from_utf16(&units).map_err(|_| self.error("Unpaired UTF-16 surrogate"))
    }
    fn multiline_string(&mut self, opening: usize) -> Result<String, ParseError> {
        let start = self.chars[..opening]
            .iter()
            .rposition(|&c| c == '\n')
            .map_or(0, |i| i + 1);
        let indent: usize = self.chars[start..opening]
            .iter()
            .map(|c| c.len_utf16())
            .sum();
        while self
            .current()
            .is_some_and(|c| matches!(c, ' ' | '\t' | '\r'))
        {
            self.advance();
        }
        if self.take('\n') {
            self.skip_indent(indent);
        }
        let mut text = String::new();
        let mut quotes = 0;
        loop {
            match self.current() {
                None => return Err(self.error("Bad multiline string")),
                Some('\'') => {
                    quotes += 1;
                    self.advance();
                    if quotes == 3 {
                        if text.ends_with('\n') {
                            text.pop();
                        }
                        return Ok(text);
                    }
                }
                Some(c) => {
                    for _ in 0..quotes {
                        text.push('\'');
                    }
                    quotes = 0;
                    if c == '\n' {
                        text.push(c);
                        self.advance();
                        self.skip_indent(indent);
                    } else {
                        if c != '\r' {
                            text.push(c);
                        }
                        self.advance();
                    }
                }
            }
        }
    }
    fn skip_indent(&mut self, indent: usize) {
        for _ in 0..indent {
            if self
                .current()
                .is_some_and(|c| matches!(c, ' ' | '\t' | '\r'))
            {
                self.advance();
            } else {
                break;
            }
        }
    }
}
fn punctuator(c: char) -> bool {
    matches!(c, '{' | '}' | '[' | ']' | ',' | ':')
}
fn keywords(text: &str) -> Option<Jval> {
    match text {
        "null" => Some(Jval::Null),
        "true" => Some(Jval::Bool(true)),
        "false" => Some(Jval::Bool(false)),
        _ => None,
    }
}
fn minimal_scalar(text: &str) -> Option<Jval> {
    if let Some(value) = keywords(text) {
        return Some(value);
    }
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'))
    {
        return None;
    }
    if text.contains(['.', 'e', 'E']) {
        text.parse::<f64>()
            .ok()
            .and_then(Number::from_f64)
            .map(Jval::Number)
    } else {
        text.parse::<i64>().ok().map(|n| Jval::Number(n.into()))
    }
}
fn hjson_scalar(text: &str) -> Option<Jval> {
    if let Some(value) = keywords(text) {
        return Some(value);
    }
    // serde_json's numeric syntax matches Hparser's leading-zero/fraction/exponent checks.
    let value: SerdeValue = serde_json::from_str(text).ok()?;
    if !value.is_number() {
        return None;
    }
    if !text.contains(['.', 'e', 'E']) {
        if let Ok(value) = text.parse::<i64>() {
            return Some(Jval::Number(value.into()));
        }
    }
    text.parse::<f64>()
        .ok()
        .and_then(Number::from_f64)
        .map(Jval::Number)
}
