// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{entities::effect::BlockEffectData, graphics::Layer, world::TILE_SIZE};


/// Both local BlockEffectData and TypeIO's network Object refer to the same Block.
fn block_data<'a>(e: &'a EffectContainer<'_>) -> Option<&'a crate::ctype::ContentRef> {
    if let Some(data) = e.data::<BlockEffectData>() {
        return Some(&data.block);
    }
    match e.data::<crate::io::type_io::Object>() {
        Some(crate::io::type_io::Object::Block(block)) => Some(block),
        _ => None,
    }
}

pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, EffectRenderer); 16] = [
        (1, "blockCrash", 90.0, block_crash),
        (15, "coreBuildBlock", 80.0, core_build_block),
        (20, "upgradeCore", 120.0, upgrade_core),
        (21, "upgradeCoreBloom", 80.0, upgrade_core_bloom),
        (22, "placeBlock", 16.0, place_block),
        (23, "coreLaunchConstruct", 35.0, core_launch_construct),
        (24, "tapBlock", 12.0, tap_block),
        (25, "breakBlock", 12.0, break_block),
        (115, "forceShrink", 20.0, force_shrink),
        (250, "healWaveMend", 40.0, heal_wave_mend),
        (251, "overdriveWave", 50.0, overdrive_wave),
        (252, "healBlock", 20.0, heal_block),
        (253, "healBlockFull", 20.0, heal_block_full),
        (254, "rotateBlock", 30.0, rotate_block),
        (255, "lightBlock", 60.0, light_block),
        (256, "overdriveBlockFull", 60.0, overdrive_block_full),
    ];
    for (id, name, lifetime, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, 50.0, renderer);
        if id == 15 || id == 20 {
            effect.layer = Layer::TURRET - 5.0;
        }
        if id == 115 {
            effect.layer = Layer::SHIELDS;
        }
        system.register_at(id, effect);
    }
}

fn block_crash(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(block) = block_data(e) else {
        return;
    };
    let block = e.world.resolve_block(block);
    let region = block.content.full_icon.as_ref().unwrap();
    d.color.a = e.fin() + 0.5;
    let offset = Mathf::lerp(0.0, 180.0, e.fout());
    d.color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.44,
    };
    d.sprite(
        &region.name,
        e.x - offset * 4.0,
        e.y,
        block.size as f32 * 8.0,
        block.size as f32 * 8.0,
        0.0,
    );
    d.color = Color::WHITE;
    d.sprite(
        &region.name,
        e.x + offset,
        e.y + offset * 5.0,
        block.size as f32 * 8.0,
        block.size as f32 * 8.0,
        0.0,
    );
}

fn core_build_block(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let Some(block) = block_data(e) else {
        return;
    };
    let region = e
        .world
        .resolve_block(block)
        .content
        .full_icon
        .as_ref()
        .unwrap();
    d.mix = Color {
        a: 1.0,
        ..Pal::ACCENT
    };
    d.color.a = e.fout();
    d.sprite(
        &region.name,
        e.x,
        e.y,
        region.width * region.scale,
        region.height * region.scale,
        0.0,
    );
}

fn upgrade_core(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(block) = block_data(e) else {
        return;
    };
    let region = e
        .world
        .resolve_block(block)
        .content
        .full_icon
        .as_ref()
        .unwrap();
    d.mix = Color {
        a: 1.0,
        ..lerp(Color::WHITE, Pal::ACCENT, e.fin())
    };
    d.color.a = e.fout();
    d.sprite(
        &region.name,
        e.x,
        e.y,
        region.width * region.scale,
        region.height * region.scale,
        0.0,
    );
}

fn upgrade_core_bloom(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::ACCENT;
    d.stroke = 4.0 * e.fout();
    outline_square(d, e.x, e.y, TILE_SIZE / 2.0 * e.rotation + 2.0);
}

fn place_block(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::ACCENT;
    d.stroke = 3.0 - e.fin() * 2.0;
    outline_square(d, e.x, e.y, TILE_SIZE / 2.0 * e.rotation + e.fin() * 3.0);
}

