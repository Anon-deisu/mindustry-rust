// Source: Arc/arc-core/src/arc/math/geom/Geometry.java
use super::{Point2, Rect, Vec2};
use crate::arc::math::{Angles, Mathf};

pub struct Geometry;
impl Geometry {
    pub const D4: [Point2; 4] = [
        Point2::new(1, 0),
        Point2::new(0, 1),
        Point2::new(-1, 0),
        Point2::new(0, -1),
    ];
    pub const D4C: [Point2; 5] = [
        Point2::new(1, 0),
        Point2::new(0, 1),
        Point2::new(-1, 0),
        Point2::new(0, -1),
        Point2::new(0, 0),
    ];
    pub const D4X: [i32; 4] = [1, 0, -1, 0];
    pub const D4Y: [i32; 4] = [0, 1, 0, -1];
    pub const D8: [Point2; 8] = [
        Point2::new(1, 0),
        Point2::new(1, 1),
        Point2::new(0, 1),
        Point2::new(-1, 1),
        Point2::new(-1, 0),
        Point2::new(-1, -1),
        Point2::new(0, -1),
        Point2::new(1, -1),
    ];
    pub const D8_EDGE: [Point2; 4] = [
        Point2::new(1, 1),
        Point2::new(-1, 1),
        Point2::new(-1, -1),
        Point2::new(1, -1),
    ];
    pub fn d4(index: i32) -> Point2 {
        Self::D4[Mathf::modulo_int(index, 4) as usize]
    }
    pub fn d4x(index: i32) -> i32 {
        Self::D4X[Mathf::modulo_int(index, 4) as usize]
    }
    pub fn d4y(index: i32) -> i32 {
        Self::D4Y[Mathf::modulo_int(index, 4) as usize]
    }
    pub fn d8(index: i32) -> Point2 {
        Self::D8[Mathf::modulo_int(index, 8) as usize]
    }
    pub fn d8edge(index: i32) -> Point2 {
        Self::D8_EDGE[Mathf::modulo_int(index, 4) as usize]
    }
    pub fn circle(x: i32, y: i32, radius: i32, mut consumer: impl FnMut(i32, i32)) {
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                if Mathf::within(dx as f32, dy as f32, 0.0, 0.0, radius as f32) {
                    consumer(dx.wrapping_add(x), dy.wrapping_add(y));
                }
            }
        }
    }
    pub fn circle_bounded(
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        radius: i32,
        mut consumer: impl FnMut(i32, i32),
    ) {
        for dx in x.wrapping_sub(radius).max(0)..=x.wrapping_add(radius).min(width.wrapping_sub(1))
        {
            for dy in
                y.wrapping_sub(radius).max(0)..=y.wrapping_add(radius).min(height.wrapping_sub(1))
            {
                if Mathf::within(dx as f32, dy as f32, x as f32, y as f32, radius as f32) {
                    consumer(dx, dy);
                }
            }
        }
    }
    pub fn vectors_to_floats(vectors: &[Vec2]) -> Vec<f32> {
        vectors
            .iter()
            .flat_map(|vector| [vector.x, vector.y])
            .collect()
    }
    pub fn find_closest<'a, T: 'a>(
        x: f32,
        y: f32,
        values: impl IntoIterator<Item = &'a T>,
        position: impl Fn(&T) -> Vec2,
        predicate: impl Fn(&T) -> bool,
    ) -> Option<&'a T> {
        let mut closest = None;
        let mut closest_distance = 0.0;
        for value in values {
            if !predicate(value) {
                continue;
            }
            let distance = position(value).dst2_xy(x, y);
            if closest.is_none() || distance < closest_distance {
                closest = Some(value);
                closest_distance = distance;
            }
        }
        closest
    }
    pub fn find_furthest<'a, T: 'a>(
        x: f32,
        y: f32,
        values: impl IntoIterator<Item = &'a T>,
        position: impl Fn(&T) -> Vec2,
        predicate: impl Fn(&T) -> bool,
    ) -> Option<&'a T> {
        let mut furthest = None;
        let mut furthest_distance = 0.0;
        for value in values {
            if !predicate(value) {
                continue;
            }
            let distance = position(value).dst2_xy(x, y);
            if furthest.is_none() || distance > furthest_distance {
                furthest = Some(value);
                furthest_distance = distance;
            }
        }
        furthest
    }
    pub fn pixel_circle(index: f32) -> Vec<Vec2> {
        Self::pixel_circle_with(index, |index, x, y| {
            Mathf::dst(x as f32, y as f32, index, index) < index - 0.5
        })
    }
    pub fn pixel_circle_with(index: f32, checker: impl Fn(f32, i32, i32) -> bool) -> Vec<Vec2> {
        let size = (index * 2.0) as i32;
        let mut points = Vec::new();
        for x in -1..size + 1 {
            for y in -1..size + 1 {
                if (checker(index, x, y)
                    || checker(index, x - 1, y)
                    || checker(index, x, y - 1)
                    || checker(index, x - 1, y - 1))
                    && !(checker(index, x, y)
                        && checker(index, x - 1, y)
                        && checker(index, x, y - 1)
                        && checker(index, x - 1, y - 1))
                {
                    points.push(x + y * (size + 1));
                }
            }
        }
        if size == 3 {
            points.sort_by(|a, b| {
                let a = Angles::angle_between(
                    (a % (size + 1)) as f32,
                    (a / (size + 1)) as f32,
                    index,
                    index,
                );
                let b = Angles::angle_between(
                    (b % (size + 1)) as f32,
                    (b / (size + 1)) as f32,
                    index,
                    index,
                );
                a.total_cmp(&b)
            });
        }
        let mut path = Vec::new();
        let mut current = 0;
        while !points.is_empty() {
            let x = points[current] % (size + 1);
            let y = points[current] / (size + 1);
            path.push(Vec2::new((x - size / 2) as f32, (y - size / 2) as f32));
            points.remove(current);
            for (i, point) in points.iter().enumerate() {
                let x2 = point % (size + 1);
                let y2 = point / (size + 1);
                if (x2 - x).abs() <= 1
                    && (y2 - y).abs() <= 1
                    && !((x2 - x).abs() == 1 && (y2 - y).abs() == 1)
                {
                    current = i;
                    break;
                }
            }
        }
        path
    }
    pub fn reg_poly(amount: usize, size: f32) -> Vec<f32> {
        let mut result = vec![0.0; amount * 2];
        let mut vector = Vec2::new(1.0, 1.0);
        vector.set_length(size);
        for i in 0..amount {
            vector.set_angle((360.0 / amount as f32) * i as f32 + 90.0);
            result[i * 2] = vector.x;
            result[i * 2 + 1] = vector.y;
        }
        result
    }
    pub fn iterate_line(
        _start: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        segment: f32,
        mut consumer: impl FnMut(f32, f32),
    ) -> f32 {
        let len = Mathf::dst(x1, y1, x2, y2);
        let steps = (len / segment) as i32;
        let step = 1.0 / steps as f32;
        let mut offset = len;
        for i in 0..steps {
            let mut vector = Vec2::new(x1, y1);
            vector.lerp(Vec2::new(x2, y2), step * i as f32);
            consumer(vector.x, vector.y);
            offset -= step;
        }
        offset
    }
    pub fn iterate_poly_segments(vertices: &[f32], mut consumer: impl FnMut(f32, f32, f32, f32)) {
        for i in (0..vertices.len()).step_by(2) {
            let next = if i == vertices.len() - 2 { 0 } else { i + 2 };
            consumer(
                vertices[i],
                vertices[i + 1],
                vertices[next],
                vertices[next + 1],
            );
        }
    }
    pub fn iterate_polygon(vertices: &[f32], mut consumer: impl FnMut(f32, f32)) {
        for i in (0..vertices.len()).step_by(2) {
            consumer(vertices[i], vertices[i + 1]);
        }
    }
    pub fn raycast(
        mut x0: i32,
        mut y0: i32,
        x1: i32,
        y1: i32,
        mut consumer: impl FnMut(i32, i32) -> bool,
    ) -> bool {
        let dx = x1.wrapping_sub(x0).wrapping_abs();
        let dy = y1.wrapping_sub(y0).wrapping_abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx.wrapping_sub(dy);
        loop {
            if consumer(x0, y0) {
                return true;
            }
            if x0 == x1 && y0 == y1 {
                return false;
            }
            let e2 = err.wrapping_mul(2);
            if e2 > dy.wrapping_neg() {
                err = err.wrapping_sub(dy);
                x0 = x0.wrapping_add(sx);
            }
            if e2 < dx {
                err = err.wrapping_add(dx);
                y0 = y0.wrapping_add(sy);
            }
        }
    }
    pub fn raycast_rect(
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        rect: Rect,
    ) -> Option<Vec2> {
        Self::raycast_rect_center(
            start_x,
            start_y,
            end_x,
            end_y,
            rect.x + rect.width / 2.0,
            rect.y + rect.height / 2.0,
            rect.width / 2.0,
            rect.height / 2.0,
        )
    }
    pub fn raycast_rect_center(
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        x: f32,
        y: f32,
        half_x: f32,
        half_y: f32,
    ) -> Option<Vec2> {
        let dx = end_x - start_x;
        let dy = end_y - start_y;
        let scale_x = 1.0 / dx;
        let scale_y = 1.0 / dy;
        let sign_x = Mathf::sign(scale_x) as f32;
        let sign_y = Mathf::sign(scale_y) as f32;
        let near_x = (x - sign_x * half_x - start_x) * scale_x;
        let near_y = (y - sign_y * half_y - start_y) * scale_y;
        let far_x = (x + sign_x * half_x - start_x) * scale_x;
        let far_y = (y + sign_y * half_y - start_y) * scale_y;
        if near_x > far_y || near_y > far_x {
            return None;
        }
        let near = java_max(near_x, near_y);
        let far = java_min(far_x, far_y);
        if near >= 1.0 || far <= 0.0 {
            return None;
        }
        let time = Mathf::clamp(near);
        Some(Vec2::new(start_x + time * dx, start_y + time * dy))
    }
    pub fn overlap(a: Rect, b: Rect, _x: bool) -> Vec2 {
        let nx = a.x + a.width / 2.0 - (b.x + b.width / 2.0);
        let ny = a.y + a.height / 2.0 - (b.y + b.height / 2.0);
        let x_overlap = a.width / 2.0 + b.width / 2.0 - nx.abs();
        let mut normal = Vec2::ZERO;
        let mut penetration = 0.0;
        if x_overlap.abs() > 0.0 {
            let y_overlap = a.height / 2.0 + b.height / 2.0 - ny.abs();
            if y_overlap.abs() > 0.0 {
                if x_overlap.abs() < y_overlap.abs() {
                    normal.x = if nx < 0.0 { 1.0 } else { -1.0 };
                    penetration = x_overlap;
                } else {
                    normal.y = if ny < 0.0 { 1.0 } else { -1.0 };
                    penetration = y_overlap;
                }
            }
        }
        let m = java_max(penetration, 0.0);
        Vec2::new(-(m * normal.x), -(m * normal.y))
    }
    pub fn to_barycoord(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Vec2 {
        let mut v0 = b;
        v0.sub(a);
        let mut v1 = c;
        v1.sub(a);
        let mut v2 = p;
        v2.sub(a);
        let d00 = v0.dot(v0);
        let d01 = v0.dot(v1);
        let d11 = v1.dot(v1);
        let d20 = v2.dot(v0);
        let d21 = v2.dot(v1);
        let denominator = d00 * d11 - d01 * d01;
        Vec2::new(
            (d11 * d20 - d01 * d21) / denominator,
            (d00 * d21 - d01 * d20) / denominator,
        )
    }
    pub fn barycoord_inside_triangle(value: Vec2) -> bool {
        value.x >= 0.0 && value.y >= 0.0 && value.x + value.y <= 1.0
    }
    pub fn from_barycoord(value: Vec2, a: Vec2, b: Vec2, c: Vec2) -> Vec2 {
        let u = 1.0 - value.x - value.y;
        Vec2::new(
            u * a.x + value.x * b.x + value.y * c.x,
            u * a.y + value.x * b.y + value.y * c.y,
        )
    }
    pub fn from_barycoord_scalar(value: Vec2, a: f32, b: f32, c: f32) -> f32 {
        let u = 1.0 - value.x - value.y;
        u * a + value.x * b + value.y * c
    }
    pub fn lowest_positive_root(a: f32, b: f32, c: f32) -> f32 {
        let det = b * b - 4.0 * a * c;
        if det < 0.0 {
            return f32::NAN;
        }
        let sqrt = Mathf::sqrt(det);
        let inverse = 1.0 / (2.0 * a);
        let mut r1 = (-b - sqrt) * inverse;
        let mut r2 = (-b + sqrt) * inverse;
        if r1 > r2 {
            std::mem::swap(&mut r1, &mut r2);
        }
        if r1 > 0.0 {
            r1
        } else if r2 > 0.0 {
            r2
        } else {
            f32::NAN
        }
    }
    pub fn colinear(a: Vec2, b: Vec2, c: Vec2) -> bool {
        let dx21 = b.x - a.x;
        let dy21 = b.y - a.y;
        let dx32 = c.x - b.x;
        let dy32 = c.y - b.y;
        (dx32 * dy21 - dx21 * dy32).abs() < Mathf::FLOAT_ROUNDING_ERROR
    }
    pub fn triangle_centroid(a: Vec2, b: Vec2, c: Vec2) -> Vec2 {
        Vec2::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0)
    }
    pub fn triangle_circumcenter(a: Vec2, b: Vec2, c: Vec2) -> Vec2 {
        let dx21 = b.x - a.x;
        let dy21 = b.y - a.y;
        let dx32 = c.x - b.x;
        let dy32 = c.y - b.y;
        let dx13 = a.x - c.x;
        let dy13 = a.y - c.y;
        let mut det = dx32 * dy21 - dx21 * dy32;
        assert!(
            !(det.abs() < Mathf::FLOAT_ROUNDING_ERROR),
            "Triangle points must not be colinear."
        );
        det *= 2.0;
        let sqr1 = a.x * a.x + a.y * a.y;
        let sqr2 = b.x * b.x + b.y * b.y;
        let sqr3 = c.x * c.x + c.y * c.y;
        Vec2::new(
            (sqr1 * dy32 + sqr2 * dy13 + sqr3 * dy21) / det,
            -(sqr1 * dx32 + sqr2 * dx13 + sqr3 * dx21) / det,
        )
    }
    pub fn triangle_circumradius(a: Vec2, b: Vec2, c: Vec2) -> f32 {
        let (x, y);
        if (b.y - a.y).abs() < Mathf::FLOAT_ROUNDING_ERROR {
            let m2 = -(c.x - b.x) / (c.y - b.y);
            let mx2 = (b.x + c.x) / 2.0;
            let my2 = (b.y + c.y) / 2.0;
            x = (b.x + a.x) / 2.0;
            y = m2 * (x - mx2) + my2;
        } else if (c.y - b.y).abs() < Mathf::FLOAT_ROUNDING_ERROR {
            let m1 = -(b.x - a.x) / (b.y - a.y);
            let mx1 = (a.x + b.x) / 2.0;
            let my1 = (a.y + b.y) / 2.0;
            x = (c.x + b.x) / 2.0;
            y = m1 * (x - mx1) + my1;
        } else {
            let m1 = -(b.x - a.x) / (b.y - a.y);
            let m2 = -(c.x - b.x) / (c.y - b.y);
            let mx1 = (a.x + b.x) / 2.0;
            let mx2 = (b.x + c.x) / 2.0;
            let my1 = (a.y + b.y) / 2.0;
            let my2 = (b.y + c.y) / 2.0;
            x = (m1 * mx1 - m2 * mx2 + my2 - my1) / (m1 - m2);
            y = m1 * (x - mx1) + my1;
        }
        let dx = a.x - x;
        let dy = a.y - y;
        Mathf::sqrt(dx * dx + dy * dy)
    }
    pub fn triangle_quality(a: Vec2, b: Vec2, c: Vec2) -> f32 {
        java_min(a.len(), java_min(b.len(), c.len())) / Self::triangle_circumradius(a, b, c)
    }
    pub fn triangle_area(a: Vec2, b: Vec2, c: Vec2) -> f32 {
        ((a.x - c.x) * (b.y - a.y) - (a.x - b.x) * (c.y - a.y)).abs() * 0.5
    }
    pub fn quadrilateral_centroid(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Vec2 {
        let x1 = (a.x + b.x + c.x) / 3.0;
        let y1 = (a.y + b.y + c.y) / 3.0;
        let x2 = (a.x + d.x + c.x) / 3.0;
        let y2 = (a.y + d.y + c.y) / 3.0;
        Vec2::new(x1 - (x1 - x2) / 2.0, y1 - (y1 - y2) / 2.0)
    }
    pub fn polygon_centroid(polygon: &[f32], offset: usize, count: usize) -> Vec2 {
        assert!(
            count >= 6,
            "A polygon must have 3 or more coordinate pairs."
        );
        let mut x = 0.0;
        let mut y = 0.0;
        let mut signed_area = 0.0;
        let mut i = offset;
        while i < offset + count - 2 {
            let x0 = polygon[i];
            let y0 = polygon[i + 1];
            let x1 = polygon[i + 2];
            let y1 = polygon[i + 3];
            let a = x0 * y1 - x1 * y0;
            signed_area += a;
            x += (x0 + x1) * a;
            y += (y0 + y1) * a;
            i += 2;
        }
        let x0 = polygon[i];
        let y0 = polygon[i + 1];
        let x1 = polygon[offset];
        let y1 = polygon[offset + 1];
        let a = x0 * y1 - x1 * y0;
        signed_area += a;
        x += (x0 + x1) * a;
        y += (y0 + y1) * a;
        if signed_area == 0.0 {
            Vec2::ZERO
        } else {
            signed_area *= 0.5;
            Vec2::new(x / (6.0 * signed_area), y / (6.0 * signed_area))
        }
    }
    pub fn polygon_area(polygon: &[f32], offset: usize, count: usize) -> f32 {
        let mut area = 0.0;
        let n = offset + count;
        for i in (offset..n).step_by(2) {
            let y1 = i + 1;
            let mut x2 = (i + 2) % n;
            if x2 < offset {
                x2 += offset;
            }
            let mut y2 = (i + 3) % n;
            if y2 < offset {
                y2 += offset;
            }
            area += polygon[i] * polygon[y2];
            area -= polygon[x2] * polygon[y1];
        }
        area * 0.5
    }
    pub fn ensure_ccw(polygon: &mut [f32], offset: usize, count: usize) {
        if !Self::is_clockwise(polygon, offset, count) {
            return;
        }
        let last_x = offset + count - 2;
        for i in (offset..offset + count / 2).step_by(2) {
            let other = last_x - i;
            polygon.swap(i, other);
            polygon.swap(i + 1, other + 1);
        }
    }
    pub fn is_clockwise(polygon: &[f32], offset: usize, count: usize) -> bool {
        if count <= 2 {
            return false;
        }
        let mut area = 0.0;
        for i in (offset..offset + count - 3).step_by(2) {
            area += polygon[i] * polygon[i + 3] - polygon[i + 2] * polygon[i + 1];
        }
        let p1x = polygon[offset + count - 2];
        let p1y = polygon[offset + count - 1];
        let p2x = polygon[offset];
        let p2y = polygon[offset + 1];
        area + p1x * p2y - p2x * p1y < 0.0
    }
}
fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.max(b)
    }
}
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else {
        a.min(b)
    }
}
