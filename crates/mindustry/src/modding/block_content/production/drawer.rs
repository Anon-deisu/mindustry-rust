// Source: core/src/mindustry/mod/ContentParser.java (DrawBlock.class)
// Source: core/src/mindustry/world/draw/*.java
use super::super::{
    draw_part::{read_ammo_parts, read_blending, read_parts},
    resolve_nested,
};
use crate::{
    arc::math::Interp,
    content::ContentRegistry,
    ctype::ContentType,
    io::json_reader::Jval,
    modding::{
        block_content_fields::assign_declared,
        patch_fields::{Field, string},
    },
    world::draw::{DrawBlockParts, DrawInterp, DrawPlasma, DrawTurret, Drawer, DrawerKind},
};

pub(crate) fn read_drawer(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<Drawer, String> {
    let (class, fields): (_, &[(String, Jval)]) = match value {
        Jval::String(name) => {
            let class = resolve_nested(name, "", warnings, registry);
            if class.is_empty() {
                return Err(format!("Type not found: {name}"));
            }
            (class, &[])
        }
        Jval::Array(values) => return Ok(Drawer::multi(read_array(values, registry, warnings)?)),
        Jval::Object(fields) => {
            let name = match child(value, "type") {
                Some(value @ (Jval::String(_) | Jval::Number(_) | Jval::Bool(_))) => string(value)?,
                _ => String::new(),
            };
            (
                resolve_nested(&name, "DrawDefault", warnings, registry),
                fields,
            )
        }
        _ => return Err("DrawBlock requires a class name, an object or an array".into()),
    };
    let mut drawer = construct(class)?;
    for (name, value) in fields {
        if name.eq_ignore_ascii_case("type") || name.eq_ignore_ascii_case("research") {
            continue;
        }
        match (&mut drawer.kind, name.as_str()) {
            (_, "iconOverride") => {
                drawer.icon_override = match value {
                    Jval::Null => None,
                    Jval::Array(values) => {
                        Some(values.iter().map(string).collect::<Result<_, _>>()?)
                    }
                    _ => return Err("DrawBlock.iconOverride requires an array of suffixes".into()),
                };
            }
            (DrawerKind::Multi(multi), "drawers") => {
                let Jval::Array(values) = value else {
                    return Err("DrawMulti.drawers requires an array".into());
                };
                multi.drawers = read_array(values, registry, warnings)?;
            }
            (DrawerKind::BlockParts(DrawBlockParts { parts }), "parts")
            | (DrawerKind::Turret(DrawTurret { parts, .. }), "parts") => {
                let read = read_parts(value, registry, warnings)?;
                if child(value, "add").is_some() {
                    parts.extend(read);
                } else {
                    *parts = read;
                }
            }
            (DrawerKind::Turret(turret), "ammoParts") => {
                let read = read_ammo_parts(value, registry, warnings)?;
                if matches!(child(value, "add"), Some(Jval::Bool(true))) {
                    turret.ammo_parts.extend(read);
                } else {
                    turret.ammo_parts = read;
                }
            }
            (DrawerKind::ArcSmelt(draw), "blending") => draw.blending = read_blending(value)?,
            (DrawerKind::GlowRegion(draw), "blending") => draw.blending = read_blending(value)?,
            (DrawerKind::Particles(draw), "blending") => draw.blending = read_blending(value)?,
            (DrawerKind::Circles(draw), "strokeInterp") => {
                draw.stroke_interp = interp(value, registry)?
            }
            (DrawerKind::CrucibleFlame(draw), "particleInterp") => {
                draw.particle_interp = interp(value, registry)?
            }
            (DrawerKind::Particles(draw), "particleInterp") => {
                draw.particle_interp = interp(value, registry)?
            }
            (DrawerKind::Particles(draw), "particleSizeInterp") => {
                draw.particle_size_interp = interp(value, registry)?
            }
            (DrawerKind::SoftParticles(draw), "particleInterp") => {
                draw.particle_interp = interp(value, registry)?
            }
            (kind, name) => match field(kind, name)? {
                Some(field) => assign_declared(field, value, registry, warnings)?,
                None => warnings.push(format!("Unknown field '{name}' for class '{class}'")),
            },
        }
    }
    // ContentParser checks nested objects after each readValue, before load().
    // Unlike DrawTurret.liquidDraw these two Liquid fields lack @Nullable.
    match &drawer.kind {
        DrawerKind::LiquidRegion(region) if region.draw_liquid.is_none() => {
            Err(missing_liquid(class))
        }
        DrawerKind::LiquidTile(tile) if tile.draw_liquid.is_none() => Err(missing_liquid(class)),
        _ => Ok(drawer),
    }
}

fn missing_liquid(class: &str) -> String {
    format!("'drawLiquid' in {class} is missing! {class}.drawLiquid cannot be null.")
}

fn child<'a>(value: &'a Jval, name: &str) -> Option<&'a Jval> {
    let Jval::Object(fields) = value else {
        return None;
    };
    fields
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

