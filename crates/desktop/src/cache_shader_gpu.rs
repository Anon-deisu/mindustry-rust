// Source: core/src/mindustry/graphics/{Shaders,CacheLayer}.java
// Source: Arc/arc-core/src/arc/graphics/gl/Shader.java
use super::surface_gpu::SurfaceGpu;
use crate::gl_profiler as glow;
use mindustry::{
    core::FileTree,
    graphics::cache_layer::{CacheShader, CacheShaderSource, SurfaceShader},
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
    surface: bool,
    #[cfg(any(target_os = "android", target_os = "ios"))]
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
        let (vertex, fragment, surface) = match source {
            CacheShaderSource::Raw {
                vertex,
                fragment,
                surface,
            } => (vertex, fragment, surface),
            source => {
                let name = match source {
                    CacheShaderSource::Builtin(kind) => SurfaceShader::BUILTINS
                        .iter()
                        .find(|(shader, _)| *shader == kind)
                        .unwrap()
                        .1
                        .to_owned(),
                    CacheShaderSource::Surface(name) => name,
                    _ => unreachable!(),
                };
                (
                    std::fs::read_to_string(files.get("shaders/screenspace.vert"))?,
                    std::fs::read_to_string(files.get(&format!("shaders/{name}.frag")))?,
                    builtin != Some(SurfaceShader::Screenspace),
                )
            }
        };
        let texture = surface.then(|| {
            files.get(match builtin {
                Some(SurfaceShader::Space) => "sprites/space.png",
                Some(SurfaceShader::Caustics) => "sprites/caustics.png",
                _ => "sprites/noise.png",
            })
        });
        let shader = Rc::new(Self {
            gl: RefCell::new(Rc::downgrade(gl)),
            program: Cell::new(None),
            texture: Cell::new(None),
            builtin,
            surface,
            #[cfg(any(target_os = "android", target_os = "ios"))]
            source: (vertex.clone(), fragment.clone(), texture.clone()),
        });
        shader.compile(gl, &vertex, &fragment, texture.as_ref())?;
        Ok(shader)
    }

    fn compile(
        self: &Rc<Self>,
        gl: &Rc<glow::Context>,
        vertex: &str,
        fragment: &str,
        texture: Option<&PathBuf>,
    ) -> Result<(), Box<dyn Error>> {
        let program = crate::planet_gpu::program(gl, vertex, fragment, true)?;
        self.program.set(Some(program));
        let space = self.builtin == Some(SurfaceShader::Space);
        if let Some(path) = texture
            && (space || self.has_uniform("u_noise"))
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
            let (vertex, fragment, texture) = &shader.source;
            shader.compile(gl, vertex, fragment, texture.as_ref())?;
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
        if !self.surface {
            return;
        }
        let space = self.builtin == Some(SurfaceShader::Space);
        if space {
            self.set_uniform_f("u_campos", &[x, y]);
            self.set_uniform_f("u_ccampos", &[x, y]);
            self.set_uniform_f("u_resolution", &[extent[0] as f32, extent[1] as f32]);
        } else {
            self.set_uniform_f("u_campos", &[x - w / 2.0, y - h / 2.0]);
            self.set_uniform_f("u_resolution", &[w, h]);
        }
        self.set_uniform_f("u_time", &[time]);
        if let Some(texture) = self.texture.get() {
            let gl = self.context();
            unsafe {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.active_texture(glow::TEXTURE0);
            }
            self.set_uniform_i(if space { "u_stars" } else { "u_noise" }, &[1]);
        }
    }

    fn has_uniform(&self, name: &str) -> bool {
        unsafe {
            self.context()
                .get_uniform_location(self.program.get().unwrap(), name)
                .is_some()
        }
    }

    fn set_uniform_f(&self, name: &str, values: &[f32]) {
        let gl = self.context();
        unsafe {
            let loc = gl.get_uniform_location(self.program.get().unwrap(), name);
            match *values {
                [a] => gl.uniform_1_f32(loc.as_ref(), a),
                [a, b] => gl.uniform_2_f32(loc.as_ref(), a, b),
                [a, b, c] => gl.uniform_3_f32(loc.as_ref(), a, b, c),
                [a, b, c, d] => gl.uniform_4_f32(loc.as_ref(), a, b, c, d),
                _ => unreachable!(),
            }
        }
    }

    fn set_uniform_i(&self, name: &str, values: &[i32]) {
        let gl = self.context();
        unsafe {
            let loc = gl.get_uniform_location(self.program.get().unwrap(), name);
            match *values {
                [a] => gl.uniform_1_i32(loc.as_ref(), a),
                [a, b] => gl.uniform_2_i32(loc.as_ref(), a, b),
                [a, b, c] => gl.uniform_3_i32(loc.as_ref(), a, b, c),
                [a, b, c, d] => gl.uniform_4_i32(loc.as_ref(), a, b, c, d),
                _ => unreachable!(),
            }
        }
    }

    fn is_surface(&self) -> bool {
        self.surface
    }

    fn is_disposed(&self) -> bool {
        self.program.get().is_none()
    }

    fn dispose(&self) {
        if let (Some(program), Some(gl)) = (self.program.take(), self.gl.borrow().upgrade()) {
            gl.cache_shaders.borrow_mut().remove(&program);
            if !gl.is_lost() {
                unsafe {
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
