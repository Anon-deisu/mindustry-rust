// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: core/src/mindustry/graphics/g3d/MeshBuilder.java
// Source: core/src/mindustry/graphics/CubemapMesh.java
// Source: core/src/mindustry/graphics/Shaders.java
// Source: core/assets/shaders/planet.vert
// Source: core/assets/shaders/planet.frag
// Source: core/assets/shaders/clouds.vert
// Source: core/assets/shaders/unlit.vert
// Source: core/assets/shaders/planetgrid.vert
// Source: core/assets/shaders/planetgrid.frag
// Source: core/assets/shaders/atmosphere.vert
// Source: core/assets/shaders/atmosphere.frag
// Source: core/assets/shaders/cubemap.vert
// Source: core/assets/shaders/cubemap.frag
// Source: core/assets/bloomshaders/*
//! Native GPU consumer of the canonical CPU planet renderer. Source shaders are
//! loaded from the shipped assets and translated only from GLSL ES syntax to 330.
use glow::HasContext;
use mindustry::{
    ContentId,
    arc::{graphics::Color, math::Vec3},
    graphics::g3d::{
        PlanetRenderer, PlanetScene,
        camera::Matrix4,
        mesh_builder::{MeshData, MeshPrimitive, MeshVertex, build_solid_hex},
        planet_mesh::PlanetMaterial,
        planet_renderer::{PlanetDraw, PlanetGeometry, PlanetOverlay},
    },
};
use std::{collections::BTreeMap, error::Error, path::Path};

pub(crate) struct GpuMesh {
    vao: glow::VertexArray,
    vertices: glow::Buffer,
    indices: glow::Buffer,
    count: i32,
    indexed: bool,
    primitive: u32,
}
impl GpuMesh {
    pub(crate) fn new(gl: &glow::Context, mesh: &MeshData) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            let vertices = gl.create_buffer()?;
            let indices = gl.create_buffer()?;
            let mut result = Self {
                vao,
                vertices,
                indices,
                count: 0,
                indexed: false,
                primitive: glow::TRIANGLES,
            };
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertices));
            for (index, count, kind, normalized, offset) in [
                (0, 3, glow::FLOAT, false, 0),
                (1, 4, glow::INT_2_10_10_10_REV, true, 12),
                (2, 4, glow::UNSIGNED_BYTE, true, 16),
                (3, 4, glow::UNSIGNED_BYTE, true, 20),
            ] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, kind, normalized, 24, offset);
            }
            result.upload(gl, mesh, glow::STATIC_DRAW);
            Ok(result)
        }
    }
    fn upload(&mut self, gl: &glow::Context, mesh: &MeshData, usage: u32) {
        let mut data = Vec::<u32>::with_capacity(mesh.vertices.len() * 6);
        for v in &mesh.vertices {
            data.extend([
                v.position.x.to_bits(),
                v.position.y.to_bits(),
                v.position.z.to_bits(),
                pack_normal(v.normal),
                v.color.to_float_bits().to_bits(),
                v.emissive.to_float_bits().to_bits(),
            ]);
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
                gl.draw_elements(self.primitive, self.count, glow::UNSIGNED_INT, 0);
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

struct Target {
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    depth: Option<glow::Renderbuffer>,
    size: [u32; 2],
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
            "layout(location=0) in vec3 a_position;\nlayout(location=1) in vec2 a_texCoord0;\nlayout(location=2) in vec4 a_color;\nuniform mat4 u_proj;\nvarying vec2 v_uv;\nvarying vec4 v_color;\nvoid main(){v_uv=a_texCoord0;v_color=a_color;gl_Position=u_proj*vec4(a_position,1.0);}",
            "varying vec2 v_uv;\nvarying vec4 v_color;\nuniform sampler2D u_texture;\nvoid main(){gl_FragColor=texture2D(u_texture,v_uv)*v_color;}",
            false,
        )?;
        unsafe {
            let vao = gl.create_vertex_array()?;
            let buffer = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (index, count, offset) in [(0, 3, 0), (1, 2, 12), (2, 4, 20)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, count, glow::FLOAT, false, 36, offset);
            }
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
        texture: Option<glow::Texture>,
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
        let mut vertices = Vec::with_capacity(54);
        for i in [0, 1, 2, 2, 3, 0] {
            vertices.extend([
                points[i].x,
                points[i].y,
                points[i].z,
                uv[i][0],
                uv[i][1],
                color.r,
                color.g,
                color.b,
                color.a,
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
            gl.bind_texture(glow::TEXTURE_2D, texture);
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
    fn new(gl: &glow::Context, depth: bool) -> Result<Self, String> {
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
    fn bind(&mut self, gl: &glow::Context, size: [u32; 2]) -> Result<(), String> {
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
                        glow::DEPTH_COMPONENT24,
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
                    return Err(format!("Planet framebuffer incomplete: {status:#x}"));
                }
            }
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            Ok(())
        }
    }
    fn dispose(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.texture);
            gl.delete_framebuffer(self.framebuffer);
            if let Some(depth) = self.depth {
                gl.delete_renderbuffer(depth);
            }
        }
    }
}

