//! Java properties bundles used by the original UI. Locale bundles overlay the base bundle.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Bundle {
    entries: BTreeMap<String, String>,
    locale: String,
    parent: Option<Box<Bundle>>,
}

impl Bundle {
    pub fn put(&mut self, key: impl Into<String>, value: impl Into<String>) -> Option<String> {
        self.entries.insert(key.into(), value.into())
    }
    pub fn with_parent(locale: impl Into<String>, parent: Bundle) -> Self {
        Self {
            entries: BTreeMap::new(),
            locale: locale.into(),
            parent: Some(Box::new(parent)),
        }
    }
    pub fn locale(&self) -> &str {
        &self.locale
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
        let mut bundle = Self::default();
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

    /// Arc Label.setText resolves both prefixes and keeps unregistered labels verbatim.
    pub fn resolve<'a>(&'a self, text: &'a str) -> &'a str {
        text.strip_prefix(['@', '$'])
            .and_then(|key| self.get(key))
            .unwrap_or(text)
    }

    pub fn format(&self, key: &str, arguments: &[&str]) -> String {
        // Arc I18NBundle.format calls get(key), not getNotNull(key).
        let missing;
        let pattern = match self.get(key) {
            Some(pattern) => pattern,
            None => {
                missing = format!("???{key}???");
                &missing
            }
        };
        self.format_string(pattern, arguments).unwrap()
    }
    /// Arc TextFormatter.simpleFormat's IllegalArgumentException path is exposed so source
    /// callers such as MapObjective.Timer can perform their own documented recovery.
    pub fn format_string(&self, pattern: &str, arguments: &[&str]) -> Result<String, String> {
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
                output.push_str(arguments[placeholder as usize]);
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

pub(super) fn java_whitespace(character: impl Into<u32>) -> bool {
    matches!(character.into(), 0x0009..=0x000d | 0x001c..=0x0020 | 0x1680 | 0x2000..=0x2006
        | 0x2008..=0x200a | 0x2028 | 0x2029 | 0x205f | 0x3000)
}
