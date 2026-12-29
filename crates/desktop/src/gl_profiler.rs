// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (-gltrace)
// Source: Arc/extensions/profiling/src/arc/profiling/GLProfiler.java
// Source: Arc/extensions/profiling/src/arc/profiling/GLInterceptor.java
// Source: Arc/extensions/profiling/src/arc/profiling/GL20Interceptor.java
// Source: Arc/extensions/profiling/src/arc/profiling/GL30Interceptor.java
// Source: Arc/extensions/profiling/src/arc/profiling/GLErrorListener.java
// Source: Arc/arc-core/src/arc/math/FloatCounter.java (windowSize = 0)
// Source: Arc/arc-core/src/arc/graphics/gl/Shader.java (desktop and GL ES preprocess)
// Source: Arc/arc-core/src/arc/graphics/gl/GLFrameBuffer.java (defaultFramebufferHandle)
mod vertex_data;
pub(super) use ::glow::*;
pub(super) use vertex_data::VertexArray;
use std::cell::{Cell, RefCell};

// The renderer and the loader share a single Rc<Context> on the window thread.
// Only -gltrace installs per-call error checks and frame counters.
pub struct Context {
    gl: ::glow::Context,
    drawable: Cell<Option<Framebuffer>>,
    lost: Cell<bool>,
    pub(super) cache_shaders: RefCell<std::collections::HashMap<
        Program, std::rc::Weak<crate::renderer::cache_shader_gpu::NativeCacheShader>,
    >>,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) cubemaps: RefCell<std::collections::HashMap<Texture, std::rc::Weak<crate::planet_gpu::NativeCubemap>>>,
    buffers: Option<RefCell<vertex_data::VertexBuffers>>,
    profiler: Option<Cell<FrameStats>>,
}

#[derive(Clone, Copy)]
struct FrameStats {
    calls: i32,
    texture_bindings: i32,
    shader_switches: i32,
    state_changes: i32,
    draw_calls: i32,
    total: f32,
    min: f32,
    max: f32,
    average: f32,
    latest: f32,
}

impl Default for FrameStats {
    fn default() -> Self {
        Self {
            calls: 0,
            texture_bindings: 0,
            shader_switches: 0,
            state_changes: 0,
            draw_calls: 0,
            total: 0.0,
            min: f32::MAX,
            max: f32::from_bits(1),
            average: 0.0,
            latest: 0.0,
        }
    }
}

enum Call {
    Other,
    Texture,
    Shader,
    State,
    Draw(i32),
}

macro_rules! intercept {
    ($($method:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)? => $name:literal $(, $call:expr)?;)*) => {
        $(
            pub(super) unsafe fn $method(&self, $($arg: $ty),*) $(-> $ret)? {
                let result = unsafe { self.gl.$method($($arg),*) };
                self.after($name, intercept!(@call $($call)?));
                result
            }
        )*
    };
    (@call) => { Call::Other };
    (@call $call:expr) => { $call };
}

impl Context {
    pub fn new(gl: ::glow::Context, trace: bool) -> Self {
        Self::with_profile(gl, trace, true)
    }

    pub(super) fn with_profile(gl: ::glow::Context, trace: bool, allow_gl30: bool) -> Self {
        Self {
            buffers: (!allow_gl30 || gl.version().major < 3).then(RefCell::default),
            gl,
            drawable: Cell::new(None),
            lost: Cell::new(false),
            cache_shaders: RefCell::default(),
            #[cfg(any(target_os = "android", target_os = "ios"))]
            cubemaps: RefCell::default(),
            profiler: trace.then(Cell::default),
        }
    }

    /// GLKView owns a nonzero framebuffer and can replace it when the
    /// drawable changes. EGL and desktop windows use framebuffer zero.
    pub fn set_default_framebuffer(&self, id: u32) {
        self.drawable.set(std::num::NonZeroU32::new(id).map(::glow::NativeFramebuffer));
    }

    /// Called when EGL has already destroyed this context. Its GL names now
    /// belong to the old namespace and must not be deleted in the new one.
    pub fn mark_lost(&self) {
        self.lost.set(true);
    }

    pub(super) fn is_lost(&self) -> bool {
        self.lost.get()
    }

    pub(super) fn gl30(&self) -> bool {
        self.buffers.is_none()
    }

    pub(super) fn version(&self) -> &Version {
        self.gl.version()
    }

    pub(super) fn supported_extensions(&self) -> &std::collections::HashSet<String> {
        self.gl.supported_extensions()
    }

