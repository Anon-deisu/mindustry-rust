// Source: core/src/mindustry/logic/LStatement.java
use super::{LAssembler, ParseError};
use std::collections::HashSet;

/// Lossless statement fields used by the assembler and the visual logic editor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LStatement {
    pub opcode: String,
    pub fields: Vec<String>,
    pub privileged: bool,
}
impl LStatement {
    pub fn invalid() -> Self {
        Self {
            opcode: "noop".into(),
            fields: Vec::new(),
            privileged: false,
        }
    }
    pub fn write(&self) -> String {
        let mut out = self.opcode.clone();
        for field in &self.fields {
            out.push(' ');
            out.push_str(field);
        }
        out
    }
    pub fn copy(&self, status_names: &HashSet<String>) -> Result<Option<Self>, ParseError> {
        let statements = LAssembler::read(&self.write(), true, status_names.clone())?;
        Ok(statements.into_iter().next())
    }
    pub fn sanitize(value: &str) -> String {
        let chars: Vec<char> = value.chars().collect();
        if chars.is_empty() {
            return "null".into();
        }
        if chars.len() == 1 {
            return if matches!(chars[0], '"' | ';' | ' ' | '\n' | '\t' | '#') {
                "invalid".into()
            } else {
                value.into()
            };
        }
        let mut out = String::new();
        if chars[0] == '"' && chars[chars.len() - 1] == '"' {
            out.push('"');
            let mut i = 1;
            while i < chars.len() - 1 {
                let c = chars[i];
                if c == '\\' && i + 1 < chars.len() - 1 {
                    if matches!(chars[i + 1], '"' | '\\' | 'n') {
                        out.push(c);
                        out.push(chars[i + 1]);
                        i += 2;
                        continue;
                    } else if chars[i + 1] == 'u'
                        && i + 5 < chars.len() - 1
                        && chars[i + 2..i + 6].iter().all(|&c| {
                            c.len_utf16() == 1
                                && crate::arc::util::strings::character_digit(c as u16, 16).is_some()
                        })
                    {
                        out.extend(&chars[i..i + 6]);
                        i += 6;
                        continue;
                    }
                }
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    _ => out.push(c),
                }
                i += 1;
            }
            out.push('"');
        } else {
            out.extend(chars.iter().map(|c| match c {
                ';' => 's',
                '"' => '\'',
                ' ' | '\t' | '\n' | '#' => '_',
                _ => *c,
            }));
        }
        out
    }
}

pub const ALIGNS: &[(&str, i32)] = &[
    ("center", 1),
    ("top", 2),
    ("bottom", 4),
    ("left", 8),
    ("right", 16),
    ("topLeft", 10),
    ("topRight", 18),
    ("bottomLeft", 12),
    ("bottomRight", 20),
];
pub fn align(name: &str) -> Option<i32> {
    ALIGNS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, value)| *value)
}
