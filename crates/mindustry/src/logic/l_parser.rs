// Source: core/src/mindustry/logic/LParser.java
use super::{LAssembler, LExecutor, LStatement, l_statements};
use crate::arc::util::strings;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseError(pub String);
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Invalid code. {}", self.0)
    }
}
impl std::error::Error for ParseError {}

pub struct LParser {
    chars: Vec<u16>,
    pos: usize,
    pub privileged: bool,
    pub max_instructions: usize,
    pub status_names: HashSet<String>,
}
impl LParser {
    pub fn new(text: &str, privileged: bool) -> Self {
        Self {
            chars: text
                .encode_utf16()
                .map(|c| if c == 13 { 10 } else { c })
                .collect(),
            pos: 0,
            privileged,
            max_instructions: LExecutor::MAX_INSTRUCTIONS,
            status_names: HashSet::new(),
        }
    }
    fn string(&mut self) -> Result<String, ParseError> {
        let from = self.pos;
        let mut utf_len = 0;
        self.pos += 1;
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            if c == 92 && self.pos + 1 < self.chars.len() {
                let next = self.chars[self.pos + 1];
                if matches!(next, 110 | 34 | 92) {
                    utf_len += utf16size(next);
                    self.pos += 2;
                    continue;
                }
                if next == 117 {
                    let Some(value) = self.chars
                        .get(self.pos + 2..self.pos + 6)
                        .and_then(unicode_escape)
                    else {
                        return Err(ParseError(
                            "Invalid \\u escape; expected 4 hex digits.".into(),
                        ));
                    };
                    utf_len += utf16size(value);
                    self.pos += 6;
                    continue;
                }
            }
            if c == 10 {
                return Err(ParseError(
                    "Missing closing quote \" before end of line.".into(),
                ));
            }
            if c == 34 {
                break;
            }
            utf_len += utf16size(c);
            self.pos += 1;
        }
        if self.pos == self.chars.len() {
            return Err(ParseError(
                "Missing closing quote \" before end of file.".into(),
            ));
        }
        if utf_len > 65535 {
            return Err(ParseError("String value too long.".into()));
        }
        self.pos += 1;
        Ok(String::from_utf16(&self.chars[from..self.pos]).unwrap())
    }
    fn tokens(&mut self) -> Result<Vec<String>, ParseError> {
        let mut tokens = Vec::new();
        let mut expect_next = false;
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            if tokens.len() >= 16 {
                return Err(ParseError(
                    "Line too long; may only contain 16 tokens".into(),
                ));
            }
            if matches!(c, 10 | 59) {
                break;
            }
            if expect_next && !matches!(c, 32 | 35 | 9) {
                return Err(ParseError("Expected space after string/token.".into()));
            }
            expect_next = false;
            match c {
                35 => {
                    while self.pos < self.chars.len() {
                        self.pos += 1;
                        if self.chars[self.pos - 1] == 10 {
                            break;
                        }
                    }
                    break;
                }
                34 => {
                    tokens.push(self.string()?);
                    expect_next = true;
                }
                32 | 9 => self.pos += 1,
                _ => {
                    let from = self.pos;
                    while self.pos < self.chars.len()
                        && !matches!(self.chars[self.pos], 10 | 32 | 35 | 9 | 59 | 34)
                    {
                        self.pos += 1;
                    }
                    tokens.push(String::from_utf16(&self.chars[from..self.pos]).unwrap());
                    expect_next = true;
                }
            }
        }
        Ok(tokens)
    }
    pub fn parse(mut self) -> Result<Vec<LStatement>, ParseError> {
        let mut statements = Vec::new();
        let mut labels = HashMap::new();
        let mut jumps = Vec::new();
        while self.pos < self.chars.len() && statements.len() < self.max_instructions {
            if matches!(self.chars[self.pos], 10 | 59 | 32) {
                self.pos += 1;
                continue;
            }
            let mut tokens = self.tokens()?;
            if tokens.is_empty() {
                continue;
            }
            if tokens[0] == "op" && tokens.len() > 1 {
                if tokens[1] == "atan2" {
                    tokens[1] = "angle".into();
                }
                if tokens[1] == "dst" {
                    tokens[1] = "len".into();
                }
            }
            if tokens[0] == "status" && tokens.len() > 2 && self.status_names.contains(&tokens[2]) {
                tokens[2] = format!("@status-{}", tokens[2]);
            }
            if tokens.len() == 1 && tokens[0].ends_with(':') {
                if labels.len() >= 500 {
                    return Err(ParseError("Too many jump locations. Max jumps: 500".into()));
                }
                let label = tokens[0][..tokens[0].len() - 1].to_owned();
                if labels.insert(label.clone(), statements.len()).is_some() {
                    return Err(ParseError(format!(
                        "Jump label already defined: \"{label}\"."
                    )));
                }
                continue;
            }
            let mut label = None;
            // Strings.canParseInt reserves Integer.MIN_VALUE for labels.
            if tokens[0] == "jump"
                && tokens.len() > 1
                && strings::parse_int(&tokens[1], i32::MIN) == i32::MIN
            {
                label = Some(std::mem::replace(&mut tokens[1], "-1".into()));
            }
            for token in tokens.iter_mut().skip(1) {
                if token == "@configure" {
                    *token = "@config".into();
                }
                if token == "configure" {
                    *token = "config".into();
                }
            }
            let mut statement = if let Some(statement) = l_statements::read(&tokens) {
                statement
            } else {
                let parser = LAssembler::custom_parsers()
                    .read()
                    .unwrap()
                    .get(&tokens[0])
                    .cloned();
                match parser {
                    Some(parse) => parse(tokens)?,
                    None => LStatement::invalid(),
                }
            };
            if !self.privileged && statement.privileged {
                statement = LStatement::invalid();
            }
            if statement.opcode == "jump" {
                if let Some(label) = label {
                    jumps.push((statements.len(), label));
                }
            }
            statements.push(statement);
        }
        for (index, label) in jumps {
            let destination = labels.get(&label).ok_or_else(|| ParseError(format!("Undefined jump location: \"{label}\". Make sure the jump label exists and is typed correctly.")))?;
            statements[index].fields[0] = destination.to_string();
        }
        Ok(statements)
    }
}

/// The parser validates the four UTF-16 units and retains their source spelling.
pub(super) fn unicode_escape(digits: &[u16]) -> Option<u16> {
    digits.iter().try_fold(0u16, |value, &unit| {
        Some(value << 4 | strings::character_digit(unit, 16)? as u16)
    })
}

pub const fn utf16size(c: u16) -> usize {
    if c != 0 && c < 0x80 {
        1
    } else if c < 0x800 {
        2
    } else {
        3
    }
}
