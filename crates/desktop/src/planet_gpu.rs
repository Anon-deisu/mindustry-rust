// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: core/src/mindustry/graphics/CubemapMesh.java
// Source: core/src/mindustry/graphics/Shaders.java
// Source: core/assets/shaders/planet.vert
// Source: core/assets/shaders/planet.frag
// Source: core/assets/shaders/clouds.vert
// Source: core/assets/shaders/unlit.vert
// Source: core/assets/shaders/unlitwhite.vert
// Source: core/assets/shaders/planetgrid.vert
// Source: core/assets/shaders/planetgrid.frag
// Source: core/assets/shaders/atmosphere.vert
// Source: core/assets/shaders/atmosphere.frag
// Source: core/assets/shaders/cubemap.vert
// Source: core/assets/shaders/cubemap.frag
// Source: core/assets/bloomshaders/*
// Source: Arc/arc-core/src/arc/graphics/g2d/Bloom.java
//! Native GPU consumer of the canonical CPU planet renderer. Source shaders are
//! loaded from the shipped assets. Context selects GLSL syntax for the active GL profile.
use crate::gl_profiler as glow;
use mindustry::{
    ContentId,
    arc::{graphics::Color, math::Vec3},
    core::FileTree,
    graphics::cubemap_mesh::{Cubemap, CubemapMesh, FACES},
    graphics::g3d::{
        PlanetRenderer, PlanetScene,
        camera::Matrix4,
        mesh_builder::{MeshAttributes, MeshData, MeshPrimitive, build_solid_hex},
        planet_mesh::PlanetMaterial,
        planet_renderer::{PlanetDraw, PlanetGeometry, PlanetOverlay},
    },
    modding::script_host::HostEventHub,
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    error::Error,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
};

pub(crate) struct GpuMesh {
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    count: i32,
    indexed: bool,
    primitive: u32,
    packed_normals: bool,
}

/// MeshBuilder.packNormals for the GL 3.3 desktop path. Negative components
/// use Java's truncation after adding the sign bias, not signed rounding.
fn pack_normals(normal: Vec3) -> f32 {
    let component = |value: f32| {
        let sign = u32::from(value < -1.0 / 512.0) << 9;
        sign | (((value * 511.0 + sign as f32) as i32 as u32) & 511)
    };
    f32::from_bits(component(normal.x) | component(normal.y) << 10 | component(normal.z) << 20)
}

fn mesh_stride(attributes: MeshAttributes, packed: bool) -> i32 {
    match attributes {
        MeshAttributes::Position => 12,
        MeshAttributes::Color => 16,
        MeshAttributes::NormalColor => if packed { 20 } else { 28 },
        MeshAttributes::NormalColorEmissive => if packed { 24 } else { 32 },
    }
}

