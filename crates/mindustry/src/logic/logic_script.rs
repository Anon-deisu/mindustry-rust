// Source: core/src/mindustry/logic/LogicScript.java
use super::{AssembleError, GlobalVars, LAssembler, LExecutor, LogicExecutionError, LogicHost};
use std::time::Instant;

pub struct LogicScript {
    pub timeout: i32,
    pub executor: LExecutor,
    pub reset_vars: bool,
    pub script: String,
}
impl LogicScript {
    pub const DEFAULT_TIMEOUT_MS: i32 = 200;
    pub const MAX_TIMEOUT_MS: i32 = 2000;
    pub fn new(script: String, globals: &GlobalVars) -> Result<Self, AssembleError> {
        let assembler = LAssembler::assemble(&script, true, globals)?;
        // LogicScript uses a privileged assembler but, unlike runLogicScript,
        // never changes the freshly constructed executor's access level.
        let mut executor = LExecutor::load(assembler, 0);
        executor.privileged = false;
        Ok(Self {
            timeout: 0,
            executor,
            reset_vars: false,
            script,
        })
    }
    pub fn run(&mut self, host: &mut dyn LogicHost, delta: f32) -> Result<(), LogicExecutionError> {
        if self.reset_vars {
            for var in &self.executor.vars {
                let mut var = var.borrow_mut();
                var.isobj = true;
                var.objval = None;
            }
        }
        self.executor.counter.borrow_mut().setnum(0.0);
        let start = Instant::now();
        let mut time_check = 0;
        let timeout = if self.timeout <= 0 {
            Self::DEFAULT_TIMEOUT_MS
        } else {
            self.timeout
        };
        loop {
            let pointer = self.executor.counter.borrow().numval;
            if !(pointer >= 0.0 && pointer < self.executor.instructions.len() as f64)
                || self.executor.stop
            {
                break;
            }
            self.executor.run_once(host, delta)?;
            time_check += 1;
            if time_check >= 100 {
                time_check = 0;
                if start.elapsed().as_millis() > timeout as u128 {
                    break;
                }
            }
        }
        Ok(())
    }
}
