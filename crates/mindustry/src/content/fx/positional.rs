// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{
    arc::math::Interp,
    entities::{
        abilities::{AbilityHealthRef, ShieldEffectData},
        damage_suppression::SuppressionSource,
    },
};

pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 5] = [
        (8, "unitSpirit", 17.0, 50.0, unit_spirit),
        (9, "itemTransfer", 12.0, 50.0, item_transfer),
        (10, "pointBeam", 25.0, 300.0, point_beam),
        (262, "chainLightning", 20.0, 300.0, chain_lightning),
        (263, "chainEmp", 30.0, 300.0, chain_emp),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, clip, renderer);
        if id == 262 || id == 263 {
            effect.follow_parent = false;
            effect.rot_with_parent = false;
        }
        system.register_at(id, effect);
    }
}

/// Rust representations of the Java Position implementations stored in Fx.data.
pub(super) fn position(e: &EffectContainer) -> Option<Vec2> {
    if let Some(position) = e.data::<Vec2>() {
        return Some(*position);
    }
    if let Some(crate::io::type_io::Object::Vec2(position)) =
        e.data::<crate::io::type_io::Object>()
    {
        return Some(*position.borrow());
    }
    if let Some(reference) = e.data::<crate::entities::unit_ref::UnitRef>() {
        let unit = e.units.resolve_ref(e.world, reference, None);
        return Some(Vec2::new(unit.x, unit.y));
    }
    if let Some(reference) = e.data::<crate::world::BuildingRef>() {
        let build = e.world.resolve_building_ref(e.units, reference, None);
        return Some(Vec2::new(build.x, build.y));
    }
    if let Some(data) = e.data::<ShieldEffectData>() {
        return match data {
            ShieldEffectData::Unit(reference)
            | ShieldEffectData::Target(AbilityHealthRef::Unit(reference)) => {
                let unit = e.units.resolve_ref(e.world, reference, None);
                Some(Vec2::new(unit.x, unit.y))
            }
            ShieldEffectData::Target(AbilityHealthRef::Building(reference)) => {
                let build = e.world.resolve_building_ref(e.units, reference, None);
                Some(Vec2::new(build.x, build.y))
            }
            _ => None,
        };
    }
    if let Some(data) = e.data::<crate::logic::LogicObject>() {
        return match data {
            crate::logic::LogicObject::Unit(reference) => {
                let unit = e.units.resolve_ref(e.world, reference, None);
                Some(Vec2::new(unit.x, unit.y))
            }
            crate::logic::LogicObject::Bullet(reference) => {
                let bullet = e.combat.captured_bullet_ref(reference);
                Some(Vec2::new(bullet.x, bullet.y))
            }
            crate::logic::LogicObject::Building(reference) => {
                let build = e.world.resolve_building_ref(e.units, reference, None);
                Some(Vec2::new(build.x, build.y))
            }
            _ => None,
        };
    }
    match e.data::<SuppressionSource>() {
        Some(SuppressionSource::Position(position)) => Some(*position),
        Some(SuppressionSource::Unit(reference)) => {
            let unit = e.units.resolve_ref(e.world, reference, None);
            Some(Vec2::new(unit.x, unit.y))
        }
        _ => None,
    }
}
fn unit_spirit(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(to) = position(e) else {
        return;
    };
    d.color = Pal::ACCENT;
    let mut point = Vec2::new(e.x, e.y);
    point.interpolate(to, e.fin(), Interp::POW2_IN);
    let size = 2.5 * e.fin();
    square(d, point.x, point.y, 1.5 * size, 45.0);
    point
        .set(e.x, e.y)
        .interpolate(to, e.fin(), Interp::POW5_IN);
    square(d, point.x, point.y, size, 45.0);
}
fn item_transfer(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(to) = position(e) else {
        return;
    };
    let mut point = Vec2::new(e.x, e.y);
    point.interpolate(to, e.fin(), Interp::POW3);
    let mut offset = to;
    offset
        .sub_xy(e.x, e.y)
        .nor()
        .rotate90(1)
        .scl(Mathf::random_seed_range(e.id as i64, 1.0) * e.fslope() * 10.0);
    point.add(offset);
    d.color = Pal::ACCENT;
    circle(d, point.x, point.y, e.fslope() * 3.0);
    d.color = e.color;
    circle(d, point.x, point.y, e.fslope() * 1.5);
}
fn point_beam(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    let Some(to) = position(e) else {
        return;
    };
    d.color = Color {
        a: e.fout(),
        ..e.color
    };
    d.stroke = 1.5;
    crate::entities::effect::lines::line(d, e.x, e.y, to.x, to.y, true);
    l.line(s, e.x, e.y, to.x, to.y, 20.0, e.color, 0.6 * e.fout());
}
fn chain_lightning(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(to) = position(e) else {
        return;
    };
    chain(e, d, to, 2.5);
}
fn chain_emp(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(to) = position(e) else {
        return;
    };
    chain(e, d, to, 4.0);
}
fn chain(e: &EffectContainer, d: &mut DrawList, to: Vec2, stroke: f32) {
    let distance = Vec2::new(e.x, e.y).dst(to);
    let mut normal = to;
    normal.sub_xy(e.x, e.y).nor();
    let range = 6.0;
    let links = (distance / range).ceil() as i32;
    let spacing = distance / links as f32;
    d.stroke = stroke * e.fout();
    d.color = lerp(Color::WHITE, e.color, e.fin());
    let mut points = vec![[e.x, e.y]];
    let mut rand = Rand::new(e.id as i64);
    let mut offset = Vec2::ZERO;
    for i in 0..links {
        let point = if i == links - 1 {
            [to.x, to.y]
        } else {
            let length = (i + 1) as f32 * spacing;
            offset.set_to_random_direction(&mut rand).scl(range / 2.0);
            [
                e.x + normal.x * length + offset.x,
                e.y + normal.y * length + offset.y,
            ]
        };
        points.push(point);
    }
    d.push(crate::graphics::draw::Primitive::Polyline {
        points,
        stroke: d.stroke,
        closed: false,
    });
}
