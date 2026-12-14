// Source: core/src/mindustry/mod/ContentParser.java (PartProgress and parseProgressOp)
use super::patch_fields::{interpolation_value, number, string};
use crate::{entities::part::PartProgress, io::json_reader::Jval};

pub(super) fn part_progress(value: &Jval) -> Result<PartProgress, String> {
    match value {
        Jval::String(name) => return progress_field(name),
        Jval::Number(_) => return Ok(PartProgress::constant(float(value)?)),
        _ => {}
    }

    let kind = get(value, "type").ok_or(
        "PartProgress object need a 'type' string field. Check the PartProgress class for a list of constants.",
    )?;
    let mut base = progress_field(&string(kind)?)?;
    if let Some(op) = operation(value) {
        return parse_progress_op(base, &string(op)?, value);
    }
    if let Some(ops) = get(value, "operations").or_else(|| get(value, "ops")) {
        let Jval::Array(ops) = ops else {
            return Err("Chained PartProgress operations must be an array.".into());
        };
        for step in ops {
            let op = operation(step).ok_or("Chained PartProgress step requires 'operation' or 'op'.")?;
            base = parse_progress_op(base, &string(op)?, step)?;
        }
    }
    Ok(base)
}

fn progress_field(name: &str) -> Result<PartProgress, String> {
    Ok(match name {
        "reload" => PartProgress::Reload,
        "smoothReload" => PartProgress::SmoothReload,
        "warmup" => PartProgress::Warmup,
        "charge" => PartProgress::Charge,
        "recoil" => PartProgress::Recoil,
        "heat" => PartProgress::Heat,
        "life" => PartProgress::Life,
        "time" => PartProgress::Time,
        _ => return Err(format!("Unknown PartProgress field '{name}'")),
    })
}

// Arc JsonValue.get returns the first case-insensitive match.
fn get<'a>(data: &'a Jval, name: &str) -> Option<&'a Jval> {
    let Jval::Object(fields) = data else { return None };
    fields.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value)
}

fn operation(data: &Jval) -> Option<&Jval> {
    get(data, "operation").or_else(|| get(data, "op"))
}

fn float(value: &Jval) -> Result<f32, String> {
    match value {
        Jval::Bool(value) => Ok(u8::from(*value) as f32),
        _ => Ok(number(value)? as f32),
    }
}

fn parse_progress_op(base: PartProgress, op: &str, data: &Jval) -> Result<PartProgress, String> {
    let required = |name: &str| get(data, name).ok_or_else(|| format!("Named value not found: {name}"));
    let scalar = |name: &str| float(required(name)?);
    let other = || part_progress(required("other")?);
    // JsonValue.getFloat(name, 0f) also uses the default for null and containers.
    let sustain_param = |name: &str| match get(data, name) {
        None | Some(Jval::Null | Jval::Array(_) | Jval::Object(_)) => Ok(0.0),
        Some(value) => float(value),
    };
    Ok(match op {
        "inv" => base.inv(),
        "slope" => base.slope(),
        "clamp" => base.clamp(),
        "delay" => base.delay(scalar("amount")?),
        "sustain" => base.sustain(sustain_param("offset")?, sustain_param("grow")?, scalar("sustain")?),
        "shorten" => base.shorten(scalar("amount")?),
        "compress" => base.compress(scalar("start")?, scalar("end")?),
        "add" => match get(data, "amount") {
            Some(value) => base.add(float(value)?),
            None => base.add_progress(other()?),
        },
        "blend" => base.blend(other()?, scalar("amount")?),
        "mul" => match get(data, "amount") {
            Some(value) => base.mul(float(value)?),
            None => base.mul_progress(other()?),
        },
        "min" => base.min(other()?),
        "sin" => base.sin(get(data, "offset").map(float).transpose()?.unwrap_or(0.0), scalar("scl")?, scalar("mag")?),
        "absin" => base.absin(scalar("scl")?, scalar("mag")?),
        "mod" => base.modulo(scalar("amount")?),
        "loop" => base.looping(scalar("time")?),
        "curve" => match get(data, "interp") {
            Some(value) => base.curve_interp(interpolation_value(value)?),
            None => base.curve(scalar("offset")?, scalar("duration")?),
        },
        _ => return Err(format!("Unknown operation '{op}', check PartProgress class for a list of methods.")),
    })
}
