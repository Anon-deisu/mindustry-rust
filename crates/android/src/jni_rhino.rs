// Source: android/src/mindustry/android/AndroidRhinoContext.java
//! Rhino compatibility for ART mods only. Android's class loader owns the
//! current DEX; each call borrows the caller's JNI frame, including on a
//! plugin thread that has no reference to the GL-thread Rust client.
use crate::{
    android_rhino_context::{AndroidClassLoader, AndroidDexHost, DexStorage},
    jni_host::{directory, string},
};
use jni::{
    JNIEnv, NativeMethod,
    errors::Result as JniResult,
    objects::{JByteArray, JClass, JObject, JString, JValue},
    sys::{jboolean, jobject},
};
use std::{io, path::Path};

const RHINO: &str = "mindustry/android/AndroidRhinoContext";
const FACTORY: &str = "mindustry/android/AndroidRhinoContext$AndroidContextFactory";
const LOADER: &str = "mindustry/android/AndroidRhinoContext$BaseAndroidClassLoader";
const DEX: &str = "com/android/dex/Dex";

pub fn register(env: &mut JNIEnv) -> JniResult<()> {
    macro_rules! native {
        ($name:literal, $sig:literal, $callback:ident) => {
            NativeMethod {
                name: $name.into(),
                sig: $sig.into(),
                fn_ptr: $callback as *mut std::ffi::c_void,
            }
        };
    }
    env.register_native_methods(
        RHINO,
        &[native!("enter", "(Ljava/io/File;)Lrhino/Context;", enter)],
    )?;
    env.register_native_methods(
        LOADER,
        &[
            native!("initialize", "(Ljava/io/File;Ljava/io/File;)V", initialize),
            native!("define", "(Ljava/lang/String;[B)Ljava/lang/Class;", define),
            native!(
                "loadClass",
                "(Ljava/lang/String;Z)Ljava/lang/Class;",
                load_class
            ),
            native!("reset", "()V", reset),
        ],
    )
}

fn enter_context<'local>(env: &mut JNIEnv<'local>, cache: &JObject) -> JniResult<JObject<'local>> {
    const CONTEXT_FACTORY: &str = "rhino/ContextFactory";
    let explicit = env
        .call_static_method(CONTEXT_FACTORY, "hasExplicitGlobal", "()Z", &[])?
        .z()?;
    let factory = if explicit {
        let current = env
            .call_static_method(
                CONTEXT_FACTORY,
                "getGlobal",
                "()Lrhino/ContextFactory;",
                &[],
            )?
            .l()?;
        if !env.is_instance_of(&current, FACTORY)? {
            env.throw_new(
                "java/lang/IllegalStateException",
                "Cannot initialize factory for Android Rhino: There is already another factory",
            )?;
            return Ok(JObject::null());
        }
        current
    } else {
        let factory = env.new_object(FACTORY, "(Ljava/io/File;)V", &[cache.into()])?;
        let setter = env
            .call_static_method(
                CONTEXT_FACTORY,
                "getGlobalSetter",
                "()Lrhino/ContextFactory$GlobalSetter;",
                &[],
            )?
            .l()?;
        env.call_method(
            setter,
            "setContextFactoryGlobal",
            "(Lrhino/ContextFactory;)V",
            &[(&factory).into()],
        )?;
        factory
    };
    env.call_method(factory, "enterContext", "()Lrhino/Context;", &[])?
        .l()
}

// The native calls are made from Java. Keep a pending Java exception, including
// ClassNotFoundException, intact; filesystem failures cross as IOException.
fn report(env: &mut JNIEnv, error: io::Error) {
    if !env.exception_check().unwrap() {
        env.throw_new("java/io/IOException", error.to_string())
            .unwrap();
    }
}

fn object_result(env: &mut JNIEnv, result: io::Result<JObject>) -> jobject {
    match result {
        Ok(value) => value.into_raw(),
        Err(error) => {
            report(env, error);
            std::ptr::null_mut()
        }
    }
}

