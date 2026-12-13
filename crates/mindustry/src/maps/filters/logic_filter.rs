// Source: core/src/mindustry/maps/filters/LogicFilter.java
use crate::logic::{GlobalVars, LExecutor, LogicError, LogicHost};

#[derive(Clone, Debug, Default)]
pub struct LogicFilter {
    pub code: Option<String>,
    pub looping: bool,
}

impl LogicFilter {
    pub const MAX_INSTRUCTIONS_EXECUTION: usize = 500 * 500 * 25;
    pub fn is_post(&self) -> bool {
        true
    }

    /// The caller updates GlobalVars from the live map before execution.
    pub fn apply(
        &self,
        globals: &GlobalVars,
        host: &mut dyn LogicHost,
        delta: f32,
    ) -> Result<Option<LExecutor>, LogicError> {
        let Some(code) = self.code.as_deref().filter(|code| !code.is_empty()) else {
            return Ok(None);
        };
        match LExecutor::run_logic_script(
            code,
            Self::MAX_INSTRUCTIONS_EXECUTION,
            self.looping,
            globals,
            host,
            delta,
        ) {
            Ok(executor) => Ok(Some(executor)),
            // runLogicScript catches assembly failures before the first instruction.
            Err(LogicError::Assembly(_)) => Ok(None),
            Err(error @ LogicError::Execution(_)) => Err(error),
        }
    }
}
