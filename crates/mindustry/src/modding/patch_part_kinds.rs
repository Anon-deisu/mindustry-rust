// Source: core/src/mindustry/entities/part/{Shape,Hover,Flare,Halo,EffectSpawner}Part.java
use crate::entities::part::{EffectSpawnerPart, FlarePart, HaloPart, HoverPart, ShapePart};
use crate::modding::patch_fields::{Field, PatchObject};

macro_rules! part_fields {
    ($part:ident, $( $name:literal => $variant:ident($field:ident) ),* $(,)?) => {
        impl PatchObject for $part {
            fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
                Ok(match name {
                    $( $name => Field::$variant(&mut self.$field), )*
                    _ => return Err(format!("Unknown {} field '{name}'", stringify!($part))),
                })
            }
        }
    };
}

part_fields!(ShapePart,
    "circle" => Bool(circle),
    "hollow" => Bool(hollow),
    "sides" => I32(sides),
    "radius" => F32(radius),
    "radiusTo" => F32(radius_to),
    "stroke" => F32(stroke),
    "strokeTo" => F32(stroke_to),
    "x" => F32(x),
    "y" => F32(y),
    "rotation" => F32(rotation),
    "moveX" => F32(move_x),
    "moveY" => F32(move_y),
    "moveRot" => F32(move_rot),
    "rotateSpeed" => F32(rotate_speed),
    "color" => OptionalColor(color),
    "colorTo" => OptionalColor(color_to),
    "mirror" => Bool(mirror),
    "clampProgress" => Bool(clamp_progress),
    "progress" => PartProgress(progress),
    "layer" => F32(layer),
    "layerOffset" => F32(layer_offset),
);

part_fields!(HoverPart,
    "radius" => F32(radius),
    "x" => F32(x),
    "y" => F32(y),
    "rotation" => F32(rotation),
    "phase" => F32(phase),
    "stroke" => F32(stroke),
    "minStroke" => F32(min_stroke),
    "circles" => I32(circles),
    "sides" => I32(sides),
    "color" => Color(color),
    "mirror" => Bool(mirror),
    "layer" => F32(layer),
    "layerOffset" => F32(layer_offset),
);

part_fields!(FlarePart,
    "sides" => I32(sides),
    "radius" => F32(radius),
    "radiusTo" => F32(radius_to),
    "stroke" => F32(stroke),
    "innerScl" => F32(inner_scl),
    "innerRadScl" => F32(inner_rad_scl),
    "x" => F32(x),
    "y" => F32(y),
    "rotation" => F32(rotation),
    "rotMove" => F32(rot_move),
    "spinSpeed" => F32(spin_speed),
    "followRotation" => Bool(follow_rotation),
    "color1" => Color(color1),
    "color2" => Color(color2),
    "clampProgress" => Bool(clamp_progress),
    "progress" => PartProgress(progress),
    "layer" => F32(layer),
);

part_fields!(HaloPart,
    "hollow" => Bool(hollow),
    "tri" => Bool(tri),
    "shapes" => I32(shapes),
    "sides" => I32(sides),
    "radius" => F32(radius),
    "radiusTo" => F32(radius_to),
    "stroke" => F32(stroke),
    "strokeTo" => F32(stroke_to),
    "triLength" => F32(tri_length),
    "triLengthTo" => F32(tri_length_to),
    "haloRadius" => F32(halo_radius),
    "haloRadiusTo" => F32(halo_radius_to),
    "x" => F32(x),
    "y" => F32(y),
    "shapeRotation" => F32(shape_rotation),
    "moveX" => F32(move_x),
    "moveY" => F32(move_y),
    "shapeMoveRot" => F32(shape_move_rot),
    "haloRotateSpeed" => F32(halo_rotate_speed),
    "haloRotation" => F32(halo_rotation),
    "rotateSpeed" => F32(rotate_speed),
    "color" => OptionalColor(color),
    "colorTo" => OptionalColor(color_to),
    "mirror" => Bool(mirror),
    "clampProgress" => Bool(clamp_progress),
    "progress" => PartProgress(progress),
    "layer" => F32(layer),
    "layerOffset" => F32(layer_offset),
);

part_fields!(EffectSpawnerPart,
    "x" => F32(x),
    "y" => F32(y),
    "width" => F32(width),
    "height" => F32(height),
    "rotation" => F32(rotation),
    "mirror" => Bool(mirror),
    "effectRot" => F32(effect_rot),
    "effectRandRot" => F32(effect_rand_rot),
    "effectInterval" => F32(effect_interval),
    "effectIntervalFrom" => F32(effect_interval_from),
    "effectChance" => F32(effect_chance),
    "effect" => EffectName(effect),
    "effectColor" => Color(effect_color),
    "useProgress" => Bool(use_progress),
    "progress" => PartProgress(progress),
    "debugDraw" => Bool(debug_draw),
    "effectIntervalState" => F32Cell(effect_interval_state),
);