extern "system" fn enter(mut env: JNIEnv, _: JClass, cache: JObject) -> jobject {
    let result = enter_context(&mut env, &cache).map_err(io::Error::other);
    object_result(&mut env, result)
}

struct DexHost<'env, 'local, 'object> {
    env: &'env mut JNIEnv<'local>,
    loader: &'env JObject<'object>,
    // Shared by CfTranslator and DexMerger within one defineClass operation.
    context: Option<JObject<'local>>,
}

impl<'env, 'local, 'object> DexHost<'env, 'local, 'object> {
    fn new(env: &'env mut JNIEnv<'local>, loader: &'env JObject<'object>) -> Self {
        Self {
            env,
            loader,
            context: None,
        }
    }

    fn class_loader(self) -> JniResult<AndroidClassLoader<Self>> {
        let path = self
            .env
            .get_field(self.loader, "dexPath", "Ljava/lang/String;")?
            .l()?;
        let storage = if path.is_null() {
            let last = self.env.get_field(self.loader, "last", "[B")?.l()?;
            DexStorage::InMemory(if last.is_null() {
                None
            } else {
                Some(self.env.convert_byte_array(JByteArray::from(last))?)
            })
        } else {
            let code_cache = self
                .env
                .get_field(self.loader, "codeCache", "Ljava/lang/String;")?
                .l()?;
            DexStorage::File {
                path: string(self.env, path)?.into(),
                code_cache: string(self.env, code_cache)?.into(),
            }
        };
        Ok(AndroidClassLoader {
            storage,
            host: self,
        })
    }

    fn translate(&mut self, name: &str, bytecode: &[u8]) -> JniResult<Vec<u8>> {
        let env = &mut self.env;
        let options = env.new_object("com/android/dx/dex/DexOptions", "()V", &[])?;
        let file = env.new_object(
            "com/android/dx/dex/file/DexFile",
            "(Lcom/android/dx/dex/DexOptions;)V",
            &[(&options).into()],
        )?;
        let bytes = env.byte_array_from_slice(bytecode)?;
        let path = env.new_string(format!("{}.class", name.replace('.', "/")))?;
        let class = env.new_object(
            "com/android/dx/cf/direct/DirectClassFile",
            "([BLjava/lang/String;Z)V",
            &[(&bytes).into(), (&path).into(), true.into()],
        )?;
        let attributes = env
            .get_static_field(
                "com/android/dx/cf/direct/StdAttributeFactory",
                "THE_ONE",
                "Lcom/android/dx/cf/direct/StdAttributeFactory;",
            )?
            .l()?;
        env.call_method(
            &class,
            "setAttributeFactory",
            "(Lcom/android/dx/cf/direct/AttributeFactory;)V",
            &[(&attributes).into()],
        )?;
        env.call_method(&class, "getMagic", "()I", &[])?;
        let context = env.new_object("com/android/dx/command/dexer/DxContext", "()V", &[])?;
        let cf = env.new_object("com/android/dx/dex/cf/CfOptions", "()V", &[])?;
        let definition = env
            .call_static_method(
                "com/android/dx/dex/cf/CfTranslator",
                "translate",
                concat!(
                    "(Lcom/android/dx/command/dexer/DxContext;",
                    "Lcom/android/dx/cf/direct/DirectClassFile;[B",
                    "Lcom/android/dx/dex/cf/CfOptions;Lcom/android/dx/dex/DexOptions;",
                    "Lcom/android/dx/dex/file/DexFile;)Lcom/android/dx/dex/file/ClassDefItem;"
                ),
                &[
                    (&context).into(),
                    (&class).into(),
                    JValue::Object(&JObject::null()),
                    (&cf).into(),
                    (&options).into(),
                    (&file).into(),
                ],
            )?
            .l()?;
        self.context = Some(context);
        env.call_method(
            &file,
            "add",
            "(Lcom/android/dx/dex/file/ClassDefItem;)V",
            &[(&definition).into()],
        )?;
        let dex = env
            .call_method(
                file,
                "toDex",
                "(Ljava/io/Writer;Z)[B",
                &[JValue::Object(&JObject::null()), false.into()],
            )?
            .l()?;
        env.convert_byte_array(JByteArray::from(dex))
    }

