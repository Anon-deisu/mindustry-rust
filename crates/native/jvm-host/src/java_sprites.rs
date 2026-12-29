// Source: core/src/mindustry/graphics/MultiPacker.java
// Source: Arc/arc-core/src/arc/graphics/{Pixmap,g2d/PixmapRegion}.java
//! Synchronous calls into the four active Rust atlas packers. Java exchanges
//! RGBA bytes, not addresses into the renderer or its movable page storage.
use crate::vm::string;
use jni::{
    JNIEnv, NativeMethod,
    errors::Result as JniResult,
    objects::{GlobalRef, JByteArray, JClass, JIntArray, JString},
    sys::{JNI_FALSE, jboolean, jbyteArray, jobject},
};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    ffi::c_void,
    ptr,
};

pub struct SpriteImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct SpriteRegion {
    pub image: SpriteImage,
    pub bounds: [i32; 4],
    pub splits: Option<[i32; 4]>,
    pub pads: Option<[i32; 4]>,
}

pub trait SpritePacker {
    fn outlined(&mut self, name: &str, register: bool) -> bool;
    fn has(&self, page: Option<usize>, name: &str) -> bool;
    fn read(&self, name: &str, packed: bool) -> Result<Option<SpriteImage>, String>;
    fn pack(&mut self, page: usize, name: String, region: SpriteRegion) -> Result<(), String>;
    fn decode(&self, bytes: &[u8]) -> Result<SpriteImage, String>;
    fn outline(&self, image: SpriteImage, color: u32, radius: i32) -> SpriteImage;
    fn draw(
        &self,
        image: SpriteImage,
        source: SpriteImage,
        dest: [i32; 2],
        bounds: [i32; 4],
        blend: bool,
    ) -> SpriteImage;
}

thread_local! {
    static CURRENT: Cell<*const ()> = const { Cell::new(ptr::null()) };
}

struct Restore(*const ());

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

pub(crate) fn enter<T>(packer: &mut dyn SpritePacker, call: impl FnOnce() -> T) -> T {
    let active = RefCell::new(packer);
    let _restore = Restore(CURRENT.replace(ptr::from_ref(&active).cast()));
    call()
}

type CallbackResult<T> = Result<T, Box<dyn Error>>;

fn callback<T: Default>(
    env: &mut JNIEnv,
    body: impl FnOnce(&mut JNIEnv, &mut dyn SpritePacker) -> CallbackResult<T>,
) -> T {
    let active = CURRENT.get();
    if active.is_null() {
        let _ = env.throw_new("java/lang/IllegalStateException", "No active MultiPacker");
        return T::default();
    }
    // SAFETY: enter registers the stack cell only on this thread. Restore
    // removes it before the cell goes out of scope, including unwinding, and
    // the borrow cannot escape body. Reject reentry through the same packer.
    let active = unsafe { &*active.cast::<RefCell<&mut dyn SpritePacker>>() };
    let Ok(mut packer) = active.try_borrow_mut() else {
        let _ = env.throw_new(
            "java/lang/IllegalStateException",
            "MultiPacker is already in use",
        );
        return T::default();
    };
    match body(env, &mut **packer) {
        Ok(result) => result,
        Err(error) => {
            if !matches!(
                error.downcast_ref::<jni::errors::Error>(),
                Some(jni::errors::Error::JavaException)
            ) {
                let _ = env.throw_new("java/lang/IllegalArgumentException", error.to_string());
            }
            T::default()
        }
    }
}

fn pixels(env: &JNIEnv, width: i32, height: i32, data: JByteArray) -> CallbackResult<SpriteImage> {
    let (width, height) = (u32::try_from(width)?, u32::try_from(height)?);
    let pixels = env.convert_byte_array(data)?;
    if width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(4))
        != Some(pixels.len() as u32)
    {
        return Err("Invalid Pixmap byte count".into());
    }
    Ok(SpriteImage {
        width,
        height,
        pixels,
    })
}

fn pixmap(env: &mut JNIEnv, class: &JClass, image: SpriteImage) -> JniResult<jobject> {
    let bytes = env.byte_array_from_slice(&image.pixels)?;
    let object = env
        .call_static_method(
            class,
            "fromBytes",
            "(II[B)Larc/graphics/Pixmap;",
            &[
                (image.width as i32).into(),
                (image.height as i32).into(),
                (&bytes).into(),
            ],
        )?
        .l()?;
    Ok(object.into_raw())
}

