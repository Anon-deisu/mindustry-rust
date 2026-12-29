// Source: Arc/arc-core/src/arc/util/I18NBundle.java
// Source: Arc/arc-core/src/arc/util/TextFormatter.java
//! Java properties bundles used by the original UI. Locale bundles overlay the base bundle.

use icu_decimal::{DecimalFormatter, input::Decimal};
use icu_locale::Locale;
use std::{borrow::Cow, collections::BTreeMap, fmt::Write};
use writeable::Writeable;

/// TextFormatter receives Object... from scripts, but Rust UI callers already
/// supply strings. Do not localize a numeric-looking string as a Number.
#[derive(Clone, Copy)]
pub(crate) enum FormatArgument<'a> {
    Text(&'a str),
    Integer(i64),
    Float(f32),
    Number(f64),
    Null,
}

impl<'a> From<&'a str> for FormatArgument<'a> {
    fn from(value: &'a str) -> Self {
        Self::Text(value)
    }
}

/// The process default before Vars.loadSettings selects a translation.
/// Android and iOS clients obtain it from their platform display instead.
pub fn system_locale() -> String {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultLocaleName(name: *mut u16, length: i32) -> i32;
        }
        let mut name = [0u16; 85];
        let length = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16(&name[..(length - 1) as usize])
            .unwrap()
            .replace('-', "_")
    }
    #[cfg(not(target_os = "windows"))]
    {
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.is_empty());
        match locale.as_deref().unwrap_or("C").split(['.', '@']).next().unwrap() {
            "C" | "POSIX" => "en_US".into(),
            name => name.replace('-', "_"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Bundle {
    entries: BTreeMap<String, String>,
    locale: String,
    // Locale.getDefault() is independent of the matched translation file.
    default_locale: String,
    parent: Option<Box<Bundle>>,
    // createEmptyBundle uses the simple formatter. setLocale selects MessageFormat
    // for files, including the root bundle whose locale is also the empty string.
    use_message_format: bool,
}

impl Bundle {
    pub fn put(&mut self, key: impl Into<String>, value: impl Into<String>) -> Option<String> {
        self.entries.insert(key.into(), value.into())
    }
    pub fn with_parent(locale: impl Into<String>, parent: Bundle) -> Self {
        Self {
            entries: BTreeMap::new(),
            locale: locale.into(),
            default_locale: parent.default_locale.clone(),
            parent: Some(Box::new(parent)),
            use_message_format: true,
        }
    }
    pub fn locale(&self) -> &str {
        &self.locale
    }
    pub fn default_locale(&self) -> &str {
        &self.default_locale
    }
    pub fn set_default_locale(&mut self, locale: &str) {
        self.default_locale = locale.to_owned();
        if let Some(parent) = self.parent_mut() {
            parent.set_default_locale(locale);
        }
    }
    pub fn parent(&self) -> Option<&Bundle> {
        self.parent.as_deref()
    }
    pub fn parent_mut(&mut self) -> Option<&mut Bundle> {
        self.parent.as_deref_mut()
    }
    /// DataBundleLoader restores this exact layer, leaving its parent identity intact.
    pub fn restore_entries(&mut self, entries: BTreeMap<String, String>) {
        self.entries = entries;
    }
    pub fn parse(source: &str) -> Result<Self, String> {
        Self::parse_locale(source, "")
    }

    /// A locale file can be the first available layer, without a root file.
    pub fn parse_locale(source: &str, locale: &str) -> Result<Self, String> {
        let mut bundle = Self {
            locale: locale.to_owned(),
            default_locale: locale.to_owned(),
            use_message_format: true,
            ..Self::default()
        };
        bundle.overlay(source)?;
        Ok(bundle)
    }

    pub fn overlay(&mut self, source: &str) -> Result<(), String> {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Mode {
            None,
            Slash,
            Unicode,
            Continue,
            KeyDone,
            Ignore,
        }
        let mut mode = Mode::None;
        let mut unicode = 0_u16;
        let mut count = 0;
        let mut buffer = Vec::<u16>::new();
        let mut key_length: Option<usize> = None;
        let mut first_character = true;
        let characters: Vec<u16> = source.encode_utf16().collect();
        let mut index = 0;
        while index < characters.len() {
            let mut character = characters[index];
            index += 1;
            if mode == Mode::Unicode {
                let digit = char::from_u32(character as u32)
                    .and_then(|ch| ch.to_digit(16))
                    .ok_or("Invalid Unicode sequence: illegal character")?;
                unicode = (unicode << 4) + digit as u16;
                count += 1;
                if count < 4 {
                    continue;
                }
                mode = Mode::None;
                buffer.push(unicode);
                continue;
            }
            if mode == Mode::Slash {
                mode = Mode::None;
                match character {
                    13 => {
                        mode = Mode::Continue;
                        continue;
                    }
                    10 => {
                        mode = Mode::Ignore;
                        continue;
                    }
                    98 => character = 8,
                    102 => character = 12,
                    110 => character = 10,
                    114 => character = 13,
                    116 => character = 9,
                    117 => {
                        mode = Mode::Unicode;
                        unicode = 0;
                        count = 0;
                        continue;
                    }
                    _ => {}
                }
            } else {
                match character {
                    35 | 33 if first_character => {
                        while index < characters.len() {
                            let next = characters[index];
                            index += 1;
                            if next == 13 || next == 10 {
                                break;
                            }
                        }
                        continue;
                    }
                    10 if mode == Mode::Continue => {
                        mode = Mode::Ignore;
                        continue;
                    }
                    10 | 13 => {
                        mode = Mode::None;
                        first_character = true;
                        if !buffer.is_empty() || key_length == Some(0) {
                            self.insert_utf16(&buffer, key_length.unwrap_or(buffer.len()))?;
                        }
                        key_length = None;
                        buffer.clear();
                        continue;
                    }
                    92 => {
                        if mode == Mode::KeyDone {
                            key_length = Some(buffer.len());
                        }
                        mode = Mode::Slash;
                        continue;
                    }
                    58 | 61 if key_length.is_none() => {
                        mode = Mode::None;
                        key_length = Some(buffer.len());
                        continue;
                    }
                    _ => {}
                }
                if java_whitespace(character) {
                    if mode == Mode::Continue {
                        mode = Mode::Ignore;
                    }
                    if buffer.is_empty() || Some(buffer.len()) == key_length || mode == Mode::Ignore
                    {
                        continue;
                    }
                    if key_length.is_none() {
                        mode = Mode::KeyDone;
                        continue;
                    }
                }
                if mode == Mode::Ignore || mode == Mode::Continue {
                    mode = Mode::None;
                }
            }
            first_character = false;
            if mode == Mode::KeyDone {
                key_length = Some(buffer.len());
                mode = Mode::None;
            }
            buffer.push(character);
        }
        if mode == Mode::Unicode {
            return Err("Invalid Unicode sequence: expected format \\uxxxx".to_owned());
        }
        if key_length.is_none() && !buffer.is_empty() {
            key_length = Some(buffer.len());
        }
        if let Some(key_length) = key_length {
            if mode == Mode::Slash {
                buffer.push(0);
            }
            self.insert_utf16(&buffer, key_length)?;
        }
        Ok(())
    }

    fn insert_utf16(&mut self, buffer: &[u16], key_length: usize) -> Result<(), String> {
        let key = String::from_utf16(&buffer[..key_length]).map_err(|error| error.to_string())?;
        let value = String::from_utf16(&buffer[key_length..]).map_err(|error| error.to_string())?;
        self.entries.insert(key, value);
        Ok(())
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }
    pub fn into_entries(self) -> BTreeMap<String, String> {
        self.entries
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .get(key)
            .map(String::as_str)
            .or_else(|| self.parent.as_deref().and_then(|parent| parent.get(key)))
    }

    /// I18NBundle.get(key) marks a missing key only after searching every parent.
    pub fn get_or_missing(&self, key: &str) -> Cow<'_, str> {
        match self.get(key) {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(format!("???{key}???")),
        }
    }

    /// Arc Label.setText resolves both prefixes and keeps unregistered labels verbatim.
    pub fn resolve<'a>(&'a self, text: &'a str) -> &'a str {
        text.strip_prefix(['@', '$'])
            .and_then(|key| self.get(key))
            .unwrap_or(text)
    }

    pub fn format(&self, key: &str, arguments: &[&str]) -> String {
        self.format_string(&self.get_or_missing(key), arguments).unwrap()
    }
    pub(crate) fn format_values(&self, key: &str, arguments: &[FormatArgument<'_>]) -> String {
        self.format_arguments(&self.get_or_missing(key), arguments).unwrap()
    }
    /// Both format(key) and formatString use the receiving bundle's formatter,
    /// even when get(key) found the pattern in a parent.
    pub fn format_string(&self, pattern: &str, arguments: &[&str]) -> Result<String, String> {
        self.format_arguments(pattern, arguments)
    }

    pub(crate) fn format_arguments<'a>(
        &self,
        pattern: &str,
        arguments: &[impl Copy + Into<FormatArgument<'a>>],
    ) -> Result<String, String> {
        if self.use_message_format {
            message_format(pattern, arguments, &self.locale)
        } else {
            Self::simple_format(pattern, arguments)
        }
    }

    fn simple_format<'a>(
        pattern: &str,
        arguments: &[impl Copy + Into<FormatArgument<'a>>],
    ) -> Result<String, String> {
        let mut output = String::new();
        let mut placeholder = -1_i32;
        let mut previous = '\0';
        let mut chars = pattern.chars().peekable();
        while let Some(character) = chars.next() {
            if placeholder < 0 {
                if character == '{' {
                    if chars.peek() == Some(&'{') {
                        chars.next();
                        output.push('{');
                    } else {
                        placeholder = 0;
                    }
                } else {
                    output.push(character);
                }
            } else if character == '}' {
                if placeholder as usize >= arguments.len() {
                    return Err(format!("Argument index out of bounds: {placeholder}"));
                }
                if previous == '{' {
                    return Err("Missing argument index after a left curly brace".into());
                }
                match arguments[placeholder as usize].into() {
                    FormatArgument::Text(text) => output.push_str(text),
                    FormatArgument::Integer(value) => write!(output, "{value}").unwrap(),
                    FormatArgument::Float(value) => output.push_str(
                        &crate::arc::util::floating_decimal::float_to_java_string(value),
                    ),
                    FormatArgument::Number(value) => output.push_str(
                        &crate::arc::util::floating_decimal::double_to_java_string(value),
                    ),
                    FormatArgument::Null => output.push_str("null"),
                }
                placeholder = -1;
            } else {
                if !character.is_ascii_digit() {
                    return Err(format!(
                        "Unexpected '{character}' while parsing argument index"
                    ));
                }
                placeholder = placeholder
                    .wrapping_mul(10)
                    .wrapping_add(character as i32 - '0' as i32);
            }
            previous = character;
        }
        if placeholder >= 0 {
            return Err("Unmatched braces in the pattern.".into());
        }
        Ok(output)
    }
}

/// Arc's replaceEscapeChars quotes a whole run of escaped left braces together.
/// A literal apostrophe must survive MessageFormat's own quote processing.
fn escape_message_pattern(pattern: &str) -> Cow<'_, str> {
    if !pattern.contains('\'') && !pattern.contains("{{") {
        return Cow::Borrowed(pattern);
    }
    let mut escaped = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\'' => escaped.push_str("''"),
            '{' => {
                let mut count = 1;
                while chars.next_if_eq(&'{').is_some() {
                    count += 1;
                }
                if count >= 2 {
                    escaped.push('\'');
                    escaped.extend(std::iter::repeat_n('{', count / 2));
                    escaped.push('\'');
                }
                if count % 2 != 0 {
                    escaped.push('{');
                }
            }
            _ => escaped.push(ch),
        }
    }
    Cow::Owned(escaped)
}

