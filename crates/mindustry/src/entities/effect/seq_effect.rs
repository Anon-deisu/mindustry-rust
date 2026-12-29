// Source: core/src/mindustry/entities/effect/SeqEffect.java
use super::{Effect, EffectContainer};
use crate::graphics::{DrawList, light_renderer::{LightRenderer, Lighting}};
use std::{cell::RefCell, rc::Rc};

pub struct SeqEffect(RefCell<Vec<Effect>>);

impl SeqEffect {
    pub fn base() -> Effect {
        let mut base = Effect::new("", 50.0, 100.0, render);
        base.initializer = Some(init);
        base
    }
    pub fn into_effect(mut base: Effect, children: Vec<Effect>) -> Effect {
        base.definition_data = Some(Rc::new(Self(RefCell::new(children))));
        base
    }
}

fn init(base: &mut Effect) {
    let data = base.definition_data.clone().unwrap();
    let sequence = data.downcast_ref::<SeqEffect>().unwrap();
    base.lifetime = 0.0;
    for child in sequence.0.borrow_mut().iter_mut() {
        child.init();
        base.clip = crate::arc::math::Mathf::max(base.clip, child.clip);
        base.lifetime += child.lifetime;
    }
}

fn render(e: &mut EffectContainer, draw: &mut DrawList, lights: &mut LightRenderer, lighting: &Lighting) {
    let sequence = e.definition_data::<SeqEffect>().unwrap();
    let mut sum = 0.0;
    for (index, child) in sequence.0.borrow().iter().enumerate() {
        if e.time <= child.lifetime + sum {
            let mut inner = EffectContainer {
                id: e.id.wrapping_add(index as i32),
                time: e.time - sum,
                lifetime: child.lifetime,
                definition: child,
                definition_data: child.definition_data.clone(),
                ..e.clone()
            };
            // SeqEffect calls render(container), not the overload that resets Z.
            (child.renderer)(&mut inner, draw, lights, lighting);
            break;
        }
        sum += child.lifetime;
    }
}
