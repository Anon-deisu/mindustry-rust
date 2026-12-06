// Source: core/src/mindustry/entities/effect/SeqEffect.java
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    arc::math::Mathf,
    graphics::{
        DrawList,
        light_renderer::{LightRenderer, Lighting},
    },
};
use std::{
    cell::RefCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

/// Child definitions render in sequence without their layers or live states.
/// Child renderers that change their container lifetime do not retime the sequence.
#[derive(Clone)]
pub struct SeqEffect<B = Effect> {
    pub base: B,
    pub effects: Vec<i32>,
}

impl Default for SeqEffect {
    fn default() -> Self {
        Self {
            base: Effect::new("", 50.0, 100.0, render_seq),
            effects: Vec::new(),
        }
    }
}

impl SeqEffect {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_effects(effects: Vec<i32>) -> Self {
        Self { effects, ..Self::default() }
    }

    pub fn init(&mut self, definitions: &mut EffectSystem) {
        self.base.lifetime = 0.0;
        for &id in &self.effects {
            definitions.init(id);
            let child = &definitions.definitions[&id];
            self.base.clip = Mathf::max(self.base.clip, child.clip);
            self.base.lifetime += child.lifetime;
        }
    }

    /// Moves the base once; the configured sequence keeps canonical child IDs.
    pub fn into_effect(self, name: impl Into<String>) -> Effect {
        let Self { base: mut effect, effects } = self;
        effect.name = name.into();
        effect.renderer = render_seq;
        effect.initializer = None;
        effect.system_initializer = Some(init_seq);
        effect.definition_data = Some(Rc::new(RefCell::new(SeqEffect {
            base: (),
            effects,
        })));
        effect
    }

    pub fn register(self, definitions: &mut EffectSystem, name: impl Into<String>) -> i32 {
        definitions.register(self.into_effect(name))
    }
}

impl<B> SeqEffect<B> {
    pub fn render(
        &self,
        e: &EffectContainer<'_>,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        let mut sum = 0.0;
        for (index, id) in self.effects.iter().enumerate() {
            let child = &e.definitions[id];
            if e.time <= child.lifetime + sum {
                let mut inner = e.clone();
                inner.id = e.id.wrapping_add(index as i32);
                inner.time = e.time - sum;
                inner.lifetime = child.lifetime;
                inner.definition = child;
                inner.definition_data = child.definition_data.clone();
                (child.renderer)(&mut inner, draw, lights, lighting);
                e.set_definition_clip(
                    e.definition.id,
                    Mathf::max(e.definition_clip(e.definition.id), e.definition_clip(*id)),
                );
                break;
            }
            sum += child.lifetime;
        }
    }
}

impl Deref for SeqEffect {
    type Target = Effect;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for SeqEffect {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

fn init_seq(definitions: &mut EffectSystem, id: i32) {
    let data = definitions.definitions[&id].definition_data.as_ref().unwrap().clone();
    let sequence = data.downcast_ref::<RefCell<SeqEffect<()>>>().unwrap().borrow();
    definitions.definitions.get_mut(&id).unwrap().lifetime = 0.0;
    for &child_id in &sequence.effects {
        definitions.init(child_id);
        let child = &definitions.definitions[&child_id];
        let (clip, lifetime) = (child.clip, child.lifetime);
        let effect = definitions.definitions.get_mut(&id).unwrap();
        effect.clip = Mathf::max(effect.clip, clip);
        effect.lifetime += lifetime;
    }
}

fn render_seq(
    e: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    e.definition_data::<RefCell<SeqEffect<()>>>()
        .unwrap()
        .borrow()
        .render(e, draw, lights, lighting);
}
