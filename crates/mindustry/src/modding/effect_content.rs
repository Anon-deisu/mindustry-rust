// Source: core/src/mindustry/mod/ContentParser.java (Effect class parser)
// Source: core/src/mindustry/entities/effect/{MultiEffect,NoiseEffect,RadialEffect,WrapEffect,SeqEffect,SoundEffect}.java
use super::declared_assets::EffectSoundContext;
use super::patch_fields::{boolean, color, integer, interpolation_value, number, string};
use crate::{
    arc::{graphics::Color, math::Interp},
    entities::effect::{Effect, EffectCreation, EffectSystem, ExplosionEffect, NoiseEffect, ParticleEffect, SeqEffect, SoundEffect, TriangleEffect, WaveEffect},
    io::json_reader::Jval,
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy)]
enum Class { Base, Particle, Wave, Explosion, Triangle, Noise, Radial, Multi, Wrap, Seq, Sound }

/// Constructs into the actual EffectSystem. The returned private name retains
/// that definition; it is not an Fx symbol available to later JSON string reads.
pub(super) fn read(
    value: &Jval,
    effects: &mut EffectSystem,
    sounds: &EffectSoundContext<'_>,
    warnings: &mut Vec<String>,
    allow_class_resolution: bool,
) -> Result<String, String> {
    if let Jval::String(name) = value {
        if !super::patch_assets::VANILLA_EFFECTS.contains(&name.as_str()) {
            return Err(format!("Unknown Fx field '{name}'"));
        }
        effects.find(name).ok_or_else(|| format!("Fx definition '{name}' has not been registered"))?;
        return Ok(name.clone());
    }
    if let Jval::Array(children) = value {
        // Java evaluates the array argument before invoking new MultiEffect.
        let children = children.iter()
            .map(|child| read_id(child, effects, sounds, warnings, allow_class_resolution))
            .collect::<Result<Vec<_>, _>>()?;
        let name = effects.inline_name();
        effects.register_multi(name.clone(), children);
        return Ok(name);
    }
    let Jval::Object(fields) = value else {
        return Err("Effect constructor requires an object, array or Fx field name".into());
    };
    let class_name = fields.iter().find(|(name, _)| name == "type")
        .map(|(_, value)| if matches!(value, Jval::Null | Jval::Object(_) | Jval::Array(_)) { Ok(String::new()) } else { string(value) }).transpose()?.unwrap_or_default();
    let class = resolve_class(&class_name, allow_class_resolution, warnings)?;
    let name = effects.inline_name();
    // All object-form constructors run before deferred field reads, including
    // nested child constructors, so Effect.all IDs keep their original order.
    let id = match class {
        Class::Base => effects.register(Effect::new(name.clone(), 50.0, 0.0, empty_renderer)),
        Class::Particle => ParticleEffect::new().register(effects, name.clone()),
        Class::Wave => WaveEffect::new().register(effects, name.clone()),
        Class::Explosion => ExplosionEffect::new().register(effects, name.clone()),
        Class::Triangle => TriangleEffect::new().register(effects, name.clone()),
        Class::Noise => NoiseEffect::new().register(effects, name.clone()),
        Class::Multi => effects.register_multi(name.clone(), Vec::new()),
        Class::Seq => SeqEffect::new().register(effects, name.clone()),
        Class::Sound => effects.register_sound(name.clone(), SoundEffect::new()),
        Class::Radial => {
            let none = effects.find("none").unwrap().id;
            effects.register_radial(name.clone(), none, 4, 90.0, 0.0, 0.0, 0.0)
        }
        Class::Wrap => {
            let none = effects.find("none").unwrap().id;
            let id = effects.register_wrap(name.clone(), none, Color::WHITE, 0.0);
            let base = effects.definitions.get_mut(&id).unwrap();
            base.lifetime = 50.0;
            base.clip = 0.0;
            id
        }
    };
    for (raw_name, value) in fields {
        if raw_name == "type" || raw_name == "research" { continue; }
        let field = raw_name.replace(' ', "_");
        if read_base(effects.definitions.get_mut(&id).unwrap(), &field, value, warnings)? { continue; }
        let known = match class {
            Class::Base => false,
            Class::Particle => {
                let base = effects.definitions.get_mut(&id).unwrap();
                let data = base.definition_data.as_ref().unwrap()
                    .downcast_ref::<RefCell<ParticleEffect<()>>>().unwrap();
                particle(&mut data.borrow_mut(), &field, value, warnings)?
            }
            Class::Wave => {
                let base = effects.definitions.get_mut(&id).unwrap();
                let data = base.definition_data.as_ref().unwrap()
                    .downcast_ref::<RefCell<WaveEffect<()>>>().unwrap();
                wave(&mut data.borrow_mut(), &field, value, warnings)?
            }
            Class::Triangle => {
                let base = effects.definitions.get_mut(&id).unwrap();
                let data = base.definition_data.as_ref().unwrap()
                    .downcast_ref::<RefCell<TriangleEffect<()>>>().unwrap();
                triangle(&mut data.borrow_mut(), &field, value, warnings)?
            }
            Class::Explosion => {
                let base = effects.definitions.get_mut(&id).unwrap();
                let data = Rc::get_mut(base.definition_data.as_mut().unwrap()).unwrap()
                    .downcast_mut::<ExplosionEffect>().unwrap();
                explosion(data, &field, value, warnings)?
            }
            Class::Noise => {
                let base = effects.definitions.get_mut(&id).unwrap();
                let data = base.definition_data.as_ref().unwrap()
                    .downcast_ref::<RefCell<NoiseEffect<()>>>().unwrap();
                noise(&mut data.borrow_mut(), &field, value, warnings)?
            }
            Class::Radial | Class::Multi | Class::Wrap | Class::Seq | Class::Sound => {
                wrapper(class, id, &field, value, effects, sounds, warnings, allow_class_resolution)?
            }
        };
        if !known {
            warnings.push(format!("Unknown field '{raw_name}' for effect class '{}'", class.name()));
        }
    }
    Ok(name)
}