impl GpuMesh {
    pub(crate) fn new(gl: &glow::Context, mesh: &MeshData) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            let indices = gl.create_buffer()?;
            let version = gl.version();
            let packed_normals = gl.gl30()
                && (cfg!(any(target_os = "android", target_os = "ios"))
                    || (version.major, version.minor) >= (3, 3));
            let mut result = Self {
                vao,
                vertices,
                indices,
                count: 0,
                indexed: false,
                primitive: glow::TRIANGLES,
                packed_normals,
            };
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            let stride = mesh_stride(mesh.attributes, packed_normals);
            let attribute = |index, count, kind, normalized, offset| {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, kind, normalized, stride, offset);
            };
            attribute(0, 3, glow::FLOAT, false, 0);
            match mesh.attributes {
                MeshAttributes::Position => {}
                MeshAttributes::Color => attribute(2, 4, glow::UNSIGNED_BYTE, true, 12),
                MeshAttributes::NormalColor | MeshAttributes::NormalColorEmissive => {
                    let color_offset = if packed_normals {
                        attribute(1, 4, glow::INT_2_10_10_10_REV, true, 12);
                        16
                    } else {
                        attribute(1, 3, glow::FLOAT, false, 12);
                        24
                    };
                    attribute(2, 4, glow::UNSIGNED_BYTE, true, color_offset);
                    if mesh.attributes == MeshAttributes::NormalColorEmissive {
                        attribute(3, 4, glow::UNSIGNED_BYTE, true, color_offset + 4);
                    }
                }
            }
            result.upload(gl, mesh, glow::STATIC_DRAW);
            Ok(result)
        }
    }
    fn upload(&mut self, gl: &glow::Context, mesh: &MeshData, usage: u32) {
        let stride = mesh_stride(mesh.attributes, self.packed_normals);
        let mut data = Vec::with_capacity(mesh.vertices.len() * stride as usize / 4);
        for v in &mesh.vertices {
            data.extend([v.position.x, v.position.y, v.position.z]);
            match mesh.attributes {
                MeshAttributes::Position => {}
                MeshAttributes::Color => data.push(v.color.to_float_bits()),
                MeshAttributes::NormalColor | MeshAttributes::NormalColorEmissive => {
                    if self.packed_normals {
                        data.push(pack_normals(v.normal));
                    } else {
                        data.extend([v.normal.x, v.normal.y, v.normal.z]);
                    }
                    data.push(v.color.to_float_bits());
                    if mesh.attributes == MeshAttributes::NormalColorEmissive {
                        data.push(v.emissive.to_float_bits());
                    }
                }
            }
        }
        self.indexed = !mesh.indices.is_empty();
        self.count = if self.indexed {
            mesh.indices.len()
        } else {
            mesh.vertices.len()
        } as i32;
        self.primitive = match mesh.primitive {
            MeshPrimitive::Triangles => glow::TRIANGLES,
            MeshPrimitive::Lines => glow::LINES,
            MeshPrimitive::LineLoop => glow::LINE_LOOP,
            MeshPrimitive::LineStrip => glow::LINE_STRIP,
            MeshPrimitive::TriangleStrip => glow::TRIANGLE_STRIP,
        };
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertices));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&data), usage);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.indices));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes(&mesh.indices), usage);
        }
    }
    pub(crate) fn draw(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            if self.indexed {
                gl.draw_elements(self.primitive, self.count, glow::UNSIGNED_SHORT, 0);
            } else {
                gl.draw_arrays(self.primitive, 0, self.count);
            }
        }
    }
    pub(crate) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.vertices);
            gl.delete_buffer(self.indices);
        }
    }
}
struct PlanetAllocation {
    revision: u64,
    auxiliary_revision: u64,
    surface: Vec<GpuMesh>,
    clouds: Vec<GpuMesh>,
    grid: Option<GpuMesh>,
}
impl PlanetAllocation {
    fn dispose(&self, gl: &glow::Context) {
        for mesh in self
            .surface
            .iter()
            .chain(&self.clouds)
            .chain(self.grid.iter())
        {
            mesh.dispose(gl);
        }
    }
}

pub(crate) struct Target {
    pub(crate) framebuffer: glow::Framebuffer,
    pub(crate) texture: glow::Texture,
    depth: Option<glow::Renderbuffer>,
    pub(crate) size: [u32; 2],
}

/// PlaneBatch3D's textured vertices retain clip-space W, so icon UVs use the
/// GPU's perspective-correct interpolation rather than an affine screen quad.
struct PlaneBatch {
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
}
impl PlaneBatch {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        let program = program(
            gl,
            "attribute vec3 a_position;\nattribute vec2 a_texCoord0;\nattribute vec4 a_color;\nuniform mat4 u_proj;\nvarying vec2 v_uv;\nvarying vec4 v_color;\nvoid main(){v_uv=a_texCoord0;v_color=a_color;gl_Position=u_proj*vec4(a_position,1.0);}",
            "varying vec2 v_uv;\nvarying vec4 v_color;\nuniform sampler2D u_texture;\nvoid main(){gl_FragColor=texture2D(u_texture,v_uv)*v_color;}",
            false,
        )?;
        unsafe {
            let vao = gl.create_vertex_array()?;
            let buffer = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (index, count, offset) in [(0, 3, 0), (1, 2, 16)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, 24, offset);
            }
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 24, 12);
            Ok(Self {
                program,
                vao,
                buffer,
            })
        }
    }
    fn draw(
        &self,
        gl: &glow::Context,
        projection: &Matrix4,
        texture: glow::Texture,
        uv: [f32; 4],
        points: [Vec3; 4],
        color: Color,
    ) {
        let uv = [
            [uv[0], uv[3]],
            [uv[2], uv[3]],
            [uv[2], uv[1]],
            [uv[0], uv[1]],
        ];
        let mut vertices = Vec::with_capacity(36);
        for i in [3, 0, 2, 1, 2, 0] {
            vertices.extend([
                points[i].x,
                points[i].y,
                points[i].z,
                color.to_float_bits(),
                uv[i][0],
                uv[i][1],
            ]);
        }
        unsafe {
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&vertices), glow::STREAM_DRAW);
            matrix(gl, self.program, "u_proj", projection);
            integer(gl, self.program, "u_texture", 0);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
    }
    fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.program);
            gl.delete_buffer(self.buffer);
            gl.delete_vertex_array(self.vao);
        }
    }
}
impl Target {
    pub(crate) fn new(gl: &glow::Context, depth: bool) -> Result<Self, String> {
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            Ok(Self {
                framebuffer: gl.create_framebuffer()?,
                texture,
                depth: if depth {
                    Some(gl.create_renderbuffer()?)
                } else {
                    None
                },
                size: [0, 0],
            })
        }
    }
    pub(crate) fn bind(&mut self, gl: &glow::Context, size: [u32; 2]) -> Result<(), String> {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if self.size != size {
                self.size = size;
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    size[0] as i32,
                    size[1] as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(self.texture),
                    0,
                );
                if let Some(depth) = self.depth {
                    gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
                    gl.renderbuffer_storage(
                        glow::RENDERBUFFER,
                        if gl.version().is_embedded && !gl.gl30() {
                            glow::DEPTH_COMPONENT16
                        } else {
                            glow::DEPTH_COMPONENT24
                        },
                        size[0] as i32,
                        size[1] as i32,
                    );
                    gl.framebuffer_renderbuffer(
                        glow::FRAMEBUFFER,
                        glow::DEPTH_ATTACHMENT,
                        glow::RENDERBUFFER,
                        Some(depth),
                    );
                }
                let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                if status != glow::FRAMEBUFFER_COMPLETE {
                    return Err(format!("Framebuffer incomplete: {status:#x}"));
                }
            }
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            Ok(())
        }
    }
    pub(crate) fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.texture);
            gl.delete_framebuffer(self.framebuffer);
            if let Some(depth) = self.depth {
                gl.delete_renderbuffer(depth);
            }
        }
    }
}

