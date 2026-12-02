// Source: core/src/mindustry/world/blocks/environment/StaticProp.java
use super::Prop;
use crate::ContentId;

#[derive(Clone, Debug)]
pub struct StaticProp {
    pub prop: Prop,
}
impl StaticProp {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut prop = Prop::new(id, name);
        prop.block.draw_dynamic = false;
        prop.block.draw_cached = true;
        Self { prop }
    }
}
