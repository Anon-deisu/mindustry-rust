// Source: core/src/mindustry/mod/ContentParser.java (DrawPart, PartProgress, parseProgressOp)
// Source: core/src/mindustry/entities/part/DrawPart.java
// Source: core/src/mindustry/entities/part/RegionPart.java
// Source: core/src/mindustry/entities/part/ShapePart.java
// Source: core/src/mindustry/entities/part/HaloPart.java
// Source: core/src/mindustry/entities/part/HoverPart.java
// Source: core/src/mindustry/entities/part/FlarePart.java
// Source: core/src/mindustry/entities/part/EffectSpawnerPart.java
use crate::{
    arc::math::Interp,
    content::ContentRegistry,
    ctype::{ContentType, ContentValue},
    entities::part::{
        DrawPart, EffectSpawnerPart, FlarePart, HaloPart, HoverPart, PartKind, PartMove,
        PartProgress, RegionPart, ShapePart,
    },
    graphics::draw::BlendMode,
    io::json_reader::Jval,
    modding::{
        block_content_fields::assign_declared,
        patch_draw::DrawField,
        patch_fields::{Field, number, string, unlockable},
    },
};
use std::collections::HashMap;

pub(crate) fn read_parts(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<Vec<DrawPart>, String> {
    let mut parts = Vec::new();
    read_seq(&mut parts, value, |item| {
        read_part(item, registry, warnings)
    })?;
    Ok(parts)
}

pub(in crate::modding) fn read_ammo_parts(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<HashMap<ContentValue, Vec<DrawPart>>, String> {
    let Jval::Object(entries) = value else {
        return Err("DrawTurret.ammoParts requires a content-to-parts object".into());
    };
    let mut result = HashMap::new();
    for (name, value) in entries {
        if name.eq_ignore_ascii_case("add") && matches!(value, Jval::Bool(true)) {
            continue;
        }
        let content = ammo_content(name, registry)?;
        // Map values are DrawPart[], not Seq<DrawPart>: only the map itself can merge.
        let parts = array(value)?
            .iter()
            .map(|item| read_part(item, registry, warnings))
            .collect::<Result<_, _>>()?;
        result.insert(content, parts);
    }
    Ok(result)
}

pub(in crate::modding) fn ammo_content(
    name: &str,
    registry: &ContentRegistry,
) -> Result<ContentValue, String> {
    let key = unlockable(name, registry)?;
    Ok(if key.content_type == ContentType::Block {
        ContentValue::Block(registry.block_reference(key.id))
    } else {
        ContentValue::Other(key)
    })
}

pub(in crate::modding) fn read_blending(value: &Jval) -> Result<BlendMode, String> {
    match string(value)?.as_str() {
        "normal" => Ok(BlendMode::Normal),
        "additive" => Ok(BlendMode::Additive),
        "disabled" => Ok(BlendMode::Disabled),
        name => Err(format!("Unknown Blending field '{name}'")),
    }
}

// Arc JsonValue.get is case-insensitive; reflected Java field names are not.
fn get<'a>(value: &'a Jval, name: &str) -> Option<&'a Jval> {
    let Jval::Object(fields) = value else {
        return None;
    };
    fields
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

fn array(value: &Jval) -> Result<&[Jval], String> {
    match value {
        Jval::Array(items) => Ok(items),
        _ => Err("Expected an array".into()),
    }
}

fn read_seq<T>(
    target: &mut Vec<T>,
    value: &Jval,
    mut read: impl FnMut(&Jval) -> Result<T, String>,
) -> Result<(), String> {
    let add = get(value, "add");
    let items = array(add.unwrap_or(value))?;
    if add.is_none() {
        target.clear();
    }
    for item in items {
        target.push(read(item)?);
    }
    Ok(())
}

pub(in crate::modding) fn read_part(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<DrawPart, String> {
    use PartKind::*;
    let Jval::Object(fields) = value else {
        return Err("DrawPart requires an object".into());
    };
    let name = match get(value, "type") {
        Some(t @ (Jval::String(_) | Jval::Number(_) | Jval::Bool(_))) => string(t)?,
        _ => String::new(),
    };
    let class = super::resolve_nested(&name, "RegionPart", warnings, registry);
    let mut part: DrawPart = match class {
        "RegionPart" => RegionPart::default().into(),
        "ShapePart" => ShapePart::default().into(),
        "HaloPart" => HaloPart::default().into(),
        "HoverPart" => HoverPart::default().into(),
        "FlarePart" => FlarePart::default().into(),
        "EffectSpawnerPart" => EffectSpawnerPart::default().into(),
        _ => return Err(format!("'{class}' is not a concrete DrawPart")),
    };
    for (name, value) in fields {
        if name.eq_ignore_ascii_case("type") || name.eq_ignore_ascii_case("research") {
            continue;
        }
        let name = name.as_str();
        match (&mut part.kind, name) {
            (Region(p), "children") => {
                read_seq(&mut p.children, value, |v| read_part(v, registry, warnings))?;
                continue;
            }
            (Region(p), "moves") => {
                read_seq(&mut p.moves, value, |v| read_move(v, registry, warnings))?;
                continue;
            }
            (Region(_), "childParam") => {
                return Err("RegionPart.childParam is per-draw scratch state".into());
            }
            _ => {}
        }
        let Some(field) = part_field(&mut part, name, None) else {
            warnings.push(format!("Unknown field '{name}' for class '{class}'"));
            continue;
        };
        let field = match field {
            Field::OptionalColor(color) if !matches!(value, Jval::Null) => {
                Field::Color(color.get_or_insert_default())
            }
            field => field,
        };
        assign_declared(field, value, registry, warnings)?;
    }
    Ok(part)
}

/// Both constructor parsing and DataPatcher.resolve address the same fields.
/// Looking up a nullable color must not construct a new Color for a snapshot.
pub(in crate::modding) fn part_field<'a>(
    part: &'a mut DrawPart,
    name: &str,
    parent: Option<&'a str>,
) -> Option<Field<'a>> {
    use PartKind::*;
    Some(match (&mut part.kind, name) {
        (_, "turretShading") => Field::Bool(&mut part.turret_shading),
        (_, "under") => Field::Bool(&mut part.under),
        (_, "weaponIndex") => Field::I32(&mut part.weapon_index),
        (_, "recoilIndex") => Field::I32(&mut part.recoil_index),
        (Region(p), "progress") => Field::Draw(DrawField::Progress(&mut p.progress)),
        (Region(p), "growProgress") => Field::Draw(DrawField::Progress(&mut p.grow_progress)),
        (Region(p), "heatProgress") => Field::Draw(DrawField::Progress(&mut p.heat_progress)),
        (Region(p), "children") => Field::Draw(DrawField::Parts(&mut p.children, parent)),
        (Region(p), "moves") => Field::Draw(DrawField::Moves(&mut p.moves)),
        (Region(p), "blending") => Field::Draw(DrawField::Blending(&mut p.blending)),
        (Region(p), "regions") => Field::Draw(DrawField::Regions(&mut p.regions)),
        (Region(p), "outlines") => Field::Draw(DrawField::Regions(&mut p.outlines)),
        (Region(p), "suffix") => Field::Text(&mut p.suffix),
        (Region(p), "name") => Field::OptionalText(&mut p.name),
        (Region(p), "heat") => Field::Text(&mut p.heat),
        (Region(p), "light") => Field::Text(&mut p.light),
        (Region(p), "mirror") => Field::Bool(&mut p.mirror),
        (Region(p), "outline") => Field::Bool(&mut p.outline),
        (Region(p), "replaceOutline") => Field::Bool(&mut p.replace_outline),
        (Region(p), "drawRegion") => Field::Bool(&mut p.draw_region),
        (Region(p), "heatLight") => Field::Bool(&mut p.heat_light),
        (Region(p), "clampProgress") => Field::Bool(&mut p.clamp_progress),
        (Region(p), "layer") => Field::F32(&mut p.layer),
        (Region(p), "layerOffset") => Field::F32(&mut p.layer_offset),
        (Region(p), "heatLayerOffset") => Field::F32(&mut p.heat_layer_offset),
        (Region(p), "turretHeatLayer") => Field::F32(&mut p.turret_heat_layer),
        (Region(p), "outlineLayerOffset") => Field::F32(&mut p.outline_layer_offset),
        (Region(p), "x") => Field::F32(&mut p.x),
        (Region(p), "y") => Field::F32(&mut p.y),
        (Region(p), "xScl") => Field::F32(&mut p.x_scl),
        (Region(p), "yScl") => Field::F32(&mut p.y_scl),
        (Region(p), "rotation") => Field::F32(&mut p.rotation),
        (Region(p), "originX") => Field::F32(&mut p.origin_x),
        (Region(p), "originY") => Field::F32(&mut p.origin_y),
        (Region(p), "moveX") => Field::F32(&mut p.move_x),
        (Region(p), "moveY") => Field::F32(&mut p.move_y),
        (Region(p), "growX") => Field::F32(&mut p.grow_x),
        (Region(p), "growY") => Field::F32(&mut p.grow_y),
        (Region(p), "moveRot") => Field::F32(&mut p.move_rot),
        (Region(p), "heatLightOpacity") => Field::F32(&mut p.heat_light_opacity),
        (Region(p), "color") => Field::OptionalColor(&mut p.color),
        (Region(p), "colorTo") => Field::OptionalColor(&mut p.color_to),
        (Region(p), "mixColor") => Field::OptionalColor(&mut p.mix_color),
        (Region(p), "mixColorTo") => Field::OptionalColor(&mut p.mix_color_to),
        (Region(p), "heatColor") => Field::Color(&mut p.heat_color),

        (Shape(p), "progress") => Field::Draw(DrawField::Progress(&mut p.progress)),
        (Shape(p), "circle") => Field::Bool(&mut p.circle),
        (Shape(p), "hollow") => Field::Bool(&mut p.hollow),
        (Shape(p), "sides") => Field::I32(&mut p.sides),
        (Shape(p), "radius") => Field::F32(&mut p.radius),
        (Shape(p), "radiusTo") => Field::F32(&mut p.radius_to),
        (Shape(p), "stroke") => Field::F32(&mut p.stroke),
        (Shape(p), "strokeTo") => Field::F32(&mut p.stroke_to),
        (Shape(p), "x") => Field::F32(&mut p.x),
        (Shape(p), "y") => Field::F32(&mut p.y),
        (Shape(p), "rotation") => Field::F32(&mut p.rotation),
        (Shape(p), "moveX") => Field::F32(&mut p.move_x),
        (Shape(p), "moveY") => Field::F32(&mut p.move_y),
        (Shape(p), "moveRot") => Field::F32(&mut p.move_rot),
        (Shape(p), "rotateSpeed") => Field::F32(&mut p.rotate_speed),
        (Shape(p), "color") => Field::OptionalColor(&mut p.color),
        (Shape(p), "colorTo") => Field::OptionalColor(&mut p.color_to),
        (Shape(p), "mirror") => Field::Bool(&mut p.mirror),
        (Shape(p), "clampProgress") => Field::Bool(&mut p.clamp_progress),
        (Shape(p), "layer") => Field::F32(&mut p.layer),
        (Shape(p), "layerOffset") => Field::F32(&mut p.layer_offset),

        (Halo(p), "progress") => Field::Draw(DrawField::Progress(&mut p.progress)),
        (Halo(p), "hollow") => Field::Bool(&mut p.hollow),
        (Halo(p), "tri") => Field::Bool(&mut p.tri),
        (Halo(p), "shapes") => Field::I32(&mut p.shapes),
        (Halo(p), "sides") => Field::I32(&mut p.sides),
        (Halo(p), "radius") => Field::F32(&mut p.radius),
        (Halo(p), "radiusTo") => Field::F32(&mut p.radius_to),
        (Halo(p), "stroke") => Field::F32(&mut p.stroke),
        (Halo(p), "strokeTo") => Field::F32(&mut p.stroke_to),
        (Halo(p), "triLength") => Field::F32(&mut p.tri_length),
        (Halo(p), "triLengthTo") => Field::F32(&mut p.tri_length_to),
        (Halo(p), "haloRadius") => Field::F32(&mut p.halo_radius),
        (Halo(p), "haloRadiusTo") => Field::F32(&mut p.halo_radius_to),
        (Halo(p), "x") => Field::F32(&mut p.x),
        (Halo(p), "y") => Field::F32(&mut p.y),
        (Halo(p), "shapeRotation") => Field::F32(&mut p.shape_rotation),
        (Halo(p), "moveX") => Field::F32(&mut p.move_x),
        (Halo(p), "moveY") => Field::F32(&mut p.move_y),
        (Halo(p), "shapeMoveRot") => Field::F32(&mut p.shape_move_rot),
        (Halo(p), "haloRotateSpeed") => Field::F32(&mut p.halo_rotate_speed),
        (Halo(p), "haloRotation") => Field::F32(&mut p.halo_rotation),
        (Halo(p), "rotateSpeed") => Field::F32(&mut p.rotate_speed),
        (Halo(p), "color") => Field::OptionalColor(&mut p.color),
        (Halo(p), "colorTo") => Field::OptionalColor(&mut p.color_to),
        (Halo(p), "mirror") => Field::Bool(&mut p.mirror),
        (Halo(p), "clampProgress") => Field::Bool(&mut p.clamp_progress),
        (Halo(p), "layer") => Field::F32(&mut p.layer),
        (Halo(p), "layerOffset") => Field::F32(&mut p.layer_offset),

        (Hover(p), "radius") => Field::F32(&mut p.radius),
        (Hover(p), "x") => Field::F32(&mut p.x),
        (Hover(p), "y") => Field::F32(&mut p.y),
        (Hover(p), "rotation") => Field::F32(&mut p.rotation),
        (Hover(p), "phase") => Field::F32(&mut p.phase),
        (Hover(p), "stroke") => Field::F32(&mut p.stroke),
        (Hover(p), "minStroke") => Field::F32(&mut p.min_stroke),
        (Hover(p), "circles") => Field::I32(&mut p.circles),
        (Hover(p), "sides") => Field::I32(&mut p.sides),
        (Hover(p), "color") => Field::Color(&mut p.color),
        (Hover(p), "mirror") => Field::Bool(&mut p.mirror),
        (Hover(p), "layer") => Field::F32(&mut p.layer),
        (Hover(p), "layerOffset") => Field::F32(&mut p.layer_offset),

        (Flare(p), "progress") => Field::Draw(DrawField::Progress(&mut p.progress)),
        (Flare(p), "sides") => Field::I32(&mut p.sides),
        (Flare(p), "radius") => Field::F32(&mut p.radius),
        (Flare(p), "radiusTo") => Field::F32(&mut p.radius_to),
        (Flare(p), "stroke") => Field::F32(&mut p.stroke),
        (Flare(p), "innerScl") => Field::F32(&mut p.inner_scl),
        (Flare(p), "innerRadScl") => Field::F32(&mut p.inner_rad_scl),
        (Flare(p), "x") => Field::F32(&mut p.x),
        (Flare(p), "y") => Field::F32(&mut p.y),
        (Flare(p), "rotation") => Field::F32(&mut p.rotation),
        (Flare(p), "rotMove") => Field::F32(&mut p.rot_move),
        (Flare(p), "spinSpeed") => Field::F32(&mut p.spin_speed),
        (Flare(p), "followRotation") => Field::Bool(&mut p.follow_rotation),
        (Flare(p), "color1") => Field::Color(&mut p.color1),
        (Flare(p), "color2") => Field::Color(&mut p.color2),
        (Flare(p), "clampProgress") => Field::Bool(&mut p.clamp_progress),
        (Flare(p), "layer") => Field::F32(&mut p.layer),

        (EffectSpawner(p), "progress") => Field::Draw(DrawField::Progress(&mut p.progress)),
        (EffectSpawner(p), "x") => Field::F32(&mut p.x),
        (EffectSpawner(p), "y") => Field::F32(&mut p.y),
        (EffectSpawner(p), "width") => Field::F32(&mut p.width),
        (EffectSpawner(p), "height") => Field::F32(&mut p.height),
        (EffectSpawner(p), "rotation") => Field::F32(&mut p.rotation),
        (EffectSpawner(p), "mirror") => Field::Bool(&mut p.mirror),
        (EffectSpawner(p), "effectRot") => Field::F32(&mut p.effect_rot),
        (EffectSpawner(p), "effectRandRot") => Field::F32(&mut p.effect_rand_rot),
        (EffectSpawner(p), "effectInterval") => Field::F32(&mut p.effect_interval),
        (EffectSpawner(p), "effectIntervalFrom") => Field::F32(&mut p.effect_interval_from),
        (EffectSpawner(p), "effectChance") => Field::F32(&mut p.effect_chance),
        (EffectSpawner(p), "effect") => Field::EffectName(&mut p.effect),
        (EffectSpawner(p), "effectColor") => Field::Color(&mut p.effect_color),
        (EffectSpawner(p), "useProgress") => Field::Bool(&mut p.use_progress),
        (EffectSpawner(p), "debugDraw") => Field::Bool(&mut p.debug_draw),
        (EffectSpawner(p), "effectIntervalState") => Field::F32Cell(&p.effect_interval_state),
        _ => return None,
    })
}