/// Bloom selects its shaders when constructed, independently of later changes
/// to the final pass's blending flag (PlanetRenderer switches it per scene).
#[derive(Clone, Copy)]
pub(crate) enum BloomPass {
    Planet { draw_skybox: bool },
    World { passes: i32, intensity: f32 },
}

// Source: Arc/arc-core/src/arc/graphics/gl/FacedCubemapData.java
pub(crate) struct NativeCubemap {
    gl: RefCell<Weak<glow::Context>>,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    paths: [PathBuf; 6],
    texture: Cell<Option<glow::Texture>>,
    size: [u32; 2],
    filter: Cell<[u32; 2]>,
    wrap: Cell<[u32; 2]>,
}

impl NativeCubemap {
    fn load(
        gl: &Rc<glow::Context>,
        path: impl Fn(&str) -> PathBuf,
    ) -> Result<Rc<dyn Cubemap>, Box<dyn Error>> {
        let paths = FACES.map(path);
        let images = Self::read_faces(&paths)?;
        let width = [4, 5, 2, 3].map(|i| images[i].width()).into_iter().max().unwrap();
        let height = [4, 5, 0, 1].map(|i| images[i].height()).into_iter().max().unwrap();
        let texture = unsafe { gl.create_texture()? };
        let map = Rc::new(Self {
            gl: RefCell::new(Rc::downgrade(gl)),
            #[cfg(any(target_os = "android", target_os = "ios"))]
            paths,
            texture: Cell::new(Some(texture)),
            size: [width, height],
            filter: Cell::new([glow::NEAREST; 2]),
            wrap: Cell::new([glow::CLAMP_TO_EDGE; 2]),
        });
        map.upload_faces(gl, &images);
        Ok(map)
    }

    fn read_faces(paths: &[PathBuf; 6]) -> image::ImageResult<Vec<image::RgbaImage>> {
        paths.iter().map(|path| image::open(path).map(|image| image.into_rgba8())).collect()
    }

    fn upload_faces(self: &Rc<Self>, gl: &glow::Context, images: &[image::RgbaImage]) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        gl.cubemaps.borrow_mut().insert(self.texture.get().unwrap(), Rc::downgrade(self));
        let [min, mag] = self.filter();
        self.set_filter(min, mag);
        let [u, v] = self.wrap();
        self.set_wrap(u, v);
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            for (index, image) in images.iter().enumerate() {
                gl.tex_image_2d(
                    glow::TEXTURE_CUBE_MAP_POSITIVE_X + index as u32,
                    0,
                    glow::RGBA8 as i32,
                    image.width() as i32,
                    image.height() as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(image.as_raw())),
                );
            }
            gl.bind_texture(glow::TEXTURE_CUBE_MAP, None);
        }
    }

    /// Script handles may outlive a surface. Rebind the same Rc, including
    /// pending skybox replacements, without re-running script constructors.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn restore_all(
        old: &glow::Context,
        gl: &Rc<glow::Context>,
    ) -> Result<(), Box<dyn Error>> {
        crate::renderer::cache_shader_gpu::NativeCacheShader::restore_all(old, gl)?;
        for map in old.cubemaps.take().into_values().filter_map(|weak| weak.upgrade()) {
            let images = Self::read_faces(&map.paths)?;
            let texture = unsafe { gl.create_texture()? };
            map.gl.replace(Rc::downgrade(gl));
            map.texture.set(Some(texture));
            map.upload_faces(gl, &images);
        }
        Ok(())
    }

    fn parameters(&self, names: [u32; 2], values: [u32; 2]) {
        self.bind(None);
        let gl = self.gl.borrow().upgrade().unwrap();
        for (name, value) in names.into_iter().zip(values) {
            unsafe { gl.tex_parameter_i32(glow::TEXTURE_CUBE_MAP, name, value as i32) };
        }
    }
}

