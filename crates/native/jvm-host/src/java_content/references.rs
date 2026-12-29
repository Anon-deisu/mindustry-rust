// Source: core/src/mindustry/core/ContentLoader.java
//! Keep one Java reference for each live Rust content identity, not one
//! per callback. The zero owner denotes the game's own content.
use super::*;
use jni::objects::JClass;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Refs(HashMap<(i32, i16), (u64, GlobalRef)>);

impl Refs {
    pub(crate) fn lookup(&self, kind: i32, id: i16) -> Option<GlobalRef> {
        self.0.get(&(kind, id)).map(|(_, object)| object.clone())
    }

    pub(crate) fn bind(&mut self, kind: i32, id: i16, object: GlobalRef) {
        self.0.insert((kind, id), (0, object));
    }

    pub(crate) fn add(
        &mut self,
        env: &mut JNIEnv,
        owner: u64,
        objects: &[(i32, GlobalRef)],
    ) -> Result<()> {
        for (kind, object) in objects {
            let id = env.get_field(object, "id", "S")?.s()?;
            self.0.insert((*kind, id), (owner, object.clone()));
        }
        Ok(())
    }

    pub(crate) fn unload(&mut self, owner: u64) {
        self.0.retain(|_, (id, _)| *id != owner);
    }
}

pub(super) fn loader<'a>(env: &mut JNIEnv<'a>, bridge: &GlobalRef) -> Result<JObject<'a>> {
    env.call_method(bridge, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()
}

pub(super) fn catalog<'a>(env: &mut JNIEnv<'a>, loader: &JObject) -> Result<JObject<'a>> {
    let vars = class(env, loader, "mindustry.Vars")?;
    env.get_static_field(&vars, "content", "Lmindustry/core/ContentLoader;")?.l()
}

fn class<'a>(env: &mut JNIEnv<'a>, loader: &JObject, name: &str) -> Result<JClass<'a>> {
    let key = env.new_string(name)?;
    Ok(env
        .call_method(
            loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[(&key).into()],
        )?
        .l()?
        .into())
}

fn write_fields(env: &mut JNIEnv, object: &JObject, values: &[(&str, FieldValue)]) -> Result<()> {
    for &(key, ref value) in values {
        match value {
            FieldValue::Bool(value) => env.set_field(object, key, "Z", (*value).into())?,
            FieldValue::Int(value) => env.set_field(object, key, "I", (*value).into())?,
            FieldValue::Float(value) => env.set_field(object, key, "F", (*value).into())?,
            FieldValue::Text(value) => {
                let text = env.new_string(value)?;
                env.set_field(object, key, "Ljava/lang/String;", (&text).into())?;
            }
            FieldValue::Color(rgba) => {
                let color = env.get_field(object, key, "Larc/graphics/Color;")?.l()?;
                for (component, value) in ["r", "g", "b", "a"].into_iter().zip(rgba) {
                    env.set_field(&color, component, "F", (*value).into())?;
                }
            }
            _ => unreachable!(),
        }
    }
    Ok(())
}

impl crate::JavaHost {
    /// The concrete IDs, mutable values and planet lists all come from the
    /// game. Seeding a pre-existing object must not run a mod constructor.
    pub fn bind_builtin_items(
        &self,
        items: &[(&str, ContentDeclaration)],
        groups: &[(&str, &[i16])],
    ) -> std::io::Result<()> {
        self.vm.call(|env| {
            let loader = loader(env, &self.vm.bridge)?;
            let class_items = class(env, &loader, "mindustry.content.Items")?;
            let class_item = class(env, &loader, "mindustry.type.Item")?;
            let class_seq = class(env, &loader, "arc.struct.Seq")?;
            let mut refs = self.content_refs.borrow_mut();
            for (key, item) in items {
                let object = env.with_local_frame(20, |env| -> Result<GlobalRef> {
                    let name = env.new_string(&item.name)?;
                    let object = env.new_object(
                        &class_item,
                        "(Ljava/lang/String;S)V",
                        &[(&name).into(), JValue::Short(item.id)],
                    )?;
                    write_fields(env, &object, &item.fields)?;
                    let field =
                        env.get_static_field_id(&class_items, *key, "Lmindustry/type/Item;")?;
                    env.set_static_field(&class_items, field, (&object).into())?;
                    env.new_global_ref(object)
                })?;
                refs.bind(item.kind, item.id, object);
            }
            for &(key, ids) in groups {
                let array = env.new_object_array(ids.len() as i32, &class_item, JObject::null())?;
                for (index, &id) in ids.iter().enumerate() {
                    let item = refs.lookup(0, id).unwrap();
                    env.set_object_array_element(&array, index as i32, &item)?;
                }
                let seq =
                    env.new_object(&class_seq, "([Ljava/lang/Object;)V", &[(&array).into()])?;
                let field = env.get_static_field_id(&class_items, key, "Larc/struct/Seq;")?;
                env.set_static_field(&class_items, field, (&seq).into())?;
            }
            Ok(())
        })
    }

    pub fn builtin_item_values(&self) -> std::io::Result<Vec<ContentDeclaration>> {
        let refs = self.content_refs.borrow();
        let items = refs
            .0
            .iter()
            .filter(|((kind, _), (owner, _))| *owner == 0 && *kind == 0)
            .map(|(_, (_, object))| (0, object.clone()))
            .collect::<Vec<_>>();
        self.vm.call(|env| read(env, &items))
    }
}
