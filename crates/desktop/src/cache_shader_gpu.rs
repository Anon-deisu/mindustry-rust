// Source: core/src/mindustry/graphics/{Shaders,CacheLayer}.java
// Source: Arc/arc-core/src/arc/graphics/gl/Shader.java
use super::surface_gpu::SurfaceGpu;
use crate::gl_profiler as glow;
use mindustry::{
    core::FileTree,
    graphics::cache_layer::{CacheShader, CacheShaderClass, CacheShaderSource, SurfaceShader},
};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    path::PathBuf,
    rc::{Rc, Weak},
};

/// The stock renderer and script field access must bind the same program.
/// A weak index on the context also lets EGL recreate live script objects.
pub(crate) struct NativeCacheShader {
    gl: RefCell<Weak<glow::Context>>,
    program: Cell<Option<glow::Program>>,
    texture: Cell<Option<glow::Texture>>,
    builtin: Option<SurfaceShader>,
    class: CacheShaderClass,
    source: (String, String, Option<PathBuf>),
}

impl NativeCacheShader {
    pub(crate) fn load(
        gl: &Rc<glow::Context>,
        files: &FileTree,
        source: CacheShaderSource,
    ) -> Result<Rc<dyn CacheShader>, Box<dyn Error>> {
        let builtin = match &source {
            CacheShaderSource::Builtin(kind) => Some(*kind),
            _ => None,
        };
        if builtin.is_some() {
            for shader in gl.cache_shaders.borrow().values().filter_map(Weak::upgrade) {
                if shader.builtin == builtin {
                    return Ok(shader);
                }
            }
        }
        let read = |base: &str, extension: &str| {
            std::fs::read_to_string(files.get(&format!("shaders/{base}.{extension}")))
        };
        let (vertex, fragment, class) = match source {
            CacheShaderSource::Raw {
                vertex,
                fragment,
                surface,
            } => (
                vertex,
                fragment,
                if surface {
                    CacheShaderClass::Surface
                } else {
                    CacheShaderClass::Shader
                },
            ),
            CacheShaderSource::Load { fragment, vertex } => (
                read(&vertex, "vert")?,
                read(&fragment, "frag")?,
                CacheShaderClass::Load,
            ),
            source => {
                let (fragment, class) = match source {
                    CacheShaderSource::Builtin(kind) => {
                        let (_, name) = SurfaceShader::BUILTINS
                            .iter()
                            .find(|(shader, _)| *shader == kind)
                            .unwrap();
                        let class = match kind {
                            SurfaceShader::Screenspace => CacheShaderClass::Load,
                            SurfaceShader::Space => CacheShaderClass::Space,
                            _ => CacheShaderClass::Surface,
                        };
                        (read(name, "frag")?, class)
                    }
                    CacheShaderSource::Surface(name) => {
                        (read(&name, "frag")?, CacheShaderClass::Surface)
                    }
                    CacheShaderSource::Space(name) => {
                        (read(&name, "frag")?, CacheShaderClass::Space)
                    }
                    _ => unreachable!(),
                };
                (read("screenspace", "vert")?, fragment, class)
            }
        };
        let texture = class.is_surface().then(|| {
            files.get(match (class, builtin) {
                (CacheShaderClass::Space, _) => "sprites/space.png",
                (_, Some(SurfaceShader::Caustics)) => "sprites/caustics.png",
                _ => "sprites/noise.png",
            })
        });
        let shader = Rc::new(Self {
            gl: RefCell::new(Rc::downgrade(gl)),
            program: Cell::new(None),
            texture: Cell::new(None),
            builtin,
            class,
            source: (vertex, fragment, texture),
        });
        shader.compile(gl)?;
        Ok(shader)
    }