impl Cubemap for NativeCubemap {
    fn size(&self) -> [u32; 2] {
        self.size
    }
    fn bind(&self, unit: Option<u32>) {
        let gl = self.gl.borrow().upgrade().unwrap();
        unsafe {
            if let Some(unit) = unit {
                gl.active_texture(glow::TEXTURE0 + unit);
            }
            gl.bind_texture(glow::TEXTURE_CUBE_MAP, self.texture.get());
        }
    }
    fn texture_handle(&self) -> u32 {
        self.texture.get().map_or(0, |texture| texture.0.get())
    }
    fn filter(&self) -> [u32; 2] {
        self.filter.get()
    }
    fn set_filter(&self, min: u32, mag: u32) {
        self.filter.set([min, mag]);
        self.parameters([glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER], self.filter.get());
    }
    fn wrap(&self) -> [u32; 2] {
        self.wrap.get()
    }
    fn set_wrap(&self, u: u32, v: u32) {
        self.wrap.set([u, v]);
        self.parameters([glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T], self.wrap.get());
    }
    fn dispose(&self) {
        // A script may outlive the window and its current OpenGL context.
        if let (Some(texture), Some(gl)) = (self.texture.take(), self.gl.borrow().upgrade()) {
            #[cfg(any(target_os = "android", target_os = "ios"))]
            gl.cubemaps.borrow_mut().remove(&texture);
            if !gl.is_lost() {
                unsafe { gl.delete_texture(texture) };
            }
        }
    }
}
impl Drop for NativeCubemap {
    fn drop(&mut self) {
        self.dispose();
    }
}

pub(crate) fn install_cubemap_loader(
    hub: &HostEventHub,
    gl: &Rc<glow::Context>,
    files: Rc<FileTree>,
) {
    let context = Rc::downgrade(gl);
    let shader_files = files.clone();
    hub.set_cache_shader_loader(move |source| {
        crate::renderer::cache_shader_gpu::NativeCacheShader::load(
            &context.upgrade().unwrap(), &shader_files, source,
        ).map_err(|error| error.to_string())
    });
    let context = Rc::downgrade(gl);
    hub.set_cubemap_loader(move |base| {
        NativeCubemap::load(&context.upgrade().unwrap(), |face| {
            files.resolve(&format!("{base}{face}.png"))
        }).map_err(|error| error.to_string())
    });
}

/// An in-progress startup can yield to the host and resume on a new EGL
/// context before Application owns a native renderer. Resolve it at each call.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) fn install_mobile_cubemap_loader(
    hub: &HostEventHub,
    gl: Rc<RefCell<Rc<glow::Context>>>,
    files: Rc<FileTree>,
) {
    let context = gl.clone();
    let shader_files = files.clone();
    hub.set_cache_shader_loader(move |source| {
        crate::renderer::cache_shader_gpu::NativeCacheShader::load(
            &context.borrow(), &shader_files, source,
        ).map_err(|error| error.to_string())
    });
    hub.set_cubemap_loader(move |base| {
        NativeCubemap::load(&gl.borrow(), |face| {
            files.resolve(&format!("{base}{face}.png"))
        }).map_err(|error| error.to_string())
    });
}

