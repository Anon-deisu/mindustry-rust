// Source: core/src/mindustry/logic/LExecutor.java
use super::AssembleError;
use crate::world::blocks::payloads::PayloadRuntimeError;

/// An unavailable concrete runtime is reported to the caller, rather than
/// changing a source instruction into a successful no-op.
#[derive(Debug)]
pub enum LogicExecutionError {
    Payload(PayloadRuntimeError),
}
impl std::fmt::Display for LogicExecutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Payload(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for LogicExecutionError {}
impl From<PayloadRuntimeError> for LogicExecutionError {
    fn from(error: PayloadRuntimeError) -> Self {
        Self::Payload(error)
    }
}

#[derive(Debug)]
pub enum LogicError {
    Assembly(AssembleError),
    Execution(LogicExecutionError),
}
impl std::fmt::Display for LogicError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Assembly(error) => error.fmt(f),
            Self::Execution(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for LogicError {}
impl From<AssembleError> for LogicError {
    fn from(error: AssembleError) -> Self {
        Self::Assembly(error)
    }
}
impl From<LogicExecutionError> for LogicError {
    fn from(error: LogicExecutionError) -> Self {
        Self::Execution(error)
    }
}
