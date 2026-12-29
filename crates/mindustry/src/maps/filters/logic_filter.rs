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

    /// LogicRuntime updates the map globals before running the filter.
    pub fn apply(
        &self,
        globals: &GlobalVars,
        host: &mut dyn LogicHost,
        delta: f32,
    ) -> Result<Option<LExecutor>, LogicError> {
        LExecutor::run_logic_script(
            self.code.as_deref().unwrap_or_default(),
            Self::MAX_INSTRUCTIONS_EXECUTION,
            self.looping,
            globals,
            host,
            delta,
        )
    }
}
