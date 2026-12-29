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

    fn retire(&mut self, env: &mut JNIEnv, counts: &[usize; 18]) -> Result<()> {
        // Unapplied data-patch objects may still be held by a mod. Preserve
        // those identities, but never return one for a new occupant of its ID.
        for (&(kind, id), (_, object)) in &self.0 {
            if id as usize >= counts[kind as usize] {
                env.set_field(object, "removed", "Z", true.into())?;
            }
        }
        self.0
            .retain(|&(kind, id), _| (id as usize) < counts[kind as usize]);
        Ok(())
    }
}

pub(super) fn loader<'a>(env: &mut JNIEnv<'a>, bridge: &GlobalRef) -> Result<JObject<'a>> {
    env.call_method(bridge, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()
}

pub(super) fn catalog<'a>(env: &mut JNIEnv<'a>, loader: &JObject) -> Result<JObject<'a>> {
    let vars = class(env, loader, "mindustry.Vars")?;
    env.get_static_field(&vars, "content", "Lmindustry/core/ContentLoader;")?
        .l()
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

fn signature(kind: i32) -> &'static str {
    match kind {
        0 => "Lmindustry/type/Item;",
        1 => "Lmindustry/world/Block;",
        3 => "Lmindustry/entities/bullet/BulletType;",
        4 => "Lmindustry/type/Liquid;",
        5 => "Lmindustry/type/StatusEffect;",
        6 => "Lmindustry/type/UnitType;",
        7 => "Lmindustry/type/Weather;",
        9 => "Lmindustry/type/SectorPreset;",
        12 => "Lmindustry/type/ErrorContent;",
        13 => "Lmindustry/type/Planet;",
        15 => "Lmindustry/type/TeamEntry;",
        16 => "Lmindustry/ai/UnitCommand;",
        17 => "Lmindustry/ai/UnitStance;",
        _ => unreachable!(),
    }
}

fn write_fields(
    env: &mut JNIEnv,
    loader: &JObject,
    refs: &Refs,
    object: &JObject,
    values: &[(&str, FieldValue)],
    java_owned: bool,
) -> Result<()> {
    for &(key, ref value) in values {
        match value {
            FieldValue::Bool(value) => env.set_field(object, key, "Z", (*value).into())?,
            FieldValue::Int(value) => env.set_field(object, key, "I", (*value).into())?,
            FieldValue::Float(value) => env.set_field(object, key, "F", (*value).into())?,
            FieldValue::Null(sig) => {
                env.set_field(object, key, *sig, (&JObject::null()).into())?;
            }
            FieldValue::Text(value) => {
                let text = env.new_string(value)?;
                env.set_field(object, key, "Ljava/lang/String;", (&text).into())?;
            }
            FieldValue::Color([r, g, b, a]) => {
                let color_class = class(env, loader, "arc.graphics.Color")?;
                let color = env.new_object(
                    color_class,
                    "(FFFF)V",
                    &[(*r).into(), (*g).into(), (*b).into(), (*a).into()],
                )?;
                env.set_field(object, key, "Larc/graphics/Color;", (&color).into())?;
            }
            FieldValue::Symbol(class_name, member) => {
                let enum_class = class(env, loader, class_name)?;
                let sig = format!("L{};", class_name.replace('.', "/"));
                let symbol = env.get_static_field(&enum_class, *member, &sig)?.l()?;
                env.set_field(object, key, &sig, (&symbol).into())?;
            }
            FieldValue::Link(kind, None) => {
                env.set_field(object, key, signature(*kind), (&JObject::null()).into())?;
            }
            FieldValue::Link(kind, Some(id)) => {
                let child = refs
                    .lookup(*kind, *id)
                    .ok_or(Error::NullPtr("content reference"))?;
                env.set_field(object, key, signature(*kind), child.as_obj().into())?;
            }
            FieldValue::Sequence(kind, ids) => {
                let seq_class = class(env, loader, "arc.struct.Seq")?;
                let values =
                    env.new_object_array(ids.len() as i32, "java/lang/Object", JObject::null())?;
                for (index, id) in ids.iter().enumerate() {
                    let child = refs
                        .lookup(*kind, *id)
                        .ok_or(Error::NullPtr("content sequence entry"))?;
                    env.set_object_array_element(&values, index as i32, &child)?;
                }
                let seq =
                    env.new_object(seq_class, "([Ljava/lang/Object;)V", &[(&values).into()])?;
                env.set_field(object, key, "Larc/struct/Seq;", (&seq).into())?;
            }
            FieldValue::Stacks(stacks) => {
                let stack_class = class(env, loader, "mindustry.type.ItemStack")?;
                let values =
                    env.new_object_array(stacks.len() as i32, &stack_class, JObject::null())?;
                for (index, &(id, amount)) in stacks.iter().enumerate() {
                    let item = refs
                        .lookup(0, id)
                        .ok_or(Error::NullPtr("item stack item"))?;
                    let stack = env.new_object(
                        &stack_class,
                        "(Lmindustry/type/Item;I)V",
                        &[item.as_obj().into(), amount.into()],
                    )?;
                    env.set_object_array_element(&values, index as i32, &stack)?;
                    env.delete_local_ref(stack)?;
                }
                env.set_field(object, key, "[Lmindustry/type/ItemStack;", (&values).into())?;
            }
            FieldValue::Constructor(id) => {
                // An anonymous Java declaration retains its original Prov.
                if !java_owned {
                    env.call_method(object, "bindConstructor", "(I)V", &[(*id).into()])?
                        .v()?;
                }
            }
            FieldValue::Team(id) => {
                let teams = class(env, loader, "mindustry.game.Team")?;
                let team = env
                    .call_static_method(
                        &teams,
                        "get",
                        "(I)Lmindustry/game/Team;",
                        &[i32::from(*id).into()],
                    )?
                    .l()?;
                env.set_field(object, key, "Lmindustry/game/Team;", (&team).into())?;
            }
            FieldValue::Reference(_) | FieldValue::References(_) | FieldValue::Status(_) => {
                unreachable!()
            }
        }
    }
    Ok(())
}

