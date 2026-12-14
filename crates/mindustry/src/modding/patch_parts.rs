// Source: core/src/mindustry/mod/ContentParser.java (DrawPart, readFields)
// Source: core/src/mindustry/entities/part/{DrawPart,RegionPart}.java
use super::patch_fields::{Field, PatchObject, string};
use crate::{
    content::ContentRegistry,
    entities::part::{
        DrawPart, EffectSpawnerPart, FlarePart, HaloPart, HoverPart, PartKind, PartMove,
        RegionPart, ShapePart,
    },
    io::json_reader::Jval,
};

pub(super) fn draw_part(value: &Jval, registry: &ContentRegistry) -> Result<DrawPart, String> {
    draw_part_with(value, registry, assign_plain)
}

pub(super) fn draw_part_with(
    value: &Jval,
    registry: &ContentRegistry,
    assign: impl FnMut(Field<'_>, &Jval, &ContentRegistry) -> Result<(), String>,
) -> Result<DrawPart, String> {
    let Jval::Object(fields) = value else {
        return Err("DrawPart constructor requires an object".into());
    };
    let name = match fields.iter().find(|(key, _)| key.eq_ignore_ascii_case("type")) {
        None | Some((_, Jval::Null)) => String::new(),
        Some((_, value)) => string(value)?,
    };
    let mut chars = name.chars();
    let class = chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    });
    let mut part: DrawPart = match class.as_str() {
        "" | "RegionPart" => RegionPart::default().into(),
        "ShapePart" => ShapePart::default().into(),
        "HoverPart" => HoverPart::default().into(),
        "FlarePart" => FlarePart::default().into(),
        "HaloPart" => HaloPart::default().into(),
        "EffectSpawnerPart" => EffectSpawnerPart::default().into(),
        _ if super::block_class_map::CLASSES.iter().any(|(simple, _)| *simple == class) => {
            return Err(format!("Class '{name}' is not a concrete DrawPart"));
        }
        _ => {
            eprintln!("No type '{name}' found, defaulting to type 'RegionPart'");
            RegionPart::default().into()
        }
    };
    read_fields(&mut part, fields, registry, assign)?;
    Ok(part)
}

pub(super) fn part_move(value: &Jval, registry: &ContentRegistry) -> Result<PartMove, String> {
    let Jval::Object(fields) = value else {
        return Err("PartMove constructor requires an object".into());
    };
    let mut movement = PartMove::default();
    read_fields(&mut movement, fields, registry, assign_plain)?;
    Ok(movement)
}

pub(super) fn added<'a>(field: &Field<'_>, value: &'a Jval) -> Option<&'a Jval> {
    let (Field::Parts(_) | Field::PartArray(_) | Field::PartMoves(_), Jval::Object(entries)) =
        (field, value) else { return None };
    entries.iter().find(|(key, _)| key.eq_ignore_ascii_case("add")).map(|(_, added)| added)
}

fn assign_plain(field: Field<'_>, value: &Jval, registry: &ContentRegistry) -> Result<(), String> {
    match added(&field, value) {
        Some(values) => field.append(values, registry),
        None => field.assign(value, registry),
    }
}

fn read_fields(
    object: &mut dyn PatchObject,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
    mut assign: impl FnMut(Field<'_>, &Jval, &ContentRegistry) -> Result<(), String>,
) -> Result<(), String> {
    for (name, value) in fields {
        if name.eq_ignore_ascii_case("type") || name.eq_ignore_ascii_case("research") {
            continue;
        }
        let mut field = Field::Object(object);
        for segment in name.replace(' ', "_").split('.') {
            field = field.child(segment, registry)?;
        }
        assign(field, value, registry)?;
    }
    Ok(())
}

impl PatchObject for DrawPart {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match name {
            "turretShading" => Ok(Field::Bool(&mut self.turret_shading)),
            "under" => Ok(Field::Bool(&mut self.under)),
            "weaponIndex" => Ok(Field::I32(&mut self.weapon_index)),
            "recoilIndex" => Ok(Field::I32(&mut self.recoil_index)),
            _ => match &mut self.kind {
                PartKind::Region(part) => part.field(name),
                PartKind::Shape(part) => part.field(name),
                PartKind::Hover(part) => part.field(name),
                PartKind::Flare(part) => part.field(name),
                PartKind::Halo(part) => part.field(name),
                PartKind::EffectSpawner(part) => part.field(name),
            },
        }
    }
}

impl PatchObject for PartMove {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "progress" => Field::PartProgress(&mut self.progress),
            "x" => Field::F32(&mut self.x),
            "y" => Field::F32(&mut self.y),
            "gx" => Field::F32(&mut self.gx),
            "gy" => Field::F32(&mut self.gy),
            "rot" => Field::F32(&mut self.rot),
            _ => return Err(format!("Unknown PartMove field '{name}'")),
        })
    }
}

impl PatchObject for RegionPart {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "suffix" => Field::Text(&mut self.suffix),
            "name" => Field::OptionalText(&mut self.name),
            "heat" => Field::Text(&mut self.heat),
            "light" => Field::Text(&mut self.light),
            "regions" => Field::Regions(&mut self.regions),
            "outlines" => Field::Regions(&mut self.outlines),
            "mirror" => Field::Bool(&mut self.mirror),
            "outline" => Field::Bool(&mut self.outline),
            "replaceOutline" => Field::Bool(&mut self.replace_outline),
            "drawRegion" => Field::Bool(&mut self.draw_region),
            "heatLight" => Field::Bool(&mut self.heat_light),
            "clampProgress" => Field::Bool(&mut self.clamp_progress),
            "progress" => Field::PartProgress(&mut self.progress),
            "growProgress" => Field::PartProgress(&mut self.grow_progress),
            "heatProgress" => Field::PartProgress(&mut self.heat_progress),
            "blending" => Field::Blending(&mut self.blending),
            "layer" => Field::F32(&mut self.layer),
            "layerOffset" => Field::F32(&mut self.layer_offset),
            "heatLayerOffset" => Field::F32(&mut self.heat_layer_offset),
            "turretHeatLayer" => Field::F32(&mut self.turret_heat_layer),
            "outlineLayerOffset" => Field::F32(&mut self.outline_layer_offset),
            "x" => Field::F32(&mut self.x),
            "y" => Field::F32(&mut self.y),
            "xScl" => Field::F32(&mut self.x_scl),
            "yScl" => Field::F32(&mut self.y_scl),
            "rotation" => Field::F32(&mut self.rotation),
            "originX" => Field::F32(&mut self.origin_x),
            "originY" => Field::F32(&mut self.origin_y),
            "moveX" => Field::F32(&mut self.move_x),
            "moveY" => Field::F32(&mut self.move_y),
            "growX" => Field::F32(&mut self.grow_x),
            "growY" => Field::F32(&mut self.grow_y),
            "moveRot" => Field::F32(&mut self.move_rot),
            "heatLightOpacity" => Field::F32(&mut self.heat_light_opacity),
            "color" => Field::OptionalColor(&mut self.color),
            "colorTo" => Field::OptionalColor(&mut self.color_to),
            "mixColor" => Field::OptionalColor(&mut self.mix_color),
            "mixColorTo" => Field::OptionalColor(&mut self.mix_color_to),
            "heatColor" => Field::Color(&mut self.heat_color),
            "children" => Field::Parts(&mut self.children),
            "moves" => Field::PartMoves(&mut self.moves),
            _ => return Err(format!("Unknown RegionPart field '{name}'")),
        })
    }
}
