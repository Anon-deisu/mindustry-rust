// Source: core/src/mindustry/entities/comp/EffectStateComp.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use super::{Effect, EffectContainer, EffectData};
use crate::{
    EntityId,
    arc::{graphics::Color, math::Vec2},
    entities::{
        comp::{ChildComp, TimedComp},
        entity_pool::EntityHandle,
    },
    graphics::{
        DrawList,
        light_renderer::{LightRenderer, Lighting},
    },
};
use std::{cell::RefCell, collections::BTreeMap};

pub struct EffectState {
    pub id: EntityId,
    pub identity: EntityHandle,
    pub added: bool,
    pub effect: i32,
    pub position: Vec2,
    pub rotation: f32,
    pub color: Color,
    pub data: Option<EffectData>,
    pub child: ChildComp,
    pub timed: TimedComp,
}
impl EffectState {
    pub fn new() -> Self {
        let id = crate::entities::entity_group::next_id();
        Self {
            id,
            identity: EntityHandle::new(id),
            added: false,
            effect: -1,
            position: Vec2::ZERO,
            rotation: 0.0,
            color: Color::WHITE,
            data: None,
            child: ChildComp::default(),
            timed: TimedComp::default(),
        }
    }
    /// EntityProcess resets primitive/uninitialized reference fields; the
    /// initialized Color object retains its contents until Effect.add sets it.
    pub fn reset_generated(&mut self) {
        self.id = crate::entities::entity_group::next_id();
        self.identity.set_id(self.id);
        self.added = false;
        self.effect = -1;
        self.position = Vec2::ZERO;
        self.rotation = 0.0;
        self.data = None;
        self.child = ChildComp::default();
        self.timed = TimedComp::default();
    }
    pub fn draw(
        &mut self,
        definitions: &mut BTreeMap<i32, Effect>,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        combat: &crate::entities::CombatWorld,
        assets: &dyn super::EffectRenderAssets,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
        paused: bool,
        animate_shields: bool,
    ) {
        let effect = &definitions[&self.effect];
        let clip_updates = RefCell::new(BTreeMap::new());
        let mut container = EffectContainer {
            world,
            units,
            combat,
            assets,
            id: self.id,
            x: self.position.x,
            y: self.position.y,
            time: self.timed.time,
            lifetime: self.timed.lifetime,
            rotation: self.rotation,
            color: self.color,
            data: self.data.clone(),
            definition_data: effect.definition_data.clone(),
            definition: effect,
            definitions,
            clip_updates: &clip_updates,
            delta,
            paused,
            animate_shields,
        };
        self.timed.lifetime = effect.render(&mut container, draw, lights, lighting);
        for (id, clip) in clip_updates.into_inner() {
            definitions.get_mut(&id).unwrap().clip = clip;
        }
    }
    pub fn clip_size(&self, effect: &Effect) -> f32 {
        effect.clip
    }
}