impl crate::JavaHost {
    /// Built-in Java fields and Vars.content must return the very same object.
    pub fn bind_static_content(
        &self,
        class_name: &str,
        kind: i32,
        fields: &[(&str, i16)],
    ) -> std::io::Result<()> {
        self.vm.call(|env| {
            let loader = loader(env, &self.vm.bridge)?;
            let owner = class(env, &loader, class_name)?;
            let refs = self.content_refs.borrow();
            for &(key, id) in fields {
                let content = refs
                    .lookup(kind, id)
                    .ok_or(Error::NullPtr("built-in content"))?;
                let field = env.get_static_field_id(&owner, key, signature(kind))?;
                env.set_static_field(&owner, field, content.as_obj().into())?;
            }
            Ok(())
        })
    }

    /// SaveVersion builds a reference table, not a table of reusable ordinals:
    /// v11 can install new patches between the header and the map region.
    pub fn set_content_mapper(
        &self,
        rows: Option<&[(i32, &[Option<i16>])]>,
    ) -> std::io::Result<()> {
        self.vm.call(|env| {
            let loader = loader(env, &self.vm.bridge)?;
            let catalog = catalog(env, &loader)?;
            let mapper = if let Some(rows) = rows {
                let refs = self.content_refs.borrow();
                let content = class(env, &loader, "mindustry.ctype.MappableContent")?;
                let empty = env.new_object_array(0, &content, JObject::null())?;
                let row_class = env.get_object_class(&empty)?;
                let table = env.new_object_array(18, row_class, &empty)?;
                for &(kind, values) in rows {
                    let row =
                        env.new_object_array(values.len() as i32, &content, JObject::null())?;
                    for (index, &value) in values.iter().enumerate() {
                        if let Some(id) = value {
                            let value = refs
                                .lookup(kind, id)
                                .ok_or(Error::NullPtr("mapped content"))?;
                            env.set_object_array_element(&row, index as i32, &value)?;
                        }
                    }
                    env.set_object_array_element(&table, kind, &row)?;
                    env.delete_local_ref(row)?;
                }
                JObject::from(table)
            } else {
                JObject::null()
            };
            env.call_method(
                catalog,
                "setTemporaryMapper",
                "([[Lmindustry/ctype/MappableContent;)V",
                &[(&mapper).into()],
            )?
            .v()
        })
    }