    pub(super) fn end_frame(&self) {
        if let Some(profiler) = &self.profiler {
            let stats = profiler.take();
            mindustry::arc::util::log::debug!(
                "[GLProfiler] calls={} textureBindings={} shaderSwitches={} stateChanges={} drawCalls={} vertices={} average={} latest={} min={} max={}",
                stats.calls,
                stats.texture_bindings,
                stats.shader_switches,
                stats.state_changes,
                stats.draw_calls,
                stats.total,
                stats.average,
                stats.latest,
                stats.min,
                stats.max
            );
        }
    }

    fn after(&self, place: &'static str, call: Call) {
        let Some(profiler) = &self.profiler else {
            return;
        };
        let mut stats = profiler.get();
        stats.calls += 1;
        match call {
            Call::Texture => stats.texture_bindings += 1,
            Call::Shader => stats.shader_switches += 1,
            Call::State if !self.gl30() => stats.state_changes += 1,
            Call::Draw(count) => {
                stats.draw_calls += 1;
                stats.latest = count as f32;
                stats.total += stats.latest;
                stats.average = stats.total / stats.draw_calls as f32;
                stats.min = stats.min.min(stats.latest);
                stats.max = stats.max.max(stats.latest);
            }
            _ => {}
        }
        profiler.set(stats);
        loop {
            let error = match unsafe { self.gl.get_error() } {
                NO_ERROR => break,
                INVALID_VALUE => "GL_INVALID_VALUE",
                INVALID_OPERATION => "GL_INVALID_OPERATION",
                INVALID_FRAMEBUFFER_OPERATION => "GL_INVALID_FRAMEBUFFER_OPERATION",
                INVALID_ENUM => "GL_INVALID_ENUM",
                OUT_OF_MEMORY => "GL_OUT_OF_MEMORY",
                number => {
                    crate::native_log::error!("[GLProfiler] Error number {number} from {place}");
                    continue;
                }
            };
            crate::native_log::error!("[GLProfiler] Error {error} from {place}");
        }
    }

    // GL20Interceptor.glGetError counts this call but never polls again.
    pub(super) fn get_error(&self) -> u32 {
        if let Some(profiler) = &self.profiler {
            let mut stats = profiler.get();
            stats.calls += 1;
            profiler.set(stats);
        }
        unsafe { self.gl.get_error() }
    }

    pub(super) unsafe fn shader_source(&self, shader: Shader, kind: u32, source: &str) {
        let source = preprocess_shader(source, kind == FRAGMENT_SHADER, self.version(), self.gl30());
        unsafe { self.gl.shader_source(shader, &source) };
        self.after("glShaderSource", Call::Other);
    }

    pub(super) unsafe fn tex_image_2d(
        &self,
        target: u32,
        level: i32,
        internal_format: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        ty: u32,
        pixels: PixelUnpackData<'_>,
    ) {
        // GL ES 2.0 uses the same unsized RGB(A) enum for both formats.
        // The supplied pixel type still distinguishes RGB565 from RGBA8888.
        let internal = if self.version().is_embedded && !self.gl30() {
            format as i32
        } else {
            internal_format
        };
        unsafe {
            self.gl.tex_image_2d(target, level, internal, width, height, border, format, ty, pixels)
        };
        self.after("glTexImage2D", Call::Other);
    }

    pub(super) unsafe fn bind_framebuffer(&self, target: u32, framebuffer: Option<Framebuffer>) {
        unsafe { self.gl.bind_framebuffer(target, framebuffer.or(self.drawable.get())) };
        self.after("glBindFramebuffer", Call::Other);
    }

