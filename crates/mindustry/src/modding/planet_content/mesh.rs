// Source: core/src/mindustry/mod/ContentParser.java (parseMesh, parseMeshes, Mat3D)
use crate::{
    arc::{graphics::Color, math::{Mat, Vec3}},
    graphics::g3d::camera::{IDENTITY, Matrix4, multiply, transform},
    io::json_reader::Jval,
    modding::patch_fields::{array, color, integer, number, string},
    type_::planet::{CloudMeshSpec, ParsedMeshSpec},
};

struct Fields<'a>(&'a [(String, Jval)]);

impl<'a> Fields<'a> {
    fn get(&self, key: &str) -> Option<&'a Jval> {
        self.0.iter().find(|(name, _)| name == key).map(|(_, value)| value)
    }

    fn required(&self, key: &str) -> Result<&'a Jval, String> {
        self.get(key).ok_or_else(|| format!("Mesh property '{key}' is required"))
    }

    fn int(&self, key: &str, default: i32) -> Result<i32, String> {
        self.get(key).map(integer).transpose().map(|value| value.unwrap_or(default))
    }

    fn float(&self, key: &str, default: f32) -> Result<f32, String> {
        self.get(key).map(number).transpose().map(|value| value.map_or(default, |n| n as f32))
    }

    fn divisions(&self, default: i32) -> Result<i32, String> {
        let divisions = self.int("divisions", default)?;
        if divisions < 0 {
            return Err(format!("Invalid PlanetGrid division: {divisions}"));
        }
        Ok(divisions)
    }

    fn color(&self, key: &str) -> Result<Color, String> {
        self.get(key).or_else(|| self.get("color")).map(color).transpose()
            .map(|value| value.unwrap_or(Color::WHITE))
    }
}

fn multi(values: &[Jval]) -> Result<ParsedMeshSpec, String> {
    Ok(ParsedMeshSpec::Multi(values.iter().map(parse).collect::<Result<_, _>>()?))
}

/// Called from the graphical mesh loader, not during content declaration.
pub(crate) fn parse(value: &Jval) -> Result<ParsedMeshSpec, String> {
    let data = match value {
        Jval::Array(values) => return multi(values),
        Jval::Object(fields) => Fields(fields),
        _ => return Err("Meshes must be objects.".into()),
    };
    let mut name = data.get("type").map(string).transpose()?.unwrap_or_else(|| "NoiseMesh".into());
    if let Some(first) = name.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    Ok(match name.as_str() {
        "NoiseMesh" => ParsedMeshSpec::Noise {
            seed: data.int("seed", 0)?,
            divisions: data.divisions(1)?,
            radius: data.float("radius", 1.0)?,
            octaves: data.int("octaves", 1)?,
            persistence: data.float("persistence", 0.5)?,
            scale: data.float("scale", 1.0)?,
            mag: data.float("mag", 0.5)?,
            color1: data.color("color1")?,
            color2: data.color("color2")?,
            color_octaves: data.int("colorOct", 1)?,
            color_persistence: data.float("colorPersistence", 0.5)?,
            color_scale: data.float("colorScale", 1.0)?,
            color_threshold: data.float("colorThreshold", 0.5)?,
        },
        "SunMesh" => {
            let colors = array(data.required("colors")?)?.iter().map(color)
                .collect::<Result<Vec<_>, _>>()?;
            if colors.is_empty() {
                return Err("SunMesh requires a non-empty color palette".into());
            }
            ParsedMeshSpec::Sun {
                divisions: data.divisions(1)?,
                octaves: data.int("octaves", 1)? as f64,
                persistence: data.float("persistence", 0.5)? as f64,
                scale: data.float("scl", 1.0)? as f64,
                power: data.float("pow", 1.0)? as f64,
                mag: data.float("mag", 0.5)? as f64,
                color_scale: data.float("colorScale", 1.0)?,
                colors,
            }
        }
        "HexSkyMesh" => ParsedMeshSpec::Sky(CloudMeshSpec {
            seed: data.int("seed", 0)?,
            speed: data.float("speed", 0.0)?,
            radius: data.float("radius", 1.0)?,
            divisions: data.divisions(3)?,
            color: data.color("color")?,
            octaves: data.int("octaves", 1)?,
            persistence: data.float("persistence", 0.5)?,
            scale: data.float("scale", 1.0)?,
            threshold: data.float("thresh", 0.5)?,
        }),
        "MultiMesh" => return multi(array(data.required("meshes")?)?),
        "MatMesh" => ParsedMeshSpec::Mat {
            mesh: Box::new(parse(data.required("mesh")?)?),
            matrix: matrix(data.get("mat"))?,
        },
        _ => return Err(format!("Unknown mesh type: {name}")),
    })
}

fn matrix(value: Option<&Jval>) -> Result<Matrix4, String> {
    let data = match value {
        None | Some(Jval::Null) => return Ok(IDENTITY),
        Some(Jval::Array(values)) if values.len() == 3 => {
            let v = Vec3::new(number(&values[0])? as f32, number(&values[1])? as f32, number(&values[2])? as f32);
            return Ok(transform(v, 0.0));
        }
        Some(Jval::Object(fields)) => Fields(fields),
        _ => return Err("Expected matrix object or three translation coordinates".into()),
    };
    let xyz = Vec3::new(data.float("x", 0.0)?, data.float("y", 0.0)?, data.float("z", 0.0)?);
    if ["x", "y", "z"].iter().all(|key| data.get(key).is_some()) {
        return Ok(transform(xyz, 0.0));
    }

    // ContentParser reads the vector from the containing object, not the child.
    let mut result = IDENTITY;
    for (name, _) in data.0 {
        let mut operation = IDENTITY;
        match name.as_str() {
            "translate" | "trans" => operation = transform(xyz, 0.0),
            "scale" | "scl" => {
                operation[0] = xyz.x;
                operation[5] = xyz.y;
                operation[10] = xyz.z;
            }
            "rotate" | "rot" => {
                let mut rotation = Mat::new();
                rotation.set_to_rotation_axis(xyz, data.float("degrees", 0.0)?);
                for column in 0..3 {
                    operation[column * 4..column * 4 + 3]
                        .copy_from_slice(&rotation.val[column * 3..column * 3 + 3]);
                }
            }
            "x" | "y" | "z" => continue,
            // The upstream mul branch recursively reads the same containing object.
            "multiply" | "mul" => return Err("Self-referential matrix multiplication".into()),
            _ => return Err(format!("Unknown matrix transformation: '{name}'")),
        }
        result = multiply(&result, &operation);
    }
    Ok(result)
}
