// Source: core/src/mindustry/logic/Controllable.java
use super::{LAccess, LogicObject};
use crate::TeamId;
pub trait Controllable {
    fn control(&mut self, access: LAccess, p1: f64, p2: f64, p3: f64, p4: f64);
    fn control_object(
        &mut self,
        access: LAccess,
        p1: Option<LogicObject>,
        p2: f64,
        p3: f64,
        p4: f64,
    );
    fn team(&self) -> TeamId;
}
