// Source: Arc/arc-core/src/arc/math/geom/Intersector.java
// Original authors: badlogicgames@gmail.com, jan.stria, Nathan Sweet.
//! Arc geometry predicates and intersections.
use super::{Circle, Rect, Vec2, Vec3};
use crate::arc::math::Mathf;
pub struct Intersector;
impl Intersector {
    /// Distance to the infinite line, not to the finite segment.
    pub fn distance_line_point(start: Vec2, end: Vec2, point: Vec2) -> f32 {
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let length = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        ((point.x - start.x) * dy - (point.y - start.y) * dx).abs() / length
    }
    pub fn nearest_segment_point(start: Vec2, end: Vec2, point: Vec2) -> Vec2 {
        let length2 = start.dst2(end);
        if length2 == 0.0 {
            return start;
        }
        let t = ((point.x - start.x) * (end.x - start.x) + (point.y - start.y) * (end.y - start.y))
            / length2;
        if t < 0.0 {
            return start;
        }
        if t > 1.0 {
            return end;
        }
        Vec2::new(
            start.x + t * (end.x - start.x),
            start.y + t * (end.y - start.y),
        )
    }
    pub fn distance_segment_point(start: Vec2, end: Vec2, point: Vec2) -> f32 {
        Self::nearest_segment_point(start, end, point).dst(point)
    }
    /// Arc's closest-point projection test, including its zero-length segment behavior.
    pub fn intersect_segment_circle(
        start: Vec2,
        end: Vec2,
        center: Vec2,
        square_radius: f32,
    ) -> bool {
        let mut segment = Vec3::new(end.x - start.x, end.y - start.y, 0.0);
        let center_from_start = Vec3::new(center.x - start.x, center.y - start.y, 0.0);
        let length = segment.len();
        let projection = center_from_start.dot(*segment.nor());
        let closest = if projection <= 0.0 {
            Vec3::new(start.x, start.y, 0.0)
        } else if projection >= length {
            Vec3::new(end.x, end.y, 0.0)
        } else {
            segment.scl(projection);
            Vec3::new(segment.x + start.x, segment.y + start.y, 0.0)
        };
        let dx = center.x - closest.x;
        let dy = center.y - closest.y;
        dx * dx + dy * dy <= square_radius
    }

    /// Returns the distance used by Arc's segment/circle displacement helper,
    /// or positive infinity if the projected point is outside the segment/circle.
    pub fn intersect_segment_circle_displace(
        start: Vec2,
        end: Vec2,
        center: Vec2,
        radius: f32,
        displacement: &mut Vec2,
    ) -> f32 {
        let mut projection =
            (center.x - start.x) * (end.x - start.x) + (center.y - start.y) * (end.y - start.y);
        let length = start.dst(end);
        projection /= length * length;
        if projection < 0.0 || projection > 1.0 {
            return f32::INFINITY;
        }

        let closest = Vec2::new(
            start.x + (end.x - start.x) * projection,
            start.y + (end.y - start.y) * projection,
        );
        let distance = closest.dst(center);
        if distance < radius {
            displacement
                .set(center.x - closest.x, center.y - closest.y)
                .nor();
            distance
        } else {
            f32::INFINITY
        }
    }

    /// Returns the first ray's scalar parameter at the intersection; parallel rays
    /// use Arc's positive-infinity sentinel.
    pub fn intersect_ray_ray(
        start1: Vec2,
        direction1: Vec2,
        start2: Vec2,
        direction2: Vec2,
    ) -> f32 {
        let diff_x = start2.x - start1.x;
        let diff_y = start2.y - start1.y;
        let determinant = direction1.x * direction2.y - direction1.y * direction2.x;
        if determinant == 0.0 {
            return f32::INFINITY;
        }
        let scale_x = direction2.x / determinant;
        let scale_y = direction2.y / determinant;
        diff_x * scale_y - diff_y * scale_x
    }

