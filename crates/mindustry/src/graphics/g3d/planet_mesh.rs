// Source: core/src/mindustry/graphics/g3d/PlanetMesh.java
// Source: core/src/mindustry/graphics/g3d/GenericMesh.java
// Source: core/src/mindustry/graphics/g3d/HexMesh.java
// Source: core/src/mindustry/graphics/g3d/HexSkyMesh.java
// Source: core/src/mindustry/graphics/g3d/SunMesh.java
// Source: core/src/mindustry/graphics/g3d/NoiseMesh.java
// Source: core/src/mindustry/graphics/g3d/MatMesh.java
// Source: core/src/mindustry/graphics/g3d/MultiMesh.java
// Source: core/src/mindustry/graphics/g3d/ShaderSphereMesh.java
// Source: core/src/mindustry/content/Planets.java
use super::{
    camera::{self, IDENTITY, Matrix4, multiply},
    mesh_builder::{HexMesher, MeshData, build_hex, build_icosphere, build_planet_grid},
};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Rand, Vec3},
        util::noise::Simplex,
    },
    core::World,
    game::GameState,
    graphics::pal::Pal,
    maps::planet::TantrosPlanetGenerator,
    type_::{
        Planet, SectorPreset,
        planet::{CloudMeshSpec, PlanetCloudSpec, PlanetGeneratorKind, PlanetMeshSpec},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanetMaterial {
    Lit,
    Emissive,
    Unlit,
    UnlitWhite,
    Cloud,
    Grid,
}

#[derive(Clone, Debug)]
pub struct PlanetMeshPart {
    pub mesh: MeshData,
    pub transform: Matrix4,
    pub material: PlanetMaterial,
    pub speed: f32,
}

#[derive(Clone, Debug)]
pub struct PlanetMeshes {
    pub planet: ContentId,
    pub revision: u64,
    pub auxiliary_revision: u64,
    pub surface: Vec<PlanetMeshPart>,
    pub clouds: Vec<PlanetMeshPart>,
    pub grid: Option<MeshData>,
}

enum GeneratorMesher {
    Base,
    Serpulo(crate::maps::planet::serpulo_planet_generator::SerpuloVisualSnapshot),
    Erekir(crate::maps::planet::erekir_planet_generator::ErekirVisualSnapshot),
    Tantros(TantrosPlanetGenerator),
}
impl HexMesher for GeneratorMesher {
    fn height(&self, p: Vec3) -> f32 {
        match self {
            Self::Base => 0.0,
            Self::Serpulo(g) => g.get_height(p),
            Self::Erekir(g) => g.get_height(p),
            Self::Tantros(g) => g.get_height(p),
        }
    }
    fn color(&self, p: Vec3) -> Color {
        let mut color = Color::WHITE;
        match self {
            Self::Base => {}
            Self::Serpulo(g) => g.get_color(p, &mut color),
            Self::Erekir(g) => g.get_color(p, &mut color),
            Self::Tantros(g) => g.get_color(p, &mut color),
        }
        color
    }
    fn emissive(&self, p: Vec3) -> Color {
        let mut color = Color::CLEAR;
        match self {
            Self::Serpulo(g) => g.get_emissive_color(p, &mut color),
            Self::Base | Self::Erekir(_) | Self::Tantros(_) => {}
        }
        color
    }
    fn is_emissive(&self) -> bool {
        matches!(self, Self::Serpulo(_))
    }
}

struct SunMesher {
    octaves: f64,
    persistence: f64,
    scale: f64,
    power: f64,
    mag: f64,
    color_scale: f32,
    colors: Vec<Color>,
}
impl HexMesher for SunMesher {
    fn color(&self, p: Vec3) -> Color {
        let height = (Simplex::noise3d(
            0,
            self.octaves,
            self.persistence,
            self.scale,
            p.x as f64,
            p.y as f64,
            p.z as f64,
        ) as f64)
            .powf(self.power)
            * self.mag;
        let mut color =
            self.colors[((height * self.colors.len() as f64) as usize).min(self.colors.len() - 1)];
        color.mul(self.color_scale);
        color
    }
}
struct CloudMesher(CloudMeshSpec);
impl HexMesher for CloudMesher {
    fn height(&self, _: Vec3) -> f32 {
        1.0
    }
    fn color(&self, _: Vec3) -> Color {
        self.0.color
    }
    fn skip(&self, p: Vec3) -> bool {
        Simplex::noise3d(
            7 + self.0.seed,
            self.0.octaves as f64,
            self.0.persistence as f64,
            self.0.scale as f64,
            p.x as f64,
            (p.y * 3.0) as f64,
            p.z as f64,
        ) >= self.0.threshold
    }
}
struct NoiseMesher {
    seed: i32,
    octaves: i32,
    persistence: f32,
    scale: f32,
    mag: f32,
    base: Color,
    tint: Color,
    color_octaves: i32,
    color_persistence: f32,
    color_scale: f32,
    threshold: f32,
}
impl HexMesher for NoiseMesher {
    fn height(&self, p: Vec3) -> f32 {
        Simplex::noise3d(
            7 + self.seed,
            self.octaves as f64,
            self.persistence as f64,
            self.scale as f64,
            (5.0 + p.x) as f64,
            (5.0 + p.y) as f64,
            (5.0 + p.z) as f64,
        ) * self.mag
    }
    fn color(&self, p: Vec3) -> Color {
        if Simplex::noise3d(
            8 + self.seed,
            self.color_octaves as f64,
            self.color_persistence as f64,
            self.color_scale as f64,
            (5.0 + p.x) as f64,
            (5.0 + p.y) as f64,
            (5.0 + p.z) as f64,
        ) > self.threshold
        {
            self.tint
        } else {
            self.base
        }
    }
}

/// Only source mesh factory parameters and immutable visual samples cross threads.
/// No Planet, Sector, GameState, World, or Rc-backed content model is duplicated.
pub struct PlanetMeshJob {
    source: MeshSource,
    factory: PlanetMeshSpec,
    clouds: Vec<PlanetCloudSpec>,
    grid: Option<std::sync::Arc<super::PlanetGrid>>,
}

struct MeshSource {
    planet: ContentId,
    radius: f32,
    generator: Option<GeneratorMesher>,
    asteroid_colors: Option<(Color, Color)>,
}

impl PlanetMeshJob {
    pub fn surface_only(mut self) -> Self {
        self.clouds.clear();
        self.grid = None;
        self
    }
    pub fn snapshot(
        planet: &Planet,
        state: &GameState,
        presets: &[SectorPreset],
        world: &World,
        network_client: bool,
    ) -> Self {
        // MeshBuilder.buildHex resets only a PlanetGenerator mesher's seed.
        // Freeze its inputs here; the worker never borrows the live generator.
        fn uses_generator(mesh: &PlanetMeshSpec) -> bool {
            match mesh {
                PlanetMeshSpec::Hex { .. } => true,
                PlanetMeshSpec::Multi(children) => children.iter().any(uses_generator),
                PlanetMeshSpec::Mat { mesh, .. } => uses_generator(mesh),
                _ => false,
            }
        }
        let generator = match planet.generator.as_ref().filter(|_| uses_generator(&planet.mesh_loader)) {
            Some(PlanetGeneratorKind::Serpulo(generator)) => {
                let mut g = generator.borrow_mut();
                g.base.seed = g.base.base_seed;
                Some(GeneratorMesher::Serpulo(g.visual_snapshot(
                    planet,
                    state,
                    network_client,
                    presets,
                    world,
                )))
            }
            Some(PlanetGeneratorKind::Erekir(generator)) => {
                let mut g = generator.borrow_mut();
                g.base.seed = g.base.base_seed;
                Some(GeneratorMesher::Erekir(g.visual_snapshot(world)))
            }
            Some(PlanetGeneratorKind::Tantros(generator)) => {
                let mut g = generator.borrow_mut();
                g.base.seed = g.base.base_seed;
                Some(GeneratorMesher::Tantros(g.clone()))
            }
            Some(PlanetGeneratorKind::Asteroid { .. }) => Some(GeneratorMesher::Base),
            _ => None,
        };
        let asteroid_colors = match &planet.mesh_loader {
            PlanetMeshSpec::Asteroid { base, tint, .. } => Some((
                world.resolve_block(base).map_color,
                world.resolve_block(tint).map_color,
            )),
            _ => None,
        };
        Self {
            source: MeshSource {
                planet: planet.id,
                radius: planet.radius,
                generator,
                asteroid_colors,
            },
            factory: planet.mesh_loader.clone(),
            clouds: planet.cloud_mesh_loader.clone(),
            grid: planet.grid.clone(),
        }
    }
    pub fn build(self, revision: u64) -> PlanetMeshes {
        let mut surface = Vec::new();
        let mut clouds = Vec::new();
        self.source.build_into(self.factory, IDENTITY, &mut surface);
        for cloud in self.clouds {
            match cloud {
                PlanetCloudSpec::Sky(spec) => {
                    self.source
                        .build_into(PlanetMeshSpec::Sky(spec), IDENTITY, &mut clouds);
                }
                PlanetCloudSpec::Mesh { factory, transform } => {
                    self.source.build_into(*factory, transform, &mut clouds);
                }
            }
        }
        PlanetMeshes {
            planet: self.source.planet,
            revision,
            auxiliary_revision: revision,
            surface,
            clouds,
            grid: self.grid.map(|grid| {
                build_planet_grid(
                    &grid,
                    Pal::ACCENT,
                    super::planet_renderer::OUTLINE_RAD * self.source.radius,
                )
            }),
        }
    }
}

impl MeshSource {
    /// MultiMesh renders its children in declaration order, in the pass of its
    /// parent. MatMesh multiplies the draw transform, not vertex normals.
    fn build_into(
        &self,
        factory: PlanetMeshSpec,
        transform: Matrix4,
        out: &mut Vec<PlanetMeshPart>,
    ) {
        let mut add = |mesh, transform, material| {
            out.push(PlanetMeshPart {
                mesh,
                transform,
                material,
                speed: 0.0,
            })
        };
        match factory {
            PlanetMeshSpec::Hex { divisions } => {
                let mesher = self.generator.as_ref().unwrap();
                let material = if mesher.is_emissive() {
                    PlanetMaterial::Emissive
                } else {
                    PlanetMaterial::Lit
                };
                add(
                    build_hex(mesher, divisions as usize, self.radius, 0.2),
                    transform,
                    material,
                );
            }
            PlanetMeshSpec::Sun {
                divisions,
                octaves,
                persistence,
                scale,
                power,
                mag,
                color_scale,
                colors,
            } => {
                let mesher = SunMesher {
                    octaves,
                    persistence,
                    scale,
                    power,
                    mag,
                    color_scale,
                    colors,
                };
                add(
                    build_hex(&mesher, divisions as usize, self.radius, 0.2),
                    transform,
                    PlanetMaterial::Unlit,
                );
            }
            PlanetMeshSpec::Asteroid {
                seed,
                pieces,
                scale,
                tint_threshold,
                ..
            } => {
                let (base, tint) = self.asteroid_colors.unwrap();
                let tint = Color {
                    a: 1.0 - tint.a,
                    ..tint
                };
                let mut mesher = NoiseMesher {
                    seed,
                    octaves: 2,
                    persistence: 0.55,
                    scale: 0.45,
                    mag: 14.0,
                    base,
                    tint,
                    color_octaves: 3,
                    color_persistence: 0.6,
                    color_scale: 0.38,
                    threshold: tint_threshold,
                };
                add(
                    build_hex(&mesher, 2, self.radius, 0.2),
                    transform,
                    PlanetMaterial::Lit,
                );
                let mut random = Rand::new(self.planet as i64 + 2);
                for j in 0..pieces {
                    mesher.seed = seed + j + 1;
                    mesher.persistence = 0.6;
                    mesher.scale = 0.38;
                    mesher.mag = 20.0;
                    let radius = 0.022 + random.random_max(0.039) * scale;
                    let mut offset = Vec3::ZERO;
                    offset
                        .set_to_random_direction(&mut random)
                        .set_length(random.random(0.44, 1.4) * scale);
                    add(
                        build_hex(&mesher, 1, radius, 0.2),
                        multiply(&transform, &camera::transform(offset, 0.0)),
                        PlanetMaterial::Lit,
                    );
                }
            }
            PlanetMeshSpec::Noise {
                seed,
                divisions,
                radius,
                octaves,
                persistence,
                scale,
                mag,
                base,
                tint,
                color_octaves,
                color_persistence,
                color_scale,
                color_threshold,
            } => {
                let mesher = NoiseMesher {
                    seed,
                    octaves,
                    persistence,
                    scale,
                    mag,
                    base,
                    tint,
                    color_octaves,
                    color_persistence,
                    color_scale,
                    threshold: color_threshold,
                };
                add(
                    build_hex(&mesher, divisions as usize, radius, 0.2),
                    transform,
                    PlanetMaterial::Lit,
                );
            }
            PlanetMeshSpec::Sky(spec) => {
                // HexSkyMesh.render builds u_trans from the planet and global
                // time itself, regardless of the transform passed to render().
                let (divisions, radius, speed) = (spec.divisions, spec.radius, spec.speed);
                out.push(PlanetMeshPart {
                    mesh: build_hex(&CloudMesher(spec), divisions as usize, self.radius, radius),
                    transform: IDENTITY,
                    material: PlanetMaterial::Cloud,
                    speed,
                });
            }
            PlanetMeshSpec::Multi(meshes) => {
                for mesh in meshes {
                    self.build_into(mesh, transform, out);
                }
            }
            PlanetMeshSpec::Mat {
                mesh,
                transform: mat,
            } => {
                self.build_into(*mesh, multiply(&transform, &mat), out);
            }
            PlanetMeshSpec::Sphere { divisions } => add(
                build_icosphere(divisions as usize, self.radius),
                transform,
                PlanetMaterial::UnlitWhite,
            ),
            PlanetMeshSpec::UnlitSphere { divisions } => add(
                build_icosphere(divisions as usize, self.radius),
                transform,
                PlanetMaterial::Unlit,
            ),
        }
    }
}