/// MessageFormat.applyPattern and subformat for the arguments supplied by Bundle.
/// The inserted text is not itself a pattern. Absent arguments use the parsed decimal
/// index, not an exception or an empty replacement.
fn message_format<'a>(
    pattern: &str,
    arguments: &[impl Copy + Into<FormatArgument<'a>>],
    locale: &str,
) -> Result<String, String> {
    let pattern = escape_message_pattern(pattern);
    let mut output = String::with_capacity(pattern.len());
    let mut chars = pattern.char_indices().peekable();
    let mut quoted = false;
    while let Some((start, ch)) = chars.next() {
        match ch {
            '\'' if chars.next_if(|&(_, c)| c == '\'').is_some() => output.push('\''),
            '\'' => quoted = !quoted,
            '{' if !quoted => {
                let mut depth = 0;
                let end = loop {
                    match chars.next() {
                        Some((_, '\'')) => quoted = !quoted,
                        Some((_, '{')) if !quoted => depth += 1,
                        Some((end, '}')) if !quoted && depth == 0 => break end,
                        Some((_, '}')) if !quoted => depth -= 1,
                        Some(_) => {}
                        // applyPattern only raises an unmatched-brace error at depth zero.
                        None if depth != 0 => return Ok(output),
                        None => return Err("Unmatched braces in the pattern.".into()),
                    }
                };
                let mut fields = pattern[start + 1..end].splitn(3, ',');
                let raw = fields.next().unwrap();
                let index = i32::try_from(crate::arc::util::strings::parse_long(raw, i64::MIN))
                    .map_err(|_| format!("can't parse argument number: {raw}"))?;
                if index < 0 {
                    return Err(format!("negative argument number: {index}"));
                }
                let kind = fields.next().unwrap_or("").trim_matches(|c| c <= ' ');
                let numeric =
                    kind.eq_ignore_ascii_case("number") || kind.eq_ignore_ascii_case("choice");
                let date = kind.eq_ignore_ascii_case("date") || kind.eq_ignore_ascii_case("time");
                if !kind.is_empty() && !numeric && !date {
                    return Err(format!("unknown format type: {kind}"));
                }
                match arguments.get(index as usize).copied().map(Into::into) {
                    None => write!(output, "{{{index}}}").unwrap(),
                    Some(FormatArgument::Null) => output.push_str("null"),
                    Some(_) if date => return Err("Cannot format given Object as a Date".into()),
                    Some(FormatArgument::Text(_)) if numeric => {
                        return Err("Cannot format given Object as a Number".into());
                    }
                    Some(FormatArgument::Text(value)) => output.push_str(value),
                    Some(value) => {
                        if kind.eq_ignore_ascii_case("choice") {
                            return Err("Unsupported choice format".into());
                        }
                        let style = fields.next().unwrap_or("").trim_matches(|c| c <= ' ');
                        output.push_str(&message_number(value, locale, style)?);
                    }
                }
            }
            _ => output.push(ch),
        }
    }
    Ok(output)
}

