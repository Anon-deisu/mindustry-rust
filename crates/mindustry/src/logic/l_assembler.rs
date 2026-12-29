// Source: core/src/mindustry/logic/LAssembler.java
use super::{
    ConditionOp, GlobalVars, LInstruction, LParser, LStatement, LVar, LogicObject, LogicOp,
    ParseError, VarRef,
};
use crate::arc::{graphics::Color, math::Rand, util::strings::character_digit};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::{Arc, LazyLock, RwLock},
};

type CustomParser = dyn Fn(&[String]) -> Option<LStatement> + Send + Sync;
static CUSTOM_PARSERS: LazyLock<RwLock<HashMap<String, Arc<CustomParser>>>> =
    LazyLock::new(Default::default);

#[derive(Debug)]
pub enum AssembleError {
    Parse(ParseError),
    UnimplementedInstruction(String),
}
impl std::fmt::Display for AssembleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(e) => e.fmt(f),
            Self::UnimplementedInstruction(name) => write!(f, "Instruction not yet ported: {name}"),
        }
    }
}
impl std::error::Error for AssembleError {}
impl From<ParseError> for AssembleError {
    fn from(value: ParseError) -> Self {
        Self::Parse(value)
    }
}

pub struct LAssembler {
    logic_fx: super::logic_fx::LogicFxRef,
    pub privileged: bool,
    pub vars: Vec<VarRef>,
    pub instructions: Vec<LInstruction>,
    pub random: Rc<RefCell<Rand>>,
    names: HashMap<String, usize>,
    globals: HashMap<String, VarRef>,
    wait_var: VarRef,
}
impl LAssembler {
    /// Mod parsers receive the complete token list, including the opcode.
    pub fn register_parser(
        name: impl Into<String>,
        parser: impl Fn(&[String]) -> Option<LStatement> + Send + Sync + 'static,
    ) {
        CUSTOM_PARSERS
            .write()
            .unwrap()
            .insert(name.into(), Arc::new(parser));
    }
    pub fn remove_parser(name: &str) {
        CUSTOM_PARSERS.write().unwrap().remove(name);
    }
    pub(super) fn parse_custom(tokens: &[String]) -> Option<LStatement> {
        let parser = CUSTOM_PARSERS.read().unwrap().get(&tokens[0]).cloned();
        match parser {
            Some(parser) => parser(tokens),
            None => super::l_statements::read_extension(tokens),
        }
    }