fn read_array(
    values: &[Jval],
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<Vec<Drawer>, String> {
    values
        .iter()
        .map(|value| read_drawer(value, registry, warnings))
        .collect()
}

fn interp(value: &Jval, registry: &ContentRegistry) -> Result<DrawInterp, String> {
    let mut interp = Interp::LINEAR;
    Field::InterpValue(&mut interp).assign(value, registry)?;
    Ok(DrawInterp::Arc(interp))
}

// Keep class construction and its concrete field table together. Bracketed
// names are actual TextureRegion fields populated by load(), not JSON options.
macro_rules! drawers {
    ($(
        $kind:ident {
            $($name:literal => $ty:ident($member:ident $(, $content:expr)?),)*
        } $( [ $($region:literal),+ ] )?
    )*) => {
        fn construct(class: &str) -> Result<Drawer, String> {
            Ok(Drawer::new(match class {
                $(concat!("Draw", stringify!($kind)) => DrawerKind::$kind(Default::default()),)*
                _ => return Err(format!("'{class}' is not a DrawBlock")),
            }))
        }

        pub(in crate::modding) fn field<'a>(kind: &'a mut DrawerKind, name: &str) -> Result<Option<Field<'a>>, String> {
            Ok(Some(match (kind, name) {
                $($(
                    (DrawerKind::$kind(draw), $name) => Field::$ty(&mut draw.$member $(, $content)?),
                )*)*
                $($(
                    (DrawerKind::$kind(_), $($region)|+) => return Err(format!(
                        "Draw{}.{name} is populated by the atlas loader", stringify!($kind)
                    )),
                )?)*
                (DrawerKind::Flame(flame) | DrawerKind::Plasma(DrawPlasma { flame, .. }), _) => match name {
                    "flameColor" => Field::Color(&mut flame.flame_color),
                    "lightRadius" => Field::F32(&mut flame.light_radius),
                    "lightAlpha" => Field::F32(&mut flame.light_alpha),
                    "lightSinScl" => Field::F32(&mut flame.light_sin_scl),
                    "lightSinMag" => Field::F32(&mut flame.light_sin_mag),
                    "flameRadius" => Field::F32(&mut flame.flame_radius),
                    "flameRadiusIn" => Field::F32(&mut flame.flame_radius_in),
                    "flameRadiusScl" => Field::F32(&mut flame.flame_radius_scl),
                    "flameRadiusMag" => Field::F32(&mut flame.flame_radius_mag),
                    "flameRadiusInMag" => Field::F32(&mut flame.flame_radius_in_mag),
                    "flameX" => Field::F32(&mut flame.flame_x),
                    "flameY" => Field::F32(&mut flame.flame_y),
                    _ => return Ok(None),
                },
                _ => return Ok(None),
            }))
        }
    };
}

