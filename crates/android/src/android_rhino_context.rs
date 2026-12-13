// Source: android/src/mindustry/android/AndroidRhinoContext.java
//! Android generated-class context and process-wide factory lifecycle.
//!
//! ECMAScript execution belongs to `mindustry::modding::scripts::Scripts` (Boa).
//! This module implements the Android bytecode/class-loader boundary; entering
//! it neither creates a second script realm nor replaces the native JS bindings.
use std::{
    any::Any,
    cell::RefCell,
    fs, io,
    marker::PhantomData,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
};

pub trait AndroidDexHost {
    type Class;
    fn translate_java_class(&mut self, name: &str, bytecode: &[u8]) -> io::Result<Vec<u8>>;
    fn merge_dex_keep_first(&mut self, new_dex: &[u8], previous: &[u8]) -> io::Result<Vec<u8>>;
    fn load_in_memory_dex(&mut self, name: &str, dex: &[u8]) -> io::Result<Self::Class>;
    fn load_file_dex(
        &mut self,
        name: &str,
        dex: &Path,
        code_cache: &Path,
    ) -> io::Result<Self::Class>;
    fn find_loaded_class(&mut self, name: &str) -> io::Result<Option<Self::Class>>;
    fn parent_load_class(&mut self, name: &str) -> io::Result<Self::Class>;
}
pub enum DexStorage {
    InMemory(Option<Vec<u8>>),
    File { path: PathBuf, code_cache: PathBuf },
}
pub struct AndroidClassLoader<H: AndroidDexHost> {
    pub host: H,
    pub storage: DexStorage,
}
impl<H: AndroidDexHost> AndroidClassLoader<H> {
    pub fn new(host: H, sdk: i32, cache: &Path, code_cache: PathBuf) -> io::Result<Self> {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let storage = if sdk >= 26 {
            DexStorage::InMemory(None)
        } else {
            fs::create_dir_all(cache)?;
            DexStorage::File {
                path: cache.join(format!("{}.dex", NEXT_ID.fetch_add(1, Ordering::Relaxed))),
                code_cache,
            }
        };
        let mut loader = Self { host, storage };
        loader.reset()?;
        Ok(loader)
    }
    fn previous(&self) -> io::Result<Option<Vec<u8>>> {
        match &self.storage {
            DexStorage::InMemory(bytes) => Ok(bytes.clone()),
            DexStorage::File { path, .. } => {
                if path.exists() {
                    Ok(Some(fs::read(path)?))
                } else {
                    Ok(None)
                }
            }
        }
    }
    pub fn define_class(&mut self, name: &str, bytecode: &[u8]) -> io::Result<H::Class> {
        let mut dex = self.host.translate_java_class(name, bytecode)?;
        if let Some(previous) = self.previous()? {
            dex = self.host.merge_dex_keep_first(&dex, &previous)?;
        }
        self.load_dex(name, dex)
    }
    fn load_dex(&mut self, name: &str, dex: Vec<u8>) -> io::Result<H::Class> {
        match &mut self.storage {
            DexStorage::InMemory(last) => {
                *last = Some(dex);
                self.host.load_in_memory_dex(name, last.as_ref().unwrap())
            }
            DexStorage::File { path, code_cache } => {
                fs::write(&*path, dex)?;
                self.host.load_file_dex(name, path, code_cache)
            }
        }
    }
    pub fn load_class(&mut self, name: &str) -> io::Result<H::Class> {
        if let Some(class) = self.host.find_loaded_class(name)? {
            return Ok(class);
        }
        if let Some(dex) = self.previous()? {
            return self.load_dex(name, dex);
        }
        self.host.parent_load_class(name)
    }
    /// GeneratedClassLoader.linkClass is intentionally empty in the original.
    pub fn link_class(&self, _class: &H::Class) {}
    pub fn reset(&mut self) -> io::Result<()> {
        match &mut self.storage {
            DexStorage::InMemory(last) => *last = None,
            DexStorage::File { path, .. } => {
                if path.exists() {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(())
    }
}

type ExplicitFactory = Arc<dyn Any + Send + Sync>;
static GLOBAL_FACTORY: Mutex<Option<ExplicitFactory>> = Mutex::new(None);
static NEXT_CONTEXT: AtomicU64 = AtomicU64::new(1);

struct ActiveContext {
    id: u64,
    enters: usize,
}
thread_local! {
    static ACTIVE_CONTEXT: RefCell<Option<ActiveContext>> = const { RefCell::new(None) };
}

/// Installs an explicit process-wide factory, matching ContextFactory's global
/// setter. Once installed, another factory cannot replace it.
pub fn install_global_context_factory<F: Any + Send + Sync>(factory: F) -> io::Result<()> {
    let mut global = GLOBAL_FACTORY.lock().unwrap();
    if global.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "ContextFactory already has an explicit global factory",
        ));
    }
    *global = Some(Arc::new(factory));
    Ok(())
}

