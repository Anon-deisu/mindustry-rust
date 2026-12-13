// Source: core/src/mindustry/type/UnitType.java (default treadEffect in init)
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    arc::math::{Rand, Vec2},
    ctype::ContentRef,
    graphics::{
        DrawList, Layer,
        light_renderer::{LightRenderer, Lighting},
    },
    world::draw::fill_circle,
};
use std::rc::Rc;

/// The anonymous renderer retains its enclosing UnitType, not a hit-size copy.
pub fn register(effects: &mut EffectSystem, owner: ContentRef) -> String {
    let name = effects.inline_name();
    let mut effect = Effect::new(&name, 50.0, 50.0, render);
    effect.layer = Layer::DEBRIS;
    effect.definition_data = Some(Rc::new(owner));
    effects.register(effect);
    name
}

fn render(
    effect: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let owner = effect.definition_data::<ContentRef>().unwrap();
    let hit_size = effect.units.resolve_unit_type(owner).hit_size;
    draw.color = effect.color;
    draw.color.mul(1.5);
    let mut random = Rand::new(effect.id as i64);
    let mut offset = Vec2::ZERO;
    for _ in 0..3 {
        offset.trns(
            effect.rotation + random.range(40.0),
            random.random_max(6.0 * effect.finpow()),
        );
        let x = effect.x + offset.x + random.range(4.0);
        let y = effect.y + offset.y + random.range(4.0);
        let radius = effect.fout().min(effect.fin() * effect.lifetime / 8.0)
            * hit_size / 28.0 * 3.0 * random.random(0.8, 1.1) + 0.3;
        fill_circle(draw, x, y, radius);
    }
}