pub(in crate::modding) fn read_move(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<PartMove, String> {
    let Jval::Object(fields) = value else {
        return Err("PartMove requires an object".into());
    };
    // Arc resolves a "class" tag before reading fields. PartMove is not a
    // JsonSerializable or AllowSerialization class and has no class tag.
    if let Some(class @ (Jval::String(_) | Jval::Number(_) | Jval::Bool(_))) = get(value, "class") {
        return Err(format!(
            "Cannot deserialize PartMove class '{}'",
            string(class)?
        ));
    }
    let mut movement = PartMove::default();
    for (name, value) in fields {
        // PartMove uses Arc Json.readFields, not ContentParser.readFields.
        if let Some(field) = move_field(&mut movement, name) {
            assign_declared(field, value, registry, warnings)?;
        }
    }
    Ok(movement)
}

pub(in crate::modding) fn move_field<'a>(
    movement: &'a mut PartMove,
    name: &str,
) -> Option<Field<'a>> {
    Some(match name {
        "progress" => Field::Draw(DrawField::Progress(&mut movement.progress)),
        "x" => Field::F32(&mut movement.x),
        "y" => Field::F32(&mut movement.y),
        "gx" => Field::F32(&mut movement.gx),
        "gy" => Field::F32(&mut movement.gy),
        "rot" => Field::F32(&mut movement.rot),
        _ => return None,
    })
}

