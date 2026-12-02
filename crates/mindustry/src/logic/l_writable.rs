// Source: core/src/mindustry/logic/LWritable.java
use super::{LExecutor, LVar};
pub trait LWritable {
    fn writable(&self, executor: &LExecutor) -> bool;
    fn write(&mut self, position: &LVar, value: &LVar);
}
