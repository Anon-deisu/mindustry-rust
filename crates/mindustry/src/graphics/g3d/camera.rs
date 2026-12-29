// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: core/src/mindustry/type/Planet.java
// Source: Arc/extensions/g3d/src/arc/graphics/g3d/Camera3D.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Mat3D.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Quat.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Frustum.java
// Source: Arc/extensions/g3d/src/arc/math/geom/Intersector3D.java
use crate::arc::math::{Mathf, Vec3, geom::Plane};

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
/// Mat3D.rotate uses a normalized quaternion. Vec3.rotate, used separately
/// for looking up sector coordinates, uses Arc's degree lookup table.
pub fn axis_rotation(axis: Vec3, degrees: f32) -> Matrix4 {
    let length = axis.len();
    if degrees == 0.0 || length == 0.0 {
        return IDENTITY;
    }
    let radians = degrees * Mathf::DEG_RAD;
    let angle = if radians < 0.0 {
        Mathf::PI2 - (-radians % Mathf::PI2)
    } else {
        radians % Mathf::PI2
    };
    let (sin, cos) = ((angle / 2.0) as f64).sin_cos();
    let mut q = *axis.cpy().scl(1.0 / length).scl(sin as f32);
    let mut w = cos as f32;
    let len = q.len2() + w * w;
    if len != 0.0 && !Mathf::equal(len, 1.0) {
        let len = len.sqrt();
        q.x /= len;
        q.y /= len;
        q.z /= len;
        w /= len;
    }
    let Vec3 { x, y, z } = q;
    [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y + z * w),
        2.0 * (x * z - y * w),
        0.0,
        2.0 * (x * y - z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + x * w),
        0.0,
        2.0 * (x * z + y * w),
        2.0 * (y * z - x * w),
        1.0 - 2.0 * (x * x + y * y),
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}
pub fn transform(position: Vec3, rotation: f32) -> Matrix4 {
    let mut matrix = axis_rotation(Vec3::Y, rotation);
    matrix[12] = position.x;
    matrix[13] = position.y;
    matrix[14] = position.z;
    matrix
}
pub fn transform_point(matrix: &Matrix4, point: Vec3) -> Vec3 {
    Vec3::new(
        matrix[0] * point.x + matrix[4] * point.y + matrix[8] * point.z + matrix[12],
        matrix[1] * point.x + matrix[5] * point.y + matrix[9] * point.z + matrix[13],
        matrix[2] * point.x + matrix[6] * point.y + matrix[10] * point.z + matrix[14],
    )
}

fn project_point(m: &Matrix4, point: Vec3) -> Vec3 {
    let inv_w = 1.0 / (m[3] * point.x + m[7] * point.y + m[11] * point.z + m[15]);
    *transform_point(m, point).scl(inv_w)
}