pub struct PlanetGpu {
    meshes: BTreeMap<ContentId, PlanetAllocation>,
    lit: glow::Program,
    cloud: glow::Program,
    unlit: glow::Program,
    unlit_white: glow::Program,
    grid: glow::Program,
    atmosphere_program: glow::Program,
    sky_program: glow::Program,
    threshold: glow::Program,
    alpha_threshold: glow::Program,
    blur: glow::Program,
    alpha_blur: glow::Program,
    composite: glow::Program,
    alpha_composite: glow::Program,
    atmosphere: GpuMesh,
    sky: GpuMesh,
    overlay: GpuMesh,
    pub(crate) skybox: CubemapMesh,
    quad: glow::VertexArray,
    quad_vertices: glow::Buffer,
    scene: Target,
    blur_a: Target,
    blur_b: Target,
    planes: PlaneBatch,
}
impl PlanetGpu {
    pub fn new(
        gl: &Rc<glow::Context>,
        assets: &Path,
        files: &FileTree,
    ) -> Result<Self, Box<dyn Error>> {
        let source =
            |folder: &str, name: &str| std::fs::read_to_string(assets.join(folder).join(name));
        // Shaders.LoadShader resolves mod overrides via Vars.tree. CubemapMesh
        // and Bloom instead request Core.files.internal directly.
        let shader_file = |name: &str| std::fs::read_to_string(files.resolve(&format!("shaders/{name}")));
        let shader = |vertex: &str, fragment: &str| -> Result<glow::Program, Box<dyn Error>> {
            Ok(program(
                gl,
                &shader_file(vertex)?,
                &shader_file(fragment)?,
                false,
            )?)
        };
        let bloom = |vertex: &str, fragment: &str| -> Result<glow::Program, Box<dyn Error>> {
            Ok(program(
                gl,
                &source("bloomshaders", vertex)?,
                &source("bloomshaders", fragment)?,
                true,
            )?)
        };
        let lit = shader("planet.vert", "planet.frag")?;
        let cloud = shader("clouds.vert", "planet.frag")?;
        let unlit = shader("unlit.vert", "planet.frag")?;
        let unlit_white = shader("unlitwhite.vert", "planet.frag")?;
        let grid = shader("planetgrid.vert", "planetgrid.frag")?;
        let atmosphere_program = shader("atmosphere.vert", "atmosphere.frag")?;
        let sky_program = program(
            gl,
            &source("shaders", "cubemap.vert")?,
            &source("shaders", "cubemap.frag")?,
            false,
        )?;
        let threshold = bloom("screenspace.vert", "threshold.frag")?;
        let alpha_threshold = bloom("screenspace.vert", "alpha_threshold.frag")?;
        let blur = bloom("blurspace.vert", "gaussian.frag")?;
        let alpha_blur = bloom("blurspace.vert", "alpha_gaussian.frag")?;
        let composite = bloom("screenspace.vert", "bloom.frag")?;
        let alpha_composite = bloom("screenspace.vert", "alpha_bloom.frag")?;
        let atmosphere = GpuMesh::new(gl, &build_solid_hex(Color::WHITE, 2, 1.5))?;
        let skybox = CubemapMesh::new(NativeCubemap::load(gl, |face| {
            assets.join("cubemaps/stars").join(format!("{face}.png"))
        })?);
        let sky = GpuMesh::new(gl, &CubemapMesh::mesh())?;
        let overlay = GpuMesh::new(gl, &MeshData::new(MeshPrimitive::Triangles))?;
        let (quad, quad_vertices) = unsafe {
            let quad = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            gl.bind_vertex_array(Some(quad));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            let points: [f32; 24] = [
                -1., -1., 0., 0., 1., -1., 1., 0., 1., 1., 1., 1., 1., 1., 1., 1., -1., 1., 0., 1.,
                -1., -1., 0., 0.,
            ];
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&points), glow::STATIC_DRAW);
            for (index, offset) in [(0, 0), (1, 8)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, 2, glow::FLOAT, false, 16, offset);
            }
            (quad, vertices)
        };
        Ok(Self {
            meshes: BTreeMap::new(),
            lit,
            cloud,
            unlit,
            unlit_white,
            grid,
            atmosphere_program,
            sky_program,
            threshold,
            alpha_threshold,
            blur,
            alpha_blur,
            composite,
            alpha_composite,
            atmosphere,
            sky,
            overlay,
            skybox,
            quad,
            quad_vertices,
            scene: Target::new(gl, true)?,
            blur_a: Target::new(gl, false)?,
            blur_b: Target::new(gl, false)?,
            planes: PlaneBatch::new(gl)?,
        })
    }
    /// The host resolves textures through its existing atlas/glyph cache.
    pub fn projection_quad(
        &self,
        gl: &glow::Context,
        scene: &PlanetScene,
        texture: glow::Texture,
        uv: [f32; 4],
        points: [Vec3; 4],
        color: Color,
    ) {
        unsafe {
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.disable(glow::DEPTH_TEST);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        }
        self.planes
            .draw(gl, &scene.camera.combined, texture, uv, points, color);
        unsafe {
            gl.disable(glow::CULL_FACE);
        }
    }
    /// Called on every native frame, even while the planet dialog is closed.
    /// A completed beforeSaveWrite job replaces and disposes its previous GPU mesh here.
    pub fn sync_meshes(
        &mut self,
        gl: &glow::Context,
        renderer: &mut PlanetRenderer,
    ) -> Result<(), Box<dyn Error>> {
        renderer.collect_meshes();
        for (&id, mesh) in &renderer.meshes {
            if self
                .meshes
                .get(&id)
                .is_some_and(|allocated| allocated.revision == mesh.revision)
            {
                continue;
            }
            if let Some(allocated) = self.meshes.get_mut(&id) {
                if allocated.auxiliary_revision == mesh.auxiliary_revision {
                    let surface = mesh
                        .surface
                        .iter()
                        .map(|part| GpuMesh::new(gl, &part.mesh))
                        .collect::<Result<Vec<_>, _>>()?;
                    for old in std::mem::replace(&mut allocated.surface, surface) {
                        old.dispose(gl);
                    }
                    allocated.revision = mesh.revision;
                    continue;
                }
            }
            let allocated = PlanetAllocation {
                revision: mesh.revision,
                auxiliary_revision: mesh.auxiliary_revision,
                surface: mesh
                    .surface
                    .iter()
                    .map(|part| GpuMesh::new(gl, &part.mesh))
                    .collect::<Result<_, _>>()?,
                clouds: mesh
                    .clouds
                    .iter()
                    .map(|part| GpuMesh::new(gl, &part.mesh))
                    .collect::<Result<_, _>>()?,
                grid: mesh
                    .grid
                    .as_ref()
                    .map(|mesh| GpuMesh::new(gl, mesh))
                    .transpose()?,
            };
            if let Some(old) = self.meshes.insert(id, allocated) {
                old.dispose(gl);
            }
        }
        Ok(())
    }
    /// Capture the skybox before Trigger.universeDraw.
    pub(crate) fn begin_universe(
        &mut self,
        gl: &glow::Context,
        scene: &PlanetScene,
    ) -> Result<(), Box<dyn Error>> {
        let size = scene.camera.viewport;
        self.scene.bind(gl, size)?;
        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.depth_mask(true);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.clear_color(0., 0., 0., 0.);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            if scene.draw_skybox {
                gl.depth_mask(false);
                gl.use_program(Some(self.sky_program));
                matrix(gl, self.sky_program, "u_proj", &scene.camera.skybox);
                self.skybox.map.bind(Some(0));
                integer(gl, self.sky_program, "u_cubemap", 0);
                self.sky.draw(gl);
                gl.depth_mask(true);
            }
        }
        Ok(())
    }

    pub(crate) fn finish_universe(
        &mut self,
        gl: &glow::Context,
        scene: &PlanetScene,
        target: Option<glow::Framebuffer>,
    ) -> Result<(), Box<dyn Error>> {
        let size = scene.camera.viewport;
        // The intervening universeDraw event may have used a 2D SpriteBatch.
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        }
        // Sector fills/borders precede the grid. Each orbit follows its own
        // planet's descendants, before the next sibling's transparent pass.
        for draw in &scene.draws {
            if matches!(draw.geometry, PlanetGeometry::Grid) {
                for overlay in scene
                    .overlays
                    .iter()
                    .filter(|overlay| overlay.planet == Some(draw.planet))
                {
                    self.draw_overlay(gl, scene, overlay);
                }
            }
            if let PlanetGeometry::Orbit(mesh) = &draw.geometry {
                self.draw_colored(gl, scene, &draw.transform, mesh, true);
            } else {
                self.draw(gl, scene, draw);
            }
        }
        for overlay in scene
            .overlays
            .iter()
            .filter(|overlay| overlay.planet.is_none())
        {
            self.draw_overlay(gl, scene, overlay);
        }
        self.render_bloom(
            gl,
            self.scene.texture,
            size,
            target,
            size,
            BloomPass::Planet { draw_skybox: scene.draw_skybox },
        )
    }

    pub(crate) fn render_bloom(
        &mut self,
        gl: &glow::Context,
        source: glow::Texture,
        size: [u32; 2],
        target: Option<glow::Framebuffer>,
        extent: [u32; 2],
        pass: BloomPass,
    ) -> Result<(), Box<dyn Error>> {
        let (threshold, blur, composite, cutoff, passes, intensity, blending) = match pass {
            BloomPass::Planet { draw_skybox } => {
                (self.threshold, self.blur, self.composite, 0.8, 6, 2.5, !draw_skybox)
            }
            BloomPass::World { passes, intensity } => (
                self.alpha_threshold, self.alpha_blur, self.alpha_composite,
                0.5, passes, intensity, true,
            ),
        };
        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.disable(glow::BLEND);
        }
        let bloom_size = size.map(|dimension| (dimension / 4).max(2));
        self.blur_a.bind(gl, bloom_size)?;
        self.screen(gl, threshold, source);
        unsafe {
            gl.uniform_2_f32(
                gl.get_uniform_location(threshold, "threshold").as_ref(),
                cutoff,
                1.0 / (1.0 - cutoff),
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
        for _ in 0..passes {
            self.blur_b.bind(gl, bloom_size)?;
            self.screen(gl, blur, self.blur_a.texture);
            unsafe {
                gl.uniform_2_f32(gl.get_uniform_location(blur, "dir").as_ref(), 1., 0.);
                gl.uniform_2_f32(
                    gl.get_uniform_location(blur, "size").as_ref(),
                    bloom_size[0] as f32,
                    bloom_size[1] as f32,
                );
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }
            self.blur_a.bind(gl, bloom_size)?;
            self.screen(gl, blur, self.blur_b.texture);
            unsafe {
                gl.uniform_2_f32(gl.get_uniform_location(blur, "dir").as_ref(), 0., 1.);
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }
        }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, target);
            gl.viewport(0, 0, extent[0] as i32, extent[1] as i32);
            if blending {
                gl.enable(glow::BLEND);
                gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            }
            self.screen(gl, composite, source);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.blur_a.texture));
            integer(gl, composite, "u_texture1", 1);
            scalar(gl, composite, "BloomIntensity", intensity);
            scalar(gl, composite, "OriginalIntensity", 1.);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.active_texture(glow::TEXTURE0);
            gl.depth_mask(true);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        }
        Ok(())
    }
    fn draw(&self, gl: &glow::Context, scene: &PlanetScene, draw: &PlanetDraw) {
        let atmosphere = matches!(draw.geometry, PlanetGeometry::Atmosphere);
        let program = if atmosphere {
            self.atmosphere_program
        } else {
            match draw.material {
                PlanetMaterial::Lit | PlanetMaterial::Emissive => self.lit,
                PlanetMaterial::Unlit => self.unlit,
                PlanetMaterial::UnlitWhite => self.unlit_white,
                PlanetMaterial::Cloud => self.cloud,
                PlanetMaterial::Grid => self.grid,
            }
        };
        unsafe {
            gl.use_program(Some(program));
            matrix(gl, program, "u_proj", &scene.camera.combined);
            matrix(gl, program, "u_trans", &draw.transform);
            vector(gl, program, "u_lightdir", draw.light);
            vector(gl, program, "u_campos", scene.camera.position);
            if matches!(draw.material, PlanetMaterial::Lit | PlanetMaterial::Emissive) {
                vector(
                    gl,
                    program,
                    "u_camdir",
                    *scene.camera.direction.cpy().rotate(Vec3::Y, draw.rotation),
                );
            }
            vector(
                gl,
                program,
                "u_ambientColor",
                Vec3::new(draw.ambient.r, draw.ambient.g, draw.ambient.b),
            );
            scalar(
                gl,
                program,
                "u_emissive",
                if draw.material == PlanetMaterial::Emissive {
                    1.
                } else {
                    0.
                },
            );
            scalar(gl, program, "u_alpha", draw.alpha);
            vector(gl, program, "u_mouse", scene.grid_mouse);
            if atmosphere {
                gl.depth_mask(false);
                gl.blend_func(glow::SRC_ALPHA, glow::ONE);
                gl.uniform_2_f32(
                    gl.get_uniform_location(program, "u_resolution").as_ref(),
                    scene.screen[0] as f32,
                    scene.screen[1] as f32,
                );
                scalar(gl, program, "u_time", scene.global_time / 10.0);
                matrix(gl, program, "u_projection", &scene.camera.combined);
                matrix(gl, program, "u_model", &draw.transform);
                matrix(gl, program, "u_invproj", &scene.camera.inverse_projection_view);
                vector(
                    gl,
                    program,
                    "u_rcampos",
                    *scene.camera.position.cpy().sub(draw.position),
                );
                vector(gl, program, "u_light", draw.light);
                vector(
                    gl,
                    program,
                    "u_color",
                    Vec3::new(draw.ambient.r, draw.ambient.g, draw.ambient.b),
                );
                scalar(gl, program, "u_innerRadius", draw.atmosphere[0]);
                scalar(gl, program, "u_outerRadius", draw.atmosphere[1]);
                self.atmosphere.draw(gl);
                gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                gl.depth_mask(true);
            } else {
                let allocated = &self.meshes[&draw.planet];
                match draw.geometry {
                    PlanetGeometry::Surface(index) => allocated.surface[index].draw(gl),
                    PlanetGeometry::Cloud(index) => allocated.clouds[index].draw(gl),
                    PlanetGeometry::Grid => allocated.grid.as_ref().unwrap().draw(gl),
                    PlanetGeometry::Atmosphere | PlanetGeometry::Orbit(_) => unreachable!(),
                }
            }
        }
    }
    fn draw_overlay(&mut self, gl: &glow::Context, scene: &PlanetScene, overlay: &PlanetOverlay) {
        self.draw_colored(gl, scene, &overlay.transform, &overlay.mesh, overlay.cull);
    }
    fn draw_colored(&mut self, gl: &glow::Context, scene: &PlanetScene, transform: &Matrix4, mesh: &MeshData, cull: bool) {
        unsafe {
            if !cull {
                gl.disable(glow::CULL_FACE);
            }
            gl.use_program(Some(self.unlit));
            matrix(gl, self.unlit, "u_proj", &scene.camera.combined);
            matrix(gl, self.unlit, "u_trans", transform);
            self.overlay.upload(gl, mesh, glow::STREAM_DRAW);
            self.overlay.draw(gl);
            gl.enable(glow::CULL_FACE);
        }
    }
    fn screen(&self, gl: &glow::Context, program: glow::Program, texture: glow::Texture) {
        unsafe {
            gl.use_program(Some(program));
            gl.bind_vertex_array(Some(self.quad));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            integer(gl, program, "u_texture0", 0);
            integer(gl, program, "u_texture", 0);
        }
    }
    pub fn dispose(&self, gl: &glow::Context) {
        for mesh in self.meshes.values() {
            mesh.dispose(gl);
        }
        self.atmosphere.dispose(gl);
        self.sky.dispose(gl);
        self.skybox.dispose();
        self.overlay.dispose(gl);
        self.scene.dispose(gl);
        self.blur_a.dispose(gl);
        self.blur_b.dispose(gl);
        self.planes.dispose(gl);
        unsafe {
            for program in [
                self.lit,
                self.cloud,
                self.unlit,
                self.unlit_white,
                self.grid,
                self.atmosphere_program,
                self.sky_program,
                self.threshold,
                self.alpha_threshold,
                self.blur,
                self.alpha_blur,
                self.composite,
                self.alpha_composite,
            ] {
                gl.delete_program(program);
            }
            gl.delete_vertex_array(self.quad);
            gl.delete_buffer(self.quad_vertices);
        }
    }
}

