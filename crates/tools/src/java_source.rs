// Source: tools/src/mindustry/tools/ScriptMainGenerator.java (ClassPath)
// Source: tools/src/mindustry/tools/SchemaGenerator.java (JavaParser and reflection)
//! Read the public signatures from the same sources that build the tools classpath.
//! Method bodies and anonymous classes do not contribute named declarations.
use crate::{Result, files};
use regex::Regex;
use std::{collections::BTreeMap, fs, path::Path, sync::LazyLock};

pub struct Field {
    pub name: String,
    pub ty: String,
    pub is_static: bool,
    pub nullable: bool,
    pub doc: Option<String>,
    pub init: Option<String>,
}

pub struct Class {
    pub package: String,
    pub name: String,
    pub simple: String,
    pub public: bool,
    pub private: bool,
    pub is_abstract: bool,
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    pub doc: Option<String>,
    pub fields: Vec<Field>,
    pub constants: Option<Vec<String>>,
    pub nested: Vec<String>,
    imports: Vec<String>,
}

impl Class {
    pub fn binary_name(&self) -> String {
        let local = &self.name[self.package.len() + 1..];
        format!("{}.{}", self.package, local.replace('.', "$"))
    }
}

#[derive(Default)]
pub struct Sources {
    pub types: BTreeMap<String, Class>,
    names: BTreeMap<String, Vec<String>>,
}

impl Sources {
    pub fn load(root: &Path, arc: &Path) -> Result<Self> {
        let mut result = Self::default();
        result.scan(&root.join("core/src"))?;
        for module in [
            "arc-core",
            "backends/backend-headless",
            "extensions/arcnet",
            "extensions/flabel",
            "extensions/freetype",
            "extensions/fx",
            "extensions/g3d",
            "extensions/packer",
        ] {
            result.scan(&arc.join(module).join("src"))?;
        }
        for class in result.types.values() {
            result
                .names
                .entry(class.simple.clone())
                .or_default()
                .push(class.name.clone());
        }
        Ok(result)
    }

    fn scan(&mut self, root: &Path) -> Result<()> {
        for file in files(root)? {
            if file.extension().is_some_and(|s| s == "java") {
                let source = fs::read_to_string(&file)?;
                Parser::new(&source).parse(&mut self.types);
            }
        }
        Ok(())
    }

    fn resolve(&self, class: &Class, token: &str) -> String {
        let (simple, suffix) = token
            .split_once('.')
            .map_or((token, ""), |(s, _)| (s, &token[s.len()..]));
        if simple.starts_with(char::is_lowercase) || simple.len() == 1 {
            return token.into();
        }
        let mut scope = class.name.as_str();
        while scope.len() >= class.package.len() {
            let candidate = format!("{scope}.{simple}");
            if self.types.contains_key(&candidate) {
                return candidate + suffix;
            }
            if scope == class.package {
                break;
            }
            scope = scope.rsplit_once('.').unwrap().0;
        }
        for import in &class.imports {
            if import.rsplit('.').next() == Some(simple) {
                return format!("{import}{suffix}");
            }
        }
        for root in class.imports.iter().filter_map(|s| s.strip_suffix(".*")) {
            let candidate = format!("{root}.{simple}");
            if self.types.contains_key(&candidate) {
                return candidate + suffix;
            }
        }
        if matches!(
            simple,
            "String"
                | "Object"
                | "Class"
                | "Boolean"
                | "Float"
                | "Integer"
                | "Double"
                | "Long"
                | "Short"
                | "Character"
                | "Byte"
                | "CharSequence"
                | "StringBuilder"
                | "Number"
                | "Runnable"
                | "Iterable"
                | "Comparable"
                | "Cloneable"
                | "Enum"
                | "Record"
        ) {
            return format!("java.lang.{token}");
        }
        // A subclass sees public member types of its superclass without imports,
        // e.g. AttributeCrafter.AttributeCrafterBuild extends GenericCrafterBuild.
        if let Some([unique]) = self.names.get(simple).map(Vec::as_slice) {
            return format!("{unique}{suffix}");
        }
        if class.imports.iter().any(|s| s == "mindustry.gen.*") {
            return format!("mindustry.gen.{token}");
        }
        token.into()
    }

    pub fn type_name(&self, class: &Class, ty: &str) -> String {
        static TYPE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"[\w$]+(?:\.[\w$]+)*").unwrap());
        TYPE.replace_all(ty, |c: &regex::Captures| self.resolve(class, &c[0]))
            .into_owned()
    }

    pub fn extends(&self, class: &Class, target: &str) -> bool {
        if class.name == target {
            return true;
        }
        class
            .superclass
            .iter()
            .chain(&class.interfaces)
            .any(|base| {
                let base = self.resolve(class, base);
                base == target
                    || self
                        .types
                        .get(&base)
                        .is_some_and(|parent| self.extends(parent, target))
            })
    }
}