    intercept! {
        create_framebuffer() -> Result<Framebuffer, String> => "glGenFramebuffers";
        create_renderbuffer() -> Result<Renderbuffer, String> => "glGenRenderbuffers";
        create_shader(shader_type: u32) -> Result<Shader, String> => "glCreateShader";
        create_texture() -> Result<Texture, String> => "glGenTextures";
        delete_shader(shader: Shader) => "glDeleteShader";
        compile_shader(shader: Shader) => "glCompileShader";
        get_shader_compile_status(shader: Shader) -> bool => "glGetShaderiv";
        get_shader_info_log(shader: Shader) -> String => "glGetShaderInfoLog";
        create_program() -> Result<Program, String> => "glCreateProgram";
        delete_program(program: Program) => "glDeleteProgram";
        attach_shader(program: Program, shader: Shader) => "glAttachShader";
        detach_shader(program: Program, shader: Shader) => "glDetachShader";
        link_program(program: Program) => "glLinkProgram";
        get_program_link_status(program: Program) -> bool => "glGetProgramiv";
        get_program_info_log(program: Program) -> String => "glGetProgramInfoLog";
        use_program(program: Option<Program>) => "glUseProgram", Call::Shader;
        create_buffer() -> Result<Buffer, String> => "glGenBuffers";
        bind_renderbuffer(target: u32, renderbuffer: Option<Renderbuffer>) => "glBindRenderbuffer";
        clear_color(red: f32, green: f32, blue: f32, alpha: f32) => "glClearColor";
        clear_stencil(stencil: i32) => "glClearStencil";
        clear(mask: u32) => "glClear";
        pixel_store_i32(parameter: u32, value: i32) => "glPixelStorei";
        buffer_data_u8_slice(target: u32, data: &[u8], usage: u32) => "glBufferData";
        check_framebuffer_status(target: u32) -> u32 => "glCheckFramebufferStatus";
        delete_buffer(buffer: Buffer) => "glDeleteBuffers";
        delete_framebuffer(framebuffer: Framebuffer) => "glDeleteFramebuffers";
        delete_renderbuffer(renderbuffer: Renderbuffer) => "glDeleteRenderbuffers";
        delete_texture(texture: Texture) => "glDeleteTextures";
        disable(parameter: u32) => "glDisable", Call::State;
        draw_arrays(mode: u32, first: i32, count: i32) => "glDrawArrays", Call::Draw(count);
        draw_elements(mode: u32, count: i32, element_type: u32, offset: i32) => "glDrawElements", Call::Draw(count);
        enable(parameter: u32) => "glEnable", Call::State;
        is_enabled(parameter: u32) -> bool => "glIsEnabled";
        enable_vertex_attrib_array(index: u32) => "glEnableVertexAttribArray";
        framebuffer_renderbuffer(target: u32, attachment: u32, renderbuffer_target: u32, renderbuffer: Option<Renderbuffer>) => "glFramebufferRenderbuffer";
        framebuffer_texture_2d(target: u32, attachment: u32, texture_target: u32, texture: Option<Texture>, level: i32) => "glFramebufferTexture2D";
        front_face(value: u32) => "glFrontFace";
        get_parameter_i32(parameter: u32) -> i32 => "glGetIntegerv";
        get_parameter_i32_slice(parameter: u32, out: &mut [i32]) => "glGetIntegerv";
        get_parameter_string(parameter: u32) -> String => "glGetString";
        get_parameter_framebuffer(parameter: u32) -> Option<Framebuffer> => "glGetIntegerv";
        get_uniform_location(program: Program, name: &str) -> Option<UniformLocation> => "glGetUniformLocation";
        bind_attrib_location(program: Program, index: u32, name: &str) => "glBindAttribLocation";
        renderbuffer_storage(target: u32, internal_format: u32, width: i32, height: i32) => "glRenderbufferStorage";
        generate_mipmap(target: u32) => "glGenerateMipmap";
        get_uniform_f32(program: Program, location: &UniformLocation, v: &mut [f32]) => "glGetUniformfv";
        uniform_1_i32(location: Option<&UniformLocation>, x: i32) => "glUniform1i";
        uniform_2_i32(location: Option<&UniformLocation>, x: i32, y: i32) => "glUniform2i";
        uniform_3_i32(location: Option<&UniformLocation>, x: i32, y: i32, z: i32) => "glUniform3i";
        uniform_4_i32(location: Option<&UniformLocation>, x: i32, y: i32, z: i32, w: i32) => "glUniform4i";
        uniform_1_f32(location: Option<&UniformLocation>, x: f32) => "glUniform1f";
        uniform_2_f32(location: Option<&UniformLocation>, x: f32, y: f32) => "glUniform2f";
        uniform_3_f32(location: Option<&UniformLocation>, x: f32, y: f32, z: f32) => "glUniform3f";
        uniform_4_f32(location: Option<&UniformLocation>, x: f32, y: f32, z: f32, w: f32) => "glUniform4f";
        uniform_1_f32_slice(location: Option<&UniformLocation>, v: &[f32]) => "glUniform1fv";
        uniform_2_f32_slice(location: Option<&UniformLocation>, v: &[f32]) => "glUniform2fv";
        uniform_matrix_3_f32_slice(location: Option<&UniformLocation>, transpose: bool, v: &[f32]) => "glUniformMatrix3fv";
        uniform_matrix_4_f32_slice(location: Option<&UniformLocation>, transpose: bool, v: &[f32]) => "glUniformMatrix4fv";
        cull_face(value: u32) => "glCullFace";
        color_mask(red: bool, green: bool, blue: bool, alpha: bool) => "glColorMask";
        depth_mask(value: bool) => "glDepthMask";
        finish() => "glFinish";
        bind_texture(target: u32, texture: Option<Texture>) => "glBindTexture", Call::Texture;
        active_texture(unit: u32) => "glActiveTexture";
        get_tex_parameter_i32(target: u32, parameter: u32) -> i32 => "glGetTexParameteriv";
        tex_parameter_i32(target: u32, parameter: u32, value: i32) => "glTexParameteri";
        tex_sub_image_2d(target: u32, level: i32, x_offset: i32, y_offset: i32, width: i32, height: i32, format: u32, ty: u32, pixels: PixelUnpackData<'_>) => "glTexSubImage2D";
        depth_func(func: u32) => "glDepthFunc";
        scissor(x: i32, y: i32, width: i32, height: i32) => "glScissor";
        vertex_attrib_4_f32(index: u32, x: f32, y: f32, z: f32, w: f32) => "glVertexAttrib4f";
        viewport(x: i32, y: i32, width: i32, height: i32) => "glViewport";
        blend_equation(mode: u32) => "glBlendEquation";
        blend_equation_separate(mode_rgb: u32, mode_alpha: u32) => "glBlendEquationSeparate";
        blend_func(src: u32, dst: u32) => "glBlendFunc";
        blend_func_separate(src_rgb: u32, dst_rgb: u32, src_alpha: u32, dst_alpha: u32) => "glBlendFuncSeparate";
        stencil_func(func: u32, reference: i32, mask: u32) => "glStencilFunc";
        stencil_mask(mask: u32) => "glStencilMask";
        stencil_op(stencil_fail: u32, depth_fail: u32, pass: u32) => "glStencilOp";
        read_pixels(x: i32, y: i32, width: i32, height: i32, format: u32, gltype: u32, pixels: PixelPackData<'_>) => "glReadPixels";
    }
}

/// Arc shaders and mod overrides start with ES 2.0 syntax. Only GL30 changes
/// the input/output names and texture calls. Attribute slots are bound at link.
pub(super) fn preprocess_shader(source: &str, fragment: bool, version: &Version, gl30: bool) -> String {
    let embedded = version.is_embedded;
    let glsl = match (embedded, gl30, version.major, version.minor) {
        (true, false, _, _) => "100",
        (true, true, _, _) => "300 es",
        (false, false, 2, 0) => "110",
        (false, false, _, _) => "120",
        (false, true, 3, 0 | 1) => "130",
        (false, true, 3, 2) => "150",
        (false, true, _, _) => "330 core",
    };
    let mut result = format!("#version {glsl}\n");
    let mut source = if embedded {
        source.to_owned()
    } else {
        source.replace("lowp ", "").replace("mediump ", "").replace("highp ", "")
    };
    if embedded && fragment {
        let highp = source.contains("#define HIGHP") && !source.contains("//#define HIGHP");
        // ES 2.0 devices may lack high precision in the fragment stage.
        if !gl30 && (highp || source.contains("highp ")) {
            result.push_str(
                "#ifdef GL_FRAGMENT_PRECISION_HIGH\n#define ARC_HIGHP highp\n#else\n#define ARC_HIGHP mediump\n#endif\n",
            );
            source = source.replace("highp ", "ARC_HIGHP ");
        }
        let precision = match (highp, gl30) {
            (false, _) => "mediump",
            (true, true) => "highp",
            (true, false) => "ARC_HIGHP",
        };
        result.push_str(&format!("precision {precision} float;\nprecision mediump int;\n"));
    }
    if gl30 {
        if fragment {
            result.push_str(if embedded {
                "out lowp vec4 out_color;\n"
            } else {
                "out vec4 out_color;\n"
            });
        }
        source = source
            .replace("attribute ", "in ")
            .replace("varying ", if fragment { "in " } else { "out " })
            .replace("texture2D(", "texture(")
            .replace("textureCube(", "texture(")
            .replace("gl_FragColor", "out_color");
    }
    result.push_str(&source);
    result
}
