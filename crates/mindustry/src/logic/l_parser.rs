// Source: core/src/mindustry/logic/LParser.java
use super::{LAssembler, LStatement, l_statements};
use crate::arc::util::strings::{character_digit, parse_int};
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
            max_instructions: super::LExecutor::MAX_INSTRUCTIONS,
            status_names: HashSet::new(),
        }
    }
    pub fn with_globals(text: &str, privileged: bool, globals: &super::GlobalVars) -> Self {
        let mut parser = Self::new(text, privileged);
        parser.status_names = globals
            .vars
            .keys()
            .filter_map(|name| name.strip_prefix("@status-").map(str::to_owned))
            .collect();
        parser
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
                    if self.pos + 5 >= self.chars.len() {
                        return Err(ParseError(
                            "Invalid \\u escape; expected 4 hex digits.".into(),
                        ));
                    }
                    let mut value = 0;
                    for &c in &self.chars[self.pos + 2..self.pos + 6] {
                        let Some(digit) = character_digit(c, 16) else {
                            return Err(ParseError(
                                "Invalid \\u escape; expected 4 hex digits.".into(),
                            ));
                        };
                        value = value << 4 | digit as u16;
                    }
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
            // Arc Strings.canParseInt treats Integer.MIN_VALUE as a label.
            let label = if tokens[0] == "jump"
                && tokens.len() > 1
                && parse_int(&tokens[1], i32::MIN) == i32::MIN
            {
                Some(std::mem::replace(&mut tokens[1], "-1".into()))
            } else {
                None
            };
            for token in tokens.iter_mut().skip(1) {
                if token == "@configure" {
                    *token = "@config".into();
                }
                if token == "configure" {
                    *token = "config".into();
                }
            }
            // LogicIO returns null only for an unknown name. A malformed
            // built-in instruction remains a noop, even if a mod uses its name.
            let mut statement = l_statements::read_builtin(&tokens)
                .or_else(|| LAssembler::parse_custom(&tokens))
                .unwrap_or_else(LStatement::invalid);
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
pub const fn utf16size(c: u16) -> usize {
    if c != 0 && c < 0x80 {
        1
    } else if c < 0x800 {
        2
    } else {
        3
    }
}
