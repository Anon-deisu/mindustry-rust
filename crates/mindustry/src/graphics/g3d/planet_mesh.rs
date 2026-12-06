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
use std::sync::Arc;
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
        planet::{CloudMeshSpec, PlanetGeneratorKind, PlanetMeshSpec},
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
    pub surface: Arc<Vec<PlanetMeshPart>>,
    pub clouds: Vec<PlanetMeshPart>,
    pub grid: Option<MeshData>,
}

enum GeneratorMesher {
    Serpulo(crate::maps::planet::serpulo_planet_generator::SerpuloVisualSnapshot),
    Erekir(crate::maps::planet::erekir_planet_generator::ErekirVisualSnapshot),
    Tantros(TantrosPlanetGenerator),
}
impl HexMesher for GeneratorMesher {
    fn height(&self, p: Vec3) -> f32 {
        match self {
            Self::Serpulo(g) => g.get_height(p),
            Self::Erekir(g) => g.get_height(p),
            Self::Tantros(g) => g.get_height(p),
        }
    }
    fn color(&self, p: Vec3) -> Color {
        let mut color = Color::WHITE;
        match self {
            Self::Serpulo(g) => g.get_color(p, &mut color),
            Self::Erekir(g) => g.get_color(p, &mut color),
            Self::Tantros(g) => g.get_color(p, &mut color),
        }
        color
    }
    fn emissive(&self, p: Vec3) -> Color {
        let mut color = Color::CLEAR;
        if let Self::Serpulo(g) = self {
            g.get_emissive_color(p, &mut color);
        }
        color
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
    persistence: f32,
    scale: f32,
    mag: f32,
    base: Color,
    tint: Color,
    threshold: f32,
}
impl HexMesher for NoiseMesher {
    fn height(&self, p: Vec3) -> f32 {
        Simplex::noise3d(
            7 + self.seed,
            2.0,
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
            3.0,
            0.6f32 as f64,
            0.38f32 as f64,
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
    public_id: ContentId,
    factory: PlanetMeshSpec,
    generator: Option<GeneratorMesher>,
    asteroid_colors: Option<(Color, Color)>,
    clouds: Vec<CloudMeshSpec>,
    radius: f32,
    grid: Option<std::sync::Arc<super::PlanetGrid>>,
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
        let generator = match planet.generator.as_ref() {
            Some(PlanetGeneratorKind::Serpulo) => {
                let mut g = SerpuloPlanetGenerator::default();
                g.base.seed = g.base.base_seed;
                Some(GeneratorMesher::Serpulo(g.visual_snapshot(
                    planet,
                    state,
                    network_client,
                    presets,
                    world,
                )))
            }
            Some(PlanetGeneratorKind::Erekir) => {
                let mut g = ErekirPlanetGenerator::default();
                g.base.seed = g.base.base_seed;
                Some(GeneratorMesher::Erekir(g.visual_snapshot(world)))
            }
            Some(PlanetGeneratorKind::Tantros) => {
                let mut g = TantrosPlanetGenerator::default();
                g.base.seed = g.base.base_seed;
                Some(GeneratorMesher::Tantros(g))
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
            planet: planet.declaration_key().id,
            public_id: planet.id(),
            factory: planet.mesh_loader.clone(),
            generator,
            asteroid_colors,
            clouds: planet.cloud_mesh_loader.clone(),
            radius: planet.radius,
            grid: planet.grid.clone(),
        }
    }
    pub fn build(self, revision: u64) -> PlanetMeshes {
        let mut surface = Vec::new();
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
                let mesher = self.generator.unwrap();
                let material = if matches!(mesher, GeneratorMesher::Serpulo(_)) {
                    PlanetMaterial::Emissive
                } else {
                    PlanetMaterial::Lit
                };
                add(
                    build_hex(&mesher, divisions as usize, self.radius, 0.2),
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
                    persistence: 0.55,
                    scale: 0.45,
                    mag: 14.0,
                    base,
                    tint,
                    threshold: tint_threshold,
                };
                add(
                    build_hex(&mesher, 2, self.radius, 0.2),
                    Vec3::ZERO,
                    PlanetMaterial::Lit,
                );
                let mut random = Rand::new(self.public_id as i64 + 2);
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
            surface: Arc::new(surface),
            clouds: self
                .clouds
                .into_iter()
                .map(|spec| {
                    let (divisions, radius, speed) = (spec.divisions, spec.radius, spec.speed);
                    PlanetMeshPart {
                        mesh: build_hex(
                            &CloudMesher(spec),
                            divisions as usize,
                            self.radius,
                            radius,
                        ),
                        offset: Vec3::ZERO,
                        material: PlanetMaterial::Cloud,
                        speed,
                    }
                })
                .collect(),
            grid: self
                .grid
                .map(|grid| build_planet_grid(&grid, Pal::ACCENT, 1.17 * self.radius)),
        }
    }
}
