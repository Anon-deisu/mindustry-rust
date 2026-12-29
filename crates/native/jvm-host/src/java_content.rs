// Source: core/src/mindustry/ctype/{Content,MappableContent,UnlockableContent}.java
// Source: core/src/mindustry/type/{Item,Liquid,StatusEffect}.java
//! Copy declaration fields across JNI once, after the mod's loadContent
//! returns and therefore after anonymous-class initializer blocks ran.
mod declarations;
mod references;
use jni::{
    JNIEnv,
    errors::{Error, Result},
    objects::{GlobalRef, JObject, JString, JValue},
};
pub(crate) use references::Refs;
use std::cell::RefCell;

#[derive(Debug)]
pub enum FieldValue {
    Bool(bool),
    Int(i32),
    Float(f32),
    Text(String),
    Color([f32; 4]),
    Null(&'static str),
    Status(i16),
    Reference(i16),
    References(Vec<i16>),
    Stacks(Vec<(i16, i32)>),
    Link(i32, Option<i16>),
    Sequence(i32, Vec<i16>),
    Symbol(&'static str, &'static str),
    Constructor(i32),
    Team(u8),
}

#[derive(Debug)]
pub struct ContentDeclaration {
    pub kind: i32,
    pub id: i16,
    pub name: String,
    pub native_type: Option<String>,
    pub fields: Vec<(&'static str, FieldValue)>,
}

struct Context {
    prefix: String,
    counts: [i32; 18],
    catalog: GlobalRef,
}

thread_local! {
    static CURRENT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

/// The constructor sees the ID and prefixed name that the Rust registry
/// will use. The next mod receives the updated counts from that registry.
struct Scope(Option<Context>);

pub(crate) fn load(
    env: &mut JNIEnv,
    bridge: &GlobalRef,
    object: &JObject,
    prefix: &str,
    counts: [i32; 18],
) -> Result<()> {
    let loader = references::loader(env, bridge)?;
    let catalog = references::catalog(env, &loader)?;
    let prefix = format!("{prefix}-");
    let java_prefix = env.new_string(&prefix)?;
    let _scope = Scope(CURRENT.replace(Some(Context {
        prefix,
        counts,
        catalog: env.new_global_ref(&catalog)?,
    })));
    env.call_method(
        catalog,
        "loadContent",
        "(Lmindustry/mod/Mod;Ljava/lang/String;)V",
        &[object.into(), (&java_prefix).into()],
    )?
    .v()
}

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.set(self.0.take());
    }
}

fn kind(env: &mut JNIEnv<'_>, object: &JObject<'_>) -> Result<i32> {
    let kind = env
        .call_method(
            object,
            "getContentType",
            "()Lmindustry/ctype/ContentType;",
            &[],
        )?
        .l()?;
    let ordinal = env.call_method(&kind, "ordinal", "()I", &[])?.i()?;
    env.delete_local_ref(kind)?;
    Ok(ordinal)
}

fn string(env: &mut JNIEnv<'_>, object: &JObject<'_>, field: &str) -> Result<Option<String>> {
    let value = env.get_field(object, field, "Ljava/lang/String;")?.l()?;
    if value.is_null() {
        return Ok(None);
    }
    let value = JString::from(value);
    let text: String = env.get_string(&value)?.into();
    env.delete_local_ref(value)?;
    Ok(Some(text))
}

pub(crate) fn declare(env: &mut JNIEnv<'_>, object: &JObject<'_>) -> Result<i32> {
    let kind = kind(env, object)?;
    let raw = string(env, object, "registeredName")?.ok_or(Error::NullPtr("Content.name"))?;
    let entry = CURRENT.with_borrow(|current| {
        let context = current.as_ref()?;
        let id = context.counts[kind as usize] as i16;
        Some((
            id,
            format!("{}{raw}", context.prefix),
            context.catalog.clone(),
        ))
    });
    let Some((id, name, catalog)) = entry else {
        env.throw_new(
            "java/lang/IllegalStateException",
            "Content must be declared in Mod.loadContent",
        )?;
        return Err(Error::JavaException);
    };
    env.set_field(object, "id", "S", JValue::Short(id))?;
    let name = env.new_string(name)?;
    env.set_field(
        object,
        "registeredName",
        "Ljava/lang/String;",
        JValue::Object(&name),
    )?;
    env.call_method(
        &catalog,
        "declare",
        "(ILjava/lang/String;Lmindustry/ctype/MappableContent;)V",
        &[kind.into(), (&name).into(), object.into()],
    )?
    .v()?;
    CURRENT.with_borrow_mut(|current| {
        current.as_mut().unwrap().counts[kind as usize] += 1;
    });
    Ok(kind)
}

pub(crate) fn read(
    env: &mut JNIEnv<'_>,
    objects: &[(i32, GlobalRef)],
) -> Result<Vec<ContentDeclaration>> {
    objects
        .iter()
        .map(|(kind, object)| {
            env.with_local_frame(48, |env| read_object(env, object.as_obj(), *kind))
        })
        .collect()
}

fn read_object(
    env: &mut JNIEnv<'_>,
    object: &JObject<'_>,
    kind: i32,
) -> Result<ContentDeclaration> {
    let id = env.get_field(object, "id", "S")?.s()?;
    let name = string(env, object, "name")?.ok_or(Error::NullPtr("Content.name"))?;
    let mut fields = Vec::new();
    let native_type = if matches!(kind, 1 | 6) {
        string(env, object, "nativeType")?
    } else {
        None
    };
    macro_rules! primitives {
        ($sig:literal, $method:ident, $variant:ident, $($key:literal),+) => {
            $(fields.push(($key, FieldValue::$variant(env.get_field(object, $key, $sig)?.$method()?)));)+
        };
    }
    for field in [
        "localizedName",
        "description",
        "details",
        "credit",
        "fullOverride",
        "databaseCategory",
        "databaseTag",
    ] {
        if let Some(value) = string(env, object, field)?
            && (field != "localizedName" || value != name)
        {
            fields.push((field, FieldValue::Text(value)));
        }
    }
    primitives!(
        "Z",
        z,
        Bool,
        "alwaysUnlocked",
        "inlineDescription",
        "hideDetails",
        "hideDatabase",
        "generateIcons",
        "allDatabaseTabs"
    );
    primitives!("F", f, Float, "selectionSize");
    let colors: &[&'static str] = match kind {
        0 => {
            primitives!(
                "F",
                f,
                Float,
                "explosiveness",
                "flammability",
                "radioactivity",
                "charge",
                "cost",
                "healthScaling",
                "frameTime"
            );
            primitives!("I", i, Int, "hardness", "frames", "transitionFrames");
            primitives!("Z", z, Bool, "lowPriority", "buildable", "hidden");
            &["color"]
        }
        1 => declarations::block(env, object, native_type.as_deref().unwrap(), &mut fields)?,
        4 => {
            primitives!(
                "Z",
                z,
                Bool,
                "gas",
                "blockReactive",
                "coolant",
                "moveThroughBlocks",
                "incinerable",
                "capPuddles",
                "hidden"
            );
            primitives!(
                "F",
                f,
                Float,
                "flammability",
                "temperature",
                "heatCapacity",
                "viscosity",
                "explosiveness",
                "particleSpacing",
                "boilPoint"
            );
            let effect = env
                .get_field(object, "effect", "Lmindustry/type/StatusEffect;")?
                .l()?;
            if !effect.is_null() {
                fields.push((
                    "effect",
                    FieldValue::Status(env.get_field(effect, "id", "S")?.s()?),
                ));
            }
            &["color", "gasColor", "barColor", "lightColor"]
        }
        5 => {
            primitives!(
                "F",
                f,
                Float,
                "damageMultiplier",
                "healthMultiplier",
                "speedMultiplier",
                "reloadMultiplier",
                "buildSpeedMultiplier",
                "dragMultiplier",
                "transitionDamage",
                "damage",
                "intervalDamageTime",
                "intervalDamage",
                "effectChance"
            );
            primitives!(
                "Z",
                z,
                Bool,
                "disarm",
                "intervalDamagePierce",
                "parentizeEffect",
                "permanent",
                "reactive",
                "dynamic",
                "show",
                "applyExtend",
                "parentizeApplyEffect",
                "outline"
            );
            &["color", "applyColor"]
        }
        6 => declarations::unit(env, object, &mut fields)?,
        _ => {
            env.throw_new(
                "java/lang/UnsupportedOperationException",
                format!("Unknown Java content type: {kind}"),
            )?;
            return Err(Error::JavaException);
        }
    };
    for &field in colors {
        let color = env.get_field(object, field, "Larc/graphics/Color;")?.l()?;
        if color.is_null()
            && matches!(
                field,
                "barColor" | "shieldColor" | "engineColor" | "trailColor"
            )
        {
            continue;
        }
        let rgba = [
            env.get_field(&color, "r", "F")?.f()?,
            env.get_field(&color, "g", "F")?.f()?,
            env.get_field(&color, "b", "F")?.f()?,
            env.get_field(&color, "a", "F")?.f()?,
        ];
        fields.push((field, FieldValue::Color(rgba)));
    }
    Ok(ContentDeclaration {
        kind,
        id,
        name,
        native_type,
        fields,
    })
}
