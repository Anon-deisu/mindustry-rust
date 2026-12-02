// Source: Arc/arc-core/src/arc/math/geom/Intersector.java
// Original authors: badlogicgames@gmail.com, jan.stria, Nathan Sweet.
//! Polygon containment operations. Other Intersector collision routines remain to port.
use super::Vec2;
pub struct Intersector;
impl Intersector {
    pub fn is_in_regular_polygon(
        sides: i32,
        cx: f32,
        cy: f32,
        radius: f32,
        rotation: f32,
        x: f32,
        y: f32,
    ) -> bool {
        let mut polygon = Vec::new();
        let mut vector = Vec2::ZERO;
        for i in 0..sides {
            vector.trns(i as f32 * 360.0 / sides as f32 + rotation, radius);
            polygon.push(cx + vector.x);
            polygon.push(cy + vector.y);
        }
        Self::is_in_polygon(&polygon, 0, polygon.len(), x, y)
    }
    pub fn is_in_polygon(polygon: &[f32], offset: usize, count: usize, x: f32, y: f32) -> bool {
        let mut odd_nodes = false;
        let mut j = offset as isize + count as isize - 2;
        let mut i = offset as isize;
        let n = j;
        while i <= n {
            let yi = polygon[i as usize + 1];
            let yj = polygon[j as usize + 1];
            if (yi < y && yj >= y) || (yj < y && yi >= y) {
                let xi = polygon[i as usize];
                if xi + (y - yi) / (yj - yi) * (polygon[j as usize] - xi) < x {
                    odd_nodes = !odd_nodes;
                }
            }
            j = i;
            i += 2;
        }
        odd_nodes
    }
    pub fn is_in_triangle(point: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
        let px1 = point.x - a.x;
        let py1 = point.y - a.y;
        let side12 = (b.x - a.x) * py1 - (b.y - a.y) * px1 > 0.0;
        if ((c.x - a.x) * py1 - (c.y - a.y) * px1 > 0.0) == side12 {
            return false;
        }
        ((c.x - b.x) * (point.y - b.y) - (c.y - b.y) * (point.x - b.x) > 0.0) == side12
    }
    pub fn point_line_side(line1: Vec2, line2: Vec2, point: Vec2) -> i32 {
        let value =
            (line2.x - line1.x) * (point.y - line1.y) - (line2.y - line1.y) * (point.x - line1.x);
        if value > 0.0 {
            1
        } else if value < 0.0 {
            -1
        } else {
            0
        }
    }
}