    fn compile(self: &Rc<Self>, gl: &Rc<glow::Context>) -> Result<(), Box<dyn Error>> {
        let (vertex, fragment, texture) = &self.source;
        let program = crate::planet_gpu::program(gl, vertex, fragment, true)?;
        self.program.set(Some(program));
        let space = self.class == CacheShaderClass::Space;
        if let Some(path) = texture
            && (space || self.uniform_location("u_noise") >= 0)
        {
            self.texture
                .set(Some(SurfaceGpu::load_texture(gl, path, true, space)?));
        }
        gl.cache_shaders
            .borrow_mut()
            .insert(program, Rc::downgrade(self));
        Ok(())
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn restore_all(
        old: &glow::Context,
        gl: &Rc<glow::Context>,
    ) -> Result<(), Box<dyn Error>> {
        for shader in old
            .cache_shaders
            .take()
            .into_values()
            .filter_map(|weak| weak.upgrade())
        {
            shader.gl.replace(Rc::downgrade(gl));
            shader.program.set(None);
            shader.texture.set(None);
            shader.compile(gl)?;
        }
        Ok(())
    }

    fn context(&self) -> Rc<glow::Context> {
        self.gl.borrow().upgrade().unwrap()
    }
}

impl CacheShader for NativeCacheShader {
    fn bind(&self) {
        unsafe { self.context().use_program(self.program.get()) };
    }

    fn apply(&self, [x, y, w, h]: [f32; 4], extent: [u32; 2], time: f32) {
        if !self.class.is_surface() {
            return;
        }
        let space = self.class == CacheShaderClass::Space;
        let set = |name, values: &[f32]| self.set_uniform_f(self.uniform_location(name), values);
        if space {
            set("u_campos", &[x, y]);
            set("u_ccampos", &[x, y]);
            set("u_resolution", &[extent[0] as f32, extent[1] as f32]);
        } else {
            set("u_campos", &[x - w / 2.0, y - h / 2.0]);
            set("u_resolution", &[w, h]);
        }
        set("u_time", &[time]);
        if let Some(texture) = self.texture.get() {
            let gl = self.context();
            unsafe {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.active_texture(glow::TEXTURE0);
            }
            let sampler = self.uniform_location(if space { "u_stars" } else { "u_noise" });
            self.set_uniform_i(sampler, &[1]);
        }
    }

    fn class(&self) -> CacheShaderClass {
        self.class
    }

    fn is_compiled(&self) -> bool {
        unsafe {
            self.context()
                .get_program_link_status(self.program.get().unwrap())
        }
    }

    fn log(&self) -> String {
        unsafe {
            self.context()
                .get_program_info_log(self.program.get().unwrap())
        }
    }

    fn source(&self, fragment: bool) -> String {
        let gl = self.context();
        let source = if fragment {
            &self.source.1
        } else {
            &self.source.0
        };
        glow::preprocess_shader(source, fragment, gl.version(), gl.gl30())
    }

    fn uniform_location(&self, name: &str) -> i32 {
        unsafe {
            self.context()
                .get_uniform_location(self.program.get().unwrap(), name)
                .map_or(-1, |location| location.0 as i32)
        }
    }

    fn set_uniform_f(&self, location: i32, values: &[f32]) {
        let gl = self.context();
        let loc = Some(glow::NativeUniformLocation(location as u32));
        unsafe {
            match *values {
                [a] => gl.uniform_1_f32(loc.as_ref(), a),
                [a, b] => gl.uniform_2_f32(loc.as_ref(), a, b),
                [a, b, c] => gl.uniform_3_f32(loc.as_ref(), a, b, c),
                [a, b, c, d] => gl.uniform_4_f32(loc.as_ref(), a, b, c, d),
                _ => unreachable!(),
            }
        }
    }

    fn set_uniform_i(&self, location: i32, values: &[i32]) {
        let gl = self.context();
        let loc = Some(glow::NativeUniformLocation(location as u32));
        unsafe {
            match *values {
                [a] => gl.uniform_1_i32(loc.as_ref(), a),
                [a, b] => gl.uniform_2_i32(loc.as_ref(), a, b),
                [a, b, c] => gl.uniform_3_i32(loc.as_ref(), a, b, c),
                [a, b, c, d] => gl.uniform_4_i32(loc.as_ref(), a, b, c, d),
                _ => unreachable!(),
            }
        }
    }

    fn is_disposed(&self) -> bool {
        self.program.get().is_none()
    }

    fn dispose(&self) {
        if let (Some(program), Some(gl)) = (self.program.take(), self.gl.borrow().upgrade()) {
            gl.cache_shaders.borrow_mut().remove(&program);
            if !gl.is_lost() {
                unsafe {
                    gl.use_program(None);
                    gl.delete_program(program);
                    if let Some(texture) = self.texture.take() {
                        gl.delete_texture(texture);
                    }
                }
            }
        }
    }
}

impl Drop for NativeCacheShader {
    fn drop(&mut self) {
        self.dispose();
    }
}