/// MessageFormat uses NumberFormat.getInstance for a bare Number: grouping,
/// at most three fractional digits, half-even rounding. The locale belongs
/// to the receiving bundle, not to the parent in which a key was found.
fn message_number(value: FormatArgument<'_>, locale: &str, style: &str) -> Result<String, String> {
    let precision = if style.is_empty() {
        3
    } else if style.eq_ignore_ascii_case("integer") {
        0
    } else {
        return Err(format!("Unsupported number format: {style}"));
    };
    let locale = match locale {
        "" | "router" => Locale::UNKNOWN,
        name => Locale::try_from_str(&name.replace('_', "-")).map_err(|e| e.to_string())?,
    };
    let formatter = DecimalFormatter::try_new((&locale).into(), Default::default())
        .map_err(|e| e.to_string())?;
    // NumberFormat.format(Object) takes Long/Integer through the exact long
    // overload. Float goes through Number.doubleValue(), not Float.toString().
    let value = match value {
        FormatArgument::Integer(value) => {
            return Ok(formatter.format(&Decimal::from(value)).write_to_string().into_owned());
        }
        FormatArgument::Float(value) => f64::from(value),
        FormatArgument::Number(value) => value,
        FormatArgument::Null | FormatArgument::Text(_) => unreachable!(),
    };
    if value.is_nan() {
        return Ok("NaN".into());
    }
    if value.is_infinite() {
        return Ok(if value.is_sign_negative() { "-∞" } else { "∞" }.into());
    }
    // DecimalFormat emits the significant digits of large integral doubles
    // rather than expanding their binary representation with spurious digits.
    let digits = if value.fract() == 0.0 {
        crate::arc::util::floating_decimal::double_to_java_string(value)
    } else {
        format!("{value:.precision$}")
    };
    let mut decimal = Decimal::try_from_str(&digits).map_err(|e| e.to_string())?;
    decimal.trim_end();
    Ok(formatter.format(&decimal).write_to_string().into_owned())
}

pub(super) fn java_whitespace(character: impl Into<u32>) -> bool {
    matches!(character.into(), 0x0009..=0x000d | 0x001c..=0x0020 | 0x1680 | 0x2000..=0x2006
        | 0x2008..=0x200a | 0x2028 | 0x2029 | 0x205f | 0x3000)
}