    fn merge(&mut self, new: &[u8], old: &[u8]) -> JniResult<Vec<u8>> {
        let env = &mut self.env;
        let files = env.new_object_array(2, DEX, JObject::null())?;
        for (index, dex) in [new, old].into_iter().enumerate() {
            let bytes = env.byte_array_from_slice(dex)?;
            let file = env.new_object(DEX, "([B)V", &[(&bytes).into()])?;
            env.set_object_array_element(&files, index as i32, file)?;
        }
        let policy = env
            .get_static_field(
                "com/android/dx/merge/CollisionPolicy",
                "KEEP_FIRST",
                "Lcom/android/dx/merge/CollisionPolicy;",
            )?
            .l()?;
        let merger = env.new_object(
            "com/android/dx/merge/DexMerger",
            concat!(
                "([Lcom/android/dex/Dex;Lcom/android/dx/merge/CollisionPolicy;",
                "Lcom/android/dx/command/dexer/DxContext;)V"
            ),
            &[
                (&files).into(),
                (&policy).into(),
                self.context.as_ref().unwrap().into(),
            ],
        )?;
        let merged = env
            .call_method(merger, "merge", "()Lcom/android/dex/Dex;", &[])?
            .l()?;
        let bytes = env.call_method(merged, "getBytes", "()[B", &[])?.l()?;
        env.convert_byte_array(JByteArray::from(bytes))
    }

    fn parent(&mut self) -> JniResult<JObject<'local>> {
        self.env
            .call_method(self.loader, "getParent", "()Ljava/lang/ClassLoader;", &[])?
            .l()
    }

    fn lookup(&mut self, loader: &JObject, method: &str, name: &str) -> JniResult<JObject<'local>> {
        let name = self.env.new_string(name)?;
        self.env
            .call_method(
                loader,
                method,
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[(&name).into()],
            )?
            .l()
    }

    fn load_memory(&mut self, name: &str, dex: &[u8]) -> JniResult<JObject<'local>> {
        let parent = self.parent()?;
        let bytes = self.env.byte_array_from_slice(dex)?;
        self.env
            .set_field(self.loader, "last", "[B", (&bytes).into())?;
        let buffer = self
            .env
            .call_static_method(
                "java/nio/ByteBuffer",
                "wrap",
                "([B)Ljava/nio/ByteBuffer;",
                &[(&bytes).into()],
            )?
            .l()?;
        let loader = self.env.new_object(
            "dalvik/system/InMemoryDexClassLoader",
            "(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V",
            &[(&buffer).into(), (&parent).into()],
        )?;
        self.lookup(&loader, "loadClass", name)
    }

    fn load_file(
        &mut self,
        name: &str,
        dex: &Path,
        code_cache: &Path,
    ) -> JniResult<JObject<'local>> {
        let parent = self.parent()?;
        let path = self.env.new_string(dex.to_string_lossy())?;
        let cache = self.env.new_string(code_cache.to_string_lossy())?;
        let loader = self.env.new_object(
            "dalvik/system/DexClassLoader",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/ClassLoader;)V",
            &[
                (&path).into(),
                (&cache).into(),
                JValue::Object(&JObject::null()),
                (&parent).into(),
            ],
        )?;
        self.lookup(&loader, "loadClass", name)
    }
}

impl<'local> AndroidDexHost for DexHost<'_, 'local, '_> {
    type Class = JObject<'local>;