fn bytes<T>(slice: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(slice.as_ptr().cast(), std::mem::size_of_val(slice)) }
}
unsafe fn matrix(gl: &glow::Context, p: glow::Program, name: &str, value: &Matrix4) {
    unsafe {
        gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(p, name).as_ref(), false, value);
    }
}
unsafe fn vector(gl: &glow::Context, p: glow::Program, name: &str, v: Vec3) {
    unsafe {
        gl.uniform_3_f32(gl.get_uniform_location(p, name).as_ref(), v.x, v.y, v.z);
    }
}
unsafe fn scalar(gl: &glow::Context, p: glow::Program, name: &str, v: f32) {
    unsafe {
        gl.uniform_1_f32(gl.get_uniform_location(p, name).as_ref(), v);
    }
}
unsafe fn integer(gl: &glow::Context, p: glow::Program, name: &str, v: i32) {
    unsafe {
        gl.uniform_1_i32(gl.get_uniform_location(p, name).as_ref(), v);
    }
}
pub(crate) fn program(
    gl: &glow::Context,
    vertex: &str,
    fragment: &str,
    screen: bool,
) -> Result<glow::Program, String> {
    // Arc Shader.preprocess supplies the profile and platform declarations,
    // including for file-tree overrides and shaders constructed by scripts.
    for source in [vertex, fragment] {
        let reason = if source.contains("#ifdef GL_ES") {
            "GL_ES specific code"
        } else if source.contains("#version") {
            "explicit version requirement"
        } else {
            continue;
        };
        return Err(format!(
            "Shader contains {reason}; this should be handled by the preprocessor. Code: \n```\n{source}\n```"
        ));
    }
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, vertex),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = match gl.create_shader(kind) {
                Ok(shader) => shader,
                Err(error) => {
                    gl.delete_program(program);
                    return Err(error);
                }
            };
            gl.shader_source(shader, kind, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                let error = gl.get_shader_info_log(shader);
                gl.delete_shader(shader);
                gl.delete_program(program);
                return Err(error);
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.bind_attrib_location(program, 0, "a_position");
        gl.bind_attrib_location(program, 2, "a_color");
        if screen || vertex.contains("a_texCoord0") {
            gl.bind_attrib_location(program, 1, "a_texCoord0");
            if vertex.contains("a_mix_color") {
                gl.bind_attrib_location(program, 3, "a_mix_color");
            }
        } else if vertex.contains("a_size") {
            gl.bind_attrib_location(program, 1, "a_size");
        } else {
            gl.bind_attrib_location(program, 1, "a_normal");
            gl.bind_attrib_location(program, 3, "a_emissive");
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            let error = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(error);
        }
        Ok(program)
    }
}
