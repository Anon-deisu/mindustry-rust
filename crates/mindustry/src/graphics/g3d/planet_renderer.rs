// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: core/src/mindustry/type/Planet.java
use super::{
    PlanetParams,
    camera::{Camera3D, Matrix4, multiply, transform},
    mesh_builder::{MeshData, MeshPrimitive, MeshVertex},
    planet_mesh::{PlanetMaterial, PlanetMeshJob, PlanetMeshPart, PlanetMeshes},
};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec3},
    },
    core::World,
    game::GameState,
    graphics::pal::Pal,
    type_::{Planet, Sector, SectorId, SectorPreset},
};
use std::{collections::BTreeMap, io, thread::JoinHandle};

pub const OUTLINE_RAD: f32 = 1.17;
pub const CAM_LENGTH: f32 = 4.0;

/// Source Planet.setPlane / PlaneBatch3D scaling. Coordinates are in the
/// projector's original 2D units (150 units per world unit).
#[derive(Clone, Copy, Debug)]
pub struct SectorPlane {
    pub origin: Vec3,
    pub up: Vec3,
    pub right: Vec3,
    pub scaling: f32,
}
impl SectorPlane {
    pub fn point(&self, x: f32, y: f32) -> Vec3 {
        *self
            .origin
            .cpy()
            .add_scaled(self.right, x * self.scaling)
            .add_scaled(self.up, y * self.scaling)
    }
    pub fn quad(&self, x: f32, y: f32, width: f32, height: f32) -> [Vec3; 4] {
        [
            self.point(x - width / 2.0, y - height / 2.0),
            self.point(x + width / 2.0, y - height / 2.0),
            self.point(x + width / 2.0, y + height / 2.0),
            self.point(x - width / 2.0, y + height / 2.0),
        ]
    }
    pub fn project_quad(
        &self,
        camera: &Camera3D,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> [[f32; 2]; 4] {
        self.quad(x, y, width, height).map(|point| {
            let [x, y, _] = camera.project(point);
            [x, y]
        })
    }
    pub fn front_facing(&self, camera: &Camera3D) -> bool {
        self.right
            .cpy()
            .crs(self.up)
            .dot(*camera.position.cpy().sub(self.origin))
            > 0.0
    }
}

#[derive(Clone, Debug)]
pub enum PlanetGeometry {
    Surface(usize),
    Cloud(usize),
    Grid,
    Atmosphere,
    Orbit(MeshData),
}

#[derive(Clone, Debug)]
pub struct PlanetDraw {
    pub planet: ContentId,
    pub geometry: PlanetGeometry,
    pub transform: Matrix4,
    pub rotation: f32,
    pub light: Vec3,
    pub ambient: Color,
    pub alpha: f32,
    pub atmosphere: [f32; 2],
    pub position: Vec3,
    pub material: PlanetMaterial,
    pub bloom: bool,
}

#[derive(Clone, Debug)]
pub struct PlanetOverlay {
    pub planet: Option<ContentId>,
    pub mesh: MeshData,
    pub transform: Matrix4,
    pub cull: bool,
}

#[derive(Clone, Debug)]
pub struct PlanetProjection {
    pub region: String,
    pub points: [Vec3; 4],
    pub color: Color,
}

#[derive(Clone, Debug)]
pub struct PlanetScene {
    pub camera: Camera3D,
    pub draw_skybox: bool,
    pub draws: Vec<PlanetDraw>,
    pub overlays: Vec<PlanetOverlay>,
    pub projections: Vec<PlanetProjection>,
    pub grid_mouse: Vec3,
    pub seconds: f32,
    pub global_time: f32,
    pub screen: [u32; 2],
}
impl PlanetScene {
    pub fn add_projection(&mut self, region: impl Into<String>, points: [Vec3; 4], color: Color) {
        self.projections.push(PlanetProjection {
            region: region.into(),
            points,
            color,
        });
    }
    pub fn project_sector(&self, planet: &Planet, sector: &Sector) -> [f32; 3] {
        let position = *sector
            .tile
            .v
            .cpy()
            .set_length(OUTLINE_RAD * planet.radius)
            .rotate(Vec3::Y, -planet.rotation(self.seconds))
            .add(planet.position);
        self.camera.project(position)
    }
    pub fn set_mouse(&mut self, planet: &Planet, x: f32, y: f32) {
        let position = self
            .camera
            .mouse_ray(x, y)
            .intersect_sphere(planet.position, OUTLINE_RAD * planet.radius)
            .map(|mut p| {
                *p.sub(planet.position)
                    .rotate(Vec3::Y, planet.rotation(self.seconds))
            })
            .unwrap_or(Vec3::ZERO);
        self.grid_mouse.lerp(position, 0.2);
    }
    pub fn add_overlay(&mut self, planet: &Planet, mesh: MeshData, cull: bool) {
        self.overlays.push(PlanetOverlay {
            planet: Some(planet.id),
            mesh,
            transform: transform(planet.position, planet.rotation(self.seconds)),
            cull,
        });
    }
    pub fn add_over_projection(&mut self, planet: &Planet, mesh: MeshData, cull: bool) {
        self.overlays.push(PlanetOverlay {
            planet: None,
            mesh,
            transform: transform(planet.position, planet.rotation(self.seconds)),
            cull,
        });
    }
}

/// One CPU mesh owner. Jobs capture visual data, build off-thread, and are
/// installed here on the application thread before the GPU provider uploads them.
pub struct PlanetRenderer {
    pub meshes: BTreeMap<ContentId, PlanetMeshes>,
    pending: Vec<(ContentId, u64, JoinHandle<PlanetMeshes>)>,
    next_revision: u64,
    grid_mouse: Vec3,
    camera_direction: Vec3,
}
impl Default for PlanetRenderer {
    fn default() -> Self {
        Self {
            meshes: BTreeMap::new(),
            pending: Vec::new(),
            next_revision: 0,
            grid_mouse: Vec3::ZERO,
            camera_direction: Vec3::new(0.0, 0.0, -1.0),
        }
    }
}
impl PlanetRenderer {
    pub fn new() -> Self {
        Self::default()
    }
    /// The asteroid meshLoader writes its tint into the canonical icon color.
    /// Run only when the graphical client loads meshes, not during headless content initialization.
    pub fn initialize_mesh_materials(planets: &mut [Planet], world: &World) {
        for planet in planets {
            if let crate::type_::planet::PlanetMeshSpec::Asteroid { tint, .. } = &planet.mesh_loader
            {
                planet.icon_color = world.resolve_block(tint).map_color;
            }
        }
    }
    pub fn load(
        &mut self,
        planets: &[Planet],
        state: &GameState,
        presets: &[SectorPreset],
        world: &World,
        network_client: bool,
    ) {
        for planet in planets {
            self.next_revision += 1;
            let mesh = PlanetMeshJob::snapshot(planet, state, presets, world, network_client)
                .build(self.next_revision);
            self.meshes.insert(planet.id, mesh);
        }
    }
    /// Source Planet.reloadMeshAsync: snapshot campaign-owned visual inputs,
    /// rebuild the actual mesh off-thread, replace it on the render thread.
    pub fn reload_mesh_async(
        &mut self,
        planet: &Planet,
        state: &GameState,
        presets: &[SectorPreset],
        world: &World,
        network_client: bool,
    ) -> io::Result<()> {
        let job =
            PlanetMeshJob::snapshot(planet, state, presets, world, network_client).surface_only();
        self.next_revision += 1;
        let revision = self.next_revision;
        let worker = std::thread::Builder::new()
            .name(format!("planet-mesh-{}", planet.name))
            .spawn(move || job.build(revision))?;
        self.pending.push((planet.id, revision, worker));
        Ok(())
    }
    pub fn collect_meshes(&mut self) {
        let mut index = 0;
        while index < self.pending.len() {
            if !self.pending[index].2.is_finished() {
                index += 1;
                continue;
            }
            let (planet, revision, worker) = self.pending.remove(index);
            let mut mesh = worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            // Concurrent reloads may finish out of order; never replace a newer snapshot.
            if self
                .meshes
                .get(&planet)
                .is_none_or(|current| current.revision < revision)
            {
                if let Some(old) = self.meshes.remove(&planet) {
                    mesh.clouds = old.clouds;
                    mesh.grid = old.grid;
                    mesh.auxiliary_revision = old.auxiliary_revision;
                }
                self.meshes.insert(planet, mesh);
            }
        }
    }
    pub fn pending_meshes(&self) -> usize {
        self.pending.len()
    }
    pub fn scene(
        &mut self,
        params: &mut PlanetParams,
        planets: &[Planet],
        seconds: f32,
        global_time: f32,
        viewport: [u32; 2],
        atmosphere: bool,
    ) -> PlanetScene {
        self.collect_meshes();
        let planet = &planets[params.planet as usize];
        let screen = viewport;
        let viewport = [
            if params.view_w <= 0 {
                viewport[0]
            } else {
                params.view_w as u32
            },
            if params.view_h <= 0 {
                viewport[1]
            } else {
                params.view_h as u32
            },
        ];
        let radius = planet.radius + planet.cam_radius;
        params
            .cam_pos
            .set_length(radius * CAM_LENGTH + (params.zoom - 1.0) * radius * 2.0);
        let mut position = params
            .other_cam_pos
            .map(|mut p| *p.lerp(planet.position, params.other_cam_alpha))
            .unwrap_or(planet.position);
        position.add(params.cam_pos);
        let camera = Camera3D::look_at(
            position,
            planet.position,
            viewport,
            60.0,
            1.0,
            150.0,
            self.camera_direction,
        );
        self.camera_direction = camera.direction;
        params.cam_up = camera.up;
        params.cam_dir = camera.direction;
        let mut scene = PlanetScene {
            camera,
            draw_skybox: params.draw_skybox,
            draws: Vec::new(),
            overlays: Vec::new(),
            projections: Vec::new(),
            grid_mouse: self.grid_mouse,
            seconds,
            global_time,
            screen,
        };
        self.surface(
            planet.solar_system,
            planets,
            params,
            global_time,
            &mut scene,
        );
        self.transparent(
            planet.solar_system,
            planets,
            params,
            seconds,
            global_time,
            atmosphere,
            &mut scene,
        );
        scene
    }
    pub fn update_mouse(&mut self, scene: &mut PlanetScene, planet: &Planet, x: f32, y: f32) {
        if scene
            .draws
            .iter()
            .any(|draw| matches!(draw.geometry, PlanetGeometry::Grid))
        {
            scene.set_mouse(planet, x, y);
            self.grid_mouse = scene.grid_mouse;
        }
    }
    pub fn pick_sector(scene: &PlanetScene, planet: &Planet, x: f32, y: f32) -> Option<SectorId> {
        let radius = OUTLINE_RAD * planet.radius;
        let mut hit = scene
            .camera
            .mouse_ray(x, y)
            .intersect_sphere(planet.position, radius)?;
        hit.sub(planet.position)
            .rotate(Vec3::Y, planet.rotation(scene.seconds));
        let distance = |sector: &Sector| sector.tile.v.cpy().set_length(radius).dst2(hit);
        planet
            .sectors
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .map(|s| s.key)
    }
    fn surface(
        &self,
        id: ContentId,
        planets: &[Planet],
        params: &PlanetParams,
        global_time: f32,
        scene: &mut PlanetScene,
    ) {
        let planet = &planets[id as usize];
        if !planet.visible {
            return;
        }
        if scene
            .camera
            .contains_sphere(planet.position, planet.clip_radius)
        {
            let meshes = &self.meshes[&id];
            for (index, mesh) in meshes.surface.iter().enumerate() {
                Self::draw_mesh(
                    planet,
                    planets,
                    params,
                    global_time,
                    PlanetGeometry::Surface(index),
                    mesh,
                    scene,
                );
            }
        }
        for &child in &planet.children {
            self.surface(child, planets, params, global_time, scene);
        }
    }
    fn transparent(
        &self,
        id: ContentId,
        planets: &[Planet],
        params: &PlanetParams,
        seconds: f32,
        global_time: f32,
        atmosphere: bool,
        scene: &mut PlanetScene,
    ) {
        let planet = &planets[id as usize];
        if !planet.visible {
            return;
        }
        let meshes = &self.meshes[&id];
        for (index, cloud) in meshes.clouds.iter().enumerate() {
            Self::draw_mesh(
                planet,
                planets,
                params,
                global_time,
                PlanetGeometry::Cloud(index),
                cloud,
                scene,
            );
        }
        if planet.has_grid() && id == params.planet && params.draw_ui && params.ui_alpha > 0.02 {
            scene.draws.push(Self::draw(
                planet,
                planets,
                seconds,
                0.0,
                PlanetGeometry::Grid,
                PlanetMaterial::Grid,
            ));
        }
        if scene
            .camera
            .contains_sphere(planet.position, planet.clip_radius)
            && planet.parent.is_some()
            && planet.has_atmosphere
            && (params.always_draw_atmosphere || atmosphere)
        {
            let mut draw = Self::draw(
                planet,
                planets,
                seconds,
                0.0,
                PlanetGeometry::Atmosphere,
                PlanetMaterial::Unlit,
            );
            draw.light = planet.get_light_normal(planets[planet.solar_system as usize].position);
            draw.ambient = planet.atmosphere_color;
            scene.draws.push(draw);
        }
        for &child in &planet.children {
            self.transparent(
                child,
                planets,
                params,
                seconds,
                global_time,
                atmosphere,
                scene,
            );
        }
        if params.draw_ui && params.ui_alpha > 0.02 && planet.draw_orbit {
            if let Some(parent) = planet.parent {
                let count = (planet.orbit_radius * 10.0) as i32;
                let center = planets[parent as usize].position;
                let mut mesh = MeshData::new(MeshPrimitive::LineLoop);
                Angles::circle_vectors(count, planet.orbit_radius, 0.0, |x, z| {
                    mesh.vertices.push(MeshVertex::colored(
                        Vec3::new(center.x + x, center.y, center.z + z),
                        Color {
                            a: params.ui_alpha,
                            ..Pal::GRAY
                        },
                    ));
                });
                let mut draw = Self::draw(
                    planet,
                    planets,
                    seconds,
                    0.0,
                    PlanetGeometry::Orbit(mesh),
                    PlanetMaterial::Unlit,
                );
                draw.transform = super::camera::IDENTITY;
                scene.draws.push(draw);
            }
        }
    }
    fn draw_mesh(
        planet: &Planet,
        planets: &[Planet],
        params: &PlanetParams,
        global_time: f32,
        geometry: PlanetGeometry,
        mesh: &PlanetMeshPart,
        scene: &mut PlanetScene,
    ) {
        let sky = mesh.material == PlanetMaterial::Cloud;
        let selected_sky = sky && planet.id == params.planet;
        if selected_sky && Mathf::zero_tolerance(1.0 - params.ui_alpha, 0.01) {
            return;
        }
        let mut draw = Self::draw(
            planet,
            planets,
            scene.seconds,
            global_time * mesh.speed / 40.0,
            geometry,
            mesh.material,
        );
        if selected_sky {
            draw.alpha = 1.0 - params.ui_alpha;
        }
        if !sky {
            draw.transform = multiply(&draw.transform, &mesh.transform);
        }
        scene.draws.push(draw);
    }
    fn draw(
        planet: &Planet,
        planets: &[Planet],
        seconds: f32,
        relative: f32,
        geometry: PlanetGeometry,
        material: PlanetMaterial,
    ) -> PlanetDraw {
        let rotation = planet.rotation(seconds) + relative;
        let solar = &planets[planet.solar_system as usize];
        PlanetDraw {
            planet: planet.id,
            geometry,
            transform: transform(planet.position, rotation),
            rotation,
            light: *solar
                .position
                .cpy()
                .sub(planet.position)
                .rotate(Vec3::Y, rotation)
                .nor(),
            ambient: solar.light_color,
            alpha: 1.0,
            atmosphere: [
                planet.radius + planet.atmosphere_rad_in,
                planet.radius + planet.atmosphere_rad_out,
            ],
            position: planet.position,
            material,
            bloom: planet.bloom,
        }
    }
    pub fn fill(planet: &Planet, sector: &Sector, color: Color, offset: f32) -> MeshData {
        let mut mesh = MeshData::new(MeshPrimitive::Triangles);
        let grid = planet.grid.as_ref().unwrap();
        let corners = &sector.tile.corners;
        let radius = OUTLINE_RAD * planet.radius + offset;
        for i in 0..corners.len() {
            mesh.triangle(
                *grid.corners[corners[i]].v.cpy().set_length(radius),
                *grid.corners[corners[(i + 1) % corners.len()]]
                    .v
                    .cpy()
                    .set_length(radius),
                *sector.tile.v.cpy().set_length(radius),
                color,
            );
        }
        mesh
    }
    pub fn draw_selection(
        planet: &Planet,
        sector: &Sector,
        color: Color,
        stroke: f32,
        length: f32,
    ) -> MeshData {
        let mut mesh = MeshData::new(MeshPrimitive::Triangles);
        let grid = planet.grid.as_ref().unwrap();
        let corners = &sector.tile.corners;
        let radius = (OUTLINE_RAD + length) * planet.radius;
        let center = *sector.tile.v.cpy().scl(radius);
        for i in 0..corners.len() {
            let a = *grid.corners[corners[i]].v.cpy().scl(radius);
            let b = *grid.corners[corners[(i + 1) % corners.len()]]
                .v
                .cpy()
                .scl(radius);
            let inner_a = *a
                .cpy()
                .sub(center)
                .set_length(a.dst(center) - stroke)
                .add(center);
            let inner_b = *b
                .cpy()
                .sub(center)
                .set_length(b.dst(center) - stroke)
                .add(center);
            mesh.quad(a, b, inner_b, inner_a, color);
        }
        mesh
    }
    pub fn draw_special_selection(
        planet: &Planet,
        sector: &Sector,
        color: Color,
        stroke: f32,
        length: f32,
    ) -> MeshData {
        let mut mesh = Self::draw_selection(planet, sector, color, stroke, length);
        let radius = (OUTLINE_RAD + length) * planet.radius;
        let center = *sector.tile.v.cpy().scl(radius);
        let grid = planet.grid.as_ref().unwrap();
        let corners = &sector.tile.corners;
        for i in (0..corners.len()).step_by(2) {
            let a = *grid.corners[corners[i]].v.cpy().scl(radius);
            let b = *grid.corners[corners[(i + 1) % corners.len()]]
                .v
                .cpy()
                .scl(radius);
            let a = *a
                .cpy()
                .sub(center)
                .set_length(a.dst(center) - stroke)
                .add(center);
            let b = *b
                .cpy()
                .sub(center)
                .set_length(b.dst(center) - stroke)
                .add(center);
            let left = *a.cpy().lerp(b, 0.1);
            let right = *a.cpy().lerp(b, 0.9);
            let inner_left = *left
                .cpy()
                .sub(center)
                .set_length(left.dst(center) - stroke)
                .add(center);
            let inner_right = *right
                .cpy()
                .sub(center)
                .set_length(right.dst(center) - stroke)
                .add(center);
            mesh.quad(left, right, inner_right, inner_left, color);
        }
        mesh
    }
    pub fn set_plane(planet: &Planet, sector: &Sector, seconds: f32) -> SectorPlane {
        let rotation = -planet.rotation(seconds);
        let origin = *sector
            .tile
            .v
            .cpy()
            .set_length((OUTLINE_RAD + 0.01) * planet.radius)
            .rotate(Vec3::Y, rotation)
            .add(planet.position);
        let up = *sector
            .plane
            .project(*sector.tile.v.cpy().add(Vec3::Y))
            .sub_scaled(sector.tile.v, planet.radius)
            .rotate(Vec3::Y, rotation)
            .nor();
        let right = *up
            .cpy()
            .rotate(Vec3::Y, -rotation)
            .add(sector.tile.v)
            .rotate(sector.tile.v, 90.0)
            .sub(sector.tile.v)
            .rotate(Vec3::Y, rotation)
            .nor();
        SectorPlane {
            origin,
            up,
            right,
            scaling: 1.0 / 150.0,
        }
    }
    pub fn draw_borders(
        planet: &Planet,
        sector: &Sector,
        mut color: Color,
        alpha: f32,
        global_time: f32,
    ) -> MeshData {
        color.a = (color.a + 0.3 + Mathf::absin(global_time, 5.0, 0.3)) * alpha;
        let mut mesh = MeshData::new(MeshPrimitive::Triangles);
        let grid = planet.grid.as_ref().unwrap();
        let corners = &sector.tile.corners;
        for i in 0..corners.len() {
            let a = grid.corners[corners[i]].v;
            let b = grid.corners[corners[(i + 1) % corners.len()]].v;
            let upper = OUTLINE_RAD * planet.radius + 0.001;
            let a1 = *a.cpy().set_length(upper);
            let b1 = *b.cpy().set_length(upper);
            let a2 = *a.cpy().set_length(planet.radius);
            let b2 = *b.cpy().set_length(planet.radius);
            mesh.triangle(a1, b1, a2, color);
            mesh.triangle(a1, a2, b1, color);
            mesh.triangle(b1, b2, a2, color);
            mesh.triangle(b1, a2, b2, color);
        }
        mesh
    }
    pub fn draw_arc(
        planet: &Planet,
        a: Vec3,
        b: Vec3,
        from: Color,
        to: Color,
        length: f32,
        time_scale: f32,
        point_count: usize,
        global_time: f32,
        stroke: Option<f32>,
    ) -> MeshData {
        let dot = 1.0 - (a.cpy().nor().dot(*b.cpy().nor()) + 1.0) / 2.0;
        let center = *b
            .cpy()
            .add(a)
            .scl(0.5)
            .set_length(planet.radius * (1.0 + length) + dot * 1.35);
        let start = *b.cpy().set_length(OUTLINE_RAD * planet.radius);
        let end = *a.cpy().set_length(OUTLINE_RAD * planet.radius);
        let normal = *start.cpy().sub(center).crs(*center.cpy().sub(end)).nor();
        let mut mesh = MeshData::new(if stroke.is_some() {
            MeshPrimitive::TriangleStrip
        } else {
            MeshPrimitive::LineStrip
        });
        for i in 0..=point_count {
            let t = i as f32 / point_count as f32;
            let q = 1.0 - t;
            let p = *start
                .cpy()
                .scl(q * q)
                .add_scaled(center, 2.0 * q * t)
                .add_scaled(end, t * t);
            let color = *from.cpy().lerp(to, (t + global_time / time_scale) % 1.0);
            if let Some(stroke) = stroke {
                mesh.vertices.push(MeshVertex::colored(
                    *p.cpy().add_scaled(normal, stroke),
                    color,
                ));
                mesh.vertices.push(MeshVertex::colored(
                    *p.cpy().add_scaled(normal, -stroke),
                    color,
                ));
            } else {
                mesh.vertices.push(MeshVertex::colored(p, color));
            }
        }
        mesh
    }
}
