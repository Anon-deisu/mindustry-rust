// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java
use mindustry::arc::math::{Mathf, Vec2};

type Quad = [[f32; 2]; 4];

fn length(v: [f32; 2], n: f32) -> [f32; 2] {
    let mut vec = Vec2::new(v[0], v[1]);
    vec.set_length(n);
    [vec.x, vec.y]
}

fn join(
    a: [f32; 2],
    b: [f32; 2],
    c: [f32; 2],
    h: f32,
    quad: &mut impl FnMut(Quad),
) -> [[f32; 2]; 4] {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let bc = [c[0] - b[0], c[1] - b[1]];
    let cross = bc[0] * ab[1] - bc[1] * ab[0];
    let dot = ab[0] * bc[0] + ab[1] * bc[1];
    let angle = (cross as f64).atan2(dot as f64) as f32;
    if Mathf::equal(angle, 0.0) || Mathf::equal(angle, Mathf::PI2) {
        let v = length(ab, h);
        let d = [b[0] - v[1], b[1] + v[0]];
        let e = [b[0] + v[1], b[1] - v[0]];
        return [d, e, d, e];
    }
    let sin = (angle as f64).sin() as f32;
    let left = angle < 0.;
    if 1. / sin.abs() <= 4. {
        let a = length(ab, h / sin);
        let c = length(bc, h / sin);
        let inside = [b[0] - a[0] + c[0], b[1] - a[1] + c[1]];
        let outside = [b[0] + a[0] - c[0], b[1] + a[1] - c[1]];
        let (d, e) = if left {
            (inside, outside)
        } else {
            (outside, inside)
        };
        [d, e, d, e]
    } else {
        let a = length(ab, h);
        let c = length(bc, h);
        let d = [b[0] - a[1], b[1] + a[0]];
        let e = [b[0] + a[1], b[1] - a[0]];
        let d2 = [b[0] - c[1], b[1] + c[0]];
        let e2 = [b[0] + c[1], b[1] - c[0]];
        let (p, q) = if left { (e, e2) } else { (d, d2) };
        quad([p, b, b, q]);
        [d, e, d2, e2]
    }
}
fn endpoint(path: [f32; 2], end: [f32; 2], half: f32) -> [[f32; 2]; 2] {
    let v = length([end[0] - path[0], end[1] - path[1]], half);
    [
        [end[0] + v[1], end[1] - v[0]],
        [end[0] - v[1], end[1] + v[0]],
    ]
}

/// Emit the same miter joins, bevel fills and seam as Lines.polyline.
/// DrawList::line already extends both endpoints of a capped segment.
pub(crate) fn polyline(
    points: &[[f32; 2]],
    stroke: f32,
    closed: bool,
    mut quad: impl FnMut(Quad),
) {
    let half = stroke / 2.0;
    let n = points.len();
    if n < 2 {
        return;
    }
    if n == 2 {
        let a = endpoint(points[1], points[0], half);
        let b = endpoint(points[0], points[1], half);
        quad([a[0], a[1], b[0], b[1]]);
        return;
    }
    // Arc Lines.polyline: bevel fills are emitted at preparePointyJoin,
    // before that iteration's connecting quad (not batched ahead of all links).
    let mut start = [[0.; 2]; 2];
    let mut first = [[0.; 2]; 4];
    for i in 1..n - 1 {
        let j = join(points[i - 1], points[i], points[i + 1], half, &mut quad);
        if i == 1 {
            if closed {
                first = join(points[n - 1], points[0], points[1], half, &mut quad);
                start = [first[3], first[2]];
            } else {
                let ends = endpoint(points[1], points[0], half);
                start = [ends[1], ends[0]];
            }
        }
        quad([start[0], start[1], j[0], j[1]]);
        start = [j[3], j[2]];
    }
    if closed {
        let j = join(points[n - 2], points[n - 1], points[0], half, &mut quad);
        quad([start[0], start[1], j[0], j[1]]);
        quad([j[2], j[3], first[1], first[0]]);
    } else {
        let ends = endpoint(points[n - 2], points[n - 1], half);
        quad([start[0], start[1], ends[1], ends[0]]);
    }
}
