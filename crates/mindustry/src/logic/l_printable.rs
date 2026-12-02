// Source: core/src/mindustry/logic/LPrintable.java
use super::LExecutor;
pub trait LPrintable {
    fn printable(&self, executor: &LExecutor) -> bool;
    fn print(&mut self, text: &mut Vec<u16>);
}