fn operation(value: &Jval) -> Option<&Jval> {
    get(value, "operation").or_else(|| get(value, "op"))
}

pub(in crate::modding) fn read_progress(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<PartProgress, String> {
    let name = match value {
        Jval::Number(_) => return Ok(PartProgress::constant(number(value)? as f32)),
        Jval::String(name) => name,
        _ => {
            let Some(Jval::String(name)) = get(value, "type") else {
                return Err(concat!(
                    "PartProgress object need a 'type' string field. ",
                    "Check the PartProgress class for a list of constants."
                )
                .into());
            };
            name
        }
    };
    let mut base = match name.as_str() {
        "reload" => PartProgress::Reload,
        "smoothReload" => PartProgress::SmoothReload,
        "warmup" => PartProgress::Warmup,
        "charge" => PartProgress::Charge,
        "recoil" => PartProgress::Recoil,
        "heat" => PartProgress::Heat,
        "life" => PartProgress::Life,
        "time" => PartProgress::Time,
        _ => return Err(format!("Unknown PartProgress field '{name}'")),
    };
    if let Some(op) = operation(value) {
        return apply_operation(base, op, value, registry);
    }
    if let Some(ops) = get(value, "operations").or_else(|| get(value, "ops")) {
        let Jval::Array(items) = ops else {
            return Err("Chained PartProgress operations must be an array.".into());
        };
        for item in items {
            let op = operation(item).ok_or("Missing PartProgress operation")?;
            base = apply_operation(base, op, item, registry)?;
        }
    }
    Ok(base)
}

// Progress operations use JsonValue.getFloat directly, including boolean values.
fn progress_float(value: &Jval) -> Result<f32, String> {
    match value {
        Jval::Bool(v) => Ok(u8::from(*v) as f32),
        Jval::String(v) => {
            let v = v.trim();
            v.strip_suffix(['f', 'F', 'd', 'D'])
                .unwrap_or(v)
                .parse()
                .map_err(|_| format!("Invalid PartProgress float '{v}'"))
        }
        _ => Ok(number(value)? as f32),
    }
}

fn apply_operation(
    base: PartProgress,
    op: &Jval,
    data: &Jval,
    registry: &ContentRegistry,
) -> Result<PartProgress, String> {
    let op = string(op)?;
    let required = |key: &str| {
        get(data, key).ok_or_else(|| format!("PartProgress operation '{op}' requires '{key}'"))
    };
    let float = |key: &str| progress_float(required(key)?);
    let optional = |key: &str| match get(data, key) {
        Some(v @ (Jval::String(_) | Jval::Number(_) | Jval::Bool(_))) => progress_float(v),
        _ => Ok(0.0),
    };
    let other = || read_progress(required("other")?, registry);
    Ok(match op.as_str() {
        "inv" => base.inv(),
        "slope" => base.slope(),
        "clamp" => base.clamp(),
        "delay" => base.delay(float("amount")?),
        "sustain" => base.sustain(optional("offset")?, optional("grow")?, float("sustain")?),
        "shorten" => base.shorten(float("amount")?),
        "compress" => base.compress(float("start")?, float("end")?),
        "add" if get(data, "amount").is_some() => base.add(float("amount")?),
        "add" => base.add_progress(other()?),
        "blend" => base.blend(other()?, float("amount")?),
        "mul" if get(data, "amount").is_some() => base.mul(float("amount")?),
        "mul" => base.mul_progress(other()?),
        "min" => base.min(other()?),
        "sin" => base.sin(
            get(data, "offset")
                .map(progress_float)
                .transpose()?
                .unwrap_or(0.0),
            float("scl")?,
            float("mag")?,
        ),
        "absin" => base.absin(float("scl")?, float("mag")?),
        "mod" => base.modulo(float("amount")?),
        "loop" => base.looping(float("time")?),
        "curve" => {
            if let Some(value) = get(data, "interp") {
                let mut interp = Interp::LINEAR;
                Field::InterpValue(&mut interp).assign(value, registry)?;
                base.curve_interp(interp)
            } else {
                base.curve(float("offset")?, float("duration")?)
            }
        }
        _ => {
            return Err(format!(
                "Unknown operation '{op}', check PartProgress class for a list of methods."
            ));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::math::Rand,
        entities::part::{PartEffectContext, PartParams},
        io::json_reader::parse_document,
        modding::block_content::production::read_drawer,
        world::{Block, BlockClass, BlockStore, draw::DrawerKind},
    };

    #[test]
    fn turret_parts_keep_payload_identity_and_drive_mirrored_child_effects() {
        let mut registry = ContentRegistry::new();
        registry.set_current_mod(Some("demo".into()));
        let id = registry.register(ContentType::Block, "demo-shell").unwrap();
        let mut blocks = BlockStore::new();
        let shell = blocks.declare(Block::new(id, "demo-shell"), BlockClass::Block);
        registry.bind_block(shell.clone());
        let value = parse_document(
            r#"{
                "type": "DrawTurret",
                "ammoParts": {"add": true, "shell": [{"type": "shapePart", "radius": 7}]},
                "parts": {"add": [{
                    "mirror": true, "moveX": 8,
                    "progress": {"type": "warmup", "ops": [
                        {"op": "delay", "amount": 0.5},
                        {"operation": "curve", "interp": "pow2In"},
                        {"op": "add", "other": {"type": "reload", "op": "inv"}}
                    ]},
                    "moves": [{"progress": "heat", "x": 4}],
                    "children": [{"type": "EffectSpawnerPart", "effect": "smoke", "effectInterval": 1}]
                }]}
            }"#,
        )
        .unwrap();
        let mut warnings = Vec::new();
        let drawer = read_drawer(&value, &registry, &mut warnings).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let DrawerKind::Turret(turret) = drawer.kind else {
            panic!("Expected DrawTurret");
        };
        let ammo = &turret.ammo_parts[&ContentValue::Block(shell)];
        assert!(matches!(&ammo[0].kind, PartKind::Shape(p) if p.radius == 7.0));

        let params = PartParams {
            rotation: 90.0,
            warmup: 0.75,
            reload: 0.5,
            heat: 0.5,
            ..Default::default()
        };
        let mut events = Vec::new();
        turret.parts[0].spawn_effects(
            &params,
            &mut PartEffectContext {
                time: 0.0,
                delta: 1.0,
                paused: false,
                random: &mut Rand::new(1),
                events: &mut events,
            },
        );
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].effect, "smoke");
        assert_eq!([events[0].x, events[1].x], [8.0, -8.0]);
    }
}