/// The first Android enter fixes the cache directory and application loader.
/// Later enters reuse that factory, even when supplied another cache path.
pub struct AndroidContextFactory<H: AndroidDexHost> {
    application_class_loader: Mutex<AndroidClassLoader<H>>,
    sdk: i32,
    cache_directory: PathBuf,
    code_cache_directory: PathBuf,
}
impl<H: AndroidDexHost> AndroidContextFactory<H> {
    pub fn new(host: H, sdk: i32, cache: &Path, code_cache: PathBuf) -> io::Result<Self> {
        Ok(Self {
            application_class_loader: Mutex::new(AndroidClassLoader::new(
                host,
                sdk,
                cache,
                code_cache.clone(),
            )?),
            sdk,
            cache_directory: cache.to_path_buf(),
            code_cache_directory: code_cache,
        })
    }
    pub fn cache_directory(&self) -> &Path {
        &self.cache_directory
    }
    /// The caller supplies a host bound to the requested parent class loader.
    pub fn create_class_loader(&self, host: H) -> io::Result<AndroidClassLoader<H>> {
        AndroidClassLoader::new(
            host,
            self.sdk,
            &self.cache_directory,
            self.code_cache_directory.clone(),
        )
    }
    pub fn with_application_class_loader<R>(
        &self,
        action: impl FnOnce(&mut AndroidClassLoader<H>) -> io::Result<R>,
    ) -> io::Result<R> {
        action(&mut self.application_class_loader.lock().unwrap())
    }
    fn on_context_released(&self) -> io::Result<()> {
        self.with_application_class_loader(AndroidClassLoader::reset)
    }
}

/// A thread's entered context. Nested enters share its identity and loader;
/// only the final explicit release resets generated DEX, like Context.exit().
/// The token is thread-affine because Rhino enter/exit are thread-affine.
#[must_use = "release the entered Android context when its owner exits"]
pub struct AndroidScriptContext<H: AndroidDexHost> {
    id: u64,
    factory: Arc<AndroidContextFactory<H>>,
    thread: PhantomData<Rc<()>>,
}
impl<H: AndroidDexHost> AndroidScriptContext<H> {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn factory(&self) -> &Arc<AndroidContextFactory<H>> {
        &self.factory
    }
    pub fn define_class(&self, name: &str, bytecode: &[u8]) -> io::Result<H::Class> {
        self.factory
            .with_application_class_loader(|loader| loader.define_class(name, bytecode))
    }
    pub fn load_class(&self, name: &str) -> io::Result<H::Class> {
        self.factory
            .with_application_class_loader(|loader| loader.load_class(name))
    }
    pub fn release(self) -> io::Result<()> {
        let released = ACTIVE_CONTEXT.with(|slot| {
            let mut active = slot.borrow_mut();
            let context = active.as_mut().unwrap();
            context.enters -= 1;
            if context.enters == 0 {
                *active = None;
                true
            } else {
                false
            }
        });
        if released {
            self.factory.on_context_released()?;
        }
        Ok(())
    }
}

pub fn enter_with_host<H: AndroidDexHost + Send + 'static>(
    sdk: i32,
    cache_directory: &Path,
    code_cache_directory: PathBuf,
    make_host: impl FnOnce() -> io::Result<H>,
) -> io::Result<AndroidScriptContext<H>> {
    let factory =
        {
            let mut global = GLOBAL_FACTORY.lock().unwrap();
            if global.is_none() {
                *global = Some(Arc::new(AndroidContextFactory::new(
                    make_host()?,
                    sdk,
                    cache_directory,
                    code_cache_directory,
                )?));
            }
            Arc::clone(global.as_ref().unwrap())
            .downcast::<AndroidContextFactory<H>>()
            .map_err(|_| io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Cannot initialize factory for Android Rhino: There is already another factory",
            ))?
        };
    let id = ACTIVE_CONTEXT.with(|slot| {
        let mut active = slot.borrow_mut();
        let context = active.get_or_insert_with(|| ActiveContext {
            id: NEXT_CONTEXT.fetch_add(1, Ordering::Relaxed),
            enters: 0,
        });
        context.enters += 1;
        context.id
    });
    Ok(AndroidScriptContext {
        id,
        factory,
        thread: PhantomData,
    })
}

#[cfg(target_os = "android")]
pub fn enter(
    cache_directory: &Path,
    activity: &crate::android_activity::AndroidActivity,
) -> io::Result<AndroidScriptContext<crate::android_dex_native::NativeAndroidDexHost>> {
    use crate::android_dex_native::NativeAndroidDexHost;
    use jni::objects::JString;
    let (sdk, code_cache, host) = activity.with_env(|env, activity| {
        let sdk = env
            .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()?;
        let cache = env
            .call_method(activity, "getCodeCacheDir", "()Ljava/io/File;", &[])?
            .l()?;
        let path = JString::from(
            env.call_method(cache, "getPath", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let code_cache = PathBuf::from(String::from(env.get_string(&path)?));
        let parent = env
            .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let parent = env.new_global_ref(parent)?;
        Ok((sdk, code_cache, NativeAndroidDexHost::new(env, parent)?))
    })?;
    enter_with_host(sdk, cache_directory, code_cache, || Ok(host))
}