fn read_id(value: &Jval, effects: &mut EffectSystem, sounds: &EffectSoundContext<'_>, warnings: &mut Vec<String>, allow_class_resolution: bool) -> Result<i32, String> {
    let name = read(value, effects, sounds, warnings, allow_class_resolution)?;
    Ok(effects.find(&name).unwrap().id)
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Self::Base => "Effect", Self::Particle => "ParticleEffect", Self::Wave => "WaveEffect",
            Self::Explosion => "ExplosionEffect", Self::Triangle => "TriangleEffect",
            Self::Noise => "NoiseEffect",
            Self::Radial => "RadialEffect", Self::Multi => "MultiEffect", Self::Wrap => "WrapEffect",
            Self::Seq => "SeqEffect", Self::Sound => "SoundEffect",
        }
    }
}
fn resolve_class(name: &str, allow_class_resolution: bool, warnings: &mut Vec<String>) -> Result<Class, String> {
    if name.is_empty() { return Ok(Class::Particle); }
    let mut chars = name.chars();
    let first = chars.next().unwrap();
    let mapped_name = if first.is_lowercase() {
        first.to_uppercase().collect::<String>() + chars.as_str()
    } else { name.to_owned() };
    let mapped = super::block_class_map::CLASSES.iter()
        .find(|(simple, _)| *simple == mapped_name).map(|(_, full)| *full);
    let qualified = allow_class_resolution.then(|| {
        super::block_class_map::CLASSES.iter().find(|(_, full)| *full == name)
            .map(|(_, full)| *full)
    }).flatten();
    let resolved = mapped.or(qualified).or_else(|| {
        (allow_class_resolution && name.contains('.')).then_some(name)
    });
    let class = match resolved {
        Some("mindustry.entities.Effect") => Class::Base,
        Some("mindustry.entities.effect.ParticleEffect") => Class::Particle,
        Some("mindustry.entities.effect.WaveEffect") => Class::Wave,
        Some("mindustry.entities.effect.ExplosionEffect") => Class::Explosion,
        Some("mindustry.entities.effect.TriangleEffect") => Class::Triangle,
        Some("mindustry.entities.effect.RadialEffect") => Class::Radial,
        Some("mindustry.entities.effect.MultiEffect") => Class::Multi,
        Some("mindustry.entities.effect.WrapEffect") => Class::Wrap,
        Some("mindustry.entities.effect.SeqEffect") => Class::Seq,
        Some("mindustry.entities.effect.SoundEffect") => Class::Sound,
        Some("mindustry.entities.effect.NoiseEffect") => Class::Noise,
        Some(_) if mapped.is_some() || qualified.is_some() => return Err(format!("Class '{name}' is not an Effect constructor")),
        _ => {
            warnings.push(format!("No type '{name}' found, defaulting to type 'ParticleEffect'"));
            Class::Particle
        }
    };
    Ok(class)
}

