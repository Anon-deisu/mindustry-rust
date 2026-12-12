// Source: core/src/mindustry/logic/LExecutor.java
use super::{
    ConditionOp, LAccess, LAssembler, LVar, LogicExecutionError, LogicObject, LogicOp, VarRef,
    logic_op::java_round,
};
use crate::{
    TeamId,
    arc::{graphics::Color, math::Rand},
    world::BuildingRef,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub enum LInstruction {
    Cutscene {
        action: super::CutsceneAction,
        params: [VarRef; 4],
    },
    Explosion {
        team: VarRef,
        x: VarRef,
        y: VarRef,
        radius: VarRef,
        damage: VarRef,
        air: VarRef,
        ground: VarRef,
        pierce: VarRef,
        effect: VarRef,
    },
    Spawn {
        unit_type: VarRef,
        x: VarRef,
        y: VarRef,
        rotation: VarRef,
        team: VarRef,
        result: VarRef,
        effect: VarRef,
    },
    SpawnWave {
        natural: VarRef,
        x: VarRef,
        y: VarRef,
    },
    SetRule {
        rule: super::LogicRule,
        value: VarRef,
        params: [VarRef; 4],
    },
    Query {
        shape: super::QueryShape,
        kind: super::QueryType,
        team: VarRef,
        x: VarRef,
        y: VarRef,
        width: VarRef,
        height: VarRef,
    },
    SetProp {
        property: VarRef,
        of: VarRef,
        value: VarRef,
    },
    SpawnBullet {
        result: VarRef,
        from: VarRef,
        weapon: VarRef,
        x: VarRef,
        y: VarRef,
        rotation: VarRef,
        team: VarRef,
        owner: VarRef,
        damage: VarRef,
        velocity_scl: VarRef,
        life_scl: VarRef,
        aim_x: VarRef,
        aim_y: VarRef,
    },
    WeatherSense {
        result: VarRef,
        weather: VarRef,
    },
    WeatherSet {
        weather: VarRef,
        state: VarRef,
    },
    Sync {
        variable: VarRef,
    },
    ClientData {
        channel: VarRef,
        value: VarRef,
        reliable: VarRef,
    },
    PlaySound {
        positional: bool,
        id: VarRef,
        volume: VarRef,
        pitch: VarRef,
        pan: VarRef,
        x: VarRef,
        y: VarRef,
        limit: VarRef,
    },
    PlayMusic {
        name: VarRef,
        interrupt: VarRef,
    },
    Message {
        kind: super::MessageType,
        duration: VarRef,
        success: VarRef,
    },
    LocalePrint { name: VarRef },
    SetMarker {
        kind: super::LMarkerControl,
        id: VarRef,
        params: [VarRef; 3],
    },
    MakeMarker {
        kind: String,
        id: VarRef,
        x: VarRef,
        y: VarRef,
        replace: VarRef,
    },
    Fetch {
        kind: super::FetchType,
        result: VarRef,
        team: VarRef,
        index: VarRef,
        extra: VarRef,
    },
    Status {
        clear: bool,
        effect: VarRef,
        unit: VarRef,
        duration: VarRef,
    },
    Effect { effect: Option<super::EffectEntryRef>, x: VarRef, y: VarRef, rotation: VarRef, color: VarRef, data: VarRef },
    SetFlag {
        flag: VarRef,
        value: VarRef,
    },
    UnitLocate(Rc<super::unit_locate::UnitLocateInstruction>),
    GetFlag {
        result: VarRef,
        flag: VarRef,
    },
    Radar(Rc<RefCell<super::radar::RadarInstruction>>),
    SetRate {
        amount: VarRef,
    },
    UnitBind {
        kind: VarRef,
    },
    UnitControl {
        kind: super::LUnitControl,
        params: [VarRef; 5],
    },
    Control {
        access: LAccess,
        target: VarRef,
        params: [VarRef; 4],
    },
    GetBlock {
        layer: super::TileLayer,
        dest: VarRef,
        x: VarRef,
        y: VarRef,
    },
    SetBlock {
        layer: super::TileLayer,
        block: VarRef,
        x: VarRef,
        y: VarRef,
        team: VarRef,
        rotation: VarRef,
    },
    Draw {
        kind: u8,
        values: [VarRef; 6],
    },
    DrawFlush {
        target: VarRef,
    },
    Noop,
    End,
    Stop,
    Set {
        to: VarRef,
        from: VarRef,
    },
    Op {
        op: LogicOp,
        dest: VarRef,
        a: VarRef,
        b: VarRef,
    },
    Select {
        result: VarRef,
        op: ConditionOp,
        comp0: VarRef,
        comp1: VarRef,
        a: VarRef,
        b: VarRef,
    },
    Jump {
        address: i32,
        op: ConditionOp,
        a: VarRef,
        b: VarRef,
    },
    Wait {
        value: VarRef,
        cur_time: Rc<Cell<f32>>,
    },
    Print {
        value: VarRef,
    },
    PrintChar {
        value: VarRef,
    },
    Format {
        value: VarRef,
    },
    PrintFlush {
        target: VarRef,
    },
    GetLink {
        output: VarRef,
        index: VarRef,
    },
    Read {
        target: VarRef,
        position: VarRef,
        output: VarRef,
    },
    Write {
        target: VarRef,
        position: VarRef,
        value: VarRef,
    },
    Sense {
        from: VarRef,
        to: VarRef,
        sense: VarRef,
    },
    Lookup {
        dest: VarRef,
        from: VarRef,
        kind: u8,
    },
    PackColor {
        result: VarRef,
        rgba: [VarRef; 4],
    },
    UnpackColor {
        rgba: [VarRef; 4],
        value: VarRef,
    },
}

#[derive(Clone, Debug)]
pub struct LogicAccess {
    pub team: TeamId,
    pub privileged: bool,
    pub processor: Option<BuildingRef>,
}

/// Implemented by the live world. Permission checks here correspond to
/// LReadable/LWritable/LPrintable/Senseable, not a second simulation model.
pub trait LogicHost {
    fn cutscene(&mut self, action: super::CutsceneAction, params: &[VarRef; 4]);
    fn explosion(
        &mut self,
        team: &VarRef,
        x: &VarRef,
        y: &VarRef,
        radius: &VarRef,
        damage: &VarRef,
        air: &VarRef,
        ground: &VarRef,
        pierce: &VarRef,
        effect: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn spawn_unit(
        &mut self,
        unit_type: &VarRef,
        x: &VarRef,
        y: &VarRef,
        rotation: &VarRef,
        team: &VarRef,
        result: &VarRef,
        effect: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn spawn_wave(
        &mut self,
        natural: &VarRef,
        x: &VarRef,
        y: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn set_rule(
        &mut self,
        rule: super::LogicRule,
        value: &VarRef,
        params: &[VarRef; 4],
    ) -> std::io::Result<()>;
    fn query(
        &mut self,
        kind: super::QueryType,
        team: Option<TeamId>,
        rect: crate::arc::math::geom::Rect,
        circle: Option<(f32, f32, f32)>,
        result: &Rc<super::l_var::LogicSequence>,
    );
    fn set_prop(
        &mut self,
        property: &VarRef,
        of: &VarRef,
        value: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn spawn_bullet(
        &mut self,
        result: &VarRef,
        from: &VarRef,
        weapon: &VarRef,
        x: &VarRef,
        y: &VarRef,
        rotation: &VarRef,
        team: &VarRef,
        owner: &VarRef,
        damage: &VarRef,
        velocity_scl: &VarRef,
        life_scl: &VarRef,
        aim_x: &VarRef,
        aim_y: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn weather_sense(&mut self, weather: &VarRef, result: &VarRef);
    fn weather_set(&mut self, weather: &VarRef, state: &VarRef) -> Result<(), LogicExecutionError>;
    fn allow_logic_data(&self) -> bool;
    fn sync_variable(
        &mut self,
        processor: &BuildingRef,
        variable: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn client_data(
        &mut self,
        channel: &VarRef,
        value: &VarRef,
        reliable: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn play_sound(
        &mut self,
        positional: bool,
        id: &VarRef,
        volume: &VarRef,
        pitch: &VarRef,
        pan: &VarRef,
        x: &VarRef,
        y: &VarRef,
        limit: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn play_music(
        &mut self,
        name: &VarRef,
        interrupt: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    /// Returns false only while the original UI message slot is occupied.
    /// The busy branch preserves the processor's text buffer for its retry.
    fn flush_message(
        &mut self,
        kind: super::MessageType,
        duration: &VarRef,
        text_buffer: &mut Vec<u16>,
    ) -> Result<bool, LogicExecutionError>;
    fn is_wait_variable(&self, variable: &VarRef) -> bool;
    fn localized_map_text(&self, name: &[u16]) -> Vec<u16>;
    fn set_marker(
        &mut self,
        kind: super::LMarkerControl,
        id: &VarRef,
        params: &[VarRef; 3],
        text_buffer: &mut Vec<u16>,
    ) -> Result<(), LogicExecutionError>;
    fn make_marker(
        &mut self,
        kind: &str,
        id: &VarRef,
        x: &VarRef,
        y: &VarRef,
        replace: &VarRef,
    ) -> Result<(), LogicExecutionError>;
    fn fetch(
        &mut self,
        kind: super::FetchType,
        team: TeamId,
        index: i32,
        extra: Option<&LogicObject>,
        result: &mut LVar,
    );
    fn status(&mut self, clear: bool, effect: &VarRef, unit: &VarRef, duration: &VarRef) -> Result<(), LogicExecutionError>;
    fn effect(&mut self, effect: i32, x: f32, y: f32, rotation: f32, color: Color, data: Option<LogicObject>);
    fn set_objective_flag(&mut self, name: &[u16], value: bool) -> Result<(), LogicExecutionError>;
    fn unit_locate(
        &mut self,
        instruction: &super::unit_locate::UnitLocateInstruction,
        bound: Option<&crate::entities::unit_ref::UnitRef>,
        access: LogicAccess,
    );
    fn objective_flag(&self, name: &[u16]) -> bool;
    fn radar(
        &mut self,
        instruction: &mut super::radar::RadarInstruction,
        bound: Option<&crate::entities::unit_ref::UnitRef>,
        access: LogicAccess,
    );
    fn instruction_rate(&self, amount: i32, access: LogicAccess) -> Option<i32>;
    fn unit_bind(
        &mut self,
        kind: &LVar,
        binds: &mut Vec<i32>,
        output: &mut LVar,
        access: LogicAccess,
    );
    fn unit_control(
        &mut self,
        unit: &LVar,
        kind: super::LUnitControl,
        params: &[VarRef; 5],
        access: LogicAccess,
    ) -> Result<(), LogicExecutionError>;
    fn control(
        &mut self,
        target: &BuildingRef,
        kind: LAccess,
        params: &[LVar; 4],
        access: LogicAccess,
    ) -> Result<(), LogicExecutionError>;
    fn get_block(&self, x: i32, y: i32, layer: super::TileLayer) -> Option<LogicObject>;
    fn set_block(
        &mut self,
        x: i32,
        y: i32,
        layer: super::TileLayer,
        block: &crate::ctype::ContentRef,
        team: TeamId,
        rotation: i32,
    ) -> Result<(), LogicExecutionError>;
    fn headless(&self) -> bool;
    fn logic_font_metrics(&self) -> (i32, i32);
    fn logic_font_has_glyph(&self, character: u16) -> bool;
    fn display_root_index(&self, building: &BuildingRef) -> Option<i32>;
    fn draw(&mut self, target: &BuildingRef, commands: &[i64], access: LogicAccess);
    fn read(
        &mut self,
        target: &LogicObject,
        position: &LVar,
        output: &mut LVar,
        access: LogicAccess,
    );
    fn write(&mut self, target: &LogicObject, position: &LVar, value: &LVar, access: LogicAccess);
    fn print(&mut self, target: &BuildingRef, text: &[u16], access: LogicAccess);
    fn sense(
        &mut self,
        target: &LogicObject,
        property: &LogicObject,
        output: &mut LVar,
        access: LogicAccess,
    );
    fn name(&self, object: &LogicObject) -> Vec<u16>;
    fn emoji(&self, object: &LogicObject) -> Option<u16>;
    fn lookup_content(&self, kind: u8, id: i32) -> Option<LogicObject>;
}

pub struct LExecutor {
    pub instructions: Vec<LInstruction>,
    /// Network-synchronized variable references, in original insertion order.
    pub vars: Vec<VarRef>,
    pub counter: VarRef,
    pub unit: VarRef,
    pub thisv: VarRef,
    pub ipt: VarRef,
    pub query_result: Option<VarRef>,
    pub yield_now: bool,
    pub stop: bool,
    pub graphics_buffer: Vec<i64>,
    pub text_buffer: Vec<u16>,
    pub links: Vec<Option<BuildingRef>>,
    pub team: TeamId,
    pub privileged: bool,
    pub processor: Option<BuildingRef>,
    pub random: Rc<RefCell<Rand>>,
    pub binds: Vec<i32>,
    /// SetRateI mutates the owning LogicBuild before its next instruction.
    pub rate_change: Option<i32>,
}
impl LExecutor {
    pub fn run_logic_script(
        code: &str,
        max_instructions: usize,
        looping: bool,
        globals: &super::GlobalVars,
        host: &mut dyn LogicHost,
        delta: f32,
    ) -> Result<Self, super::LogicError> {
        let assembler = LAssembler::assemble(code, true, globals, host.allow_logic_data())?;
        let mut executor = Self::load(assembler, 0);
        for _ in 1..max_instructions {
            let counter = executor.counter.borrow().numval;
            if (!looping && counter >= executor.instructions.len() as f64 || counter < 0.0)
                || executor.yield_now
            {
                break;
            }
            executor.run_once(host, delta)?;
        }
        Ok(executor)
    }
    pub const MAX_INSTRUCTIONS: usize = 1000;
    pub const MAX_GRAPHICS_BUFFER: usize = 256;
    pub const MAX_DISPLAY_BUFFER: usize = 1024;
    pub const MAX_TEXT_BUFFER: usize = 400;
    pub fn load(mut builder: LAssembler, ipt: i32) -> Self {
        let vars: Vec<_> = builder
            .vars
            .iter()
            .filter(|v| {
                let v = v.borrow();
                !v.constant || (!v.name.starts_with('_') && !v.name.starts_with('@'))
            })
            .cloned()
            .collect();
        for (index, var) in vars.iter().enumerate() {
            var.borrow_mut().id = index as i32;
        }
        let counter = builder.get_var("@counter").unwrap();
        let unit = builder.get_var("@unit").unwrap();
        let thisv = builder.get_var("@this").unwrap();
        let ipt = builder.put_number("@ipt", ipt as f64);
        let query_result = if builder.privileged {
            Some(builder.put_object("@queries", None))
        } else {
            None
        };
        Self {
            instructions: builder.instructions,
            vars,
            counter,
            unit,
            thisv,
            ipt,
            query_result,
            yield_now: false,
            stop: false,
            graphics_buffer: Vec::new(),
            text_buffer: Vec::new(),
            links: Vec::new(),
            team: 0,
            privileged: builder.privileged,
            processor: None,
            random: builder.random,
            binds: Vec::new(),
            rate_change: None,
        }
    }
    pub fn initialized(&self) -> bool {
        !self.instructions.is_empty()
    }
    pub fn optional_var(&self, index: i32) -> Option<VarRef> {
        if index < 0 {
            None
        } else {
            self.vars.get(index as usize).cloned()
        }
    }
    pub fn optional_var_named(&self, name: &str) -> Option<VarRef> {
        self.vars.iter().find(|v| v.borrow().name == name).cloned()
    }
    pub fn text(&self) -> String {
        String::from_utf16_lossy(&self.text_buffer)
    }
    pub fn access(&self) -> LogicAccess {
        LogicAccess {
            team: self.team,
            privileged: self.privileged,
            processor: self.processor.clone(),
        }
    }
    pub fn run_once(
        &mut self,
        host: &mut dyn LogicHost,
        delta: f32,
    ) -> Result<(), LogicExecutionError> {
        let address = {
            let mut counter = self.counter.borrow_mut();
            if counter.numval >= self.instructions.len() as f64 || counter.numval < 0.0 {
                counter.numval = 0.0;
            }
            if !(counter.numval < self.instructions.len() as f64) {
                return Ok(());
            }
            counter.isobj = false;
            let address = counter.numval as i32 as usize;
            counter.numval += 1.0;
            address
        };
        self.execute(self.instructions[address].clone(), host, delta)
    }
    pub fn execute(
        &mut self,
        instruction: LInstruction,
        host: &mut dyn LogicHost,
        delta: f32,
    ) -> Result<(), LogicExecutionError> {
        match instruction {
            LInstruction::Cutscene { action, params } => host.cutscene(action, &params),
            LInstruction::Explosion { team, x, y, radius, damage, air, ground, pierce, effect } => {
                host.explosion(&team, &x, &y, &radius, &damage, &air, &ground, &pierce, &effect)?;
            }
            LInstruction::Spawn { unit_type, x, y, rotation, team, result, effect } => {
                host.spawn_unit(&unit_type, &x, &y, &rotation, &team, &result, &effect)?;
            }
            LInstruction::SpawnWave { natural, x, y } => {
                host.spawn_wave(&natural, &x, &y)?;
            }
            LInstruction::SetRule { rule, value, params } => {
                host.set_rule(rule, &value, &params)?;
            }
            LInstruction::Query { shape, kind, team, x, y, width, height } => {
                let Some(query_result) = self.query_result.as_ref() else {
                    return Ok(());
                };
                let previous = match query_result.borrow().obj() {
                    Some(LogicObject::Sequence(sequence)) => Some(sequence.clone()),
                    _ => None,
                };
                let results = match previous {
                    Some(sequence) => sequence,
                    None => {
                        let sequence = Rc::new(super::l_var::LogicSequence {
                            ordered: false,
                            items: RefCell::new(Vec::new()),
                        });
                        query_result.borrow_mut().setconst(Some(LogicObject::Sequence(sequence.clone())));
                        sequence
                    }
                };
                let x = x.borrow().numf_world();
                let y = y.borrow().numf_world();
                let width = width.borrow().numf_world();
                let height = height.borrow().numf_world();
                let (rect, circle) = if shape == super::QueryShape::Circle {
                    (
                        crate::arc::math::geom::Rect::new(x - width, y - width, width * 2.0, width * 2.0),
                        Some((x, y, width)),
                    )
                } else {
                    (crate::arc::math::geom::Rect::new(x, y, width, height), None)
                };
                results.items.borrow_mut().clear();
                let team = team.borrow().team();
                host.query(kind, team, rect, circle, &results);
            }
            LInstruction::SetProp { property, of, value } => {
                host.set_prop(&property, &of, &value)?;
            }
            LInstruction::SpawnBullet {
                result, from, weapon, x, y, rotation, team, owner, damage,
                velocity_scl, life_scl, aim_x, aim_y,
            } => {
                host.spawn_bullet(
                    &result, &from, &weapon, &x, &y, &rotation, &team, &owner,
                    &damage, &velocity_scl, &life_scl, &aim_x, &aim_y,
                )?;
            }
            LInstruction::WeatherSense { result, weather } => {
                host.weather_sense(&weather, &result);
            }
            LInstruction::WeatherSet { weather, state } => {
                host.weather_set(&weather, &state)?;
            }
            LInstruction::Sync { variable } => {
                use crate::arc::util::Time;
                if !variable.borrow().constant
                    && {
                        let sync_time = variable.borrow().sync_time;
                        Time::millis().wrapping_sub(sync_time) > 1000 / 20
                    }
                    && self.processor.is_some()
                {
                    variable.borrow_mut().sync_time = Time::millis();
                    host.sync_variable(self.processor.as_ref().unwrap(), &variable)?;
                }
            }
            LInstruction::ClientData { channel, value, reliable } => {
                host.client_data(&channel, &value, &reliable)?;
            }
            LInstruction::PlaySound { positional, id, volume, pitch, pan, x, y, limit } => {
                host.play_sound(positional, &id, &volume, &pitch, &pan, &x, &y, &limit)?;
            }
            LInstruction::PlayMusic { name, interrupt } => {
                host.play_music(&name, &interrupt)?;
            }
            LInstruction::Message { kind, duration, success } => {
                // This assignment precedes all parameter reads, including aliases
                // of duration and @wait, exactly as FlushMessageI.run.
                success.borrow_mut().setnum(1.0);
                if !host.flush_message(kind, &duration, &mut self.text_buffer)? {
                    if host.is_wait_variable(&success) {
                        self.counter.borrow_mut().numval -= 1.0;
                        self.yield_now = true;
                    } else {
                        success.borrow_mut().setnum(0.0);
                    }
                }
            }
            LInstruction::LocalePrint { name } => {
                if self.text_buffer.len() >= Self::MAX_TEXT_BUFFER {
                    return Ok(());
                }
                let name = {
                    let name = name.borrow();
                    if !name.isobj {
                        return Ok(());
                    }
                    print_value(&name, host)
                };
                // LocalePrintI appends the whole property after its one limit test.
                self.text_buffer.extend(host.localized_map_text(&name));
            }
            LInstruction::SetMarker { kind, id, params } => {
                host.set_marker(kind, &id, &params, &mut self.text_buffer)?;
            }
            LInstruction::MakeMarker { kind, id, x, y, replace } => {
                host.make_marker(&kind, &id, &x, &y, &replace)?;
            }
            LInstruction::Fetch { kind, result, team, index, extra } => {
                let index = index.borrow().numi();
                let team = team.borrow().team();
                let Some(team) = team else {
                    return Ok(());
                };
                let extra = match kind {
                    super::FetchType::Unit | super::FetchType::UnitCount
                    | super::FetchType::Build | super::FetchType::BuildCount => {
                        extra.borrow().obj().cloned()
                    }
                    _ => None,
                };
                host.fetch(kind, team, index, extra.as_ref(), &mut result.borrow_mut());
            }
            LInstruction::Status { clear, effect, unit, duration } => {
                host.status(clear, &effect, &unit, &duration)?;
            }
            LInstruction::Effect { effect, x, y, rotation, color, data } => {
                if let Some(effect) = effect {
                    let effect = effect.borrow();
                    let color = Color::from_double(color.borrow().num());
                    let rotation = rotation.borrow().numf();
                    let rotation = if effect.rotate || rotation.is_nan() { rotation } else { rotation.min(1000.0) };
                    host.effect(effect.effect, x.borrow().numf_world(), y.borrow().numf_world(), rotation, color, data.borrow().obj().cloned());
                }
            },
            LInstruction::SetFlag { flag, value } => {
                let flag = flag.borrow().obj().cloned();
                let value = value.borrow().bool();
                if let Some(LogicObject::String(name)) = flag {
                    if host.objective_flag(&name) != value {
                        host.set_objective_flag(&name, value)?;
                    }
                }
            }
            LInstruction::UnitLocate(instruction) => {
                let bound = match self.unit.borrow().obj() {
                    Some(LogicObject::Unit(reference)) => Some(reference.clone()),
                    _ => None,
                };
                host.unit_locate(&instruction, bound.as_ref(), self.access());
            }
            LInstruction::GetFlag { result, flag } => {
                let flag = flag.borrow().obj().cloned();
                if let Some(LogicObject::String(name)) = flag {
                    result.borrow_mut().setbool(host.objective_flag(&name));
                } else {
                    result.borrow_mut().setobj(None);
                }
            }
            LInstruction::Radar(instruction) => {
                let bound = match self.unit.borrow().obj() {
                    Some(LogicObject::Unit(reference)) => Some(reference.clone()),
                    _ => None,
                };
                host.radar(&mut instruction.borrow_mut(), bound.as_ref(), self.access());
            }
            LInstruction::SetRate { amount } => {
                // In "setrate @ipt" the operand and destination are the same LVar.
                let amount = amount.borrow().numi();
                if let Some(rate) = host.instruction_rate(amount, self.access()) {
                    self.ipt.borrow_mut().numval = rate as f64;
                    self.rate_change = Some(rate);
                }
            }
            LInstruction::UnitBind { kind } => {
                let kind = kind.borrow().clone();
                let access = self.access();
                host.unit_bind(&kind, &mut self.binds, &mut self.unit.borrow_mut(), access);
            }
            LInstruction::UnitControl { kind, params } => {
                let unit = self.unit.borrow().clone();
                host.unit_control(&unit, kind, &params, self.access())?;
            }
            LInstruction::Control {
                access,
                target,
                params,
            } => {
                let target = target.borrow().building();
                if let Some(target) = target {
                    let params = params.each_ref().map(|p| p.borrow().clone());
                    host.control(&target, access, &params, self.access())?;
                }
            }
            LInstruction::GetBlock { layer, dest, x, y } => {
                let x = crate::arc::math::Mathf::round(x.borrow().numf());
                let y = crate::arc::math::Mathf::round(y.borrow().numf());
                dest.borrow_mut().setobj(host.get_block(x, y, layer));
            }
            LInstruction::SetBlock {
                layer,
                block,
                x,
                y,
                team,
                rotation,
            } => {
                let block = block.borrow().obj().cloned();
                if let Some(LogicObject::Block(reference)) = block {
                    host.set_block(
                        x.borrow().numi(),
                        y.borrow().numi(),
                        layer,
                        &reference,
                        team.borrow().team().unwrap_or(0),
                        rotation.borrow().numi().clamp(0, 3),
                    )?;
                }
            }
            LInstruction::Draw { kind, values } => self.draw(kind, &values, host),
            LInstruction::DrawFlush { target } => {
                if let Some(target) = target.borrow().building() {
                    host.draw(&target, &self.graphics_buffer, self.access());
                }
                self.graphics_buffer.clear();
            }
            LInstruction::Noop => {}
            LInstruction::End => self.counter.borrow_mut().numval = self.instructions.len() as f64,
            LInstruction::Stop => {
                self.counter.borrow_mut().numval -= 1.0;
                self.yield_now = true;
                self.stop = true;
            }
            LInstruction::Set { to, from } => {
                let value = from.borrow().clone();
                if !to.borrow().constant {
                    to.borrow_mut().set(&value);
                }
            }
            LInstruction::Op { op, dest, a, b } => {
                let value = op.eval(&a.borrow(), &b.borrow(), &mut self.random.borrow_mut());
                dest.borrow_mut().setnum(value);
            }
            LInstruction::Select {
                result,
                op,
                comp0,
                comp1,
                a,
                b,
            } => {
                let source = if op.test(&comp0.borrow(), &comp1.borrow()) {
                    a
                } else {
                    b
                };
                let value = source.borrow().clone();
                if !result.borrow().constant {
                    result.borrow_mut().set(&value);
                }
            }
            LInstruction::Jump { address, op, a, b } => {
                if address != -1 && op.test(&a.borrow(), &b.borrow()) {
                    self.counter.borrow_mut().numval = address as f64;
                }
            }
            LInstruction::Wait { value, cur_time } => {
                let value = value.borrow().num();
                if value <= 0.0 {
                    self.yield_now = true;
                    cur_time.set(0.0);
                } else if cur_time.get() as f64 >= value {
                    cur_time.set(0.0);
                } else {
                    self.counter.borrow_mut().numval -= 1.0;
                    self.yield_now = true;
                    cur_time.set(cur_time.get() + delta / 60.0);
                }
            }
            LInstruction::Print { value } => {
                if self.text_buffer.len() >= Self::MAX_TEXT_BUFFER {
                    return Ok(());
                }
                let value = value.borrow();
                let text = print_value(&value, host);
                if value.isobj {
                    let amount = text
                        .len()
                        .min(Self::MAX_TEXT_BUFFER - self.text_buffer.len());
                    self.text_buffer.extend_from_slice(&text[..amount]);
                } else {
                    self.text_buffer.extend_from_slice(&text);
                }
            }
            LInstruction::PrintChar { value } => {
                if self.text_buffer.len() >= Self::MAX_TEXT_BUFFER {
                    return Ok(());
                }
                let value = value.borrow();
                if value.isobj {
                    if let Some(object) = value.obj() {
                        if let Some(emoji) = host.emoji(object) {
                            self.text_buffer.push(emoji);
                        }
                    }
                } else {
                    self.text_buffer.push(value.numval.floor() as i32 as u16);
                }
            }
            LInstruction::Format { value } => {
                let mut placeholder = None;
                let mut number = 10;
                for index in 0..self.text_buffer.len().saturating_sub(2) {
                    if self.text_buffer[index] == 123 && self.text_buffer[index + 2] == 125 {
                        let digit = self.text_buffer[index + 1];
                        if (48..=57).contains(&digit) && digit - 48 < number {
                            number = digit - 48;
                            placeholder = Some(index);
                        }
                    }
                }
                if let Some(index) = placeholder {
                    let text = print_value(&value.borrow(), host);
                    self.text_buffer.splice(index..index + 3, text);
                    self.text_buffer.truncate(Self::MAX_TEXT_BUFFER);
                }
            }
            LInstruction::PrintFlush { target } => {
                if let Some(building) = target.borrow().building() {
                    host.print(&building, &self.text_buffer, self.access());
                }
                self.text_buffer.clear();
            }
            LInstruction::GetLink { output, index } => {
                let index = index.borrow().numi();
                let object = if index < 0 {
                    None
                } else {
                    self.links
                        .get(index as usize)
                        .cloned()
                        .flatten()
                        .map(LogicObject::Building)
                };
                output.borrow_mut().setobj(object);
            }
            LInstruction::Read {
                target,
                position,
                output,
            } => {
                let target = target.borrow().obj().cloned();
                let position = position.borrow().clone();
                let address = position.numi();
                match target {
                    Some(LogicObject::String(value)) => {
                        let result = if address < 0 {
                            f64::NAN
                        } else {
                            value
                                .get(address as usize)
                                .map(|c| *c as f64)
                                .unwrap_or(f64::NAN)
                        };
                        output.borrow_mut().setnum(result);
                    }
                    Some(LogicObject::Sequence(value)) => {
                        let result = if address < 0 {
                            None
                        } else {
                            value.items.borrow().get(address as usize).cloned().flatten()
                        };
                        output.borrow_mut().setobj(result);
                    }
                    Some(target) => {
                        let mut result = output.borrow().clone();
                        host.read(&target, &position, &mut result, self.access());
                        *output.borrow_mut() = result;
                    }
                    None => output.borrow_mut().setobj(None),
                }
            }
            LInstruction::Write {
                target,
                position,
                value,
            } => {
                let target = target.borrow().obj().cloned();
                let position = position.borrow().clone();
                let value = value.borrow().clone();
                if let Some(target) = target {
                    host.write(&target, &position, &value, self.access());
                }
            }
            LInstruction::Sense { from, to, sense } => {
                let target = from.borrow().obj().cloned();
                let property = sense.borrow().obj().cloned();
                if target.is_none() && property == Some(LogicObject::Access(LAccess::Dead)) {
                    to.borrow_mut().setnum(1.0);
                    return Ok(());
                }
                if matches!(
                    property,
                    Some(LogicObject::Access(LAccess::Size | LAccess::BufferSize))
                ) {
                    let size = match &target {
                        Some(LogicObject::String(text)) => Some(text.len()),
                        Some(LogicObject::Sequence(seq)) => Some(seq.items.borrow().len()),
                        _ => None,
                    };
                    if let Some(size) = size {
                        to.borrow_mut().setnum(size as f64);
                        return Ok(());
                    }
                }
                match (target, property) {
                    (Some(target), Some(property)) if !matches!(&property,LogicObject::Access(access) if access.privileged() && !self.privileged) => {
                        host.sense(&target, &property, &mut to.borrow_mut(), self.access())
                    }
                    _ => to.borrow_mut().setobj(None),
                }
            }
            LInstruction::Lookup { dest, from, kind } => {
                let id = from.borrow().numi();
                dest.borrow_mut().setobj(host.lookup_content(kind, id));
            }
            LInstruction::PackColor { result, rgba } => {
                let c = rgba.map(|v| v.borrow().numf().clamp(0.0, 1.0));
                result
                    .borrow_mut()
                    .setnum(Color::new(c[0], c[1], c[2], c[3]).to_double_bits());
            }
            LInstruction::UnpackColor { rgba, value } => {
                let c = Color::from_double(value.borrow().num());
                for (v, n) in rgba.into_iter().zip([c.r, c.g, c.b, c.a]) {
                    v.borrow_mut().setnum(n as f64);
                }
            }
        }
        Ok(())
    }
}
impl LExecutor {
    fn draw(&mut self, kind: u8, values: &[VarRef; 6], host: &dyn LogicHost) {
        if host.headless() || self.graphics_buffer.len() >= Self::MAX_GRAPHICS_BUFFER {
            return;
        }
        let values = values.each_ref().map(|v| v.borrow().clone());
        let [x, y, p1, p2, p3, p4] = &values;
        if kind == 2 {
            let value = x.num().to_bits() as u32;
            self.graphics_buffer.push(display_command(
                1,
                [
                    (value >> 24) as i32,
                    ((value >> 16) & 255) as i32,
                    ((value >> 8) & 255) as i32,
                    (value & 255) as i32,
                    0,
                    0,
                ],
            ));
        } else if kind == 11 {
            if !self.text_buffer.is_empty() {
                let (advance, line_height) = host.logic_font_metrics();
                let align = p1.numi();
                let (mut max_width, mut lines, mut line_width) = (0i32, 1i32, 0i32);
                for &c in &self.text_buffer {
                    if c == 10 {
                        max_width = max_width.max(line_width);
                        line_width = 0;
                        lines += 1;
                    } else {
                        line_width += 1;
                    }
                }
                max_width = max_width.max(line_width);
                let width = max_width.wrapping_mul(advance) as f32;
                let height = lines.wrapping_mul(line_height) as f32;
                let ha = ((if align & 8 != 0 { -1.0 } else { 0.0 })
                    + 1.0
                    + (if align & 16 != 0 { 1.0 } else { 0.0 }))
                    / 2.0;
                let va = ((if align & 4 != 0 { -1.0 } else { 0.0 })
                    + 1.0
                    + (if align & 2 != 0 { 1.0 } else { 0.0 }))
                    / 2.0;
                let x_offset = (width * ha) as i32;
                let x_offset = x_offset.wrapping_neg();
                let y_offset = ((height * va) as i32)
                    .wrapping_neg()
                    .wrapping_add((lines - 1).wrapping_mul(line_height));
                let (mut cur_x, mut cur_y) = (x.numi(), y.numi());
                for &c in &self.text_buffer {
                    if c == 10 {
                        cur_y = cur_y.wrapping_sub(line_height);
                        cur_x = x.numi();
                        continue;
                    }
                    if host.logic_font_has_glyph(c) {
                        self.graphics_buffer.push(display_command(
                            11,
                            [
                                pack_sign(cur_x.wrapping_add(x_offset)),
                                pack_sign(cur_y.wrapping_add(y_offset)),
                                c as i32,
                                0,
                                0,
                                0,
                            ],
                        ));
                    }
                    cur_x = cur_x.wrapping_add(advance);
                    if self.graphics_buffer.len() >= Self::MAX_GRAPHICS_BUFFER {
                        break;
                    }
                }
                self.text_buffer.clear();
            }
        } else {
            let (mut num1, mut num4, mut xval, mut yval) = (
                pack_sign(p1.numi()),
                pack_sign(p4.numi()),
                pack_sign(x.numi()),
                pack_sign(y.numi()),
            );
            if kind == 10 {
                let packed = match p1.obj() {
                    // DisplayCmd is the source's numeric graphics protocol.
                    Some(LogicObject::Item(reference)) => {
                        (reference.id() as i32) << 5 | crate::ctype::ContentType::Item as i32
                    }
                    Some(LogicObject::Liquid(reference)) => {
                        (reference.id() as i32) << 5 | crate::ctype::ContentType::Liquid as i32
                    }
                    Some(LogicObject::Status(reference)) => {
                        (reference.id() as i32) << 5 | crate::ctype::ContentType::Status as i32
                    }
                    Some(LogicObject::Block(reference)) => {
                        (reference.id() as i32) << 5 | crate::ctype::ContentType::Block as i32
                    }
                    Some(LogicObject::TeamEntry(reference)) => {
                        (reference.id() as i32) << 5 | crate::ctype::ContentType::Team as i32
                    }
                    Some(LogicObject::Weather(reference)) => {
                        (reference.id() as i32) << 5 | crate::ctype::ContentType::Weather as i32
                    }
                    Some(LogicObject::UnitType(reference)) => {
                        (reference.id() as i32) << 5 | crate::ctype::ContentType::Unit as i32
                    }
                    Some(LogicObject::Content { kind, id }) => {
                        (*id as i32) << 5 | (*kind as i32 & 31)
                    }
                    Some(LogicObject::Building(reference)) => host
                        .display_root_index(reference)
                        .map(|index| index << 5 | 30)
                        .unwrap_or(-1),
                    _ => -1,
                };
                num1 = packed & 1023;
                num4 = packed >> 10;
            } else if kind == 13 {
                xval = pack_sign((x.numf() / 0.05) as i32);
                yval = pack_sign((y.numf() / 0.05) as i32);
            }
            self.graphics_buffer.push(display_command(
                kind,
                [
                    xval,
                    yval,
                    num1,
                    pack_sign(p2.numi()),
                    pack_sign(p3.numi()),
                    num4,
                ],
            ));
        }
    }
}
pub fn pack_sign(value: i32) -> i32 {
    value.wrapping_abs() & 511 | if value < 0 { 512 } else { 0 }
}
/// Generated DisplayCmdStruct packs the command followed by six 10-bit fields.
pub fn display_command(kind: u8, values: [i32; 6]) -> i64 {
    let mut result = (kind & 15) as u64;
    for (index, value) in values.into_iter().enumerate() {
        result |= ((value as u64) & 1023) << (4 + index * 10);
    }
    result as i64
}
fn print_value(value: &LVar, host: &dyn LogicHost) -> Vec<u16> {
    if value.isobj {
        match &value.objval {
            None => "null".encode_utf16().collect(),
            Some(LogicObject::String(value)) => value.to_vec(),
            Some(LogicObject::Access(access)) => access.name().encode_utf16().collect(),
            Some(value) => host.name(value),
        }
    } else {
        let value = if (value.numval - java_round(value.numval) as f64).abs() < 0.00001 {
            java_round(value.numval).to_string()
        } else {
            super::logic_op::java_double_string(value.numval)
        };
        value.encode_utf16().collect()
    }
}
