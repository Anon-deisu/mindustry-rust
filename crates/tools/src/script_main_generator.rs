// Source: tools/src/mindustry/tools/ScriptMainGenerator.java
use crate::{
    Result,
    java_source::{Class, Sources},
    schema_generator,
};
use std::{fmt::Write, fs, path::Path};

const MAPPED: &[&str] = &[
    "mindustry.entities.effect",
    "mindustry.entities.bullet",
    "mindustry.entities.abilities",
    "mindustry.ai.types",
    "mindustry.type.weather",
    "mindustry.type.weapons",
    "mindustry.type.ammo",
    "mindustry.game.Objectives",
    "mindustry.world.blocks",
    "mindustry.world.consumers",
    "mindustry.world.draw",
    "mindustry.type",
    "mindustry.entities.pattern",
    "mindustry.entities.part",
];

pub fn generate(root: &Path, arc: &Path, rust_map: Option<&Path>) -> Result<()> {
    let sources = Sources::load(root, arc)?;
    let mut classes: Vec<_> = sources
        .types
        .values()
        .filter(|class| {
            (class.package == "mindustry"
                || class.package.starts_with("mindustry.")
                || class.package == "arc"
                || class.package.starts_with("arc."))
                && !class.private
                && !class.simple.contains("Legacy")
                && !class.name.starts_with("mindustry.tools.")
                && class.package != "arc.flabel.effects"
        })
        .collect();
    classes.sort_by_cached_key(|c| c.binary_name());
    write_script(&sources, &classes, &root.join("core/assets/scripts"))?;

    let mut mapped: Vec<_> = classes
        .into_iter()
        .filter(|class| class.public && MAPPED.iter().any(|prefix| class.name.starts_with(prefix)))
        .collect();
    mapped.push(&sources.types["mindustry.world.Block"]);
    schema_generator::generate(root, &sources, &mapped)?;
    write_class_map(
        &mapped,
        &root.join("core/src/mindustry/mod/ClassMap.java"),
        rust_map,
    )?;
    println!("Generated {} class mappings.", mapped.len());
    schema_generator::write_default_content(root, &sources)
}

fn write_script(sources: &Sources, classes: &[&Class], scripts: &Path) -> Result<()> {
    let base = fs::read_to_string(scripts.join("base.js"))?;
    let mut script = format!("//Generated class. Do not modify.\n\n{base}\n");
    // Generated code (Icon, Tex, Call, Sounds and Musics) has no source file.
    // The remaining whitelisted Java classes are in excluded java.* packages.
    let mut packages: Vec<_> = classes.iter().map(|c| c.package.as_str()).collect();
    packages.push("mindustry.gen");
    packages.sort_unstable();
    packages.dedup();
    for package in &packages {
        writeln!(script, "importPackage(Packages.{package})")?;
    }
    println!("Imported {} packages.", packages.len());
    // Class.getClasses presents the public member classes in reverse declaration order.
    for event in sources.types["mindustry.game.EventType"]
        .nested
        .iter()
        .rev()
    {
        let class = &sources.types[event];
        if class.public {
            writeln!(script, "const {} = Packages.{}", class.simple, class.name)?;
        }
    }
    fs::write(scripts.join("global.js"), script)?;
    Ok(())
}

fn write_class_map(classes: &[&Class], java: &Path, rust: Option<&Path>) -> Result<()> {
    let mut source = String::from(
        "package mindustry.mod;\n\nimport arc.struct.*;\n\
         /** Generated class. Maps simple class names to concrete classes. For use in JSON mods. */\n\
         @SuppressWarnings(\"deprecation\")\n\
         public class ClassMap{\n    public static final ObjectMap<String, Class<?>> classes = new ObjectMap<>();\n    \n    static{\n",
    );
    for class in classes {
        writeln!(
            source,
            "        classes.put(\"{}\", {}.class);",
            class.simple, class.name
        )?;
    }
    source.push_str("    }\n}\n");
    fs::write(java, source)?;
    if let Some(file) = rust {
        let mut source = String::from(
            "// Source: core/src/mindustry/mod/ClassMap.java\n\
             pub(super) const CLASSES: &[(&str, &str)] = &[\n",
        );
        for class in classes {
            writeln!(source, "    (\"{}\", \"{}\"),", class.simple, class.name)?;
        }
        source.push_str("];\n");
        fs::write(file, source)?;
    }
    Ok(())
}
