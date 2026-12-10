// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{
    arc::math::{Interp, Rect},
    entities::effect::{ItemEffectData, LegDestroyData, PayloadDepositData, PayloadEffectContent},
    graphics::{Layer, TextureRegion},
};
pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 5] = [
        (26, "payloadDeposit", 30.0, 50.0, payload_deposit),
        (142, "dropItem", 20.0, 50.0, drop_item),
        (264, "legDestroy", 90.0, 100.0, leg_destroy),
        (265, "debugLine", 90.0, 1000000000000.0, debug_line),
        (266, "debugRect", 90.0, 1000000000000.0, debug_rect),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, clip, renderer);
        match id {
            26 => effect.layer = Layer::FLYING_UNIT_LOW - 5.0,
            264 => effect.layer = Layer::GROUND_UNIT + 5.0,
            _ => {}
        }
        system.register_at(id, effect);
    }
}
fn payload_deposit(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(data) = e.data::<PayloadDepositData>() else {
        return;
    };
    let mut position = Vec2::new(e.x, e.y);
    position.lerp(data.target, e.finpow());
    d.scale = [Interp::POW3_OUT.apply(e.fout()) * 1.05; 2];
    let (region, rotation) = match &data.item {
        PayloadEffectContent::Block(reference) => {
            let block = e.world.resolve_block(reference);
            Drawf::square_shadow(
                d,
                position.x,
                position.y,
                block.size as f32 * crate::world::TILE_SIZE * 1.85,
                1.0,
            );
            (block.content.full_icon.as_ref().unwrap(), 0.0)
        }
        PayloadEffectContent::UnitType(reference) => {
            let unit = e.units.resolve_unit_type(reference);
            // Source: core/src/mindustry/type/UnitType.java, drawSoftShadow(x,y,rotation,alpha).
            let region = unit.region.as_ref().unwrap();
            let shadow = unit.soft_shadow_region.as_ref().unwrap();
            let size = region.width.max(region.height) * region.scale * unit.soft_shadow_scl;
            d.color = Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.4,
            };
            d.sprite(
                &shadow.name,
                e.x,
                e.y,
                size * 1.6,
                size * 1.6,
                e.rotation - 90.0,
            );
            d.color = Color::WHITE;
            (unit.full_icon.as_ref().unwrap(), e.rotation - 90.0)
        }
    };
    d.mix = Color {
        a: e.fin(),
        ..Pal::ACCENT
    };
    d.sprite(
        &region.name,
        position.x,
        position.y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}
fn drop_item(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let length = 20.0 * e.finpow();
    let size = 7.0 * e.fout();
    let item = if let Some(data) = e.data::<ItemEffectData>() {
        &e.world.items[data.item as usize]
    } else if let Some(crate::io::type_io::Object::Item(reference)) =
        e.data::<crate::io::type_io::Object>()
    {
        e.world.items.resolve(reference)
    } else {
        return;
    };
    let region = item
        .unlockable
        .full_icon
        .as_ref()
        .unwrap();
    d.sprite(
        &region.name,
        e.x + Angles::trnsx(e.rotation, length),
        e.y + Angles::trnsy(e.rotation, length),
        size,
        size,
        0.0,
    );
}
fn leg_destroy(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(data) = e
        .data
        .as_ref()
        .and_then(|data| data.downcast_ref::<LegDestroyData>())
    else {
        return;
    };
    let mut rand = Rand::new(e.id as i64);
    e.lifetime = rand.random(70.0, 130.0);
    let mut offset = Vec2::ZERO;
    offset.trns(
        rand.random_max(360.0),
        rand.random_max(data.region.width / 8.0) * e.finpow(),
    );
    d.color.a = e.foutpowdown();
    d.stroke = data.region.height * e.assets.draw_scale();
    textured_line(
        d,
        &data.region,
        data.a.x + offset.x,
        data.a.y + offset.y,
        data.b.get().x + offset.x,
        data.b.get().y + offset.y,
    );
}
fn debug_line(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    // Only render coordinates are materialized; the network's mutable Vec2[]
    // and its elements remain the same objects held by EffectState.data.
    let points: Vec<[f32; 2]> = if let Some(points) = e.data::<Vec<Vec2>>() {
        points.iter().map(|point| [point.x, point.y]).collect()
    } else if let Some(crate::io::type_io::Object::Vec2Array(points)) =
        e.data::<crate::io::type_io::Object>()
    {
        points.borrow().iter().map(|point| {
            let point = point.borrow();
            [point.x, point.y]
        }).collect()
    } else {
        return;
    };
    d.color = e.color;
    d.stroke = 2.0;
    if points.len() == 2 {
        crate::entities::effect::lines::line(
            d, points[0][0], points[0][1], points[1][0], points[1][1], true,
        );
    } else {
        d.push(crate::graphics::draw::Primitive::Polyline {
            points,
            stroke: d.stroke,
            closed: false,
        });
    }
    d.reset();
}
fn debug_rect(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(rect) = e.data::<Rect>() else {
        return;
    };
    d.color = e.color;
    d.stroke = 2.0;
    // Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java, rect.
    d.rect(rect.x, rect.y, rect.width, d.stroke);
    d.rect(rect.x, rect.y + rect.height, rect.width, -d.stroke);
    d.rect(rect.x + rect.width, rect.y, -d.stroke, rect.height);
    d.rect(rect.x, rect.y, d.stroke, rect.height);
    d.reset();
}
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java, line(TextureRegion,...,false).
fn textured_line(d: &mut DrawList, region: &TextureRegion, x: f32, y: f32, x2: f32, y2: f32) {
    let half = d.stroke / 2.0;
    let len = Vec2::new(x2 - x, y2 - y).len();
    let dx = (x2 - x) / len * half;
    let dy = (y2 - y) / len * half;
    d.textured_quad(
        &region.name,
        [
            [x - dy, y + dx],
            [x + dy, y - dx],
            [x2 + dy, y2 - dx],
            [x2 - dy, y2 + dx],
        ],
        [d.color; 4],
    );
}
