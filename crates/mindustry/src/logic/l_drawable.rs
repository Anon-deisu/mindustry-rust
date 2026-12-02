// Source: core/src/mindustry/logic/LDrawable.java
use super::LExecutor;
pub trait LDrawable {
    fn drawable(&self, executor: &LExecutor) -> bool;
    fn draw(&mut self, buffer: &mut Vec<i64>);
}