    /// Intersects infinite lines (unlike `intersect_segments`) and optionally writes
    /// their intersection point.
    pub fn intersect_lines(
        a: Vec2,
        b: Vec2,
        c: Vec2,
        d: Vec2,
        intersection: Option<&mut Vec2>,
    ) -> bool {
        let denominator = (d.y - c.y) * (b.x - a.x) - (d.x - c.x) * (b.y - a.y);
        if denominator == 0.0 {
            return false;
        }
        if let Some(intersection) = intersection {
            let ua = ((d.x - c.x) * (a.y - c.y) - (d.y - c.y) * (a.x - c.x)) / denominator;
            intersection.set(a.x + (b.x - a.x) * ua, a.y + (b.y - a.y) * ua);
        }
        true
    }
    pub fn intersect_segments(
        a: Vec2,
        b: Vec2,
        c: Vec2,
        d: Vec2,
        intersection: Option<&mut Vec2>,
    ) -> bool {
        let denominator = (d.y - c.y) * (b.x - a.x) - (d.x - c.x) * (b.y - a.y);
        if denominator == 0.0 {
            return false;
        }
        let yd = a.y - c.y;
        let xd = a.x - c.x;
        let ua = ((d.x - c.x) * yd - (d.y - c.y) * xd) / denominator;
        if ua < 0.0 || ua > 1.0 {
            return false;
        }
        let ub = ((b.x - a.x) * yd - (b.y - a.y) * xd) / denominator;
        if ub < 0.0 || ub > 1.0 {
            return false;
        }
        if let Some(intersection) = intersection {
            intersection.set(a.x + (b.x - a.x) * ua, a.y + (b.y - a.y) * ua);
        }
        true
    }
    /// The non-fast source routine tests all four edges before start containment.
    pub fn intersect_segment_rectangle(start: Vec2, end: Vec2, rect: Rect) -> bool {
        let end_x = rect.x + rect.width;
        let end_y = rect.y + rect.height;
        Self::intersect_segments(
            start,
            end,
            Vec2::new(rect.x, rect.y),
            Vec2::new(rect.x, end_y),
            None,
        ) || Self::intersect_segments(
            start,
            end,
            Vec2::new(rect.x, rect.y),
            Vec2::new(end_x, rect.y),
            None,
        ) || Self::intersect_segments(
            start,
            end,
            Vec2::new(end_x, rect.y),
            Vec2::new(end_x, end_y),
            None,
        ) || Self::intersect_segments(
            start,
            end,
            Vec2::new(rect.x, end_y),
            Vec2::new(end_x, end_y),
            None,
        ) || rect.contains(start.x, start.y)
    }

    /// Writes the intersection rectangle only when the two rectangles overlap.
    pub fn intersect_rectangles(rect1: Rect, rect2: Rect, intersection: &mut Rect) -> bool {
        if !rect1.overlaps(rect2) {
            return false;
        }
        intersection.x = Mathf::max(rect1.x, rect2.x);
        intersection.width =
            Mathf::min(rect1.x + rect1.width, rect2.x + rect2.width) - intersection.x;
        intersection.y = Mathf::max(rect1.y, rect2.y);
        intersection.height =
            Mathf::min(rect1.y + rect1.height, rect2.y + rect2.height) - intersection.y;
        true
    }