    pub fn reset_content_catalog(&self) -> std::io::Result<()> {
        self.vm.call(|env| {
            let loader = loader(env, &self.vm.bridge)?;
            let catalog = catalog(env, &loader)?;
            env.call_method(catalog, "reset", "()V", &[])?.v()?;
            self.content_refs.borrow_mut().0.clear();
            Ok(())
        })
    }

    /// Reuse the object retained by a Java constructor or a previous native
    /// pass. Publish every identity before setting cross references, including
    /// planet children, internal missile units and nested bullet types.
    pub fn bind_content_catalog(
        &self,
        entries: &[ContentDeclaration],
        counts: [usize; 18],
        names: &[(i32, i16, bool)],
        last: Option<(i32, i16)>,
        aliases: &[(&str, &str)],
    ) -> std::io::Result<()> {
        self.vm.call(|env| {
            let loader = loader(env, &self.vm.bridge)?;
            let catalog = catalog(env, &loader)?;
            let mut refs = self.content_refs.borrow_mut();
            refs.retire(env, &counts)?;
            for (kind, count) in counts.iter().enumerate() {
                if *count == 0 {
                    env.call_method(&catalog, "reset", "(I)V", &[(kind as i32).into()])?
                        .v()?;
                }
            }
            for &(from, to) in aliases {
                let from = env.new_string(from)?;
                let to = env.new_string(to)?;
                env.call_method(
                    &catalog,
                    "alias",
                    "(Ljava/lang/String;Ljava/lang/String;)V",
                    &[(&from).into(), (&to).into()],
                )?
                .v()?;
            }
            for entry in entries {
                if entry.id == 0 {
                    env.call_method(&catalog, "reset", "(I)V", &[entry.kind.into()])?
                        .v()?;
                }
                let object = if let Some(object) = refs.lookup(entry.kind, entry.id) {
                    object
                } else {
                    let object = env.with_local_frame(12, |env| -> Result<GlobalRef> {
                        let content = class(env, &loader, entry.native_type.as_deref().unwrap())?;
                        let object = if matches!(entry.kind, 3 | 12) {
                            env.new_object(content, "(S)V", &[entry.id.into()])?
                        } else {
                            let name = env.new_string(&entry.name)?;
                            env.new_object(
                                content,
                                "(Ljava/lang/String;S)V",
                                &[(&name).into(), entry.id.into()],
                            )?
                        };
                        env.new_global_ref(object)
                    })?;
                    refs.bind(entry.kind, entry.id, object.clone());
                    object
                };
                env.call_method(
                    &catalog,
                    "append",
                    "(ILmindustry/ctype/Content;)V",
                    &[entry.kind.into(), object.as_obj().into()],
                )?
                .v()?;
            }
            for &(kind, id, winner) in names {
                let object = refs.lookup(kind, id).unwrap();
                env.call_method(
                    &catalog,
                    "index",
                    "(ILmindustry/ctype/MappableContent;Z)V",
                    &[kind.into(), object.as_obj().into(), winner.into()],
                )?
                .v()?;
            }
            for entry in entries {
                let (owner, object) = &refs.0[&(entry.kind, entry.id)];
                env.with_local_frame(72, |env| {
                    write_fields(
                        env,
                        &loader,
                        &refs,
                        object.as_obj(),
                        &entry.fields,
                        *owner != 0,
                    )
                })?;
            }
            if let Some((kind, id)) = last {
                let last = refs
                    .lookup(kind, id)
                    .ok_or(Error::NullPtr("last content"))?;
                env.set_field(
                    &catalog,
                    "lastAdded",
                    "Lmindustry/ctype/Content;",
                    last.as_obj().into(),
                )?;
            }
            Ok(())
        })
    }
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
                    write_fields(env, &loader, &refs, &object, &item.fields, false)?;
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