macro_rules! fields {
    ($target:ident, $name:ident, $value:ident, $warnings:ident; $( $wire:literal => $member:ident : $reader:ident ),* $(,)?) => {
        match $name {
            $( $wire => { $target.$member = $reader($value, $warnings)?; true }, )*
            _ => false,
        }
    };
}
fn read_base(base: &mut Effect, name: &str, value: &Jval, warnings: &mut Vec<String>) -> Result<bool, String> {
    if matches!(name, "id" | "renderer") {
        return Err(format!("Effect field '{name}' requires a reflected runtime object assignment"));
    }
    Ok(fields!(base, name, value, warnings;
        "lifetime" => lifetime: scalar, "clip" => clip: scalar,
        "startDelay" => start_delay: scalar, "baseRotation" => base_rotation: scalar,
        "followParent" => follow_parent: flag, "rotWithParent" => rot_with_parent: flag,
        "layer" => layer: scalar, "layerDuration" => layer_duration: scalar,
    ))
}
fn particle(target: &mut ParticleEffect<()>, name: &str, value: &Jval, warnings: &mut Vec<String>) -> Result<bool, String> {
    if name == "tex" { return Err("ParticleEffect.tex requires the current atlas region reader".into()); }
    Ok(fields!(target, name, value, warnings;
        "colorFrom" => color_from: tint, "colorTo" => color_to: tint,
        "particles" => particles: count, "randLength" => rand_length: flag,
        "casingFlip" => casing_flip: flag, "cone" => cone: scalar,
        "length" => length: scalar, "baseLength" => base_length: scalar,
        "interp" => interp: curve, "sizeInterp" => size_interp: optional_curve,
        "colorInterp" => color_interp: optional_curve, "offsetX" => offset_x: scalar,
        "offsetY" => offset_y: scalar, "lightScl" => light_scl: scalar,
        "lightOpacity" => light_opacity: scalar, "lightColor" => light_color: optional_tint,
        "spin" => spin: scalar, "sizeFrom" => size_from: scalar, "sizeTo" => size_to: scalar,
        "sizeChangeStart" => size_change_start: scalar, "widthChangeStart" => width_change_start: scalar,
        "heightChangeStart" => height_change_start: scalar, "useRotation" => use_rotation: flag,
        "offset" => offset: scalar, "region" => region: text,
        "widthFrom" => width_from: scalar, "widthTo" => width_to: scalar,
        "heightFrom" => height_from: scalar, "heightTo" => height_to: scalar,
        "widthInterp" => width_interp: optional_curve, "heightInterp" => height_interp: optional_curve,
        "line" => line: flag, "strokeFrom" => stroke_from: scalar, "strokeTo" => stroke_to: scalar,
        "lenFrom" => len_from: scalar, "lenTo" => len_to: scalar, "cap" => cap: flag,
    ))
}
fn wave(target: &mut WaveEffect<()>, name: &str, value: &Jval, warnings: &mut Vec<String>) -> Result<bool, String> {
    Ok(fields!(target, name, value, warnings;
        "colorFrom" => color_from: tint, "colorTo" => color_to: tint, "lightColor" => light_color: optional_tint,
        "sizeFrom" => size_from: scalar, "sizeTo" => size_to: scalar, "lightScl" => light_scl: scalar,
        "lightOpacity" => light_opacity: scalar, "sides" => sides: count, "rotation" => rotation: scalar,
        "strokeFrom" => stroke_from: scalar, "strokeTo" => stroke_to: scalar,
        "interp" => interp: curve, "lightInterp" => light_interp: curve,
        "offsetX" => offset_x: scalar, "offsetY" => offset_y: scalar,
    ))
}
fn triangle(target: &mut TriangleEffect<()>, name: &str, value: &Jval, warnings: &mut Vec<String>) -> Result<bool, String> {
    Ok(fields!(target, name, value, warnings;
        "colorFrom" => color_from: tint, "colorTo" => color_to: tint, "flippable" => flippable: flag,
        "interp" => interp: curve, "widthInterp" => width_interp: optional_curve,
        "heightInterp" => height_interp: optional_curve, "colorInterp" => color_interp: optional_curve,
        "startX" => start_x: scalar, "startY" => start_y: scalar, "endX" => end_x: scalar, "endY" => end_y: scalar,
        "lightScl" => light_scl: scalar, "lightOpacityFrom" => light_opacity_from: scalar,
        "lightOpacityTo" => light_opacity_to: scalar, "lightColor" => light_color: optional_tint,
        "widthFrom" => width_from: scalar, "widthTo" => width_to: scalar,
        "heightFrom" => height_from: scalar, "heightTo" => height_to: scalar,
        "useRotation" => use_rotation: flag, "spin" => spin: count, "offset" => offset: scalar,
    ))
}
fn explosion(target: &mut ExplosionEffect, name: &str, value: &Jval, warnings: &mut Vec<String>) -> Result<bool, String> {
    Ok(fields!(target, name, value, warnings;
        "waveColor" => wave_color: tint, "smokeColor" => smoke_color: tint, "sparkColor" => spark_color: tint,
        "waveLife" => wave_life: scalar, "waveStroke" => wave_stroke: scalar, "waveRad" => wave_rad: scalar,
        "waveRadBase" => wave_rad_base: scalar, "sparkStroke" => spark_stroke: scalar,
        "sparkRad" => spark_rad: scalar, "sparkLen" => spark_len: scalar,
        "smokeSize" => smoke_size: scalar, "smokeSizeBase" => smoke_size_base: scalar,
        "smokeRad" => smoke_rad: scalar, "smokes" => smokes: count, "sparks" => sparks: count,
    ))
}
fn noise(target: &mut NoiseEffect<()>, name: &str, value: &Jval, warnings: &mut Vec<String>) -> Result<bool, String> {
    if name == "color" && matches!(value, Jval::Null) {
        target.color = None;
        return Ok(true);
    }
    if name == "tex" {
        match value {
            Jval::Null => {
                target.tex = None;
                target.tex_path = None;
                return Ok(true);
            }
            Jval::String(path) => {
                if path.is_empty() {
                    return Err("NoiseEffect.tex expects a non-empty standalone texture asset path".into());
                }
                // JSON can name an existing standalone asset, but cannot carry
                // an Arc Texture/GL handle. Resolve the key via EffectRenderAssets
                // when the definition first renders, matching the nullable cache.
                target.tex = None;
                target.tex_path = Some(path.clone());
                return Ok(true);
            }
            _ => {
                return Err("NoiseEffect.tex expects a standalone texture asset path or null".into());
            }
        }
    }
    Ok(fields!(target, name, value, warnings;
        "noisePath" => noise_path: text, "color" => color: optional_tint,
        "noiseScl" => noise_scl: scalar, "opacity" => opacity: scalar,
        "baseSpeed" => base_speed: scalar, "intensity" => intensity: scalar,
        "windX" => wind_x: scalar, "windY" => wind_y: scalar,
        "layers" => layers: count, "layerSpeedMul" => layer_speed_mul: scalar,
        "layerAlphaMul" => layer_alpha_mul: scalar, "layerSclMul" => layer_scl_mul: scalar,
        "layerColorMul" => layer_color_mul: scalar,
    ))
}
fn wrapper(class: Class, id: i32, name: &str, value: &Jval, effects: &mut EffectSystem, sounds: &EffectSoundContext<'_>, warnings: &mut Vec<String>, allow_class_resolution: bool) -> Result<bool, String> {
    match (class, name) {
        (Class::Multi | Class::Seq, "effects") => {
            let Jval::Array(children) = value else { return Err(format!("{}.effects requires an Effect array", class.name())); };
            let children = children.iter().map(|child| read_id(child, effects, sounds, warnings, allow_class_resolution))
                .collect::<Result<Vec<_>, _>>()?;
            if matches!(class, Class::Seq) {
                let data = effects.definitions.get(&id).unwrap().definition_data.as_ref().unwrap()
                    .downcast_ref::<RefCell<SeqEffect<()>>>().unwrap();
                data.borrow_mut().effects = children;
            } else {
                let EffectCreation::Multi(target) = effects.creation_mut(id) else { unreachable!() };
                *target = children;
            }
        }
        (Class::Radial | Class::Wrap | Class::Sound, "effect") => {
            let child = read_id(value, effects, sounds, warnings, allow_class_resolution)?;
            match effects.creation_mut(id) {
                EffectCreation::Radial { effect, .. } | EffectCreation::Wrap { effect, .. } => *effect = child,
                EffectCreation::Sound(target) => target.borrow_mut().effect = Some(child),
                EffectCreation::Multi(_) => unreachable!(),
            }
        }
        (Class::Sound, "sound") => {
            let sound = sounds.read(value, warnings)?;
            let EffectCreation::Sound(target) = effects.creation_mut(id) else { unreachable!() };
            target.borrow_mut().sound = sound;
        }
        (Class::Sound, _) => {
            let EffectCreation::Sound(target) = effects.creation_mut(id) else { unreachable!() };
            let target = &mut *target.borrow_mut();
            return Ok(fields!(target, name, value, warnings;
                "minPitch" => min_pitch: scalar, "maxPitch" => max_pitch: scalar,
                "minVolume" => min_volume: scalar, "maxVolume" => max_volume: scalar,
            ));
        }
        (Class::Radial, _) => {
            let EffectCreation::Radial { amount, rotation_spacing, rotation_offset, length_offset, effect_rotation_offset, .. } = effects.creation_mut(id) else { unreachable!() };
            match name {
                "amount" => *amount = count(value, warnings)?,
                "rotationSpacing" => *rotation_spacing = scalar(value, warnings)?,
                "rotationOffset" => *rotation_offset = scalar(value, warnings)?,
                "lengthOffset" => *length_offset = scalar(value, warnings)?,
                "effectRotationOffset" => *effect_rotation_offset = scalar(value, warnings)?,
                _ => return Ok(false),
            }
        }
        (Class::Wrap, _) => {
            let EffectCreation::Wrap { color, rotation, .. } = effects.creation_mut(id) else { unreachable!() };
            match name {
                "color" => *color = tint(value, warnings)?,
                "rotation" => *rotation = scalar(value, warnings)?,
                _ => return Ok(false),
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}
fn scalar(value: &Jval, _warnings: &mut Vec<String>) -> Result<f32, String> { Ok(number(value)? as f32) }
fn count(value: &Jval, _warnings: &mut Vec<String>) -> Result<i32, String> {
    if let Jval::Array(values) = value {
        let mut result = 0;
        for value in values {
            let Jval::String(name) = value else {
                return Err("Integer bitfield values must all be strings".into());
            };
            result |= super::block_content_fields::env_bits(name)?;
        }
        Ok(result)
    } else { integer(value) }
}
fn flag(value: &Jval, _warnings: &mut Vec<String>) -> Result<bool, String> { boolean(value) }
fn text(value: &Jval, _warnings: &mut Vec<String>) -> Result<String, String> { string(value) }
fn curve(value: &Jval, _warnings: &mut Vec<String>) -> Result<Interp, String> { interpolation_value(value) }
fn optional_curve(value: &Jval, warnings: &mut Vec<String>) -> Result<Option<Interp>, String> {
    curve(value, warnings).map(Some)
}
fn tint(value: &Jval, warnings: &mut Vec<String>) -> Result<Color, String> {
    if let Jval::Number(value) = value {
        if !matches!(value.to_string().len(), 6 | 8) {
            warnings.push(format!("Colors should be strings, not numbers: '{value}'"));
        }
    }
    color(value)
}
fn optional_tint(value: &Jval, warnings: &mut Vec<String>) -> Result<Option<Color>, String> {
    tint(value, warnings).map(Some)
}
fn empty_renderer(
    _effect: &mut crate::entities::effect::EffectContainer<'_>,
    _draw: &mut crate::graphics::DrawList,
    _lights: &mut crate::graphics::light_renderer::LightRenderer,
    _lighting: &crate::graphics::light_renderer::Lighting,
) {}
