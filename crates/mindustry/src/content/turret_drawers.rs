// Source: core/src/mindustry/content/Blocks.java
// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
// Upstream: 19a0f40d44514f4802a8b79770456e7e32e34da0
use crate::{
    ContentId,
    arc::graphics::Color,
    content::{Blocks, Items},
    entities::part::*,
    graphics::{Layer, Pal},
    world::draw::*,
};

/// Source drawer definitions, independent of ammunition/runtime registration.
pub fn drawer(block: ContentId) -> Option<Drawer> {
    Some(match block {
        // Blocks.java:3937
        Blocks::FUSE => DrawTurret::default().into(),
        // Blocks.java:3977
        Blocks::RIPPLE => DrawTurret::default().into(),
        // Blocks.java:4228
        Blocks::FORESHADOW => DrawTurret::default().into(),
        // Blocks.java:4341
        Blocks::MELTDOWN => DrawTurret::default().into(),
        // Blocks.java:4378
        Blocks::BREACH => DrawTurret::new("reinforced-").into(),
        // Blocks.java:4580
        Blocks::SUBLIMATE => {
            let mut draw = DrawTurret::new("reinforced-");
            draw.parts.push({
                let mut part = RegionPart::new("-back");
                part.progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_rot = 40.0;
                part.x = 22.0 / 4.0;
                part.y = -1.0 / 4.0;
                part.move_y = 6.0 / 4.0;
                part.heat_color = Color::rgba8888(0xfa2859ff);
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-front");
                part.progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_rot = 40.0;
                part.x = 20.0 / 4.0;
                part.y = 17.0 / 4.0;
                part.move_x = 1.0;
                part.move_y = 1.0;
                part.heat_color = Color::rgba8888(0xfa2859ff);
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-nozzle");
                part.progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_x = 8.0 / 4.0;
                part.heat_color = Color::rgba8888(0xf03b0eff);
                let mut part: DrawPart = part.into();
                part
            });
            draw.into()
        }
        // Blocks.java:4666
        Blocks::TITAN => {
            let mut draw = DrawTurret::new("reinforced-");
            draw.parts.push({
                let mut part = RegionPart::new("-barrel");
                part.progress =
                    PartProgress::Recoil.curve_interp(crate::arc::math::Interp::POW2_IN);
                part.move_y = -5.0 * 4.0 / 3.0;
                part.heat_color = Color::rgba8888(0xf03b0eff);
                part.mirror = false;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-side");
                part.heat_progress = PartProgress::Warmup;
                part.progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_x = 2.0 * 4.0 / 3.0;
                part.move_y = -0.5;
                part.move_rot = -40.0;
                part.heat_color = Color::RED;
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.into()
        }
        // Blocks.java:5057
        Blocks::AFFLICT => {
            let mut draw = DrawTurret::new("reinforced-");
            draw.parts.push({
                let mut part = RegionPart::new("-blade");
                part.progress = PartProgress::Recoil;
                part.heat_color = Color::rgba8888(0xff6214ff);
                part.mirror = true;
                part.move_x = 2.0;
                part.move_y = -1.0;
                part.move_rot = -7.0;
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-blade-glow");
                part.progress = PartProgress::Recoil;
                part.heat_progress = PartProgress::Warmup;
                part.heat_color = Color::rgba8888(0xff6214ff);
                part.draw_region = false;
                part.mirror = true;
                part.move_x = 2.0;
                part.move_y = -1.0;
                part.move_rot = -7.0;
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.into()
        }
        // Blocks.java:5180
        Blocks::LUSTRE => {
            let mut draw = DrawTurret::new("reinforced-");
            draw.parts.push({
                let mut part = RegionPart::new("-blade");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Warmup;
                part.heat_color = Color::rgba8888(0xff6214ff);
                part.mirror = true;
                part.move_x = 2.0;
                part.move_rot = -7.0;
                part.moves
                    .push(PartMove::new(PartProgress::Warmup, 0.0, -2.0, 3.0));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-inner");
                part.heat_progress = PartProgress::Warmup.blend(
                    PartProgress::Constant(0.0)
                        .absin(2.0, 1.0)
                        .mul_progress(PartProgress::Warmup),
                    0.2,
                );
                part.progress = PartProgress::Warmup;
                part.heat_color = Color::rgba8888(0xff6214ff);
                part.mirror = true;
                part.move_x = 2.0;
                part.move_y = -8.0;
                let mut part: DrawPart = part.into();
                part.under = false;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-mid");
                part.heat_progress = PartProgress::Warmup.blend(
                    PartProgress::Constant(0.0)
                        .absin(2.0, 1.0)
                        .mul_progress(PartProgress::Warmup),
                    0.2,
                );
                part.progress = PartProgress::Warmup;
                part.heat_color = Color::rgba8888(0xff6214ff);
                part.move_y = -8.0;
                part.mirror = false;
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.into()
        }
        // Blocks.java:5245
        Blocks::SCATHE => {
            let mut draw = DrawTurret::new("reinforced-");
            draw.parts.push({
                let mut part = RegionPart::new("-blade");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Warmup;
                part.heat_color = Color::RED;
                part.move_rot = -22.0;
                part.move_x = 0.0;
                part.move_y = -5.0;
                part.mirror = true;
                part.children.push({
                    let mut part = RegionPart::new("-side");
                    part.progress = PartProgress::Warmup.delay(0.6);
                    part.heat_progress = PartProgress::Recoil;
                    part.heat_color = Color::RED;
                    part.mirror = true;
                    part.move_y = -4.0;
                    part.move_x = 1.0;
                    part.moves
                        .push(PartMove::new(PartProgress::Recoil, 1.0, 6.0, -40.0));
                    let mut part: DrawPart = part.into();
                    part.under = false;
                    part
                });
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-mid");
                part.progress = PartProgress::Recoil;
                part.heat_progress = PartProgress::Warmup.add(-0.2).add_progress(
                    PartProgress::Constant(0.0)
                        .sin(0.0, 9.0, 0.2)
                        .mul_progress(PartProgress::Warmup),
                );
                part.mirror = false;
                part.move_y = -5.0;
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-missile");
                part.progress =
                    PartProgress::Reload.curve_interp(crate::arc::math::Interp::POW2_IN);
                part.color_to = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                part.color = Some(Color::WHITE);
                part.mix_color_to = Some(Pal::ACCENT);
                part.mix_color = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                part.outline = false;
                part.layer_offset = -0.01;
                part.moves
                    .push(PartMove::new(PartProgress::Warmup.inv(), 0.0, -4.0, 0.0));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.ammo_parts.insert(
                crate::ctype::ContentValue::Other(crate::ctype::ContentKey {
                    content_type: crate::ctype::ContentType::Item,
                    id: Items::CARBIDE,
                }),
                vec![{
                    let mut part = RegionPart::new("-missile");
                    part.progress =
                        PartProgress::Reload.curve_interp(crate::arc::math::Interp::POW2_IN);
                    part.color_to = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                    part.color = Some(Color::WHITE);
                    part.mix_color_to = Some(Pal::ACCENT);
                    part.mix_color = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                    part.outline = false;
                    part.layer_offset = -0.01;
                    part.moves
                        .push(PartMove::new(PartProgress::Warmup.inv(), 0.0, -4.0, 0.0));
                    let mut part: DrawPart = part.into();
                    part.under = true;
                    part
                }],
            );
            draw.ammo_parts.insert(
                crate::ctype::ContentValue::Other(crate::ctype::ContentKey {
                    content_type: crate::ctype::ContentType::Item,
                    id: Items::PHASE_FABRIC,
                }),
                vec![{
                    let mut part = RegionPart::new("-missile-phase");
                    part.progress =
                        PartProgress::Reload.curve_interp(crate::arc::math::Interp::POW2_IN);
                    part.color_to = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                    part.color = Some(Color::WHITE);
                    part.mix_color_to = Some(Pal::ACCENT);
                    part.mix_color = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                    part.outline = false;
                    part.layer_offset = -0.01;
                    part.moves
                        .push(PartMove::new(PartProgress::Warmup.inv(), 0.0, -4.0, 0.0));
                    let mut part: DrawPart = part.into();
                    part.under = true;
                    part
                }],
            );
            draw.ammo_parts.insert(
                crate::ctype::ContentValue::Other(crate::ctype::ContentKey {
                    content_type: crate::ctype::ContentType::Item,
                    id: Items::SURGE_ALLOY,
                }),
                vec![{
                    let mut part = RegionPart::new("-missile-surge");
                    part.progress =
                        PartProgress::Reload.curve_interp(crate::arc::math::Interp::POW2_IN);
                    part.color_to = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                    part.color = Some(Color::WHITE);
                    part.mix_color_to = Some(Pal::ACCENT);
                    part.mix_color = Some(Color::new(1.0, 1.0, 1.0, 0.0));
                    part.outline = false;
                    part.layer_offset = -0.01;
                    part.moves
                        .push(PartMove::new(PartProgress::Warmup.inv(), 0.0, -4.0, 0.0));
                    let mut part: DrawPart = part.into();
                    part.under = true;
                    part
                }],
            );
            draw.into()
        }
        // Blocks.java:5689
        Blocks::SMITE => {
            let mut draw = DrawTurret::new("reinforced-");
            draw.parts.push({
                let mut part = RegionPart::new("-mid");
                part.heat_progress = PartProgress::Heat.blend(PartProgress::Warmup, 0.5);
                part.mirror = false;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-blade");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_x = 5.5;
                part.moves
                    .push(PartMove::new(PartProgress::Recoil, 0.0, -3.0, 0.0));
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-front");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Recoil;
                part.mirror = true;
                part.move_y = 4.0;
                part.move_x = 6.5;
                part.moves
                    .push(PartMove::new(PartProgress::Recoil, 0.0, -5.5, 0.0));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-back");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_x = 5.5;
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup.delay(0.2);
                part.color = Some(Pal::ACCENT);
                part.circle = true;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 2.0;
                part.radius = 10.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                part.rotate_speed = 1.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup.delay(0.2);
                part.color = Some(Pal::ACCENT);
                part.circle = true;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 1.6;
                part.radius = 4.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                part.rotate_speed = 1.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup.delay(0.5);
                part.color = Some(Pal::ACCENT);
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                part.halo_rotation = 90.0;
                part.shapes = 2;
                part.tri_length = 0.0;
                part.tri_length_to = 20.0;
                part.halo_radius = 16.0;
                part.tri = true;
                part.radius = 4.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup.delay(0.5);
                part.color = Some(Pal::ACCENT);
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                part.halo_rotation = 90.0;
                part.shapes = 2;
                part.tri_length = 0.0;
                part.tri_length_to = 5.0;
                part.halo_radius = 16.0;
                part.tri = true;
                part.radius = 4.0;
                part.shape_rotation = 180.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup.delay(0.5);
                part.color = Some(Pal::ACCENT);
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                part.halo_rotate_speed = -1.0;
                part.shapes = 4;
                part.tri_length = 0.0;
                part.tri_length_to = 5.0;
                part.halo_rotation = 45.0;
                part.halo_radius = 16.0;
                part.tri = true;
                part.radius = 8.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup.delay(0.5);
                part.color = Some(Pal::ACCENT);
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                part.halo_rotate_speed = -1.0;
                part.shapes = 4;
                part.shape_rotation = 180.0;
                part.tri_length = 0.0;
                part.tri_length_to = 2.0;
                part.halo_rotation = 45.0;
                part.halo_radius = 16.0;
                part.tri = true;
                part.radius = 8.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup.delay(0.5);
                part.color = Some(Pal::ACCENT);
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                part.halo_rotate_speed = 1.0;
                part.shapes = 4;
                part.tri_length = 0.0;
                part.tri_length_to = 3.0;
                part.halo_rotation = 45.0;
                part.halo_radius = 10.0;
                part.tri = true;
                part.radius = 6.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-blade-bar");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.outline = false;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.y = 44.0 / 4.0 - 0.0 * 38.0 / 4.0;
                part.move_x = 2.0;
                part.color = Some(Pal::ACCENT);
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-blade-bar");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.outline = false;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.y = 44.0 / 4.0 - 1.0 * 38.0 / 4.0;
                part.move_x = 2.0;
                part.color = Some(Pal::ACCENT);
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-blade-bar");
                part.progress = PartProgress::Warmup;
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.outline = false;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.y = 44.0 / 4.0 - 2.0 * 38.0 / 4.0;
                part.move_x = 2.0;
                part.color = Some(Pal::ACCENT);
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-spine");
                part.progress = PartProgress::Warmup.delay(0.0 / 5.0);
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.move_y = -22.0 / 4.0 - 0.0 * 3.0;
                part.move_x = 52.0 / 4.0 - 0.0 * 1.0 + 2.0;
                part.move_rot = -0.0 * 30.0;
                part.color = Some(Pal::ACCENT);
                part.moves.push(PartMove::new(
                    PartProgress::Recoil.delay(0.0 / 5.0),
                    0.0,
                    0.0,
                    35.0,
                ));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-spine");
                part.progress = PartProgress::Warmup.delay(1.0 / 5.0);
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.move_y = -22.0 / 4.0 - 1.0 * 3.0;
                part.move_x = 52.0 / 4.0 - 1.0 * 1.0 + 2.0;
                part.move_rot = -1.0 * 30.0;
                part.color = Some(Pal::ACCENT);
                part.moves.push(PartMove::new(
                    PartProgress::Recoil.delay(1.0 / 5.0),
                    0.0,
                    0.0,
                    35.0,
                ));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-spine");
                part.progress = PartProgress::Warmup.delay(2.0 / 5.0);
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.move_y = -22.0 / 4.0 - 2.0 * 3.0;
                part.move_x = 52.0 / 4.0 - 2.0 * 1.0 + 2.0;
                part.move_rot = -2.0 * 30.0;
                part.color = Some(Pal::ACCENT);
                part.moves.push(PartMove::new(
                    PartProgress::Recoil.delay(2.0 / 5.0),
                    0.0,
                    0.0,
                    35.0,
                ));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-spine");
                part.progress = PartProgress::Warmup.delay(3.0 / 5.0);
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.move_y = -22.0 / 4.0 - 3.0 * 3.0;
                part.move_x = 52.0 / 4.0 - 3.0 * 1.0 + 2.0;
                part.move_rot = -3.0 * 30.0;
                part.color = Some(Pal::ACCENT);
                part.moves.push(PartMove::new(
                    PartProgress::Recoil.delay(3.0 / 5.0),
                    0.0,
                    0.0,
                    35.0,
                ));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.into()
        }
        // Blocks.java:5959
        Blocks::MALIGN => {
            let mut draw = DrawTurret::new("reinforced-");
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup.delay(0.9);
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.circle = true;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 1.6;
                part.radius = 11.0;
                part.layer = Layer::EFFECT;
                part.y = 25.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup.delay(0.9);
                part.rotate_speed = -3.5;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.sides = 4;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 1.6;
                part.radius = 11.0 - 1.0;
                part.layer = Layer::EFFECT;
                part.y = 25.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup.delay(0.9);
                part.rotate_speed = -3.5;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.sides = 4;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 1.6;
                part.radius = 11.0 - 1.0;
                part.layer = Layer::EFFECT;
                part.y = 25.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup.delay(0.9);
                part.rotate_speed = -3.5 / 2.0;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.sides = 4;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 2.0;
                part.radius = 3.0;
                part.layer = Layer::EFFECT;
                part.y = 25.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup.delay(0.9);
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.tri = true;
                part.shapes = 3;
                part.tri_length = 0.0;
                part.tri_length_to = 5.0;
                part.radius = 6.0;
                part.halo_radius = 11.0;
                part.halo_rotate_speed = 1.5 / 2.0;
                part.shape_rotation = 180.0;
                part.halo_rotation = 180.0;
                part.layer = Layer::EFFECT;
                part.y = 25.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-mouth");
                part.heat_color = Color::PURPLE;
                part.heat_progress = PartProgress::Warmup;
                part.move_y = -8.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-end");
                part.move_y = 0.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-front");
                part.heat_color = Color::PURPLE;
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_rot = 33.0;
                part.move_y = -4.0;
                part.move_x = 10.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-back");
                part.heat_color = Color::PURPLE;
                part.heat_progress = PartProgress::Warmup;
                part.mirror = true;
                part.move_rot = 10.0;
                part.move_x = 2.0;
                part.move_y = 5.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-mid");
                part.heat_color = Color::PURPLE;
                part.heat_progress = PartProgress::Recoil;
                part.move_y = -9.5;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.circle = true;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 2.0;
                part.radius = 10.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = ShapePart::default();
                part.progress = PartProgress::Warmup;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.sides = 3;
                part.rotation = 90.0;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 2.0;
                part.radius = 4.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.sides = 3;
                part.shapes = 3;
                part.hollow = true;
                part.stroke = 0.0;
                part.stroke_to = 2.0;
                part.radius = 3.0;
                part.halo_radius = 10.0 + part.radius / 2.0;
                part.halo_rotate_speed = 1.5;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.tri = true;
                part.shapes = 3;
                part.tri_length = 0.0;
                part.tri_length_to = 10.0;
                part.radius = 6.0;
                part.halo_radius = 16.0;
                part.halo_rotation = 180.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.tri = true;
                part.shapes = 3;
                part.tri_length = 0.0;
                part.tri_length_to = 3.0;
                part.radius = 6.0;
                part.halo_radius = 16.0;
                part.shape_rotation = 180.0;
                part.halo_rotation = 180.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.sides = 3;
                part.tri = true;
                part.shapes = 3;
                part.tri_length = 0.0;
                part.tri_length_to = 10.0;
                part.shape_rotation = 180.0;
                part.radius = 6.0;
                part.halo_radius = 16.0;
                part.halo_rotate_speed = -1.5;
                part.halo_rotation = 180.0 / 3.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = HaloPart::default();
                part.progress = PartProgress::Warmup;
                part.color = Some(Color::rgba8888(0xd370d3ff));
                part.sides = 3;
                part.tri = true;
                part.shapes = 3;
                part.tri_length = 0.0;
                part.tri_length_to = 4.0;
                part.radius = 6.0;
                part.halo_radius = 16.0;
                part.halo_rotate_speed = -1.5;
                part.halo_rotation = 180.0 / 3.0;
                part.layer = Layer::EFFECT;
                part.y = -15.0;
                let mut part: DrawPart = part.into();
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-spine");
                part.outline = false;
                part.progress = PartProgress::Warmup.delay(1.0 / 5.0);
                part.heat_progress = PartProgress::Warmup.add_progress(
                    PartProgress::Constant(0.0)
                        .absin(3.0, 0.2)
                        .add(-0.2)
                        .mul_progress(PartProgress::Warmup),
                );
                part.mirror = true;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.move_y = 9.0;
                part.move_x = 1.0 + 1.0 * 4.0;
                part.move_rot = 1.0 * 60.0 - 130.0;
                part.color = Some(Color::rgba8888(0xbb68c3ff));
                part.heat_color = {
                    let mut color = {
                        let mut color = Color::PURPLE;
                        color.add_rgba(0.1, 0.1, 0.1, 0.0);
                        color
                    };
                    color.mul(1.2);
                    color
                };
                part.moves.push(PartMove::new(
                    PartProgress::Recoil.delay(1.0 / 5.0),
                    1.0,
                    0.0,
                    3.0,
                ));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-spine");
                part.outline = false;
                part.progress = PartProgress::Warmup.delay(2.0 / 5.0);
                part.heat_progress = PartProgress::Warmup.add_progress(
                    PartProgress::Constant(0.0)
                        .absin(3.0, 0.2)
                        .add(-0.2)
                        .mul_progress(PartProgress::Warmup),
                );
                part.mirror = true;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.move_y = 9.0;
                part.move_x = 1.0 + 2.0 * 4.0;
                part.move_rot = 2.0 * 60.0 - 130.0;
                part.color = Some(Color::rgba8888(0xbb68c3ff));
                part.heat_color = {
                    let mut color = {
                        let mut color = Color::PURPLE;
                        color.add_rgba(0.1, 0.1, 0.1, 0.0);
                        color
                    };
                    color.mul(1.2);
                    color
                };
                part.moves.push(PartMove::new(
                    PartProgress::Recoil.delay(2.0 / 5.0),
                    1.0,
                    0.0,
                    3.0,
                ));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.parts.push({
                let mut part = RegionPart::new("-spine");
                part.outline = false;
                part.progress = PartProgress::Warmup.delay(3.0 / 5.0);
                part.heat_progress = PartProgress::Warmup.add_progress(
                    PartProgress::Constant(0.0)
                        .absin(3.0, 0.2)
                        .add(-0.2)
                        .mul_progress(PartProgress::Warmup),
                );
                part.mirror = true;
                part.layer_offset = -0.3;
                part.turret_heat_layer = Layer::TURRET - 0.2;
                part.move_y = 9.0;
                part.move_x = 1.0 + 3.0 * 4.0;
                part.move_rot = 3.0 * 60.0 - 130.0;
                part.color = Some(Color::rgba8888(0xbb68c3ff));
                part.heat_color = {
                    let mut color = {
                        let mut color = Color::PURPLE;
                        color.add_rgba(0.1, 0.1, 0.1, 0.0);
                        color
                    };
                    color.mul(1.2);
                    color
                };
                part.moves.push(PartMove::new(
                    PartProgress::Recoil.delay(3.0 / 5.0),
                    1.0,
                    0.0,
                    3.0,
                ));
                let mut part: DrawPart = part.into();
                part.under = true;
                part
            });
            draw.into()
        }
        _ => return None,
    })
}