fn core_launch_construct(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::ACCENT;
    d.stroke = 4.0 - e.fin() * 3.0;
    outline_square(
        d,
        e.x,
        e.y,
        TILE_SIZE / 2.0 * e.rotation * 1.2 + e.fin() * 5.0,
    );
    Angles::rand_len_vectors(
        e.id as i64,
        5 + (e.rotation * 5.0) as i32,
        e.rotation * 3.0 + (TILE_SIZE * e.rotation) * e.finpow() * 1.5,
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                1.0 + e.fout() * (4.0 + e.rotation),
            );
        },
    );
}

fn tap_block(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::ACCENT;
    d.stroke = 3.0 - e.fin() * 2.0;
    ring(d, e.x, e.y, 4.0 + (TILE_SIZE / 1.5 * e.rotation) * e.fin());
}

fn break_block(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::REMOVE;
    d.stroke = 3.0 - e.fin() * 2.0;
    outline_square(d, e.x, e.y, TILE_SIZE / 2.0 * e.rotation + e.fin() * 3.0);
    Angles::rand_len_vectors(
        e.id as i64,
        3 + (e.rotation * 3.0) as i32,
        e.rotation * 2.0 + (TILE_SIZE * e.rotation) * e.finpow(),
        |x, y| {
            square(
                d,
                e.x + x,
                e.y + y,
                1.0 + e.fout() * (3.0 + e.rotation),
                0.0,
            );
        },
    );
}

fn heal_wave_mend(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, e.finpow() * e.rotation);
}

fn overdrive_wave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout();
    ring(d, e.x, e.y, e.finpow() * e.rotation);
}

fn heal_block(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    d.stroke = 2.0 * e.fout() + 0.5;
    outline_square(
        d,
        e.x,
        e.y,
        1.0 + (e.fin() * e.rotation * TILE_SIZE / 2.0 - 1.0),
    );
}

fn heal_block_full(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(block) = block_data(e) else {
        return;
    };
    let region = e
        .world
        .resolve_block(block)
        .content
        .full_icon
        .as_ref()
        .unwrap();
    d.mix = Color { a: 1.0, ..e.color };
    d.color.a = e.fout();
    d.sprite(
        &region.name,
        e.x,
        e.y,
        region.width * region.scale,
        region.height * region.scale,
        0.0,
    );
}

fn rotate_block(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: e.fout(),
        ..Pal::ACCENT
    };
    square(d, e.x, e.y, e.rotation * TILE_SIZE / 2.0, 0.0);
}

fn light_block(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: e.fout(),
        ..e.color
    };
    square(d, e.x, e.y, e.rotation * TILE_SIZE / 2.0, 0.0);
}

fn overdrive_block_full(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color {
        a: e.fslope() * 0.4,
        ..e.color
    };
    square(d, e.x, e.y, e.rotation * TILE_SIZE, 0.0);
}

fn force_shrink(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: e.fout(),
        ..e.color
    };
    let radius = e.rotation * e.fout();
    if e.animate_shields {
        fill_hexagon(d, e.x, e.y, radius);
    } else {
        d.stroke = 1.5;
        d.color.a = 0.09;
        fill_hexagon(d, e.x, e.y, radius);
        d.color.a = 1.0;
        outline_poly(d, e.x, e.y, 6, radius, 0.0);
    }
}

// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java, poly with six sides.
fn fill_hexagon(d: &mut DrawList, x: f32, y: f32, radius: f32) {
    for i in (0..5).step_by(2) {
        d.quad([
            [x, y],
            [
                x + Angles::trnsx(60.0 * i as f32, radius),
                y + Angles::trnsy(60.0 * i as f32, radius),
            ],
            [
                x + Angles::trnsx(60.0 * (i + 1) as f32, radius),
                y + Angles::trnsy(60.0 * (i + 1) as f32, radius),
            ],
            [
                x + Angles::trnsx(60.0 * (i + 2) as f32, radius),
                y + Angles::trnsy(60.0 * (i + 2) as f32, radius),
            ],
        ]);
    }
}

// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java, square/rect.
pub(super) fn outline_square(d: &mut DrawList, x: f32, y: f32, radius: f32) {
    let stroke = d.stroke;
    let x = x - radius;
    let y = y - radius;
    let size = radius * 2.0;
    d.rect(x, y, size, stroke);
    d.rect(x, y + size, size, -stroke);
    d.rect(x + size, y, -stroke, size);
    d.rect(x, y, stroke, size);
}
