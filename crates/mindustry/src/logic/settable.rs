// Source: core/src/mindustry/logic/Settable.java
use super::{LAccess, LogicObject};
use crate::ContentId;
pub trait Settable {
    fn set_prop(&mut self, property: LAccess, value: f64);
    fn set_prop_object(&mut self, property: LAccess, value: Option<LogicObject>);
    fn set_prop_content(&mut self, kind: u8, content: ContentId, value: f64);
}
