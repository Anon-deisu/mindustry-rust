// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: core/src/mindustry/type/Planet.java
// Source: Arc/extensions/g3d/src/arc/graphics/g3d/Camera3D.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Mat3D.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Intersector3D.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Frustum.java
use crate::arc::math::{Vec3, geom::Plane};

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

// Arc Mat3D.inv: preserve the original determinant/cofactor evaluation order.
fn inverse(val: &Matrix4) -> Matrix4 {
    let determinant = val[3] * val[6] * val[9] * val[12] - val[2] * val[7] * val[9] * val[12] - val[3] * val[5]
        * val[10] * val[12] + val[1] * val[7] * val[10] * val[12] + val[2] * val[5] * val[11] * val[12] - val[1]
        * val[6] * val[11] * val[12] - val[3] * val[6] * val[8] * val[13] + val[2] * val[7] * val[8] * val[13]
        + val[3] * val[4] * val[10] * val[13] - val[0] * val[7] * val[10] * val[13] - val[2] * val[4] * val[11]
        * val[13] + val[0] * val[6] * val[11] * val[13] + val[3] * val[5] * val[8] * val[14] - val[1] * val[7]
        * val[8] * val[14] - val[3] * val[4] * val[9] * val[14] + val[0] * val[7] * val[9] * val[14] + val[1]
        * val[4] * val[11] * val[14] - val[0] * val[5] * val[11] * val[14] - val[2] * val[5] * val[8] * val[15]
        + val[1] * val[6] * val[8] * val[15] + val[2] * val[4] * val[9] * val[15] - val[0] * val[6] * val[9]
        * val[15] - val[1] * val[4] * val[10] * val[15] + val[0] * val[5] * val[10] * val[15];
    assert!(determinant != 0.0, "non-invertible matrix");
    let inverse_determinant = 1.0 / determinant;
    let mut out = [0.0; 16];
    out[0] = val[9] * val[14] * val[7] - val[13] * val[10] * val[7] + val[13] * val[6] * val[11] - val[5]
        * val[14] * val[11] - val[9] * val[6] * val[15] + val[5] * val[10] * val[15];
    out[4] = val[12] * val[10] * val[7] - val[8] * val[14] * val[7] - val[12] * val[6] * val[11] + val[4]
        * val[14] * val[11] + val[8] * val[6] * val[15] - val[4] * val[10] * val[15];
    out[8] = val[8] * val[13] * val[7] - val[12] * val[9] * val[7] + val[12] * val[5] * val[11] - val[4]
        * val[13] * val[11] - val[8] * val[5] * val[15] + val[4] * val[9] * val[15];
    out[12] = val[12] * val[9] * val[6] - val[8] * val[13] * val[6] - val[12] * val[5] * val[10] + val[4]
        * val[13] * val[10] + val[8] * val[5] * val[14] - val[4] * val[9] * val[14];
    out[1] = val[13] * val[10] * val[3] - val[9] * val[14] * val[3] - val[13] * val[2] * val[11] + val[1]
        * val[14] * val[11] + val[9] * val[2] * val[15] - val[1] * val[10] * val[15];
    out[5] = val[8] * val[14] * val[3] - val[12] * val[10] * val[3] + val[12] * val[2] * val[11] - val[0]
        * val[14] * val[11] - val[8] * val[2] * val[15] + val[0] * val[10] * val[15];
    out[9] = val[12] * val[9] * val[3] - val[8] * val[13] * val[3] - val[12] * val[1] * val[11] + val[0]
        * val[13] * val[11] + val[8] * val[1] * val[15] - val[0] * val[9] * val[15];
    out[13] = val[8] * val[13] * val[2] - val[12] * val[9] * val[2] + val[12] * val[1] * val[10] - val[0]
        * val[13] * val[10] - val[8] * val[1] * val[14] + val[0] * val[9] * val[14];
    out[2] = val[5] * val[14] * val[3] - val[13] * val[6] * val[3] + val[13] * val[2] * val[7] - val[1]
        * val[14] * val[7] - val[5] * val[2] * val[15] + val[1] * val[6] * val[15];
    out[6] = val[12] * val[6] * val[3] - val[4] * val[14] * val[3] - val[12] * val[2] * val[7] + val[0]
        * val[14] * val[7] + val[4] * val[2] * val[15] - val[0] * val[6] * val[15];
    out[10] = val[4] * val[13] * val[3] - val[12] * val[5] * val[3] + val[12] * val[1] * val[7] - val[0]
        * val[13] * val[7] - val[4] * val[1] * val[15] + val[0] * val[5] * val[15];
    out[14] = val[12] * val[5] * val[2] - val[4] * val[13] * val[2] - val[12] * val[1] * val[6] + val[0]
        * val[13] * val[6] + val[4] * val[1] * val[14] - val[0] * val[5] * val[14];
    out[3] = val[9] * val[6] * val[3] - val[5] * val[10] * val[3] - val[9] * val[2] * val[7] + val[1]
        * val[10] * val[7] + val[5] * val[2] * val[11] - val[1] * val[6] * val[11];
    out[7] = val[4] * val[10] * val[3] - val[8] * val[6] * val[3] + val[8] * val[2] * val[7] - val[0]
        * val[10] * val[7] - val[4] * val[2] * val[11] + val[0] * val[6] * val[11];
    out[11] = val[8] * val[5] * val[3] - val[4] * val[9] * val[3] - val[8] * val[1] * val[7] + val[0]
        * val[9] * val[7] + val[4] * val[1] * val[11] - val[0] * val[5] * val[11];
    out[15] = val[4] * val[9] * val[2] - val[8] * val[5] * val[2] + val[8] * val[1] * val[6] - val[0]
        * val[9] * val[6] - val[4] * val[1] * val[10] + val[0] * val[5] * val[10];
    out.map(|value| value * inverse_determinant)
}