    fn translate_java_class(&mut self, name: &str, bytecode: &[u8]) -> io::Result<Vec<u8>> {
        self.translate(name, bytecode).map_err(io::Error::other)
    }

    fn merge_dex_keep_first(&mut self, new: &[u8], previous: &[u8]) -> io::Result<Vec<u8>> {
        self.merge(new, previous).map_err(io::Error::other)
    }

    fn load_in_memory_dex(&mut self, name: &str, dex: &[u8]) -> io::Result<Self::Class> {
        self.load_memory(name, dex).map_err(io::Error::other)
    }

    fn load_file_dex(
        &mut self,
        name: &str,
        dex: &Path,
        code_cache: &Path,
    ) -> io::Result<Self::Class> {
        self.load_file(name, dex, code_cache)
            .map_err(io::Error::other)
    }

    fn find_loaded_class(&mut self, name: &str) -> io::Result<Option<Self::Class>> {
        let class = self
            .lookup(self.loader, "findLoadedClass", name)
            .map_err(io::Error::other)?;
        Ok((!class.is_null()).then_some(class))
    }

    fn parent_load_class(&mut self, name: &str) -> io::Result<Self::Class> {
        let parent = self.parent().map_err(io::Error::other)?;
        self.lookup(&parent, "loadClass", name)
            .map_err(io::Error::other)
    }
}

fn init_storage(
    env: &mut JNIEnv,
    loader: &JObject,
    cache: JObject,
    code_cache: JObject,
) -> io::Result<()> {
    let sdk = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .and_then(|value| value.i())
        .map_err(io::Error::other)?;
    let cache = directory(env, cache).map_err(io::Error::other)?;
    let code_cache = directory(env, code_cache).map_err(io::Error::other)?;
    let state = AndroidClassLoader::new(DexHost::new(env, loader), sdk, &cache, code_cache)?;
    if let DexStorage::File { path, code_cache } = state.storage {
        for (name, path) in [("dexPath", path), ("codeCache", code_cache)] {
            let value = env
                .new_string(path.to_string_lossy())
                .map_err(io::Error::other)?;
            env.set_field(loader, name, "Ljava/lang/String;", (&value).into())
                .map_err(io::Error::other)?;
        }
    }
    Ok(())
}

extern "system" fn initialize(
    mut env: JNIEnv,
    loader: JObject,
    cache: JObject,
    code_cache: JObject,
) {
    if let Err(error) = init_storage(&mut env, &loader, cache, code_cache) {
        report(&mut env, error);
    }
}

extern "system" fn reset(mut env: JNIEnv, loader: JObject) {
    let result = DexHost::new(&mut env, &loader)
        .class_loader()
        .map_err(io::Error::other)
        .and_then(|mut state| state.reset())
        .and_then(|_| {
            env.set_field(&loader, "last", "[B", JValue::Object(&JObject::null()))
                .map_err(io::Error::other)
        });
    if let Err(error) = result {
        report(&mut env, error);
    }
}

extern "system" fn define(
    mut env: JNIEnv,
    loader: JObject,
    name: JString,
    data: JByteArray,
) -> jobject {
    let result = (|| {
        env.ensure_local_capacity(64).map_err(io::Error::other)?;
        let name = string(&mut env, name.into()).map_err(io::Error::other)?;
        let bytes = env.convert_byte_array(data).map_err(io::Error::other)?;
        DexHost::new(&mut env, &loader)
            .class_loader()
            .map_err(io::Error::other)?
            .define_class(&name, &bytes)
    })();
    object_result(&mut env, result)
}

extern "system" fn load_class(
    mut env: JNIEnv,
    loader: JObject,
    name: JString,
    _: jboolean,
) -> jobject {
    let result = (|| {
        let name = string(&mut env, name.into()).map_err(io::Error::other)?;
        DexHost::new(&mut env, &loader)
            .class_loader()
            .map_err(io::Error::other)?
            .load_class(&name)
    })();
    object_result(&mut env, result)
}
