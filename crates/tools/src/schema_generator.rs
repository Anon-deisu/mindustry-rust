// Source: tools/src/mindustry/tools/SchemaGenerator.java
use crate::{
    Result, files,
    java_source::{Class, Field, Sources},
};
use regex::Regex;
use serde_json::{Value, json};
use std::{collections::HashSet, fs, path::Path, sync::LazyLock};

mod content;
pub use content::write_default_content;

const UNIT: &str = "mindustry.type.UnitType";
const BLOCK: &str = "mindustry.world.Block";
const AI: &str = "mindustry.entities.units.AIController";
const OBJECTIVE: &str = "mindustry.game.Objectives.Objective";
const UNLOCKABLE: &str = "mindustry.ctype.UnlockableContent";

fn write(output: &Path, name: &str, schema: &Value) -> Result<()> {
    fs::write(
        output.join(format!("{name}.json")),
        serde_json::to_string_pretty(schema)?,
    )?;
    Ok(())
}

fn default_value(field: &Field) -> Option<String> {
    static NUMERIC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^-?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?[fFdDlL]?$").unwrap());
    let mut value = field.init.as_deref()?;
    if value == "{}" || (value.contains("new") && value.contains('[') && value.contains(']')) {
        value = "[]";
    }
    if NUMERIC.is_match(value) {
        value = value.trim_end_matches(['f', 'F', 'd', 'D', 'l', 'L']);
    } else if !field.ty.ends_with("[]") {
        value = value.rsplit('.').next().unwrap();
    }
    if field.ty == "float" && value.ends_with('f') {
        value = &value[..value.len() - 1];
    }
    (!value.contains("->") && !value.contains(['(', ')'])).then(|| value.to_owned())
}

fn field(ty: &str, doc: Option<&str>, nullable: bool) -> Value {
    let mut result = json!({"type": ty});
    if nullable {
        result["nullable"] = true.into();
    }
    if let Some(doc) = doc {
        result["doc"] = doc.into();
    }
    result
}

fn inject(name: &str, schema: &mut Value) {
    match name {
        UNIT => {
            schema["type"] = field(
                "JsonUnitType",
                Some("Type of the unit that is created."),
                false,
            );
            schema["template"] = field("TemplateUnitType", Some("UnitType template class."), false);
            schema["defaultController"] = field(
                AI,
                Some(
                    "Unconditional controller; always assigned, even if on the player team. This overwrites RTS AI.",
                ),
                false,
            );
            schema["aiController"] = field(
                AI,
                Some("Controller used when the unit is not on the player team."),
                false,
            );
            schema["controller"] = field(
                AI,
                Some(
                    "Controller used when the unit is not on the player team. Equivalent to aiController.",
                ),
                false,
            );
        }
        "mindustry.type.Planet" => {
            schema["sectorSize"] = field("int", Some("Planet sector subdivisions."), false)
        }
        BLOCK => {
            schema["consumes"] = field("Consumes", Some("Things that the block consumes."), true)
        }
        _ => {}
    }
    if matches!(
        name,
        BLOCK
            | "mindustry.type.Liquid"
            | UNIT
            | "mindustry.type.Item"
            | "mindustry.type.StatusEffect"
            | "mindustry.type.Planet"
            | "mindustry.type.Weather"
            | "mindustry.type.SectorPreset"
    ) {
        schema["research"] = field("Research", Some("Tech tree research dependencies."), true);
    }
}

fn write_schema(
    output: &Path,
    sources: &Sources,
    class: &Class,
    enums: &mut HashSet<String>,
) -> Result<()> {
    let Some(superclass) = &class.superclass else {
        return Ok(());
    };
    if sources.extends(class, "mindustry.gen.Building") {
        return Ok(());
    }
    let mut schema = json!({});
    if class.is_abstract {
        schema["abstract"] = true.into();
    }
    schema["superclass"] = if sources.extends(class, OBJECTIVE) {
        OBJECTIVE.into()
    } else {
        sources.type_name(class, superclass).into()
    };
    if let Some(doc) = &class.doc {
        schema["doc"] = doc.as_str().into();
    }
    for f in class.fields.iter().filter(|f| !f.is_static) {
        let ty = sources.type_name(class, &f.ty);
        let mut value = field(&ty, f.doc.as_deref(), f.nullable);
        if let Some(init) = default_value(f) {
            value["default"] = init.into();
        }
        if let Some(decl) = sources.types.get(&ty)
            && let Some(values) = &decl.constants
            && enums.insert(ty.clone())
        {
            let mut enum_schema = json!({"superclass": "Enum"});
            if let Some(doc) = &decl.doc {
                enum_schema["doc"] = doc.as_str().into();
            }
            enum_schema["values"] = json!(values);
            write(output, &ty, &enum_schema)?;
        }
        schema[&f.name] = value;
    }
    inject(&class.name, &mut schema);
    write(output, &class.name, &schema)
}