/// Invocation-local values read before UniverseDrawBegin, like the original
/// renderer's w/h locals and Bloom.blending assignment.
pub(crate) struct PlanetRenderFrame {
    pub size: [u32; 2],
    pub blending: bool,
}

pub struct PlanetGpu {
    meshes: BTreeMap<ContentId, PlanetAllocation>,
    lit: glow::Program,
    cloud: glow::Program,
    unlit: glow::Program,
    grid: glow::Program,
    atmosphere_program: glow::Program,
    sky_program: glow::Program,
    threshold: glow::Program,
    blur: glow::Program,
    composite: glow::Program,
    atmosphere: GpuMesh,
    sky: GpuMesh,
    overlay: GpuMesh,
    cubemap: glow::Texture,
    quad: glow::VertexArray,
    quad_vertices: glow::Buffer,
    scene: Target,
    blur_a: Target,
    blur_b: Target,
    planes: PlaneBatch,
}
impl PlanetGpu {
    pub fn new(gl: &glow::Context, assets: &Path) -> Result<Self, Box<dyn Error>> {
        let source =
            |folder: &str, name: &str| std::fs::read_to_string(assets.join(folder).join(name));
        let shader = |vertex: &str, fragment: &str| -> Result<glow::Program, Box<dyn Error>> {
            Ok(program(
                gl,
                &source("shaders", vertex)?,
                &source("shaders", fragment)?,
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
        let grid = shader("planetgrid.vert", "planetgrid.frag")?;
        let atmosphere_program = shader("atmosphere.vert", "atmosphere.frag")?;
        let sky_program = shader("cubemap.vert", "cubemap.frag")?;
        let threshold = bloom("screenspace.vert", "threshold.frag")?;
        let blur = bloom("blurspace.vert", "gaussian.frag")?;
        let composite = bloom("screenspace.vert", "bloom.frag")?;
        let atmosphere = GpuMesh::new(gl, &build_solid_hex(Color::WHITE, 2, 1.5))?;
        let mut sky_mesh = MeshData::new(MeshPrimitive::Triangles);
        for p in SKY_VERTICES.chunks_exact(3) {
            sky_mesh.vertices.push(MeshVertex::colored(
                Vec3::new(p[0], p[1], p[2]),
                Color::WHITE,
            ));
        }
        let sky = GpuMesh::new(gl, &sky_mesh)?;
        let overlay = GpuMesh::new(gl, &MeshData::new(MeshPrimitive::Triangles))?;
        let (cubemap, quad, quad_vertices) = unsafe {
            let cubemap = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_CUBE_MAP, Some(cubemap));
            for (index, name) in ["right", "left", "top", "bottom", "front", "back"]
                .into_iter()
                .enumerate()
            {
                let image = image::open(assets.join("cubemaps/stars").join(format!("{name}.png")))?
                    .into_rgba8();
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
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_R, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_CUBE_MAP, name, value as i32);
            }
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
            (cubemap, quad, vertices)
        };
        Ok(Self {
            meshes: BTreeMap::new(),
            lit,
            cloud,
            unlit,
            grid,
            atmosphere_program,
            sky_program,
            threshold,
            blur,
            composite,
            atmosphere,
            sky,
            overlay,
            cubemap,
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
        texture: Option<glow::Texture>,
        uv: [f32; 4],
        points: [Vec3; 4],
        color: Color,
    ) {
        unsafe {
            gl.depth_mask(false);
        }
        self.planes
            .draw(gl, &scene.camera.combined, texture, uv, points, color);
        unsafe {
            gl.depth_mask(true);
        }
    }
    /// Called on every native frame, even while the planet dialog is closed.
    /// A completed beforeSaveWrite job replaces and disposes its previous GPU mesh here.
    pub fn sync_meshes(
        &mut self,
        gl: &glow::Context,
        renderer: &mut PlanetRenderer,
    ) -> Result<(), Box<dyn Error>> {
        let meshes = renderer.meshes.lock().unwrap();
        for (&id, slot) in meshes.iter() {
            let mesh = slot.mesh.lock().unwrap();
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
    /// Establish the real default-framebuffer state before UniverseDrawBegin.
    pub(crate) fn begin_scene(
        &self,
        gl: &glow::Context,
        scene: &PlanetScene,
    ) -> PlanetRenderFrame {
        unsafe {
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::SCISSOR_TEST);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.depth_mask(true);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
        }
        PlanetRenderFrame {
            size: scene.camera.viewport,
            blending: !scene.draw_skybox,
        }
    }
    /// Bloom capture and skybox execute after UniverseDrawBegin returns.
    pub(crate) fn capture_scene(
        &mut self,
        gl: &glow::Context,
        scene: &mut PlanetScene,
        frame: &PlanetRenderFrame,
    ) -> Result<(), Box<dyn Error>> {
        self.scene.bind(gl, frame.size)?;
        unsafe {
            gl.clear_color(0., 0., 0., 0.);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            if scene.draw_skybox {
                let last_position = scene.camera.position;
                scene.camera.position = Vec3::ZERO;
                scene.camera.update();
                gl.depth_mask(false);
                gl.use_program(Some(self.sky_program));
                matrix(gl, self.sky_program, "u_proj", &scene.camera.combined);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_CUBE_MAP, Some(self.cubemap));
                integer(gl, self.sky_program, "u_cubemap", 0);
                self.sky.draw(gl);
                gl.depth_mask(true);
                scene.camera.position = last_position;
                scene.camera.update();
            }
        }
        Ok(())
    }
    /// Original surface/transparent/over-projection submission after UniverseDraw.
    pub(crate) fn draw_scene(&mut self, gl: &glow::Context, scene: &PlanetScene) {
        // Source interface sector fills/borders precede the grid and atmosphere;
        // orbit/over-projection geometry is submitted after transparent planets.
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
            self.draw(gl, scene, draw);
        }
        for overlay in scene
            .overlays
            .iter()
            .filter(|overlay| overlay.planet.is_none())
        {
            self.draw_overlay(gl, scene, overlay);
        }
    }
    /// Keep the source Bloom state through the subsequent UniverseDrawEnd slot.
    pub(crate) fn compose_bloom(
        &mut self,
        gl: &glow::Context,
        frame: &PlanetRenderFrame,
    ) -> Result<(), Box<dyn Error>> {
        let size = frame.size;
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.disable(glow::BLEND);
        }
        let bloom_size = [size[0] / 4, size[1] / 4];
        self.blur_a.bind(gl, bloom_size)?;
        // PlanetRenderer constructs Bloom with useBlending=false. Its later
        // blending flag changes GL composition, not the selected shader family.
        let threshold = self.threshold;
        self.screen(gl, threshold, self.scene.texture);
        unsafe {
            gl.uniform_2_f32(
                gl.get_uniform_location(threshold, "threshold").as_ref(),
                0.8,
                1.0 / (1.0 - 0.8),
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
        }
        for _ in 0..6 {
            self.blur_b.bind(gl, bloom_size)?;
            self.screen(gl, self.blur, self.blur_a.texture);
            unsafe {
                gl.uniform_2_f32(gl.get_uniform_location(self.blur, "dir").as_ref(), 1., 0.);
                gl.uniform_2_f32(
                    gl.get_uniform_location(self.blur, "size").as_ref(),
                    bloom_size[0] as f32,
                    bloom_size[1] as f32,
                );
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }
            self.blur_a.bind(gl, bloom_size)?;
            self.screen(gl, self.blur, self.blur_b.texture);
            unsafe {
                gl.uniform_2_f32(gl.get_uniform_location(self.blur, "dir").as_ref(), 0., 1.);
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }
        }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            if frame.blending {
                gl.enable(glow::BLEND);
                gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            }
            let composite = self.composite;
            self.screen(gl, composite, self.scene.texture);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.blur_a.texture));
            integer(gl, composite, "u_texture1", 1);
            scalar(gl, composite, "BloomIntensity", 2.5);
            scalar(gl, composite, "OriginalIntensity", 1.);
            gl.draw_arrays(glow::TRIANGLES, 0, 6);
            gl.active_texture(glow::TEXTURE0);
        }
        Ok(())
    }
    pub(crate) fn begin_projections(&self, gl: &glow::Context) {
        unsafe {
            gl.enable(glow::BLEND);
        }
    }
    /// Called only after the actual projection batch has completed.
    pub(crate) fn end_scene(&self, gl: &glow::Context) {
        unsafe {
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);
        }
    }
    fn draw(&self, gl: &glow::Context, scene: &PlanetScene, draw: &PlanetDraw) {
        let atmosphere = matches!(draw.geometry, PlanetGeometry::Atmosphere);
        let program = if atmosphere {
            self.atmosphere_program
        } else {
            match draw.material {
                PlanetMaterial::Lit | PlanetMaterial::Emissive => self.lit,
                PlanetMaterial::Unlit => self.unlit,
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
                gl.blend_func_separate(
                    glow::SRC_ALPHA,
                    glow::ONE,
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                );
                matrix(gl, program, "u_projection", &scene.camera.combined);
                matrix(gl, program, "u_model", &draw.transform);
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
                gl.blend_func_separate(
                    glow::SRC_ALPHA,
                    glow::ONE_MINUS_SRC_ALPHA,
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                );
                gl.depth_mask(true);
            } else {
                let allocated = &self.meshes[&draw.planet];
                match draw.geometry {
                    PlanetGeometry::Surface(index) => allocated.surface[index].draw(gl),
                    PlanetGeometry::Cloud(index) => allocated.clouds[index].draw(gl),
                    PlanetGeometry::Grid => allocated.grid.as_ref().unwrap().draw(gl),
                    PlanetGeometry::Atmosphere => unreachable!(),
                }
            }
        }
    }
    fn draw_overlay(&mut self, gl: &glow::Context, scene: &PlanetScene, overlay: &PlanetOverlay) {
        self.draw_mesh(
            gl,
            &scene.camera.combined,
            &overlay.mesh,
            &overlay.transform,
            overlay.cull,
        );
    }
    /// Execute a real VertexBatch3D mesh in the current trigger's render phase.
    pub(crate) fn draw_mesh(
        &mut self,
        gl: &glow::Context,
        projection: &Matrix4,
        mesh: &MeshData,
        transform: &Matrix4,
        cull: bool,
    ) {
        unsafe {
            if !cull {
                gl.disable(glow::CULL_FACE);
            }
            gl.use_program(Some(self.unlit));
            matrix(gl, self.unlit, "u_proj", projection);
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
                self.grid,
                self.atmosphere_program,
                self.sky_program,
                self.threshold,
                self.blur,
                self.composite,
            ] {
                gl.delete_program(program);
            }
            gl.delete_texture(self.cubemap);
            gl.delete_vertex_array(self.quad);
            gl.delete_buffer(self.quad_vertices);
        }
    }
}

