// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: core/src/mindustry/type/Planet.java
use crate::arc::math::Vec3;

pub type Matrix4 = [f32; 16];
pub const IDENTITY: Matrix4 = [
    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
];
pub fn multiply(a: &Matrix4, b: &Matrix4) -> Matrix4 {
    let mut out = [0.; 16];
    for col in 0..4 {
        for row in 0..4 {
            for i in 0..4 {
                out[col * 4 + row] += a[i * 4 + row] * b[col * 4 + i];
            }
        }
    }
    out
}
pub fn transform(position: Vec3, rotation: f32) -> Matrix4 {
    let (s, c) = rotation.to_radians().sin_cos();
    [
        c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., position.x, position.y, position.z, 1.,
    ]
}
pub fn transform_point(matrix: &Matrix4, point: Vec3) -> Vec3 {
    Vec3::new(
        matrix[0] * point.x + matrix[4] * point.y + matrix[8] * point.z + matrix[12],
        matrix[1] * point.x + matrix[5] * point.y + matrix[9] * point.z + matrix[13],
        matrix[2] * point.x + matrix[6] * point.y + matrix[10] * point.z + matrix[14],
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Ray3 {
    pub origin: Vec3,
    pub direction: Vec3,
}
impl Ray3 {
    pub fn intersect_sphere(&self, center: Vec3, radius: f32) -> Option<Vec3> {
        let oc = *self.origin.cpy().sub(center);
        let b = oc.dot(self.direction);
        let c = oc.len2() - radius * radius;
        let discriminant = b * b - c;
        if discriminant < 0.0 {
            return None;
        }
        let t = -b - discriminant.sqrt();
        let t = if t < 0.0 { -b + discriminant.sqrt() } else { t };
        (t >= 0.0).then(|| *self.origin.cpy().add_scaled(self.direction, t))
    }
}

#[derive(Clone, Debug)]
pub struct Camera3D {
    pub position: Vec3,
    pub direction: Vec3,
    pub up: Vec3,
    pub right: Vec3,
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    pub viewport: [u32; 2],
    pub combined: Matrix4,
    pub skybox: Matrix4,
}
impl Camera3D {
    pub fn new(position: Vec3, target: Vec3, viewport: [u32; 2]) -> Self {
        Self::with_projection(position, target, viewport, 60.0, 0.1, 150.0)
    }
    /// Explicit source Camera3D projection; startup uses its original 1/100 planes.
    pub fn with_projection(position: Vec3, target: Vec3, viewport: [u32; 2], fov: f32, near: f32, far: f32) -> Self {
        let direction = *target.cpy().sub(position).nor();
        let right = *direction.cpy().crs(Vec3::Y).nor();
        let up = *right.cpy().crs(direction).nor();
        let mut camera = Self {
            position,
            direction,
            right,
            up,
            fov,
            near,
            far,
            viewport,
            combined: IDENTITY,
            skybox: IDENTITY,
        };
        let f = 1.0 / (camera.fov.to_radians() / 2.0).tan();
        let (n, z) = (camera.near, camera.far);
        let projection = [
            f / (viewport[0] as f32 / viewport[1] as f32),
            0.,
            0.,
            0.,
            0.,
            f,
            0.,
            0.,
            0.,
            0.,
            (z + n) / (n - z),
            -1.,
            0.,
            0.,
            2.0 * z * n / (n - z),
            0.,
        ];
        let mut view = [
            right.x,
            up.x,
            -direction.x,
            0.,
            right.y,
            up.y,
            -direction.y,
            0.,
            right.z,
            up.z,
            -direction.z,
            0.,
            0.,
            0.,
            0.,
            1.,
        ];
        camera.skybox = multiply(&projection, &view);
        view[12] = -right.dot(position);
        view[13] = -up.dot(position);
        view[14] = direction.dot(position);
        camera.combined = multiply(&projection, &view);
        camera
    }
    /// Screen coordinates, origin at the lower left, depth in [0, 1].
    pub fn project(&self, point: Vec3) -> [f32; 3] {
        let v = transform_point(&self.combined, point);
        let m = &self.combined;
        let w = m[3] * point.x + m[7] * point.y + m[11] * point.z + m[15];
        [
            (v.x / w + 1.0) * self.viewport[0] as f32 * 0.5,
            (v.y / w + 1.0) * self.viewport[1] as f32 * 0.5,
            (v.z / w + 1.0) * 0.5,
        ]
    }
    pub fn mouse_ray(&self, x: f32, y: f32) -> Ray3 {
        let tangent = (self.fov.to_radians() / 2.0).tan();
        let dx = (2.0 * x / self.viewport[0] as f32 - 1.0) * tangent * self.viewport[0] as f32
            / self.viewport[1] as f32;
        let dy = (2.0 * y / self.viewport[1] as f32 - 1.0) * tangent;
        Ray3 {
            origin: self.position,
            direction: *self
                .direction
                .cpy()
                .add_scaled(self.right, dx)
                .add_scaled(self.up, dy)
                .nor(),
        }
    }
    pub fn contains_sphere(&self, center: Vec3, radius: f32) -> bool {
        let v = *center.cpy().sub(self.position);
        let z = v.dot(self.direction);
        let tangent = (self.fov.to_radians() / 2.0).tan();
        let horizontal = tangent * self.viewport[0] as f32 / self.viewport[1] as f32;
        z + radius >= self.near
            && z - radius <= self.far
            && v.dot(self.up).abs() <= z * tangent + radius * (1.0 + tangent * tangent).sqrt()
            && v.dot(self.right).abs()
                <= z * horizontal + radius * (1.0 + horizontal * horizontal).sqrt()
    }
}