drawers! {
    ArcSmelt {
        "flameColor" => Color(flame_color), "midColor" => Color(mid_color),
        "flameRad" => F32(flame_rad), "circleSpace" => F32(circle_space),
        "flameRadiusScl" => F32(flame_radius_scl), "flameRadiusMag" => F32(flame_radius_mag),
        "circleStroke" => F32(circle_stroke), "x" => F32(x), "y" => F32(y), "alpha" => F32(alpha),
        "particles" => I32(particles), "particleLife" => F32(particle_life),
        "particleRad" => F32(particle_rad), "particleStroke" => F32(particle_stroke),
        "particleLen" => F32(particle_len), "drawCenter" => Bool(draw_center),
    }
    Block {}
    BlockParts {} ["preview"]
    BlurSpin {
        "suffix" => Text(suffix), "rotateSpeed" => F32(rotate_speed), "x" => F32(x),
        "y" => F32(y), "blurThresh" => F32(blur_thresh),
    } ["region", "blurRegion"]
    Bubbles {
        "color" => Color(color), "amount" => I32(amount), "sides" => I32(sides),
        "strokeMin" => F32(stroke_min), "spread" => F32(spread), "timeScl" => F32(time_scl),
        "recurrence" => F32(recurrence), "radius" => F32(radius), "fill" => Bool(fill),
    }
    Cells {
        "color" => Color(color), "particleColorFrom" => Color(particle_color_from),
        "particleColorTo" => Color(particle_color_to), "particles" => I32(particles),
        "range" => F32(range), "recurrence" => F32(recurrence), "radius" => F32(radius),
        "lifetime" => F32(lifetime),
    } ["middle"]
    Circles {
        "color" => Color(color), "amount" => I32(amount), "sides" => I32(sides),
        "strokeMin" => F32(stroke_min), "strokeMax" => F32(stroke_max),
        "timeScl" => F32(time_scl), "radius" => F32(radius), "radiusOffset" => F32(radius_offset),
        "x" => F32(x), "y" => F32(y),
    }
    CrucibleFlame {
        "flameColor" => Color(flame_color), "midColor" => Color(mid_color),
        "flameRad" => F32(flame_rad), "circleSpace" => F32(circle_space),
        "flameRadiusScl" => F32(flame_radius_scl), "flameRadiusMag" => F32(flame_radius_mag),
        "circleStroke" => F32(circle_stroke), "x" => F32(x), "y" => F32(y), "alpha" => F32(alpha),
        "particles" => I32(particles), "particleLife" => F32(particle_life),
        "particleRad" => F32(particle_rad), "particleSize" => F32(particle_size),
        "fadeMargin" => F32(fade_margin), "rotateScl" => F32(rotate_scl),
    }
    Cultivator {
        "plantColor" => Color(plant_color), "plantColorLight" => Color(plant_color_light),
        "bottomColor" => Color(bottom_color), "bubbles" => I32(bubbles), "sides" => I32(sides),
        "strokeMin" => F32(stroke_min), "spread" => F32(spread), "timeScl" => F32(time_scl),
        "recurrence" => F32(recurrence), "radius" => F32(radius), "x" => F32(x), "y" => F32(y),
    } ["middle"]
    Default {}
    Fade {
        "suffix" => Text(suffix), "alpha" => F32(alpha), "scale" => F32(scale), "x" => F32(x),
        "y" => F32(y),
    } ["region"]
    Flame {} ["top"]
    Frames {
        "frames" => I32(frames), "interval" => F32(interval), "sine" => Bool(sine),
    } ["regions"]
    GlowRegion {
        "suffix" => Text(suffix), "alpha" => F32(alpha), "glowScale" => F32(glow_scale),
        "glowIntensity" => F32(glow_intensity), "rotateSpeed" => F32(rotate_speed),
        "layer" => F32(layer), "rotate" => Bool(rotate), "color" => Color(color),
    } ["region"]
    HeatInput {
        "suffix" => Text(suffix), "heatColor" => Color(heat_color),
        "heatPulse" => F32(heat_pulse), "heatPulseScl" => F32(heat_pulse_scl),
    } ["heat"]
    HeatOutput {
        "heatColor" => Color(heat_color), "heatPulse" => F32(heat_pulse),
        "heatPulseScl" => F32(heat_pulse_scl), "glowMult" => F32(glow_mult),
        "rotOffset" => I32(rot_offset), "drawGlow" => Bool(draw_glow),
    } ["heat", "glow", "top1", "top2"]
    HeatRegion {
        "color" => Color(color), "pulse" => F32(pulse), "pulseScl" => F32(pulse_scl),
        "layer" => F32(layer), "suffix" => Text(suffix),
    } ["heat"]
    LiquidOutputs {} ["liquidOutputRegions"]
    LiquidRegion {
        "drawLiquid" => OptionalContent(draw_liquid, ContentType::Liquid),
        "suffix" => Text(suffix), "alpha" => F32(alpha),
    } ["liquid"]
    LiquidTile {
        "drawLiquid" => OptionalContent(draw_liquid, ContentType::Liquid),
        "padding" => F32(padding), "padLeft" => F32(pad_left), "padRight" => F32(pad_right),
        "padTop" => F32(pad_top), "padBottom" => F32(pad_bottom), "alpha" => F32(alpha),
    }
    Multi {}
    MultiWeave {
        "rotateSpeed" => F32(rotate_speed), "rotateSpeed2" => F32(rotate_speed2),
        "fadeWeave" => Bool(fade_weave), "glowColor" => Color(glow_color),
        "weaveColor" => Color(weave_color), "pulse" => F32(pulse), "pulseScl" => F32(pulse_scl),
    } ["weave", "glow"]
    Particles {
        "color" => Color(color), "sides" => I32(sides), "x" => F32(x), "y" => F32(y),
        "alpha" => F32(alpha), "particles" => I32(particles),
        "particleRotation" => F32(particle_rotation), "particleLife" => F32(particle_life),
        "particleRad" => F32(particle_rad), "particleSize" => F32(particle_size),
        "fadeMargin" => F32(fade_margin), "rotateScl" => F32(rotate_scl),
        "reverse" => Bool(reverse), "poly" => Bool(poly),
    }
    Pistons {
        "sinMag" => F32(sin_mag), "sinScl" => F32(sin_scl), "sinOffset" => F32(sin_offset),
        "sideOffset" => F32(side_offset), "lenOffset" => F32(len_offset),
        "horiOffset" => F32(hori_offset), "angleOffset" => F32(angle_offset), "x" => F32(x),
        "y" => F32(y), "sides" => I32(sides), "suffix" => Text(suffix),
    } ["region1", "region2", "regiont", "iconRegion"]
    Plasma {
        "x" => F32(x), "y" => F32(y), "suffix" => Text(suffix), "plasmas" => I32(plasmas),
        "plasma1" => Color(plasma1), "plasma2" => Color(plasma2),
    } ["regions", "top"]
    Power {
        "suffix" => Text(suffix), "drawPlan" => Bool(draw_plan), "mixcol" => Bool(mixcol),
        "emptyLightColor" => Color(empty_light_color),
        "fullLightColor" => Color(full_light_color), "layer" => F32(layer),
    } ["emptyRegion", "fullRegion"]
    PulseShape {
        "color" => Color(color), "stroke" => F32(stroke), "timeScl" => F32(time_scl),
        "minStroke" => F32(min_stroke), "x" => F32(x), "y" => F32(y),
        "radiusScl" => F32(radius_scl), "layer" => F32(layer), "square" => Bool(square),
    }
    PumpLiquid {} ["liquid"]
    Region {
        "suffix" => Text(suffix), "name" => OptionalText(name), "color" => OptionalColor(color),
        "spinSprite" => Bool(spin_sprite), "drawPlan" => Bool(draw_plan),
        "buildingRotate" => Bool(building_rotate), "rotateSpeed" => F32(rotate_speed),
        "x" => F32(x), "y" => F32(y), "rotation" => F32(rotation), "layer" => F32(layer),
    } ["region"]
    Shape {
        "color" => Color(color), "sides" => I32(sides), "radius" => F32(radius),
        "timeScl" => F32(time_scl), "layer" => F32(layer), "x" => F32(x), "y" => F32(y),
        "useWarmupRadius" => Bool(use_warmup_radius),
    }
    SideRegion {} ["top1", "top2"]
    SoftParticles {
        "color" => Color(color), "color2" => Color(color2), "x" => F32(x), "y" => F32(y),
        "alpha" => F32(alpha), "particles" => I32(particles),
        "particleLife" => F32(particle_life), "particleRad" => F32(particle_rad),
        "particleSize" => F32(particle_size), "fadeMargin" => F32(fade_margin),
        "rotateScl" => F32(rotate_scl),
    } ["region"]
    Spikes {
        "color" => Color(color), "amount" => I32(amount), "layers" => I32(layers),
        "stroke" => F32(stroke), "rotateSpeed" => F32(rotate_speed), "radius" => F32(radius),
        "length" => F32(length), "x" => F32(x), "y" => F32(y), "layerSpeed" => F32(layer_speed),
    }
    Turret {
        "basePrefix" => Text(base_prefix),
        "liquidDraw" => OptionalContent(liquid_draw, ContentType::Liquid),
        "turretLayer" => F32(turret_layer), "shadowLayer" => F32(shadow_layer),
        "heatLayer" => F32(heat_layer),
    } ["base", "liquid", "top", "heat", "preview", "outline"]
    WarmupRegion {
        "sinMag" => F32(sin_mag), "sinScl" => F32(sin_scl), "color" => Color(color),
    } ["region"]
    Weave {
        "x" => F32(x), "y" => F32(y),
    } ["weave"]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{content::Liquids, graphics::draw::BlendMode, io::json_reader::parse_document};

    #[test]
    fn multi_drawers_preserve_class_fields_inheritance_and_icon_overrides() {
        let mut registry = ContentRegistry::new();
        Liquids::load(&mut registry).unwrap();
        let value = parse_document(
            r#"{
            "type":"DrawMulti", "iconOverride":["-back",""], "drawers":[
                {"type":"drawLiquidTile", "drawLiquid":"slag", "padding":3, "padLeft":1},
                {"type":"DrawPlasma", "plasmas":7, "lightRadius":32},
                {"type":"DrawParticles", "blending":"additive", "particleInterp":"pow2In"}
            ]
        }"#,
        )
        .unwrap();
        let mut warnings = Vec::new();
        let mut drawer = read_drawer(&value, &registry, &mut warnings).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        drawer.prepare();
        assert_eq!(drawer.icon_override.unwrap(), ["-back", ""]);
        let DrawerKind::Multi(multi) = drawer.kind else {
            unreachable!()
        };
        assert!(
            matches!(&multi.drawers[0].kind, DrawerKind::LiquidTile(tile)
            if tile.draw_liquid == Some(Liquids::SLAG) && tile.pad_left == 1.0 && tile.pad_top == 3.0)
        );
        assert!(matches!(&multi.drawers[1].kind, DrawerKind::Plasma(plasma)
            if plasma.plasmas == 7 && plasma.flame.light_radius == 32.0));
        assert!(
            matches!(&multi.drawers[2].kind, DrawerKind::Particles(particles)
            if particles.blending == BlendMode::Additive && particles.particle_interp.apply(0.5) == 0.25)
        );
    }

    #[test]
    fn string_classes_have_no_default_and_nested_liquid_fields_are_required() {
        let registry = ContentRegistry::new();
        let mut warnings = Vec::new();
        for name in [
            "MissingDraw",
            "DrawLiquidRegion",
            "DrawLiquidTile",
            "Router",
        ] {
            assert!(read_drawer(&Jval::String(name.into()), &registry, &mut warnings).is_err());
        }
        assert!(warnings.is_empty());
        let value = parse_document(r#"{"type":"MissingDraw"}"#).unwrap();
        let drawer = read_drawer(&value, &registry, &mut warnings).unwrap();
        assert!(matches!(drawer.kind, DrawerKind::Default(_)));
        assert_eq!(warnings.len(), 1);
    }
}