fn project_point(matrix: &Matrix4, point: Vec3) -> Vec3 {
    let inverse_w = 1.0
        / (point.x * matrix[3] + point.y * matrix[7] + point.z * matrix[11] + matrix[15]);
    Vec3::new(
        (point.x * matrix[0] + point.y * matrix[4] + point.z * matrix[8] + matrix[12]) * inverse_w,
        (point.x * matrix[1] + point.y * matrix[5] + point.z * matrix[9] + matrix[13]) * inverse_w,
        (point.x * matrix[2] + point.y * matrix[6] + point.z * matrix[10] + matrix[14]) * inverse_w,
    )
}

#[derive(Clone, Copy, Debug)]
pub struct Ray3 {
    pub origin: Vec3,
    pub direction: Vec3,
}
impl Ray3 {
    pub fn intersect_sphere(&self, center: Vec3, radius: f32) -> Option<Vec3> {
        let length = self.direction.dot(*center.cpy().sub(self.origin));
        if length < 0.0 {
            return None;
        }
        let distance_squared = center.dst2(*self.origin.cpy().add_scaled(self.direction, length));
        let radius_squared = radius * radius;
        if distance_squared > radius_squared {
            return None;
        }
        Some(*self.direction.cpy()
            .scl(length - ((radius_squared - distance_squared) as f64).sqrt() as f32)
            .add(self.origin))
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
    pub inverse_projection_view: Matrix4,
    pub skybox: Matrix4,
    /// Original near, far, left, right, top and bottom clipping planes.
    pub frustum_planes: [Plane; 6],
    /// Original near/far clip rectangles, counterclockwise from bottom-left.
    pub frustum_points: [Vec3; 8],
}
impl Camera3D {
    pub fn new(position: Vec3, target: Vec3, viewport: [u32; 2]) -> Self {
        Self::new_with_direction(position, target, viewport, Vec3::new(0.0, 0.0, -1.0))
    }
    pub(super) fn new_with_direction(
        position: Vec3,
        target: Vec3,
        viewport: [u32; 2],
        previous_direction: Vec3,
    ) -> Self {
        Self::with_direction(position, target, viewport, 60.0, 1.0, 150.0, previous_direction)
    }
    /// Explicit source Camera3D projection; startup uses its original 1/100 planes.
    pub fn with_projection(position: Vec3, target: Vec3, viewport: [u32; 2], fov: f32, near: f32, far: f32) -> Self {
        Self::with_direction(position, target, viewport, fov, near, far, Vec3::new(0.0, 0.0, -1.0))
    }
    fn with_direction(
        position: Vec3,
        target: Vec3,
        viewport: [u32; 2],
        fov: f32,
        near: f32,
        far: f32,
        previous_direction: Vec3,
    ) -> Self {
        let target_direction = *target.cpy().sub(position).nor();
        let mut direction = previous_direction;
        let mut up = Vec3::Y;
        if !target_direction.is_zero() {
            let dot = target_direction.dot(up);
            if (dot - 1.0).abs() < 0.000000001 {
                up = *direction.cpy().scl(-1.0);
            } else if (dot + 1.0).abs() < 0.000000001 {
                up = direction;
            }
            direction = target_direction;
            up = *direction.cpy().crs(up).crs(direction).nor();
        }
        let right = *direction.cpy().crs(up).nor();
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
            inverse_projection_view: IDENTITY,
            skybox: IDENTITY,
            frustum_planes: [Plane::default(); 6],
            frustum_points: [Vec3::ZERO; 8],
        };
        camera.update();
        camera
    }
    /// Arc Camera3D.update reads the camera's current position/direction/up.
    pub fn update(&mut self) {
        let view_direction = *self.position.cpy().add(self.direction).sub(self.position).nor();
        self.right = *view_direction.cpy().crs(self.up).nor();
        let view_up = *self.right.cpy().crs(view_direction).nor();
        let f = (1.0 / ((self.fov as f64 * (std::f64::consts::PI / 180.0)) / 2.0).tan()) as f32;
        let (n, z) = (self.near.abs(), self.far.abs());
        let projection = [
            f / (self.viewport[0] as f32 / self.viewport[1] as f32),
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
            (2.0 * z * n) / (n - z),
            0.,
        ];
        let mut view = [
            self.right.x,
            view_up.x,
            -view_direction.x,
            0.,
            self.right.y,
            view_up.y,
            -view_direction.y,
            0.,
            self.right.z,
            view_up.z,
            -view_direction.z,
            0.,
            0.,
            0.,
            0.,
            1.,
        ];
        self.skybox = multiply(&projection, &view);
        view[12] = -self.right.dot(self.position);
        view[13] = -view_up.dot(self.position);
        view[14] = view_direction.dot(self.position);
        self.combined = multiply(&projection, &view);
        self.inverse_projection_view = inverse(&self.combined);
        let clip_points = [
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(1.0, 1.0, -1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
        ];
        for (point, clip) in self.frustum_points.iter_mut().zip(clip_points) {
            *point = project_point(&self.inverse_projection_view, clip);
        }
        for (plane, [a, b, c]) in self.frustum_planes.iter_mut().zip([
            [1, 0, 2],
            [4, 5, 7],
            [0, 4, 3],
            [5, 1, 6],
            [2, 3, 6],
            [4, 0, 1],
        ]) {
            plane.set_from_points(
                self.frustum_points[a],
                self.frustum_points[b],
                self.frustum_points[c],
            );
        }
    }
    /// Screen coordinates, origin at the lower left, depth in [0, 1].
    pub fn project(&self, point: Vec3) -> [f32; 3] {
        let point = project_point(&self.combined, point);
        [
            self.viewport[0] as f32 * (point.x + 1.0) / 2.0,
            self.viewport[1] as f32 * (point.y + 1.0) / 2.0,
            (point.z + 1.0) / 2.0,
        ]
    }
    fn unproject(&self, x: f32, y: f32, depth: f32) -> Vec3 {
        project_point(
            &self.inverse_projection_view,
            Vec3::new(
                (2.0 * x) / self.viewport[0] as f32 - 1.0,
                (2.0 * y) / self.viewport[1] as f32 - 1.0,
                2.0 * depth - 1.0,
            ),
        )
    }
    pub fn mouse_ray(&self, x: f32, y: f32) -> Ray3 {
        let origin = self.unproject(x, y, 0.0);
        let mut direction = self.unproject(x, y, 1.0);
        direction.sub(origin).nor();
        Ray3 { origin, direction }
    }
    pub fn contains_sphere(&self, center: Vec3, radius: f32) -> bool {
        for plane in &self.frustum_planes {
            if plane.normal.x * center.x
                + plane.normal.y * center.y
                + plane.normal.z * center.z
                < -radius - plane.d
            {
                return false;
            }
        }
        true
    }
}