fn inverse(matrix: &Matrix4) -> Matrix4 {
    // Keep Mat3D.inv's order of operations. The same inverse determines both
    // the frustum and the picked ray at the boundary of two sectors.
    let [a, e, i, m, b, f, j, n, c, g, k, o, d, h, l, p] = *matrix;
    let determinant = m * j * g * d - i * n * g * d - m * f * k * d + e * n * k * d + i * f * o * d
        - e * j * o * d
        - m * j * c * h
        + i * n * c * h
        + m * b * k * h
        - a * n * k * h
        - i * b * o * h
        + a * j * o * h
        + m * f * c * l
        - e * n * c * l
        - m * b * g * l
        + a * n * g * l
        + e * b * o * l
        - a * f * o * l
        - i * f * c * p
        + e * j * c * p
        + i * b * g * p
        - a * j * g * p
        - e * b * k * p
        + a * f * k * p;
    assert!(determinant != 0.0, "non-invertible matrix");
    let inv_det = 1.0 / determinant;
    let remaining: [[usize; 3]; 4] = [[1, 2, 3], [0, 2, 3], [0, 1, 3], [0, 1, 2]];
    std::array::from_fn(|index| {
        let row = index % 4;
        let col = index / 4;
        let [r0, r1, r2] = remaining[col];
        let [c0, c1, c2] = remaining[row].map(|c| c * 4);
        let [a, b, c] = [matrix[c0 + r0], matrix[c1 + r0], matrix[c2 + r0]];
        let [d, e, f] = [matrix[c0 + r1], matrix[c1 + r1], matrix[c2 + r1]];
        let [g, h, i] = [matrix[c0 + r2], matrix[c1 + r2], matrix[c2 + r2]];
        let minor = if (row + col) % 2 == 0 {
            b * f * g - c * e * g + c * d * h - a * f * h - b * d * i + a * e * i
        } else {
            c * e * g - b * f * g - c * d * h + a * f * h + b * d * i - a * e * i
        };
        minor * inv_det
    })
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
        let distance2 = center.dst2(*self.origin.cpy().add_scaled(self.direction, length));
        let radius2 = radius * radius;
        if distance2 > radius2 {
            return None;
        }
        Some(
            *self
                .direction
                .cpy()
                .scl(length - (radius2 - distance2).sqrt())
                .add(self.origin),
        )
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
    pub frustum: [Plane; 6],
    pub skybox: Matrix4,
}
impl Camera3D {
    pub fn new(position: Vec3, target: Vec3, viewport: [u32; 2]) -> Self {
        Self::with_projection(position, target, viewport, 60.0, 1.0, 150.0)
    }
    /// Explicit source Camera3D projection; startup uses its original 1/100 planes.
    pub fn with_projection(
        position: Vec3,
        target: Vec3,
        viewport: [u32; 2],
        fov: f32,
        near: f32,
        far: f32,
    ) -> Self {
        Self::look_at(
            position,
            target,
            viewport,
            fov,
            near,
            far,
            Vec3::new(0.0, 0.0, -1.0),
        )
    }
    pub(super) fn look_at(
        position: Vec3,
        target: Vec3,
        viewport: [u32; 2],
        fov: f32,
        near: f32,
        far: f32,
        previous_direction: Vec3,
    ) -> Self {
        let mut direction = *target.cpy().sub(position).nor();
        let mut up = Vec3::Y;
        if direction.is_zero() {
            direction = previous_direction;
        } else {
            let dot = direction.dot(up);
            if (dot - 1.0).abs() < 0.000000001 {
                up = *previous_direction.cpy().scl(-1.0);
            } else if (dot + 1.0).abs() < 0.000000001 {
                up = previous_direction;
            }
            up = *direction.cpy().crs(up).crs(direction).nor();
        }
        let f = (1.0 / ((fov as f64).to_radians() / 2.0).tan()) as f32;
        let (n, z) = (near.abs(), far.abs());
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
        // Camera3D.update reconstructs the view from position + direction.
        // The skybox has its own view, with the camera at the origin.
        let view_at = |position: Vec3| {
            let forward = *position.cpy().add(direction).sub(position).nor();
            let right = *forward.cpy().crs(up).nor();
            let vertical = *right.cpy().crs(forward).nor();
            let view = [
                right.x,
                vertical.x,
                -forward.x,
                0.,
                right.y,
                vertical.y,
                -forward.y,
                0.,
                right.z,
                vertical.z,
                -forward.z,
                0.,
                -right.dot(position),
                -vertical.dot(position),
                forward.dot(position),
                1.,
            ];
            (multiply(&projection, &view), right)
        };
        let (combined, right) = view_at(position);
        let (skybox, _) = view_at(Vec3::ZERO);
        let inverse_projection_view = inverse(&combined);
        let points = [
            Vec3::new(-1., -1., -1.),
            Vec3::new(1., -1., -1.),
            Vec3::new(1., 1., -1.),
            Vec3::new(-1., 1., -1.),
            Vec3::new(-1., -1., 1.),
            Vec3::new(1., -1., 1.),
            Vec3::new(1., 1., 1.),
            Vec3::new(-1., 1., 1.),
        ]
        .map(|point| project_point(&inverse_projection_view, point));
        let frustum = [
            [1, 0, 2],
            [4, 5, 7],
            [0, 4, 3],
            [5, 1, 6],
            [2, 3, 6],
            [4, 0, 1],
        ]
        .map(|[a, b, c]| Plane::from_points(points[a], points[b], points[c]));
        Self {
            position,
            direction,
            right,
            up,
            fov,
            near,
            far,
            viewport,
            combined,
            inverse_projection_view,
            frustum,
            skybox,
        }
    }
    /// Screen coordinates, origin at the lower left, depth in [0, 1].
    pub fn project(&self, point: Vec3) -> [f32; 3] {
        let v = project_point(&self.combined, point);
        [
            (v.x + 1.0) * self.viewport[0] as f32 * 0.5,
            (v.y + 1.0) * self.viewport[1] as f32 * 0.5,
            (v.z + 1.0) * 0.5,
        ]
    }
    pub fn unproject(&self, x: f32, y: f32, depth: f32) -> Vec3 {
        let point = Vec3::new(
            2.0 * x / self.viewport[0] as f32 - 1.0,
            2.0 * y / self.viewport[1] as f32 - 1.0,
            2.0 * depth - 1.0,
        );
        project_point(&self.inverse_projection_view, point)
    }
    pub fn mouse_ray(&self, x: f32, y: f32) -> Ray3 {
        let origin = self.unproject(x, y, 0.0);
        Ray3 {
            origin,
            direction: *self.unproject(x, y, 1.0).sub(origin).nor(),
        }
    }
    pub fn contains_sphere(&self, center: Vec3, radius: f32) -> bool {
        !self
            .frustum
            .iter()
            .any(|plane| plane.normal.dot(center) < -radius - plane.d)
    }
}
