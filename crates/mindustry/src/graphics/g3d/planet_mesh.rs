// Source: core/src/mindustry/graphics/g3d/PlanetMesh.java
// Source: core/src/mindustry/graphics/g3d/HexMesh.java
// Source: core/src/mindustry/graphics/g3d/HexSkyMesh.java
// Source: core/src/mindustry/graphics/g3d/SunMesh.java
// Source: core/src/mindustry/graphics/g3d/NoiseMesh.java
// Source: core/src/mindustry/graphics/g3d/MatMesh.java
// Source: core/src/mindustry/graphics/g3d/MultiMesh.java
// Source: core/src/mindustry/graphics/g3d/ShaderSphereMesh.java
// Source: core/src/mindustry/content/Planets.java
use super::mesh_builder::{HexMesher, MeshData, build_hex, build_planet_grid};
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
    maps::planet::{ErekirPlanetGenerator, SerpuloPlanetGenerator, TantrosPlanetGenerator},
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
    Cloud,
    Grid,
}

#[derive(Clone, Debug)]
pub struct PlanetMeshPart {
    pub mesh: MeshData,
    pub offset: Vec3,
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
}

// Mesh generation keeps the generator snapshot borrowed from the job.  The
// renderer's generic builder receives that borrow directly, so mirror the
// mesher implementation for references instead of cloning generator state.
impl HexMesher for &GeneratorMesher {
    fn height(&self, p: Vec3) -> f32 {
        (*self).height(p)
    }
    fn color(&self, p: Vec3) -> Color {
        (*self).color(p)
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
    fn height(&self, _: Vec3) -> f32 {
        0.0
    }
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
    planet: ContentId,
    factory: PlanetMeshSpec,
    generator: Option<std::sync::Arc<GeneratorMesher>>,
    asteroid_colors: Option<(Color, Color)>,
    clouds: Vec<PlanetCloudSpec>,
    radius: f32,
    grid: Option<std::sync::Arc<super::PlanetGrid>>,
    surface_only: bool,
}

enum PlanetCloudOutput {
    Deferred(PlanetCloudSpec),
    Ready(PlanetMeshPart),
}

impl PlanetMeshJob {
    pub fn surface_only(mut self) -> Self {
        self.clouds.clear();
        self.grid = None;
        self.surface_only = true;
        self
    }
    pub fn snapshot(
        planet: &Planet,
        state: &GameState,
        presets: &[SectorPreset],
        world: &World,
        network_client: bool,
    ) -> Self {
        let generator = match planet.generator.as_ref() {
            Some(PlanetGeneratorKind::Serpulo) => {
                let mut g = SerpuloPlanetGenerator::default();
                g.base.seed = g.base.base_seed;
                Some(std::sync::Arc::new(GeneratorMesher::Serpulo(g.visual_snapshot(
                    planet,
                    state,
                    network_client,
                    presets,
                    world,
                ))))
            }
            Some(PlanetGeneratorKind::Erekir) => {
                let mut g = ErekirPlanetGenerator::default();
                g.base.seed = g.base.base_seed;
                Some(std::sync::Arc::new(GeneratorMesher::Erekir(g.visual_snapshot(world))))
            }
            Some(PlanetGeneratorKind::Tantros) => {
                let mut g = TantrosPlanetGenerator::default();
                g.base.seed = g.base.base_seed;
                Some(std::sync::Arc::new(GeneratorMesher::Tantros(g)))
            }
            Some(PlanetGeneratorKind::Asteroid { .. }) => {
                Some(std::sync::Arc::new(GeneratorMesher::Base))
            }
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
            planet: planet.id,
            factory: planet.mesh_loader.clone(),
            generator,
            asteroid_colors,
            clouds: planet.cloud_mesh_loader.clone(),
            radius: planet.radius,
            grid: planet.grid.clone(),
            surface_only: false,
        }
    }
    pub fn build(self, revision: u64) -> PlanetMeshes {
        let mut surface = Vec::new();
        let mut clouds: Vec<PlanetCloudOutput> = if self.surface_only {
            Vec::new()
        } else {
            self.clouds
                .into_iter()
                .map(PlanetCloudOutput::Deferred)
                .collect()
        };
        let mut add = |mesh, offset, material| {
            surface.push(PlanetMeshPart {
                mesh,
                offset,
                material,
                speed: 0.0,
            })
        };
        match self.factory {
            PlanetMeshSpec::Hex { divisions } => {
                let mesher = self.generator.as_deref().unwrap();
                let material = if matches!(mesher, GeneratorMesher::Serpulo(_)) {
                    PlanetMaterial::Emissive
                } else {
                    PlanetMaterial::Lit
                };
                add(
                    build_hex(mesher, divisions as usize, self.radius, 0.2),
                    Vec3::ZERO,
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
                    Vec3::ZERO,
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
                    Vec3::ZERO,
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
                        offset,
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
                    build_hex(&mesher, divisions as usize, self.radius * radius, 0.2),
                    Vec3::ZERO,
                    PlanetMaterial::Lit,
                );
            }
            PlanetMeshSpec::Sky(spec) if !self.surface_only => {
                clouds.push(PlanetCloudOutput::Deferred(PlanetCloudSpec::Sky(spec)));
            }
            PlanetMeshSpec::Sky(_) => {}
            PlanetMeshSpec::Multi(meshes) => {
                for mesh in meshes {
                    let nested = PlanetMeshJob {
                        planet: self.planet,
                        factory: mesh,
                        // Hex meshes in a MultiMesh use the same concrete
                        // planet generator as the parent.  Java's MultiMesh
                        // stores actual child meshes, so dropping this
                        // generator would panic on the first Hex child.
                        generator: self.generator.clone(),
                        asteroid_colors: self.asteroid_colors,
                        clouds: Vec::new(),
                        radius: self.radius,
                        grid: None,
                        surface_only: self.surface_only,
                    }
                    .build(revision);
                    surface.extend(nested.surface);
                    clouds.extend(nested.clouds.into_iter().map(PlanetCloudOutput::Ready));
                }
            }
            PlanetMeshSpec::Mat { mesh, transform } => {
                let nested = PlanetMeshJob {
                    planet: self.planet,
                    factory: *mesh,
                    generator: self.generator.clone(),
                    asteroid_colors: self.asteroid_colors,
                    clouds: Vec::new(),
                    radius: self.radius,
                    grid: None,
                    surface_only: self.surface_only,
                }
                .build(revision);
                surface.extend(nested.surface.into_iter().map(|mut part| {
                    transform_mesh(&mut part.mesh, &transform);
                    part
                }));
                clouds.extend(nested.clouds.into_iter().map(|mut part| {
                    transform_mesh(&mut part.mesh, &transform);
                    PlanetCloudOutput::Ready(part)
                }));
            }
            PlanetMeshSpec::Sphere { divisions } => add(
                super::mesh_builder::build_icosphere(divisions as usize, self.radius),
                Vec3::ZERO,
                PlanetMaterial::Unlit,
            ),
        }
        PlanetMeshes {
            planet: self.planet,
            revision,
            auxiliary_revision: revision,
            surface,
            clouds: clouds
                .into_iter()
                .flat_map(|cloud| match cloud {
                    PlanetCloudOutput::Ready(part) => vec![part],
                    PlanetCloudOutput::Deferred(spec) => match spec {
                        PlanetCloudSpec::Sky(spec) => {
                            let (divisions, radius, speed) =
                                (spec.divisions, spec.radius, spec.speed);
                            let mut mesh = build_hex(
                                &CloudMesher(spec.clone()),
                                divisions as usize,
                                self.radius,
                                radius,
                            );
                            transform_mesh(&mut mesh, &spec.transform);
                            vec![PlanetMeshPart {
                                mesh,
                                offset: Vec3::ZERO,
                                material: PlanetMaterial::Cloud,
                                speed,
                            }]
                        }
                        PlanetCloudSpec::Mesh { factory, transform } => {
                            let nested = PlanetMeshJob {
                                planet: self.planet,
                                factory: *factory,
                                generator: self.generator.clone(),
                                asteroid_colors: self.asteroid_colors,
                                clouds: Vec::new(),
                                radius: self.radius,
                                grid: None,
                                surface_only: true,
                            }
                            .build(revision);
                            nested
                                .surface
                                .into_iter()
                                .map(|mut part| {
                                    transform_mesh(&mut part.mesh, &transform);
                                    part
                                })
                                .collect()
                        }
                    },
                })
                .collect(),
            grid: self
                .grid
                .map(|grid| build_planet_grid(&grid, Pal::ACCENT, 1.17 * self.radius)),
        }
    }
}

fn transform_mesh(mesh: &mut MeshData, transform: &[f32; 16]) {
    for vertex in &mut mesh.vertices {
        vertex.position = super::camera::transform_point(transform, vertex.position);
        let normal = vertex.normal;
        let (a, b, c) = (transform[0], transform[4], transform[8]);
        let (d, e, f) = (transform[1], transform[5], transform[9]);
        let (g, h, i) = (transform[2], transform[6], transform[10]);
        let determinant = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        if determinant == 0.0 {
            vertex.normal = Vec3::ZERO;
        } else {
            let reciprocal = 1.0 / determinant;
            vertex.normal = *Vec3::new(
                ((e * i - f * h) * normal.x + (f * g - d * i) * normal.y
                    + (d * h - e * g) * normal.z)
                    * reciprocal,
                ((c * h - b * i) * normal.x + (a * i - c * g) * normal.y
                    + (b * g - a * h) * normal.z)
                    * reciprocal,
                ((b * f - c * e) * normal.x + (c * d - a * f) * normal.y
                    + (a * e - b * d) * normal.z)
                    * reciprocal,
            )
            .nor();
        }
    }
}
