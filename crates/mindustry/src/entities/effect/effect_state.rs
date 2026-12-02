// Source: core/src/mindustry/entities/comp/EffectStateComp.java
use super::{Effect, EffectContainer, EffectData};
use crate::{
    EntityId,
    arc::{graphics::Color, math::Vec2},
    entities::comp::{ChildComp, TimedComp},
    graphics::{
        DrawList,
        light_renderer::{LightRenderer, Lighting},
    },
};

pub struct EffectState {
    pub id: EntityId,
    pub effect: i32,
    pub position: Vec2,
    pub rotation: f32,
    pub color: Color,
    pub data: Option<EffectData>,
    pub child: ChildComp,
    pub timed: TimedComp,
}
impl EffectState {
    pub fn draw(
        &mut self,
        effect: &Effect,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
        paused: bool,
    ) {
        let mut container = EffectContainer {
            id: self.id,
            x: self.position.x,
            y: self.position.y,
            time: self.timed.time,
            lifetime: self.timed.lifetime,
            rotation: self.rotation,
            color: self.color,
            data: self.data.clone(),
            delta,
            paused,
        };
        self.timed.lifetime = effect.render(&mut container, draw, lights, lighting);
    }
    pub fn clip_size(&self, effect: &Effect) -> f32 {
        effect.clip
    }
}