fn patch(env: &JNIEnv, array: JIntArray) -> JniResult<Option<[i32; 4]>> {
    if array.is_null() {
        return Ok(None);
    }
    let mut values = [0; 4];
    env.get_int_array_region(&array, 0, &mut values)?;
    Ok(Some(values))
}

extern "system" fn outlined(
    mut env: JNIEnv,
    _: JClass,
    name: JString,
    register: jboolean,
) -> jboolean {
    callback(&mut env, |env, packer| {
        Ok(packer.outlined(&string(env, &name)?, register != JNI_FALSE) as jboolean)
    })
}

extern "system" fn has(mut env: JNIEnv, _: JClass, page: i32, name: JString) -> jboolean {
    callback(&mut env, |env, packer| {
        Ok(packer.has((page != -1).then_some(page as usize), &string(env, &name)?) as jboolean)
    })
}

extern "system" fn read(
    mut env: JNIEnv,
    class: JClass,
    name: JString,
    packed: jboolean,
) -> jobject {
    callback(&mut env, |env, packer| {
        let Some(image) = packer.read(&string(env, &name)?, packed != JNI_FALSE)? else {
            return Ok(ptr::null_mut());
        };
        Ok(pixmap(env, &class, image)?)
    })
}

extern "system" fn pack(
    mut env: JNIEnv,
    _: JClass,
    page: i32,
    name: JString,
    width: i32,
    height: i32,
    data: JByteArray,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    splits: JIntArray,
    pads: JIntArray,
) {
    callback(&mut env, |env, packer| {
        let region = SpriteRegion {
            image: pixels(env, width, height, data)?,
            bounds: [x, y, w, h],
            splits: patch(env, splits)?,
            pads: patch(env, pads)?,
        };
        packer.pack(page as usize, string(env, &name)?, region)?;
        Ok(())
    });
}

extern "system" fn decode(mut env: JNIEnv, class: JClass, data: JByteArray) -> jobject {
    callback(&mut env, |env, packer| {
        let image = packer.decode(&env.convert_byte_array(data)?)?;
        Ok(pixmap(env, &class, image)?)
    })
}

extern "system" fn outline(
    mut env: JNIEnv,
    class: JClass,
    width: i32,
    height: i32,
    data: JByteArray,
    color: i32,
    radius: i32,
) -> jobject {
    callback(&mut env, |env, packer| {
        let image = packer.outline(pixels(env, width, height, data)?, color as u32, radius);
        Ok(pixmap(env, &class, image)?)
    })
}

extern "system" fn draw(
    mut env: JNIEnv,
    _: JClass,
    width: i32,
    height: i32,
    data: JByteArray,
    sw: i32,
    sh: i32,
    source: JByteArray,
    x: i32,
    y: i32,
    sx: i32,
    sy: i32,
    w: i32,
    h: i32,
    blend: jboolean,
) -> jbyteArray {
    callback(&mut env, |env, packer| {
        let image = packer.draw(
            pixels(env, width, height, data)?,
            pixels(env, sw, sh, source)?,
            [x, y],
            [sx, sy, w, h],
            blend != JNI_FALSE,
        );
        Ok(env.byte_array_from_slice(&image.pixels)?.into_raw())
    })
}

pub(crate) fn bind(env: &mut JNIEnv, class: &GlobalRef) -> JniResult<()> {
    let methods = [
        (
            "outlined",
            "(Ljava/lang/String;Z)Z",
            outlined as *mut c_void,
        ),
        ("hasPacked", "(ILjava/lang/String;)Z", has as *mut c_void),
        (
            "read",
            "(Ljava/lang/String;Z)Larc/graphics/Pixmap;",
            read as *mut c_void,
        ),
        (
            "pack",
            "(ILjava/lang/String;II[BIIII[I[I)V",
            pack as *mut c_void,
        ),
        ("decode", "([B)Larc/graphics/Pixmap;", decode as *mut c_void),
        (
            "outline",
            "(II[BII)Larc/graphics/Pixmap;",
            outline as *mut c_void,
        ),
        ("draw", "(II[BII[BIIIIIIZ)[B", draw as *mut c_void),
    ]
    .map(|(name, sig, fn_ptr)| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr,
    });
    env.register_native_methods(class, &methods)
}