// Source MeshBuilder.packNormals, used by its OpenGL 3.3 packed-normal layout.
fn pack_normal(normal: Vec3) -> u32 {
    let xs = i32::from(normal.x < -1.0 / 512.0);
    let ys = i32::from(normal.y < -1.0 / 512.0);
    let zs = i32::from(normal.z < -1.0 / 512.0);
    (zs << 29
        | ((normal.z * 511.0 + (zs << 9) as f32) as i32 & 511) << 20
        | ys << 19
        | ((normal.y * 511.0 + (ys << 9) as f32) as i32 & 511) << 10
        | xs << 9
        | ((normal.x * 511.0 + (xs << 9) as f32) as i32 & 511)) as u32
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
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, vertex),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let shader = gl.create_shader(kind)?;
            let source = source
                .replace("lowp ", "")
                .replace("mediump ", "")
                .replace("highp ", "")
                .replace("attribute ", "in ")
                .replace(
                    "varying ",
                    if kind == glow::VERTEX_SHADER {
                        "out "
                    } else {
                        "in "
                    },
                )
                .replace("texture2D(", "texture(")
                .replace("textureCube(", "texture(")
                .replace("gl_FragColor", "out_color");
            let source = format!(
                "#version 330 core\n{}\n{source}",
                if kind == glow::FRAGMENT_SHADER {
                    "out vec4 out_color;"
                } else {
                    ""
                }
            );
            gl.shader_source(shader, &source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.bind_attrib_location(program, 0, "a_position");
        if screen {
            gl.bind_attrib_location(program, 1, "a_texCoord0");
        } else {
            gl.bind_attrib_location(program, 1, "a_normal");
            gl.bind_attrib_location(program, 2, "a_color");
            gl.bind_attrib_location(program, 3, "a_emissive");
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

const SKY_VERTICES: [f32; 108] = [
    -1., 1., -1., -1., -1., -1., 1., -1., -1., 1., -1., -1., 1., 1., -1., -1., 1., -1., -1., -1.,
    1., -1., -1., -1., -1., 1., -1., -1., 1., -1., -1., 1., 1., -1., -1., 1., 1., -1., -1., 1.,
    -1., 1., 1., 1., 1., 1., 1., 1., 1., 1., -1., 1., -1., -1., -1., -1., 1., -1., 1., 1., 1., 1.,
    1., 1., 1., 1., 1., -1., 1., -1., -1., 1., -1., 1., -1., 1., 1., -1., 1., 1., 1., 1., 1., 1.,
    -1., 1., 1., -1., 1., -1., -1., -1., -1., -1., -1., 1., 1., -1., -1., 1., -1., -1., -1., -1.,
    1., 1., -1., 1.,
];