    pub fn new(privileged: bool, globals: &GlobalVars) -> Self {
        let mut symbols = globals.vars.clone();
        if !privileged {
            for name in &globals.privileged_names {
                if let Some(null) = globals.get(name, false) {
                    symbols.insert(name.clone(), null);
                } else {
                    symbols.remove(name);
                }
            }
        }
        let mut out = Self {
            logic_fx: globals.logic_fx.clone(),
            privileged,
            vars: Vec::new(),
            instructions: Vec::new(),
            random: globals.random.clone(),
            names: HashMap::new(),
            globals: symbols,
            wait_var: globals.wait_var(),
        };
        out.put_var("@counter").borrow_mut().isobj = false;
        out.put_object("@unit", None);
        out.put_object("@this", None);
        out
    }
    pub fn assemble(
        text: &str,
        privileged: bool,
        globals: &GlobalVars,
    ) -> Result<Self, AssembleError> {
        Self::assemble_with_logic_data(text, privileged, globals, false)
    }
    pub fn assemble_with_logic_data(
        text: &str,
        privileged: bool,
        globals: &GlobalVars,
        allow_logic_data: bool,
    ) -> Result<Self, AssembleError> {
        let statements = Self::read(text, privileged, globals)?;
        let mut assembler = Self::new(privileged, globals);
        for statement in statements {
            // ClientDataStatement.build returns null before resolving any
            // operands. Jump addresses were already resolved by LParser.
            if statement.opcode == "clientdata" && !allow_logic_data {
                continue;
            }
            let instruction = assembler.build(&statement)?;
            assembler.instructions.push(instruction);
        }
        Ok(assembler)
    }
    pub fn read(
        text: &str,
        privileged: bool,
        globals: &GlobalVars,
    ) -> Result<Vec<LStatement>, ParseError> {
        LParser::with_globals(text, privileged, globals).parse()
    }
    pub fn write(statements: &[LStatement]) -> String {
        statements
            .iter()
            .map(|s| format!("{}\n", s.write()))
            .collect()
    }
    pub fn put_var(&mut self, name: &str) -> VarRef {
        if let Some(index) = self.names.get(name) {
            return self.vars[*index].clone();
        }
        let mut var = LVar::new(name);
        var.isobj = true;
        let value = Rc::new(RefCell::new(var));
        self.names.insert(name.to_owned(), self.vars.len());
        self.vars.push(value.clone());
        value
    }
    pub fn get_var(&self, name: &str) -> Option<VarRef> {
        self.names.get(name).map(|i| self.vars[*i].clone())
    }
    pub fn put_number(&mut self, name: &str, value: f64) -> VarRef {
        let var = self.put_var(name);
        {
            let mut v = var.borrow_mut();
            v.isobj = false;
            v.numval = value;
            v.objval = None;
            v.constant = true;
        }
        var
    }
    pub fn put_object(&mut self, name: &str, value: Option<LogicObject>) -> VarRef {
        let var = self.put_var(name);
        {
            let mut v = var.borrow_mut();
            v.isobj = true;
            v.objval = value;
            v.constant = true;
        }
        var
    }
    pub fn var(&mut self, symbol: &str) -> VarRef {
        if let Some(var) = self.globals.get(symbol) {
            return var.clone();
        }
        if symbol.len() > 1 && symbol.starts_with('"') && symbol.ends_with('"') {
            return self.put_object(
                &format!("___{symbol}"),
                Some(LogicObject::String(
                    unescape(&symbol[1..symbol.len() - 1]).into(),
                )),
            );
        }
        let value = self.parse_double(symbol);
        if value.is_nan() {
            self.put_var(symbol)
        } else {
            let value = if value.is_infinite() { 0.0 } else { value };
            self.put_number(
                &format!("___{}", super::logic_op::java_double_string(value)),
                value,
            )
        }
    }
    pub fn parse_double(&self, symbol: &str) -> f64 {
        if !symbol.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | '%')) {
            return f64::NAN;
        }
        for (prefix, negative, binary) in [
            ("0b", false, true),
            ("+0b", false, true),
            ("-0b", true, true),
            ("0x", false, false),
            ("+0x", false, false),
            ("-0x", true, false),
        ] {
            if symbol.starts_with(prefix) {
                return parse_hex_or_bin(negative, symbol, binary, prefix.len());
            }
        }
        if symbol.starts_with("%[") && symbol.ends_with(']') && symbol.len() > 3 {
            return crate::arc::graphics::Colors::get(&symbol[2..symbol.len() - 1])
                .map(|c| c.to_double_bits())
                .unwrap_or(f64::NAN);
        }
        let code_units: Vec<u16> = symbol.encode_utf16().collect();
        if symbol.starts_with('%') && matches!(code_units.len(), 7 | 9) {
            let part = |offset: usize| {
                let digits = String::from_utf16_lossy(&code_units[offset..offset + 2]);
                crate::arc::util::strings::parse_int_radix(&digits, 16, 0) as u32
            };
            return Color::rgba8888(
                part(1) << 24
                    | part(3) << 16
                    | part(5) << 8
                    | if code_units.len() == 9 { part(7) } else { 255 },
            )
            .to_double_bits();
        }
        parse_decimal(symbol)
    }
    fn build(&mut self, s: &LStatement) -> Result<LInstruction, AssembleError> {
        let f = &s.fields;
        // LStatements.build argument order determines the variable IDs used on the wire.
        Ok(match s.opcode.as_str() {
            "query" => {
                let kind = super::QueryType::from_name(&f[1]).unwrap();
                LInstruction::Query {
                    shape: super::QueryShape::from_name(&f[0]).unwrap(),
                    kind,
                    team: self.var(&f[2]),
                    x: self.var(&f[3]),
                    y: self.var(&f[4]),
                    w: self.var(&f[5]),
                    h: self.var(&f[6]),
                }
            }
            "spawn" => LInstruction::Spawn {
                unit_type: self.var(&f[0]),
                x: self.var(&f[1]),
                y: self.var(&f[2]),
                rotation: self.var(&f[3]),
                team: self.var(&f[4]),
                result: self.var(&f[5]),
                effect: self.var(&f[6]),
            },
            "bullet" => LInstruction::Bullet {
                result: self.var(&f[0]),
                from: self.var(&f[1]),
                index: self.var(&f[2]),
                x: self.var(&f[3]),
                y: self.var(&f[4]),
                rotation: self.var(&f[5]),
                team: self.var(&f[6]),
                owner: self.var(&f[7]),
                damage: self.var(&f[8]),
                velocity_scale: self.var(&f[9]),
                lifetime_scale: self.var(&f[10]),
                aim_x: self.var(&f[11]),
                aim_y: self.var(&f[12]),
            },
            "message" => {
                let duration = self.var(&f[1]);
                let success = self.var(&f[2]);
                LInstruction::Message {
                    kind: super::MessageType::from_name(&f[0]).unwrap(),
                    duration,
                    wait: Rc::ptr_eq(&success, &self.wait_var),
                    success,
                }
            }
            "cutscene" => LInstruction::Cutscene {
                action: super::CutsceneAction::from_name(&f[0]).unwrap(),
                params: std::array::from_fn(|index| self.var(&f[index + 1])),
            },
            "setprop" => LInstruction::SetProp {
                property: self.var(&f[0]),
                target: self.var(&f[1]),
                value: self.var(&f[2]),
            },
            "playmusic" => LInstruction::PlayMusic {
                name: self.var(&f[0]),
                interrupt: self.var(&f[1]),
            },
            "weathersense" => LInstruction::WeatherSense {
                weather: self.var(&f[1]),
                result: self.var(&f[0]),
            },
            "weatherset" => LInstruction::WeatherSet {
                weather: self.var(&f[0]),
                state: self.var(&f[1]),
            },
            "explosion" => LInstruction::Explosion {
                team: self.var(&f[0]),
                x: self.var(&f[1]),
                y: self.var(&f[2]),
                radius: self.var(&f[3]),
                damage: self.var(&f[4]),
                air: self.var(&f[5]),
                ground: self.var(&f[6]),
                pierce: self.var(&f[7]),
                effect: self.var(&f[8]),
            },
            "setrule" => LInstruction::SetRule {
                rule: super::LogicRule::from_name(&f[0]).unwrap(),
                value: self.var(&f[1]),
                p1: self.var(&f[2]),
                p2: self.var(&f[3]),
                p3: self.var(&f[4]),
                p4: self.var(&f[5]),
            },
            "playsound" => LInstruction::PlaySound {
                positional: f[0] == "true",
                id: self.var(&f[1]),
                volume: self.var(&f[2]),
                pitch: self.var(&f[3]),
                pan: self.var(&f[4]),
                x: self.var(&f[5]),
                y: self.var(&f[6]),
                limit: self.var(&f[7]),
            },
            "setmarker" => LInstruction::SetMarker {
                control: super::LMarkerControl::from_name(&f[0]).unwrap(),
                id: self.var(&f[1]),
                p1: self.var(&f[2]),
                p2: self.var(&f[3]),
                p3: self.var(&f[4]),
            },
            "makemarker" => LInstruction::MakeMarker {
                kind: Rc::from(f[0].as_str()),
                id: self.var(&f[1]),
                x: self.var(&f[2]),
                y: self.var(&f[3]),
                replace: self.var(&f[4]),
            },
            "localeprint" => LInstruction::LocalePrint {
                value: self.var(&f[0]),
            },
            "spawnwave" => LInstruction::SpawnWave {
                natural: self.var(&f[2]),
                x: self.var(&f[0]),
                y: self.var(&f[1]),
            },
            "fetch" => LInstruction::Fetch {
                kind: super::FetchType::from_name(&f[0]).unwrap(),
                result: self.var(&f[1]),
                team: self.var(&f[2]),
                extra: self.var(&f[4]),
                index: self.var(&f[3]),
            },
            "status" => LInstruction::Status {
                clear: f[0] == "true",
                effect: self.var(&f[1]),
                unit: self.var(&f[2]),
                duration: self.var(&f[3]),
            },
            "setflag" => LInstruction::SetFlag {
                flag: self.var(&f[0]),
                value: self.var(&f[1]),
            },
            "ulocate" => {
                let locate = super::LLocate::from_name(&f[0]).unwrap();
                let flag = crate::world::meta::BlockFlag::ALL[super::l_statements::enum_values(
                    "BlockFlag",
                )
                .iter()
                .position(|name| *name == f[1])
                .unwrap()];
                let enemy = self.var(&f[2]);
                let ore = self.var(&f[3]);
                let outputs = std::array::from_fn(|index| self.var(&f[index + 4]));
                LInstruction::UnitLocate(Rc::new(super::unit_locate::UnitLocateInstruction::new(
                    locate, flag, enemy, ore, outputs,
                )))
            }
            "getflag" => LInstruction::GetFlag {
                result: self.var(&f[0]),
                flag: self.var(&f[1]),
            },
            "setrate" => LInstruction::SetRate {
                amount: self.var(&f[0]),
            },
            "sync" => LInstruction::Sync {
                variable: self.var(&f[0]),
            },
            "clientdata" => LInstruction::ClientData {
                channel: self.var(&f[0]),
                value: self.var(&f[1]),
                reliable: self.var(&f[2]),
            },
            "radar" | "uradar" => {
                let targets =
                    std::array::from_fn(|index| super::RadarTarget::from_name(&f[index]).unwrap());
                let sort = super::RadarSort::from_name(&f[3]).unwrap();
                let radar = self.var(if s.opcode == "uradar" { "@unit" } else { &f[4] });
                let order = self.var(&f[5]);
                let output = self.var(&f[6]);
                LInstruction::Radar(Rc::new(RefCell::new(super::radar::RadarInstruction::new(
                    targets, sort, radar, order, output,
                ))))
            }
            "ubind" => LInstruction::UnitBind {
                kind: self.var(&f[0]),
            },
            "ucontrol" => {
                let kind = super::LUnitControl::from_name(&f[0]).unwrap();
                LInstruction::UnitControl {
                    kind,
                    params: [
                        self.var(&f[1]),
                        self.var(&f[2]),
                        self.var(&f[3]),
                        self.var(&f[4]),
                        self.var(&f[5]),
                    ],
                }
            }
            "control" => {
                let access = super::LAccess::from_name(&f[0]).unwrap();
                LInstruction::Control {
                    access,
                    target: self.var(&f[1]),
                    params: [
                        self.var(&f[2]),
                        self.var(&f[3]),
                        self.var(&f[4]),
                        self.var(&f[5]),
                    ],
                }
            }
            "effect" => {
                let effect = self.logic_fx.borrow().get(&f[0]);
                LInstruction::Effect {
                    effect,
                    x: self.var(&f[1]),
                    y: self.var(&f[2]),
                    rotation: self.var(&f[3]),
                    color: self.var(&f[4]),
                    data: self.var(&f[5]),
                }
            }
            "getblock" => LInstruction::GetBlock {
                layer: super::TileLayer::from_name(&f[0]).unwrap(),
                x: self.var(&f[2]),
                y: self.var(&f[3]),
                dest: self.var(&f[1]),
            },
            "setblock" => LInstruction::SetBlock {
                layer: super::TileLayer::from_name(&f[0]).unwrap(),
                x: self.var(&f[2]),
                y: self.var(&f[3]),
                block: self.var(&f[1]),
                team: self.var(&f[4]),
                rotation: self.var(&f[5]),
            },
            "draw" => LInstruction::Draw {
                kind: super::l_statements::enum_values("GraphicsType")
                    .iter()
                    .position(|kind| *kind == f[0])
                    .unwrap() as u8,
                values: [
                    self.var(&f[1]),
                    self.var(&f[2]),
                    self.var(&f[3]),
                    self.var(&f[4]),
                    self.var(&f[5]),
                    self.var(&f[6]),
                ],
            },
            "drawflush" => LInstruction::DrawFlush {
                target: self.var(&f[0]),
            },
            "noop" => LInstruction::Noop,
            "end" => LInstruction::End,
            "stop" => LInstruction::Stop,
            "set" => LInstruction::Set {
                from: self.var(&f[1]),
                to: self.var(&f[0]),
            },
            "op" => LInstruction::Op {
                op: LogicOp::from_name(&f[0]).unwrap(),
                a: self.var(&f[2]),
                b: self.var(&f[3]),
                dest: self.var(&f[1]),
            },
            "select" => LInstruction::Select {
                result: self.var(&f[0]),
                op: ConditionOp::from_name(&f[1]).unwrap(),
                comp0: self.var(&f[2]),
                comp1: self.var(&f[3]),
                a: self.var(&f[4]),
                b: self.var(&f[5]),
            },
            "jump" => LInstruction::Jump {
                address: f[0].parse().unwrap(),
                op: ConditionOp::from_name(&f[1]).unwrap(),
                a: self.var(&f[2]),
                b: self.var(&f[3]),
            },
            "wait" => LInstruction::Wait {
                value: self.var(&f[0]),
                cur_time: Rc::new(Cell::new(0.0)),
            },
            "print" => LInstruction::Print {
                value: self.var(&f[0]),
            },
            "printchar" => LInstruction::PrintChar {
                value: self.var(&f[0]),
            },
            "format" => LInstruction::Format {
                value: self.var(&f[0]),
            },
            "printflush" => LInstruction::PrintFlush {
                target: self.var(&f[0]),
            },
            "getlink" => LInstruction::GetLink {
                output: self.var(&f[0]),
                index: self.var(&f[1]),
            },
            "read" => LInstruction::Read {
                target: self.var(&f[1]),
                position: self.var(&f[2]),
                output: self.var(&f[0]),
            },
            "write" => LInstruction::Write {
                target: self.var(&f[1]),
                position: self.var(&f[2]),
                value: self.var(&f[0]),
            },
            "sensor" => LInstruction::Sense {
                from: self.var(&f[1]),
                to: self.var(&f[0]),
                sense: self.var(&f[2]),
            },
            "lookup" => LInstruction::Lookup {
                kind: super::l_statements::enum_values("ContentType")
                    .iter()
                    .position(|k| *k == f[0])
                    .unwrap() as u8,
                dest: self.var(&f[1]),
                from: self.var(&f[2]),
            },
            "packcolor" => LInstruction::PackColor {
                result: self.var(&f[0]),
                rgba: [
                    self.var(&f[1]),
                    self.var(&f[2]),
                    self.var(&f[3]),
                    self.var(&f[4]),
                ],
            },
            "unpackcolor" => LInstruction::UnpackColor {
                rgba: [
                    self.var(&f[0]),
                    self.var(&f[1]),
                    self.var(&f[2]),
                    self.var(&f[3]),
                ],
                value: self.var(&f[4]),
            },
            _ => {
                let extension = super::l_statements::extension(&s.opcode)
                    .ok_or_else(|| AssembleError::UnimplementedInstruction(s.opcode.clone()))?;
                (extension.build)(self, s)
            }
        })
    }
}
pub fn parse_hex_or_bin(negative: bool, symbol: &str, binary: bool, offset: usize) -> f64 {
    if offset >= symbol.len() {
        return f64::NAN;
    }
    let digits = symbol[offset..].trim_start_matches('0');
    let shift = if binary { 1 } else { 4 };
    if digits.encode_utf16().count() > 64 / shift {
        return f64::NAN;
    }
    let mut acc = 0i64;
    for c in digits.encode_utf16() {
        let Some(digit) = character_digit(c, 1 << shift) else {
            return f64::NAN;
        };
        acc = acc.wrapping_shl(shift as u32) | digit as i64;
    }
    if negative {
        acc.wrapping_neg() as f64
    } else {
        acc as f64
    }
}
pub fn unescape(value: &str) -> Vec<u16> {
    let chars: Vec<u16> = value.encode_utf16().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == 92 && i + 1 < chars.len() {
            match chars[i + 1] {
                110 => {
                    out.push(10);
                    i += 2;
                    continue;
                }
                34 | 92 => {
                    out.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                117 if i + 5 < chars.len() => {
                    let mut code = 0;
                    for &digit in &chars[i + 2..i + 6] {
                        code = code << 4 | character_digit(digit, 16).unwrap() as u16;
                    }
                    out.push(code);
                    i += 6;
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

// Source: Arc/arc-core/src/arc/util/Strings.java
/// Arc's parser deliberately differs from Java Double.parseDouble: mantissa
/// integers must fit a long, fractional digits truncate at eighteen, and D
/// suffixes/Infinity/NaN are not accepted numeric literals.
pub fn parse_decimal(value: &str) -> f64 {
    let chars: Vec<u16> = value.encode_utf16().collect();
    let len = chars.len();
    if len == 0 {
        return f64::NAN;
    }
    let (mut sign, mut start, mut end) = (1i64, 0usize, len);
    if matches!(chars[len - 1], 70 | 102 | 46) {
        end -= 1;
    }
    if chars[0] == 43 {
        start = 1;
    }
    if chars[0] == 45 {
        start = 1;
        sign = -1;
    }
    if start >= end {
        return f64::NAN;
    }
    let (mut dot, mut exponent_index) = (None, None);
    for (i, &c) in chars.iter().enumerate().take(end).skip(start) {
        if c == 46 {
            if dot.replace(i).is_some() {
                return f64::NAN;
            }
        }
        if c == 101 || c == 69 {
            if exponent_index.replace(i).is_some() {
                return f64::NAN;
            }
        }
    }
    if let (Some(dot), Some(e)) = (dot, exponent_index) {
        if dot > e {
            return f64::NAN;
        }
    }
    let mantissa_end = exponent_index.unwrap_or(end);
    let exponent = if let Some(e) = exponent_index {
        let Some(value) = parse_long(&chars[e + 1..end]) else {
            return f64::NAN;
        };
        if value == i64::MIN {
            return f64::NAN;
        }
        value
    } else {
        0
    };
    if let Some(dot) = dot {
        let whole = if start == dot {
            0
        } else {
            let Some(value) = parse_long(&chars[start..dot]) else {
                return f64::NAN;
            };
            value
        };
        if whole < 0 {
            return f64::NAN;
        }
        let digits = mantissa_end - (dot + 1);
        if digits == 0 {
            return whole as f64 * 10.0_f64.powf(exponent as f64) * sign as f64;
        }
        let used = digits.min(18);
        let Some(decimal) = parse_long(&chars[dot + 1..dot + 1 + used]) else {
            return f64::NAN;
        };
        if decimal < 0 {
            return f64::NAN;
        }
        if chars[dot + 1 + used..mantissa_end]
            .iter()
            .any(|c| !(48..=57).contains(c))
        {
            return f64::NAN;
        }
        let pow = 10.0_f64.powi(used as i32);
        let p = pow as i64;
        let mantissa = if whole <= (i64::MAX - decimal) / p {
            (whole * p + decimal) as f64 / pow
        } else {
            whole as f64 + decimal as f64 / pow
        };
        return mantissa * 10.0_f64.powf(exponent as f64) * sign as f64;
    }
    let Some(whole) = parse_long(&chars[start..mantissa_end]) else {
        return f64::NAN;
    };
    if whole == i64::MIN {
        return f64::NAN;
    }
    if exponent_index.is_some() {
        whole as f64 * 10.0_f64.powf(exponent as f64) * sign as f64
    } else {
        whole.wrapping_mul(sign) as f64
    }
}
fn parse_long(chars: &[u16]) -> Option<i64> {
    if chars.is_empty() {
        return None;
    }
    let mut negative = false;
    let mut index = 0;
    let mut limit = -i64::MAX;
    if chars[0] < 48 {
        match chars[0] {
            45 => {
                negative = true;
                limit = i64::MIN;
            }
            43 => {}
            _ => return None,
        }
        if chars.len() == 1 {
            return None;
        }
        index = 1;
    }
    let mut result = 0i64;
    let multmin = limit / 10;
    for &c in &chars[index..] {
        let digit = character_digit(c, 10)? as i64;
        if result < multmin {
            return None;
        }
        result *= 10;
        if result < limit + digit {
            return None;
        }
        result -= digit;
    }
    Some(if negative { result } else { -result })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::LExecutor;

    #[test]
    fn min_int_jump_resolves_a_label_before_assembly() {
        let globals = GlobalVars::new(1);
        let jump = "jump -2147483648 strictEqual \"x\" \"\\u0078\"";
        assert!(LAssembler::read(jump, false, &globals).is_err());
        let code = format!("{jump}\nnoop\n-2147483648:\njump -2147483647 always 0 0");
        let asm = LAssembler::assemble(&code, false, &globals).unwrap();
        let LInstruction::Jump { address, op, a, b } = &asm.instructions[0] else {
            unreachable!()
        };
        assert_eq!(*address, 2);
        assert!(op.test(&a.borrow(), &b.borrow()));
        assert!(matches!(
            asm.instructions[2],
            LInstruction::Jump {
                address: -2147483647,
                ..
            }
        ));
    }

    #[test]
    fn custom_parser_normalizes_tokens_and_obeys_processor_privileges() {
        let globals = GlobalVars::new(1);
        LAssembler::register_parser("test-alias", |tokens| {
            (tokens.len() > 1).then(|| crate::logic::l_statements::read(&tokens[1..]))
        });
        let source = "test-alias op ushr result 0xffffffffffffffff -1\ntest-alias setflag @configure true\ntest-alias";
        let normal = LAssembler::assemble(source, false, &globals).unwrap();
        let privileged = LAssembler::assemble(source, true, &globals).unwrap();
        LAssembler::remove_parser("test-alias");
        let LInstruction::Op { op, a, b, .. } = &normal.instructions[0] else {
            unreachable!()
        };
        assert_eq!(op.eval(&a.borrow(), &b.borrow(), &mut Rand::new(1)), 1.0);
        assert!(matches!(normal.instructions[1], LInstruction::Noop));
        assert!(matches!(normal.instructions[2], LInstruction::Noop));
        let LInstruction::SetFlag { flag, .. } = &privileged.instructions[1] else {
            unreachable!()
        };
        assert_eq!(flag.borrow().name, "@config");
    }

    #[test]
    fn disabled_clientdata_leaves_no_instruction_or_variable_slots() {
        let globals = GlobalVars::new(1);
        let code = "jump after always 0 0\nclientdata channel data reliable\nafter:\nset target 1";
        let build = |allow| {
            LExecutor::load(
                LAssembler::assemble_with_logic_data(code, true, &globals, allow).unwrap(),
                0,
            )
        };
        let disabled = build(false);
        assert_eq!(disabled.instructions.len(), 2);
        assert!(matches!(
            disabled.instructions[0],
            LInstruction::Jump { address: 2, .. }
        ));
        assert_eq!(disabled.optional_var(1).unwrap().borrow().name, "target");
        let enabled = build(true);
        assert!(matches!(
            enabled.instructions[1],
            LInstruction::ClientData { .. }
        ));
        assert_eq!(enabled.optional_var(4).unwrap().borrow().name, "target");
    }
}
