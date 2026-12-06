// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{
    arc::math::Interp,
    entities::abilities::{Ability, AbilityHealthRef, ShieldEffectData},
    type_::UnitEntityKind,
};

pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, EffectRenderer); 5] = [
        (6, "unitControl", 30.0, unit_control),
        (7, "unitDespawn", 100.0, unit_despawn),
        (178, "regenSuppressSeek", 140.0, regen_suppress_seek),
        (258, "arcShieldBreak", 40.0, arc_shield_break),
        (261, "unitShieldBreak", 35.0, unit_shield_break),
    ];
    for (id, name, lifetime, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, 50.0, renderer);
        if id == 178 {
            effect.follow_parent = false;
            effect.rot_with_parent = false;
        }
        system.register_at(id, effect);
    }
}

/// Java's Unit instanceof accepts every runtime representation of that same Unit.
fn unit_data<'a>(e: &'a EffectContainer<'_>) -> Option<&'a crate::entities::Unit> {
    let reference = if let Some(reference) = e.data::<crate::entities::UnitRef>() {
        reference
    } else if let Some(data) = e.data::<ShieldEffectData>() {
        match data {
            ShieldEffectData::Unit(reference)
            | ShieldEffectData::Target(AbilityHealthRef::Unit(reference)) => reference,
            _ => return None,
        }
    } else if let Some(crate::logic::LogicObject::Unit(reference)) =
        e.data::<crate::logic::LogicObject>()
    {
        reference
    } else {
        return None;
    };
    Some(e.units.resolve_ref(e.world, reference, None))
}

fn unit_control(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(select) = unit_data(e) else {
        return;
    };
    let is_block = select.entity_kind == UnitEntityKind::Block;
    let (region, rotation) = if is_block {
        let proxy = e
            .units
            .block_units
            .values()
            .find(|proxy| proxy.unit.reference == select.reference)
            .unwrap();
        let tile = e
            .world
            .resolve_building_ref(e.units, proxy.tile.as_ref().unwrap(), None);
        (
            e.world
                .resolve_block(&tile.block)
                .content
                .full_icon
                .as_ref()
                .unwrap(),
            0.0,
        )
    } else {
        (
            e.units
                .resolve_unit_type(select.type_ref())
                .full_icon
                .as_ref()
                .unwrap(),
            select.rotation - 90.0,
        )
    };
    d.mix = Color {
        a: 1.0,
        ..Pal::ACCENT
    };
    d.color.a = e.fout();
    d.sprite(
        &region.name,
        select.x,
        select.y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
    d.color.a = 1.0;
    d.stroke = e.fslope();
    outline_poly(
        d,
        select.x,
        select.y,
        4,
        e.fout() * select.hit_size * 2.0,
        0.0,
    );
    d.stroke = e.fslope() * 2.0;
    outline_poly(
        d,
        select.x,
        select.y,
        4,
        e.fout() * select.hit_size * 3.0,
        0.0,
    );
    d.reset();
}

fn unit_despawn(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(select) = unit_data(e) else {
        return;
    };
    let region = e
        .units
        .resolve_unit_type(select.type_ref())
        .full_icon
        .as_ref()
        .unwrap();
    let scale = Interp::POW2_OUT.apply(e.fout());
    d.mix = Color {
        a: 1.0,
        ..Pal::ACCENT
    };
    d.sprite(
        &region.name,
        select.x,
        select.y,
        region.width * region.scale * scale,
        region.height * region.scale * scale,
        select.rotation - 90.0,
    );
    d.reset();
}

fn arc_shield_break(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.stroke = 3.0 * e.fout();
    d.color = e.color;
    let Some(unit) = unit_data(e) else {
        return;
    };
    let Some(ability) = unit.abilities.iter().find_map(|ability| match &**ability {
        Ability::ShieldArc(ability) => Some(ability),
        _ => None,
    }) else {
        return;
    };
    let mut position = Vec2::new(ability.x, ability.y);
    position.rotate(unit.rotation - 90.0);
    position.add_xy(unit.x, unit.y);
    let rotation = unit.rotation + ability.angle_offset - ability.angle / 2.0;
    line_arc(
        d,
        position.x,
        position.y,
        ability.radius + ability.width / 2.0,
        ability.angle / 360.0,
        rotation,
    );
    line_arc(
        d,
        position.x,
        position.y,
        ability.radius - ability.width / 2.0,
        ability.angle / 360.0,
        rotation,
    );
    for sign in [-1.0, 1.0] {
        let angle = unit.rotation + ability.angle_offset - ability.angle / 2.0 * sign;
        crate::entities::effect::lines::line(
            d,
            position.x + Angles::trnsx(angle, ability.radius + ability.width / 2.0),
            position.y + Angles::trnsy(angle, ability.radius + ability.width / 2.0),
            position.x + Angles::trnsx(angle, ability.radius - ability.width / 2.0),
            position.y + Angles::trnsy(angle, ability.radius - ability.width / 2.0),
            true,
        );
    }
}

fn unit_shield_break(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let Some(unit) = unit_data(e) else {
        return;
    };
    let radius = unit.hit_size * 1.3;
    e.scaled(16.0, |c| {
        d.color = Color { a: 0.9, ..e.color };
        d.stroke = c.fout() * 2.0 + 0.1;
        Angles::rand_len_vectors(
            e.id as i64,
            (radius * 1.2) as i32,
            radius / 2.0 + c.finpow() * radius * 1.25,
            |x, y| {
                crate::entities::effect::lines::line_angle(
                    d,
                    c.x + x,
                    c.y + y,
                    Mathf::angle(x, y),
                    c.fout() * 5.0 + 1.0,
                    true,
                );
            },
        );
    });
    d.color = Color {
        a: e.fout() * 0.9,
        ..e.color
    };
    d.stroke = e.fout();
    ring(d, e.x, e.y, radius);
}

fn regen_suppress_seek(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    e.lifetime = Mathf::random_seed_between(e.id as i64, 120.0, 200.0);
    let Some(to) = super::positional::position(e) else {
        return;
    };
    let mut control = to;
    control
        .sub_xy(e.x, e.y)
        .nor()
        .rotate90(1)
        .scl(Mathf::random_seed_range(e.id as i64, 1.0) * 50.0)
        .add_xy(e.x, e.y);
    // Source: Arc/arc-core/src/arc/math/geom/Bezier.java, quadratic.
    let t = e.fout();
    let dt = 1.0 - t;
    let mut position = Vec2::new(e.x, e.y);
    position.scl(dt * dt);
    control.scl(2.0 * dt * t);
    position.add(control);
    let mut end = to;
    end.scl(t * t);
    position.add(end);
    d.color = e.color;
    circle(d, position.x, position.y, e.fslope() * 2.0 + 0.1);
}

// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java, arc.
fn line_arc(d: &mut DrawList, x: f32, y: f32, radius: f32, fraction: f32, rotation: f32) {
    let max = (50.0 * fraction).ceil() as i32;
    let mut vector = Vec2::ZERO;
    let mut points = Vec::new();
    for i in 0..=max {
        vector.trns(i as f32 / max as f32 * fraction * 360.0 + rotation, radius);
        points.push([x + vector.x, y + vector.y]);
    }
    d.push(crate::graphics::draw::Primitive::Polyline {
        points,
        stroke: d.stroke,
        closed: false,
    });
}
