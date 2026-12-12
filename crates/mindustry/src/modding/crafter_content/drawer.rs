// Source: core/src/mindustry/mod/ContentParser.java (DrawBlock class parser)
// Source: core/src/mindustry/world/draw/Draw*.java
use crate::{
    content::ContentRegistry,
    ctype::ContentType,
    graphics::draw::BlendMode,
    io::json_reader::Jval,
    modding::{block_class_map::CLASSES, patch_fields::{Field, array, interpolation_value, string}},
    world::draw::{self, DrawInterp, Drawer, DrawerKind},
};

pub(crate) fn read(
    value: &Jval,
    registry: &ContentRegistry,
    allow_class_resolution: bool,
    warnings: &mut Vec<String>,
) -> Result<Drawer, String> {
    let (name, fields): (String, &[(String, Jval)]) = match value {
        Jval::Array(values) => return Ok(Drawer::multi(
            values.iter().map(|v| read(v, registry, allow_class_resolution, warnings))
                .collect::<Result<_, _>>()?,
        )),
        Jval::String(name) => (name.clone(), &[]),
        Jval::Object(fields) => {
            // JsonValue.getString("type", "") ignores null and non-scalar children.
            let name = match fields.iter().find(|(key, _)| key.eq_ignore_ascii_case("type")) {
                None | Some((_, Jval::Null | Jval::Array(_) | Jval::Object(_))) => String::new(),
                Some((_, value)) => string(value)?,
            };
            (name, fields)
        }
        _ => return Err("DrawBlock requires a class name, object or array".into()),
    };
    // ContentParser.resolve has a default class only for the object form.
    let mut chars = name.chars();
    let mapped = match chars.next() {
        Some(first) if first.is_lowercase() => first.to_uppercase().collect::<String>() + chars.as_str(),
        _ => name.clone(),
    };
    let class = match CLASSES.iter().find(|(simple, qualified)| {
        *simple == mapped || (allow_class_resolution && *qualified == name)
    }) {
        Some((simple, _)) => *simple,
        None if matches!(value, Jval::Object(_)) => {
            if !name.is_empty() {
                warnings.push(format!("No type '{name}' found, defaulting to type 'DrawDefault'"));
            }
            "DrawDefault"
        }
        None => return Err(format!("Type not found: {name}")),
    };
    let mut drawer: Drawer = match class {
        "DrawDefault" => draw::DrawDefault::default().into(),
        "DrawMulti" => draw::DrawMulti::default().into(),
        "DrawRegion" => draw::DrawRegion::default().into(),
        "DrawLiquidTile" => draw::DrawLiquidTile::default().into(),
        "DrawLiquidRegion" => draw::DrawLiquidRegion::default().into(),
        "DrawPumpLiquid" => draw::DrawPumpLiquid::default().into(),
        "DrawLiquidOutputs" => draw::DrawLiquidOutputs::default().into(),
        "DrawFlame" => draw::DrawFlame::default().into(),
        "DrawGlowRegion" => draw::DrawGlowRegion::default().into(),
        "DrawHeatInput" => draw::DrawHeatInput::default().into(),
        "DrawHeatRegion" => draw::DrawHeatRegion::default().into(),
        "DrawWarmupRegion" => draw::DrawWarmupRegion::default().into(),
        "DrawFade" => draw::DrawFade::default().into(),
        "DrawFrames" => draw::DrawFrames::default().into(),
        "DrawBlurSpin" => draw::DrawBlurSpin::default().into(),
        "DrawSideRegion" => draw::DrawSideRegion::default().into(),
        "DrawWeave" => draw::DrawWeave::default().into(),
        "DrawMultiWeave" => draw::DrawMultiWeave::default().into(),
        "DrawPistons" => draw::DrawPistons::default().into(),
        "DrawArcSmelt" => draw::DrawArcSmelt::default().into(),
        "DrawCrucibleFlame" => draw::DrawCrucibleFlame::default().into(),
        "DrawParticles" => draw::DrawParticles::default().into(),
        "DrawSoftParticles" => draw::DrawSoftParticles::default().into(),
        "DrawBubbles" => draw::DrawBubbles::default().into(),
        "DrawCells" => draw::DrawCells::default().into(),
        "DrawCultivator" => draw::DrawCultivator::default().into(),
        "DrawCircles" => draw::DrawCircles::default().into(),
        "DrawPulseShape" => draw::DrawPulseShape::default().into(),
        "DrawShape" => draw::DrawShape::default().into(),
        "DrawSpikes" => draw::DrawSpikes::default().into(),
        "DrawPlasma" => draw::DrawPlasma::default().into(),
        "DrawHeatOutput" => draw::DrawHeatOutput::default().into(),
        "DrawPower" => draw::DrawPower::default().into(),
        "DrawBlock" => draw::DrawBlock::default().into(),
        _ => return Err(format!("Class '{class}' has no GenericCrafter drawer constructor")),
    };
    for (raw, value) in fields {
        let key = raw.replace(' ', "_");
        match key.as_str() {
            _ if raw.eq_ignore_ascii_case("type") || raw.eq_ignore_ascii_case("research") => continue,
            "iconOverride" => {
                drawer.icon_override = match value {
                    Jval::Null => None,
                    _ => Some(array(value)?.iter().map(string).collect::<Result<_, _>>()?),
                };
                continue;
            }
            _ => {}
        }
        let field = match (&mut drawer.kind, key.as_str()) {
            (DrawerKind::Multi(d), "drawers") => {
                d.drawers = array(value)?.iter()
                    .map(|v| read(v, registry, allow_class_resolution, warnings))
                    .collect::<Result<_, _>>()?;
                continue;
            }
            (DrawerKind::Region(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::Region(d), "name") => Field::OptionalText(&mut d.name),
            (DrawerKind::Region(d), "color") => Field::OptionalColor(&mut d.color),
            (DrawerKind::Region(d), "spinSprite") => Field::Bool(&mut d.spin_sprite),
            (DrawerKind::Region(d), "drawPlan") => Field::Bool(&mut d.draw_plan),
            (DrawerKind::Region(d), "buildingRotate") => Field::Bool(&mut d.building_rotate),
            (DrawerKind::Region(d), "rotateSpeed") => Field::F32(&mut d.rotate_speed),
            (DrawerKind::Region(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Region(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Region(d), "rotation") => Field::F32(&mut d.rotation),
            (DrawerKind::Region(d), "layer") => Field::F32(&mut d.layer),
            (DrawerKind::LiquidTile(d), "drawLiquid") => Field::OptionalContentRef(&mut d.draw_liquid, ContentType::Liquid),
            (DrawerKind::LiquidTile(d), "padding") => Field::F32(&mut d.padding),
            (DrawerKind::LiquidTile(d), "padLeft") => Field::F32(&mut d.pad_left),
            (DrawerKind::LiquidTile(d), "padRight") => Field::F32(&mut d.pad_right),
            (DrawerKind::LiquidTile(d), "padTop") => Field::F32(&mut d.pad_top),
            (DrawerKind::LiquidTile(d), "padBottom") => Field::F32(&mut d.pad_bottom),
            (DrawerKind::LiquidTile(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::LiquidRegion(d), "drawLiquid") => Field::OptionalContentRef(&mut d.draw_liquid, ContentType::Liquid),
            (DrawerKind::LiquidRegion(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::LiquidRegion(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::Flame(d), "flameColor") => Field::Color(&mut d.flame_color),
            (DrawerKind::Flame(d), "lightRadius") => Field::F32(&mut d.light_radius),
            (DrawerKind::Flame(d), "lightAlpha") => Field::F32(&mut d.light_alpha),
            (DrawerKind::Flame(d), "lightSinScl") => Field::F32(&mut d.light_sin_scl),
            (DrawerKind::Flame(d), "lightSinMag") => Field::F32(&mut d.light_sin_mag),
            (DrawerKind::Flame(d), "flameRadius") => Field::F32(&mut d.flame_radius),
            (DrawerKind::Flame(d), "flameRadiusIn") => Field::F32(&mut d.flame_radius_in),
            (DrawerKind::Flame(d), "flameRadiusScl") => Field::F32(&mut d.flame_radius_scl),
            (DrawerKind::Flame(d), "flameRadiusMag") => Field::F32(&mut d.flame_radius_mag),
            (DrawerKind::Flame(d), "flameRadiusInMag") => Field::F32(&mut d.flame_radius_in_mag),
            (DrawerKind::Flame(d), "flameX") => Field::F32(&mut d.flame_x),
            (DrawerKind::Flame(d), "flameY") => Field::F32(&mut d.flame_y),
            (DrawerKind::HeatInput(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::HeatInput(d), "heatColor") => Field::Color(&mut d.heat_color),
            (DrawerKind::HeatInput(d), "heatPulse") => Field::F32(&mut d.heat_pulse),
            (DrawerKind::HeatInput(d), "heatPulseScl") => Field::F32(&mut d.heat_pulse_scl),
            (DrawerKind::HeatRegion(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::HeatRegion(d), "pulse") => Field::F32(&mut d.pulse),
            (DrawerKind::HeatRegion(d), "pulseScl") => Field::F32(&mut d.pulse_scl),
            (DrawerKind::HeatRegion(d), "layer") => Field::F32(&mut d.layer),
            (DrawerKind::HeatRegion(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::GlowRegion(d), "blending") => {
                d.blending = blending(value)?;
                continue;
            }
            (DrawerKind::GlowRegion(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::GlowRegion(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::GlowRegion(d), "glowScale") => Field::F32(&mut d.glow_scale),
            (DrawerKind::GlowRegion(d), "glowIntensity") => Field::F32(&mut d.glow_intensity),
            (DrawerKind::GlowRegion(d), "rotateSpeed") => Field::F32(&mut d.rotate_speed),
            (DrawerKind::GlowRegion(d), "layer") => Field::F32(&mut d.layer),
            (DrawerKind::GlowRegion(d), "rotate") => Field::Bool(&mut d.rotate),
            (DrawerKind::GlowRegion(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::WarmupRegion(d), "sinMag") => Field::F32(&mut d.sin_mag),
            (DrawerKind::WarmupRegion(d), "sinScl") => Field::F32(&mut d.sin_scl),
            (DrawerKind::WarmupRegion(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::Fade(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::Fade(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::Fade(d), "scale") => Field::F32(&mut d.scale),
            (DrawerKind::Fade(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Fade(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Frames(d), "frames") => Field::I32(&mut d.frames),
            (DrawerKind::Frames(d), "interval") => Field::F32(&mut d.interval),
            (DrawerKind::Frames(d), "sine") => Field::Bool(&mut d.sine),
            (DrawerKind::BlurSpin(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::BlurSpin(d), "rotateSpeed") => Field::F32(&mut d.rotate_speed),
            (DrawerKind::BlurSpin(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::BlurSpin(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::BlurSpin(d), "blurThresh") => Field::F32(&mut d.blur_thresh),
            (DrawerKind::Weave(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Weave(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::MultiWeave(d), "rotateSpeed") => Field::F32(&mut d.rotate_speed),
            (DrawerKind::MultiWeave(d), "rotateSpeed2") => Field::F32(&mut d.rotate_speed2),
            (DrawerKind::MultiWeave(d), "fadeWeave") => Field::Bool(&mut d.fade_weave),
            (DrawerKind::MultiWeave(d), "glowColor") => Field::Color(&mut d.glow_color),
            (DrawerKind::MultiWeave(d), "weaveColor") => Field::Color(&mut d.weave_color),
            (DrawerKind::MultiWeave(d), "pulse") => Field::F32(&mut d.pulse),
            (DrawerKind::MultiWeave(d), "pulseScl") => Field::F32(&mut d.pulse_scl),
            (DrawerKind::Pistons(d), "sinMag") => Field::F32(&mut d.sin_mag),
            (DrawerKind::Pistons(d), "sinScl") => Field::F32(&mut d.sin_scl),
            (DrawerKind::Pistons(d), "sinOffset") => Field::F32(&mut d.sin_offset),
            (DrawerKind::Pistons(d), "sideOffset") => Field::F32(&mut d.side_offset),
            (DrawerKind::Pistons(d), "lenOffset") => Field::F32(&mut d.len_offset),
            (DrawerKind::Pistons(d), "horiOffset") => Field::F32(&mut d.hori_offset),
            (DrawerKind::Pistons(d), "angleOffset") => Field::F32(&mut d.angle_offset),
            (DrawerKind::Pistons(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Pistons(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Pistons(d), "sides") => Field::I32(&mut d.sides),
            (DrawerKind::Pistons(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::ArcSmelt(d), "flameColor") => Field::Color(&mut d.flame_color),
            (DrawerKind::ArcSmelt(d), "midColor") => Field::Color(&mut d.mid_color),
            (DrawerKind::ArcSmelt(d), "flameRad") => Field::F32(&mut d.flame_rad),
            (DrawerKind::ArcSmelt(d), "circleSpace") => Field::F32(&mut d.circle_space),
            (DrawerKind::ArcSmelt(d), "flameRadiusScl") => Field::F32(&mut d.flame_radius_scl),
            (DrawerKind::ArcSmelt(d), "flameRadiusMag") => Field::F32(&mut d.flame_radius_mag),
            (DrawerKind::ArcSmelt(d), "circleStroke") => Field::F32(&mut d.circle_stroke),
            (DrawerKind::ArcSmelt(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::ArcSmelt(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::ArcSmelt(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::ArcSmelt(d), "particles") => Field::I32(&mut d.particles),
            (DrawerKind::ArcSmelt(d), "particleLife") => Field::F32(&mut d.particle_life),
            (DrawerKind::ArcSmelt(d), "particleRad") => Field::F32(&mut d.particle_rad),
            (DrawerKind::ArcSmelt(d), "particleStroke") => Field::F32(&mut d.particle_stroke),
            (DrawerKind::ArcSmelt(d), "particleLen") => Field::F32(&mut d.particle_len),
            (DrawerKind::ArcSmelt(d), "drawCenter") => Field::Bool(&mut d.draw_center),
            (DrawerKind::ArcSmelt(d), "blending") => {
                d.blending = blending(value)?;
                continue;
            }
            (DrawerKind::CrucibleFlame(d), "flameColor") => Field::Color(&mut d.flame_color),
            (DrawerKind::CrucibleFlame(d), "midColor") => Field::Color(&mut d.mid_color),
            (DrawerKind::CrucibleFlame(d), "flameRad") => Field::F32(&mut d.flame_rad),
            (DrawerKind::CrucibleFlame(d), "circleSpace") => Field::F32(&mut d.circle_space),
            (DrawerKind::CrucibleFlame(d), "flameRadiusScl") => Field::F32(&mut d.flame_radius_scl),
            (DrawerKind::CrucibleFlame(d), "flameRadiusMag") => Field::F32(&mut d.flame_radius_mag),
            (DrawerKind::CrucibleFlame(d), "circleStroke") => Field::F32(&mut d.circle_stroke),
            (DrawerKind::CrucibleFlame(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::CrucibleFlame(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::CrucibleFlame(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::CrucibleFlame(d), "particles") => Field::I32(&mut d.particles),
            (DrawerKind::CrucibleFlame(d), "particleLife") => Field::F32(&mut d.particle_life),
            (DrawerKind::CrucibleFlame(d), "particleRad") => Field::F32(&mut d.particle_rad),
            (DrawerKind::CrucibleFlame(d), "particleSize") => Field::F32(&mut d.particle_size),
            (DrawerKind::CrucibleFlame(d), "fadeMargin") => Field::F32(&mut d.fade_margin),
            (DrawerKind::CrucibleFlame(d), "rotateScl") => Field::F32(&mut d.rotate_scl),
            (DrawerKind::CrucibleFlame(d), "particleInterp") => {
                d.particle_interp = DrawInterp::Arc(interpolation_value(value)?);
                continue;
            }
            (DrawerKind::Particles(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::Particles(d), "sides") => Field::I32(&mut d.sides),
            (DrawerKind::Particles(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Particles(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Particles(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::Particles(d), "particles") => Field::I32(&mut d.particles),
            (DrawerKind::Particles(d), "particleRotation") => Field::F32(&mut d.particle_rotation),
            (DrawerKind::Particles(d), "particleLife") => Field::F32(&mut d.particle_life),
            (DrawerKind::Particles(d), "particleRad") => Field::F32(&mut d.particle_rad),
            (DrawerKind::Particles(d), "particleSize") => Field::F32(&mut d.particle_size),
            (DrawerKind::Particles(d), "fadeMargin") => Field::F32(&mut d.fade_margin),
            (DrawerKind::Particles(d), "rotateScl") => Field::F32(&mut d.rotate_scl),
            (DrawerKind::Particles(d), "reverse") => Field::Bool(&mut d.reverse),
            (DrawerKind::Particles(d), "poly") => Field::Bool(&mut d.poly),
            (DrawerKind::Particles(d), "particleInterp") => {
                d.particle_interp = DrawInterp::Arc(interpolation_value(value)?);
                continue;
            }
            (DrawerKind::Particles(d), "particleSizeInterp") => {
                d.particle_size_interp = DrawInterp::Arc(interpolation_value(value)?);
                continue;
            }
            (DrawerKind::Particles(d), "blending") => {
                d.blending = blending(value)?;
                continue;
            }
            (DrawerKind::SoftParticles(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::SoftParticles(d), "color2") => Field::Color(&mut d.color2),
            (DrawerKind::SoftParticles(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::SoftParticles(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::SoftParticles(d), "alpha") => Field::F32(&mut d.alpha),
            (DrawerKind::SoftParticles(d), "particles") => Field::I32(&mut d.particles),
            (DrawerKind::SoftParticles(d), "particleLife") => Field::F32(&mut d.particle_life),
            (DrawerKind::SoftParticles(d), "particleRad") => Field::F32(&mut d.particle_rad),
            (DrawerKind::SoftParticles(d), "particleSize") => Field::F32(&mut d.particle_size),
            (DrawerKind::SoftParticles(d), "fadeMargin") => Field::F32(&mut d.fade_margin),
            (DrawerKind::SoftParticles(d), "rotateScl") => Field::F32(&mut d.rotate_scl),
            (DrawerKind::SoftParticles(d), "particleInterp") => {
                d.particle_interp = DrawInterp::Arc(interpolation_value(value)?);
                continue;
            }
            (DrawerKind::Bubbles(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::Bubbles(d), "amount") => Field::I32(&mut d.amount),
            (DrawerKind::Bubbles(d), "sides") => Field::I32(&mut d.sides),
            (DrawerKind::Bubbles(d), "strokeMin") => Field::F32(&mut d.stroke_min),
            (DrawerKind::Bubbles(d), "spread") => Field::F32(&mut d.spread),
            (DrawerKind::Bubbles(d), "timeScl") => Field::F32(&mut d.time_scl),
            (DrawerKind::Bubbles(d), "recurrence") => Field::F32(&mut d.recurrence),
            (DrawerKind::Bubbles(d), "radius") => Field::F32(&mut d.radius),
            (DrawerKind::Bubbles(d), "fill") => Field::Bool(&mut d.fill),
            (DrawerKind::Cells(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::Cells(d), "particleColorFrom") => Field::Color(&mut d.particle_color_from),
            (DrawerKind::Cells(d), "particleColorTo") => Field::Color(&mut d.particle_color_to),
            (DrawerKind::Cells(d), "particles") => Field::I32(&mut d.particles),
            (DrawerKind::Cells(d), "range") => Field::F32(&mut d.range),
            (DrawerKind::Cells(d), "recurrence") => Field::F32(&mut d.recurrence),
            (DrawerKind::Cells(d), "radius") => Field::F32(&mut d.radius),
            (DrawerKind::Cells(d), "lifetime") => Field::F32(&mut d.lifetime),
            (DrawerKind::Cultivator(d), "plantColor") => Field::Color(&mut d.plant_color),
            (DrawerKind::Cultivator(d), "plantColorLight") => Field::Color(&mut d.plant_color_light),
            (DrawerKind::Cultivator(d), "bottomColor") => Field::Color(&mut d.bottom_color),
            (DrawerKind::Cultivator(d), "bubbles") => Field::I32(&mut d.bubbles),
            (DrawerKind::Cultivator(d), "sides") => Field::I32(&mut d.sides),
            (DrawerKind::Cultivator(d), "strokeMin") => Field::F32(&mut d.stroke_min),
            (DrawerKind::Cultivator(d), "spread") => Field::F32(&mut d.spread),
            (DrawerKind::Cultivator(d), "timeScl") => Field::F32(&mut d.time_scl),
            (DrawerKind::Cultivator(d), "recurrence") => Field::F32(&mut d.recurrence),
            (DrawerKind::Cultivator(d), "radius") => Field::F32(&mut d.radius),
            (DrawerKind::Cultivator(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Cultivator(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Circles(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::Circles(d), "amount") => Field::I32(&mut d.amount),
            (DrawerKind::Circles(d), "sides") => Field::I32(&mut d.sides),
            (DrawerKind::Circles(d), "strokeMin") => Field::F32(&mut d.stroke_min),
            (DrawerKind::Circles(d), "strokeMax") => Field::F32(&mut d.stroke_max),
            (DrawerKind::Circles(d), "timeScl") => Field::F32(&mut d.time_scl),
            (DrawerKind::Circles(d), "radius") => Field::F32(&mut d.radius),
            (DrawerKind::Circles(d), "radiusOffset") => Field::F32(&mut d.radius_offset),
            (DrawerKind::Circles(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Circles(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Circles(d), "strokeInterp") => {
                d.stroke_interp = DrawInterp::Arc(interpolation_value(value)?);
                continue;
            }
            (DrawerKind::PulseShape(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::PulseShape(d), "stroke") => Field::F32(&mut d.stroke),
            (DrawerKind::PulseShape(d), "timeScl") => Field::F32(&mut d.time_scl),
            (DrawerKind::PulseShape(d), "minStroke") => Field::F32(&mut d.min_stroke),
            (DrawerKind::PulseShape(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::PulseShape(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::PulseShape(d), "radiusScl") => Field::F32(&mut d.radius_scl),
            (DrawerKind::PulseShape(d), "layer") => Field::F32(&mut d.layer),
            (DrawerKind::PulseShape(d), "square") => Field::Bool(&mut d.square),
            (DrawerKind::Shape(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::Shape(d), "sides") => Field::I32(&mut d.sides),
            (DrawerKind::Shape(d), "radius") => Field::F32(&mut d.radius),
            (DrawerKind::Shape(d), "timeScl") => Field::F32(&mut d.time_scl),
            (DrawerKind::Shape(d), "layer") => Field::F32(&mut d.layer),
            (DrawerKind::Shape(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Shape(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Shape(d), "useWarmupRadius") => Field::Bool(&mut d.use_warmup_radius),
            (DrawerKind::Spikes(d), "color") => Field::Color(&mut d.color),
            (DrawerKind::Spikes(d), "amount") => Field::I32(&mut d.amount),
            (DrawerKind::Spikes(d), "layers") => Field::I32(&mut d.layers),
            (DrawerKind::Spikes(d), "stroke") => Field::F32(&mut d.stroke),
            (DrawerKind::Spikes(d), "rotateSpeed") => Field::F32(&mut d.rotate_speed),
            (DrawerKind::Spikes(d), "radius") => Field::F32(&mut d.radius),
            (DrawerKind::Spikes(d), "length") => Field::F32(&mut d.length),
            (DrawerKind::Spikes(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Spikes(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Spikes(d), "layerSpeed") => Field::F32(&mut d.layer_speed),
            (DrawerKind::Plasma(d), "x") => Field::F32(&mut d.x),
            (DrawerKind::Plasma(d), "y") => Field::F32(&mut d.y),
            (DrawerKind::Plasma(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::Plasma(d), "plasmas") => Field::I32(&mut d.plasmas),
            (DrawerKind::Plasma(d), "plasma1") => Field::Color(&mut d.plasma1),
            (DrawerKind::Plasma(d), "plasma2") => Field::Color(&mut d.plasma2),
            (DrawerKind::Plasma(d), "flameColor") => Field::Color(&mut d.flame.flame_color),
            (DrawerKind::Plasma(d), "lightRadius") => Field::F32(&mut d.flame.light_radius),
            (DrawerKind::Plasma(d), "lightAlpha") => Field::F32(&mut d.flame.light_alpha),
            (DrawerKind::Plasma(d), "lightSinScl") => Field::F32(&mut d.flame.light_sin_scl),
            (DrawerKind::Plasma(d), "lightSinMag") => Field::F32(&mut d.flame.light_sin_mag),
            (DrawerKind::Plasma(d), "flameRadius") => Field::F32(&mut d.flame.flame_radius),
            (DrawerKind::Plasma(d), "flameRadiusIn") => Field::F32(&mut d.flame.flame_radius_in),
            (DrawerKind::Plasma(d), "flameRadiusScl") => Field::F32(&mut d.flame.flame_radius_scl),
            (DrawerKind::Plasma(d), "flameRadiusMag") => Field::F32(&mut d.flame.flame_radius_mag),
            (DrawerKind::Plasma(d), "flameRadiusInMag") => Field::F32(&mut d.flame.flame_radius_in_mag),
            (DrawerKind::Plasma(d), "flameX") => Field::F32(&mut d.flame.flame_x),
            (DrawerKind::Plasma(d), "flameY") => Field::F32(&mut d.flame.flame_y),
            (DrawerKind::HeatOutput(d), "heatColor") => Field::Color(&mut d.heat_color),
            (DrawerKind::HeatOutput(d), "heatPulse") => Field::F32(&mut d.heat_pulse),
            (DrawerKind::HeatOutput(d), "heatPulseScl") => Field::F32(&mut d.heat_pulse_scl),
            (DrawerKind::HeatOutput(d), "glowMult") => Field::F32(&mut d.glow_mult),
            (DrawerKind::HeatOutput(d), "rotOffset") => Field::I32(&mut d.rot_offset),
            (DrawerKind::HeatOutput(d), "drawGlow") => Field::Bool(&mut d.draw_glow),
            (DrawerKind::Power(d), "suffix") => Field::Text(&mut d.suffix),
            (DrawerKind::Power(d), "drawPlan") => Field::Bool(&mut d.draw_plan),
            (DrawerKind::Power(d), "mixcol") => Field::Bool(&mut d.mixcol),
            (DrawerKind::Power(d), "emptyLightColor") => Field::Color(&mut d.empty_light_color),
            (DrawerKind::Power(d), "fullLightColor") => Field::Color(&mut d.full_light_color),
            (DrawerKind::Power(d), "layer") => Field::F32(&mut d.layer),
            _ => {
                warnings.push(format!("Unknown field '{raw}' for class '{class}'"));
                continue;
            }
        };
        // Preserve declaration-time component edits on the original drawer color.
        match (field, value) {
            (Field::Color(color), Jval::Object(children)) => {
                for (name, component) in children {
                    Field::Color(&mut *color).child(name, registry)?.assign(component, registry)?;
                }
            }
            (field, value) => field.assign(value, registry)?,
        }
    }
    Ok(drawer)
}

fn blending(value: &Jval) -> Result<BlendMode, String> {
    match string(value)?.as_str() {
        "normal" => Ok(BlendMode::Normal),
        "additive" => Ok(BlendMode::Additive),
        "disabled" => Ok(BlendMode::Disabled),
        name => Err(format!("Unknown Blending field '{name}'")),
    }
}