fn sound_names(root: &Path) -> Result<Vec<String>> {
    // AssetsProcess.processSounds sorts by file name, not by relative path.
    const KEYWORDS: &str = "abstract assert boolean break byte case catch char class const continue default do double else enum extends false final finally float for goto if implements import instanceof int interface long native new null package private protected public return short static strictfp super switch synchronized this throw throws transient true try void volatile while _";
    let mut paths = files(&root.join("core/assets/sounds"))?;
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    let mut sounds = Vec::new();
    let mut seen = HashSet::new();
    for path in &paths {
        let name = path.file_stem().unwrap().to_str().unwrap();
        if !seen.insert(name) {
            return Err(format!("Duplicate file name: {}!", path.display()).into());
        }
        sounds.push(if KEYWORDS.split_whitespace().any(|s| s == name) {
            format!("{name}s")
        } else {
            name.to_owned()
        });
    }
    sounds.extend(["none".into(), "unset".into()]);
    Ok(sounds)
}

pub fn generate(root: &Path, sources: &Sources, classes: &[&Class]) -> Result<()> {
    let output = root.join("build/schemas");
    fs::create_dir_all(&output)?;
    let mut enums = HashSet::new();
    for class in classes {
        write_schema(&output, sources, class, &mut enums)?;
    }
    for name in [
        UNLOCKABLE,
        "mindustry.ctype.MappableContent",
        "mindustry.entities.Effect",
    ] {
        write_schema(&output, sources, &sources.types[name], &mut enums)?;
    }
    let subclasses = |base| {
        classes
            .iter()
            .filter(|c| sources.extends(c, base))
            .map(|c| c.simple.as_str())
            .collect::<Vec<_>>()
    };
    let names = |name: &str, ty: Option<&str>| {
        let class = &sources.types[name];
        class
            .fields
            .iter()
            .filter(|f| ty.is_none_or(|t| sources.type_name(class, &f.ty) == t))
            .map(|f| f.name.as_str())
            .collect::<Vec<_>>()
    };
    let visibility = "mindustry.world.meta.BuildVisibility";
    let interp = "arc.math.Interp";
    for (name, doc, values) in [
        (
            "TemplateUnitType",
            "Template for unit types.",
            subclasses(UNIT),
        ),
        (
            visibility,
            "Types of block build visibility.",
            names(visibility, None),
        ),
        (interp, "All types of interpolation.", names(interp, None)),
        (AI, "Type of unit AI", subclasses(AI)),
    ] {
        write(
            &output,
            name,
            &json!({"doc": doc, "superclass": "Enum", "values": values}),
        )?;
    }
    for (name, doc, class, ty) in [
        (
            "allTeams",
            "All team names.",
            "mindustry.game.Team",
            "mindustry.game.Team",
        ),
        (
            "allEffects",
            "All preset effect names.",
            "mindustry.content.Fx",
            "mindustry.entities.Effect",
        ),
        (
            "allAttributes",
            "All attribute names.",
            "mindustry.world.meta.Attribute",
            "mindustry.world.meta.Attribute",
        ),
    ] {
        write(
            &output,
            name,
            &json!({"doc": doc, "values": names(class, Some(ty))}),
        )?;
    }
    write(
        &output,
        "allSounds",
        &json!({"doc": "All preset sound names.", "values": sound_names(root)?}),
    )?;
    let extra = root.join("tools/extra-schemas");
    for path in files(&extra)? {
        let target = output.join(path.strip_prefix(&extra)?);
        fs::create_dir_all(target.parent().unwrap())?;
        fs::copy(path, target)?;
    }
    Ok(())
}
