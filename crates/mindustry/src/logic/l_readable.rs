// Source: core/src/mindustry/logic/LReadable.java
use super::{LExecutor, LVar};
pub trait LReadable {
    fn readable(&self, executor: &LExecutor) -> bool;
    fn read(&self, position: &LVar, output: &mut LVar);
}