// Quoted text and comments are single lexical units: delimiters inside them
// can never terminate declarations or split an initializer list.
static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?s)//[^\r\n]*|/\*.*?\*/|""".*?"""|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[\w$]+|->|\S"#,
    )
    .unwrap()
});

struct Parser<'a> {
    tokens: Vec<&'a str>,
    pos: usize,
    package: String,
    imports: Vec<String>,
}

#[derive(Default)]
struct Modifiers {
    public: bool,
    private: bool,
    is_static: bool,
    is_abstract: bool,
    nullable: bool,
    doc: Option<String>,
}

fn javadoc(text: &str) -> String {
    text[3..text.len() - 2]
        .lines()
        .map(|line| line.trim_start().strip_prefix('*').unwrap_or(line).trim())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .into()
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        let tokens = TOKENS
            .find_iter(source)
            .map(|m| m.as_str())
            .filter(|s| {
                !s.starts_with("//")
                    && (!s.starts_with("/*") || (s.starts_with("/**") && s.len() >= 5))
            })
            .collect();
        Self {
            tokens,
            pos: 0,
            package: String::new(),
            imports: Vec::new(),
        }
    }

    fn peek(&self) -> &'a str {
        self.tokens.get(self.pos).copied().unwrap_or("")
    }

    fn take(&mut self) -> &'a str {
        let token = self.tokens[self.pos];
        self.pos += 1;
        token
    }

    fn eat(&mut self, token: &str) -> bool {
        if self.peek() == token {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn group(&mut self, open: &str, close: &str) {
        let mut depth = 0;
        loop {
            let t = self.take();
            if t == open {
                depth += 1;
            } else if t == close {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
        }
    }

    fn modifiers(&mut self) -> Modifiers {
        let mut mods = Modifiers::default();
        loop {
            match self.peek() {
                "public" => mods.public = true,
                "private" => mods.private = true,
                "static" => mods.is_static = true,
                "abstract" => mods.is_abstract = true,
                "protected" | "final" | "volatile" | "transient" | "synchronized" | "native"
                | "strictfp" | "sealed" | "default" => {}
                "@" => {
                    self.take();
                    if self.peek() == "interface" {
                        break;
                    }
                    let mut annotation = self.take();
                    while self.eat(".") {
                        annotation = self.take();
                    }
                    mods.nullable |= annotation == "Nullable";
                    if self.peek() == "(" {
                        self.group("(", ")");
                    }
                    continue;
                }
                s if s.starts_with("/**") => mods.doc = Some(javadoc(s)),
                _ => break,
            }
            self.take();
        }
        mods
    }

    fn parse(&mut self, types: &mut BTreeMap<String, Class>) {
        while !self.peek().is_empty() {
            let mods = self.modifiers();
            match self.peek() {
                "package" | "import" => {
                    let package = self.take() == "package";
                    self.eat("static");
                    let start = self.pos;
                    while !self.eat(";") {
                        self.take();
                    }
                    let name = self.tokens[start..self.pos - 1].concat();
                    if package {
                        if name == "mindustry.entities.comp" {
                            return;
                        }
                        self.package = name;
                    } else {
                        self.imports.push(name);
                    }
                }
                "class" | "enum" | "record" | "interface" => {
                    self.class(types, &self.package.clone(), mods);
                }
                "" => break,
                _ => {
                    self.take();
                }
            }
        }
    }

    fn class(
        &mut self,
        types: &mut BTreeMap<String, Class>,
        owner: &str,
        mods: Modifiers,
    ) -> String {
        let kind = self.take();
        let simple = self.take();
        let name = format!("{owner}.{simple}");
        let mut superclass = match kind {
            "interface" => None,
            "enum" => Some("java.lang.Enum".into()),
            "record" => Some("java.lang.Record".into()),
            _ => Some("java.lang.Object".into()),
        };
        let mut interfaces = Vec::new();
        while !self.eat("{") {
            match self.peek() {
                "<" => self.group("<", ">"),
                "(" => self.group("(", ")"),
                "extends" | "implements" => {
                    let parent = self.take() == "extends" && kind == "class";
                    loop {
                        let start = self.pos;
                        self.take();
                        while self.eat(".") {
                            self.take();
                        }
                        let base = self.tokens[start..self.pos].concat();
                        if self.peek() == "<" {
                            self.group("<", ">");
                        }
                        if parent {
                            superclass = Some(base);
                        } else {
                            interfaces.push(base);
                        }
                        if !self.eat(",") {
                            break;
                        }
                    }
                }
                _ => {
                    self.take();
                }
            }
        }
        let mut class = Class {
            package: self.package.clone(),
            name: name.clone(),
            simple: simple.into(),
            public: mods.public,
            private: mods.private,
            is_abstract: mods.is_abstract,
            superclass,
            interfaces,
            doc: mods.doc,
            fields: Vec::new(),
            constants: (kind == "enum").then(|| self.enum_constants()),
            nested: Vec::new(),
            imports: self.imports.clone(),
        };
        loop {
            let mut mods = self.modifiers();
            if self.eat("}") {
                break;
            }
            if kind == "interface" {
                mods.public = !mods.private;
                mods.is_static = true;
            }
            match self.peek() {
                "class" | "enum" | "record" | "interface" => {
                    class.nested.push(self.class(types, &name, mods));
                }
                _ => self.member(&mut class, mods),
            }
        }
        types.insert(name.clone(), class);
        name
    }

    fn enum_constants(&mut self) -> Vec<String> {
        let mut values = Vec::new();
        while self.peek() != "}" && !self.eat(";") {
            self.modifiers();
            if self.peek() == "}" || self.eat(";") {
                break;
            }
            values.push(self.take().to_owned());
            if self.peek() == "(" {
                self.group("(", ")");
            }
            if self.peek() == "{" {
                self.group("{", "}");
            }
            self.eat(",");
        }
        values
    }

    fn member(&mut self, class: &mut Class, mods: Modifiers) {
        let start = self.pos;
        let mut assigned = false;
        let mut method = false;
        loop {
            match self.peek() {
                "=" => assigned = true,
                "(" => {
                    method |= !assigned;
                    self.group("(", ")");
                    continue;
                }
                "{" => {
                    self.group("{", "}");
                    if !assigned {
                        return;
                    }
                    continue;
                }
                ";" => {
                    if mods.public
                        && !method
                        && start != self.pos
                        && (class.package.starts_with("mindustry")
                            || class.name == "arc.math.Interp")
                    {
                        fields(&self.tokens[start..self.pos], mods, &mut class.fields);
                    }
                    self.take();
                    return;
                }
                _ => {}
            }
            self.take();
        }
    }
}

fn fields(tokens: &[&str], mods: Modifiers, result: &mut Vec<Field>) {
    let mut start = 0;
    let mut depth = 0;
    let mut assigned = false;
    let mut ty = String::new();
    for i in 0..=tokens.len() {
        match tokens.get(i).copied() {
            Some("{" | "(" | "[") => depth += 1,
            Some("}" | ")" | "]") => depth -= 1,
            Some("<") if !assigned => depth += 1,
            Some(">") if !assigned => depth -= 1,
            Some("=") if depth == 0 => assigned = true,
            Some(",") if depth != 0 => {}
            Some(",") | None => {
                let mut part = &tokens[start..i];
                let doc = if part[0].starts_with("/**") {
                    let raw = part[0];
                    part = &part[1..];
                    Some(raw[3..raw.len() - 2].trim_end_matches('\n').into())
                } else {
                    mods.doc.clone()
                };
                let end = part.iter().position(|s| *s == "=").unwrap_or(part.len());
                let mut name = end - 1;
                while part[name] == "]" {
                    name -= 2;
                }
                if start == 0 {
                    ty = part[..name]
                        .concat()
                        .replace(',', ", ")
                        .replace("?extends", "? extends ")
                        .replace("?super", "? super ");
                }
                result.push(Field {
                    name: part[name].into(),
                    ty: format!("{ty}{}", part[name + 1..end].concat()),
                    nullable: mods.nullable,
                    is_static: mods.is_static,
                    doc,
                    init: assigned.then(|| initializer(&part[end + 1..])),
                });
                start = i + 1;
                assigned = false;
            }
            _ => {}
        }
    }
}

// VariableDeclarator.getInitializer().toString() uses the Java pretty-printer.
// Keep operator spacing in expression defaults and omit trailing array commas.
fn initializer(tokens: &[&str]) -> String {
    let mut out = String::new();
    let mut previous = "";
    for (i, &token) in tokens.iter().enumerate() {
        match token {
            "{" if tokens.get(i + 1) != Some(&"}") => out.push_str("{ "),
            "}" if previous != "{" => out.push_str(" }"),
            "," if tokens.get(i + 1) != Some(&"}") => out.push_str(", "),
            "," => {}
            "+" | "-"
                if matches!(previous, "" | "(" | "{" | "," | "*" | "/" | "=")
                    || (previous.ends_with(['e', 'E'])
                        && previous.starts_with(char::is_numeric)) =>
            {
                out.push_str(token)
            }
            "+" | "-" | "*" | "/" | "%" | "|" | "&" => {
                out.push(' ');
                out.push_str(token);
                out.push(' ');
            }
            _ => out.push_str(token),
        }
        previous = token;
    }
    out
}
