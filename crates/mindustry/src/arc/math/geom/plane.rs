// Source: Arc/extensions/g3d/src/arc/math/geom/Plane.java
// Original authors: badlogicgames@gmail.com; PlaneSide: mzechner.
use super::Vec3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub d: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PlaneSide {
    OnPlane = 0,
    Back = 1,
    Front = 2,
}

impl Plane {
    /// The constructor normalizes the supplied normal, but does not rescale d.
    pub fn new(mut normal: Vec3, d: f32) -> Self {
        normal.nor();
        Self { normal, d }
    }
    pub fn from_normal_point(mut normal: Vec3, point: Vec3) -> Self {
        normal.nor();
        Self {
            normal,
            d: -normal.dot(point),
        }
    }
    pub fn from_points(point1: Vec3, point2: Vec3, point3: Vec3) -> Self {
        let mut plane = Self::default();
        plane.set_from_points(point1, point2, point3);
        plane
    }
    pub fn set_from_points(&mut self, point1: Vec3, point2: Vec3, point3: Vec3) -> &mut Self {
        self.normal
            .set_vec(point1)
            .sub(point2)
            .crs(Vec3::new(
                point2.x - point3.x,
                point2.y - point3.y,
                point2.z - point3.z,
            ))
            .nor();
        self.d = -point1.dot(self.normal);
        self
    }
    /// Like Plane.set(nx,ny,nz,d), this setter leaves the normal length unchanged.
    pub fn set_components(&mut self, nx: f32, ny: f32, nz: f32, d: f32) -> &mut Self {
        self.normal.set(nx, ny, nz);
        self.d = d;
        self
    }
    pub fn project(&self, mut vector: Vec3) -> Vec3 {
        self.project_mut(&mut vector);
        vector
    }
    pub fn project_mut<'a>(&self, vector: &'a mut Vec3) -> &'a mut Vec3 {
        let npd = self.normal.dot(*vector) + self.d;
        vector.sub_xyz(
            npd * self.normal.x,
            npd * self.normal.y,
            npd * self.normal.z,
        )
    }
    pub fn distance(&self, point: Vec3) -> f32 {
        self.normal.dot(point) + self.d
    }
    pub fn test_point(&self, point: Vec3) -> PlaneSide {
        let distance = self.distance(point);
        if distance == 0.0 {
            PlaneSide::OnPlane
        } else if distance < 0.0 {
            PlaneSide::Back
        } else {
            PlaneSide::Front
        }
    }
    pub fn test_point_xyz(&self, x: f32, y: f32, z: f32) -> PlaneSide {
        self.test_point(Vec3::new(x, y, z))
    }
    pub fn is_front_facing(&self, direction: Vec3) -> bool {
        self.normal.dot(direction) <= 0.0
    }
    pub fn get_normal(&self) -> &Vec3 {
        &self.normal
    }
    pub fn get_normal_mut(&mut self) -> &mut Vec3 {
        &mut self.normal
    }
    pub fn get_d(&self) -> f32 {
        self.d
    }
    pub fn set_point_normal(&mut self, point: Vec3, normal: Vec3) -> &mut Self {
        self.normal = normal;
        self.d = -point.dot(normal);
        self
    }
    pub fn set_point_normal_xyz(
        &mut self,
        px: f32,
        py: f32,
        pz: f32,
        nx: f32,
        ny: f32,
        nz: f32,
    ) -> &mut Self {
        self.normal.set(nx, ny, nz);
        self.d = -(px * nx + py * ny + pz * nz);
        self
    }
    pub fn set(&mut self, plane: Self) -> &mut Self {
        self.normal = plane.normal;
        self.d = plane.d;
        self
    }
}
impl std::fmt::Display for Plane {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}, {}", self.normal, self.d)
    }
}