    /// Tangency is not overlap. Power-node links use this test against a tile's hitbox.
    pub fn overlaps_circle_rect(circle: Circle, rect: Rect) -> bool {
        let nearest_x = if circle.x < rect.x {
            rect.x
        } else if circle.x > rect.x + rect.width {
            rect.x + rect.width
        } else {
            circle.x
        };
        let nearest_y = if circle.y < rect.y {
            rect.y
        } else if circle.y > rect.y + rect.height {
            rect.y + rect.height
        } else {
            circle.y
        };
        let dx = nearest_x - circle.x;
        let dy = nearest_y - circle.y;
        dx * dx + dy * dy < circle.radius * circle.radius
    }
    /// Source: arc-core/src/arc/math/geom/Intersector.java, segment/rectangle fast path.
    pub fn intersect_segment_rectangle_fast(
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        rect_x: f32,
        rect_y: f32,
        rect_w: f32,
        rect_h: f32,
    ) -> bool {
        let delta_x = end_x - start_x;
        let delta_y = end_y - start_y;
        let x = rect_x + rect_w / 2.0;
        let y = rect_y + rect_h / 2.0;
        let half_x = rect_w / 2.0;
        let half_y = rect_h / 2.0;
        let scale_x = 1.0 / delta_x;
        let scale_y = 1.0 / delta_y;
        let sign_x = Mathf::sign(scale_x) as f32;
        let sign_y = Mathf::sign(scale_y) as f32;
        let near_x = (x - sign_x * half_x - start_x) * scale_x;
        let near_y = (y - sign_y * half_y - start_y) * scale_y;
        let far_x = (x + sign_x * half_x - start_x) * scale_x;
        let far_y = (y + sign_y * half_y - start_y) * scale_y;
        near_x < far_y
            && near_y < far_x
            && Mathf::max(near_x, near_y) < 1.0
            && Mathf::min(far_x, far_y) > 0.0
    }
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
        Self::point_line_side_xy(line1.x, line1.y, line2.x, line2.y, point.x, point.y)
    }
    pub fn point_line_side_xy(x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> i32 {
        let value = (x2 - x1) * (y - y1) - (y2 - y1) * (x - x1);
        if value > 0.0 {
            1
        } else if value < 0.0 {
            -1
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_range_excludes_tangency_even_at_a_tile_corner() {
        let range = Circle::from_edge(Vec2::ZERO, Vec2::new(3.0, 4.0));
        assert!(range.contains(3.0, 4.0));
        assert!(range.contains_circle(Circle::new(4.0, 0.0, 1.0)));
        assert!(!range.overlaps(Circle::new(6.0, 0.0, 1.0)));
        assert!(!Intersector::overlaps_circle_rect(
            range,
            Rect::new(3.0, 4.0, 8.0, 8.0)
        ));
        assert!(Intersector::overlaps_circle_rect(
            range,
            Rect::new(3.0, 3.9, 8.0, 8.0)
        ));
    }

    #[test]
    fn arc_line_and_ray_intersections_match_source_semantics() {
        let mut point = Vec2::new(9.0, 9.0);
        assert!(Intersector::intersect_lines(
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(2.0, -1.0),
            Vec2::new(2.0, 1.0),
            Some(&mut point),
        ));
        assert_eq!(point, Vec2::new(2.0, 0.0));
        assert!(!Intersector::intersect_lines(
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 1.0),
            None,
        ));
        assert_eq!(
            Intersector::intersect_ray_ray(
                Vec2::ZERO,
                Vec2::new(2.0, 0.0),
                Vec2::new(0.0, 3.0),
                Vec2::new(0.0, -1.0),
            ),
            0.0,
        );
        assert!(
            Intersector::intersect_ray_ray(
                Vec2::ZERO,
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 1.0),
                Vec2::new(1.0, 0.0),
            )
            .is_infinite()
        );
    }

    #[test]
    fn arc_segment_circle_and_rectangle_intersections_match_source_semantics() {
        assert!(Intersector::intersect_segment_circle(
            Vec2::new(-2.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::ZERO,
            1.0,
        ));
        assert!(!Intersector::intersect_segment_circle(
            Vec2::new(-2.0, 2.0),
            Vec2::new(2.0, 2.0),
            Vec2::ZERO,
            1.0,
        ));
        let mut displacement = Vec2::ZERO;
        assert_eq!(
            Intersector::intersect_segment_circle_displace(
                Vec2::new(-2.0, 0.0),
                Vec2::new(2.0, 0.0),
                Vec2::new(0.0, 0.5),
                1.0,
                &mut displacement,
            ),
            0.5
        );
        assert_eq!(displacement, Vec2::new(0.0, 1.0));

        let mut intersection = Rect::default();
        assert!(Intersector::intersect_rectangles(
            Rect::new(0.0, 0.0, 4.0, 4.0),
            Rect::new(3.0, -1.0, 2.0, 3.0),
            &mut intersection,
        ));
        assert_eq!(intersection, Rect::new(3.0, 0.0, 1.0, 2.0));
        assert!(!Intersector::intersect_rectangles(
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Rect::new(1.0, 0.0, 1.0, 1.0),
            &mut intersection,
        ));
    }
}
