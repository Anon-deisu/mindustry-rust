// Source: Arc/arc-core/src/arc/math/Angles.java
use super::{Mathf, Rand, Vec2};
pub struct Angles;
impl Angles {
    pub fn forward_distance(a: f32, b: f32) -> f32 {
        // Distance when rotating in the positive (counter-clockwise) direction.
        // Arc normalizes this to one turn; using abs() breaks values crossing 0.
        (b - a).rem_euclid(360.0)
    }
    pub fn backward_distance(a: f32, b: f32) -> f32 {
        (a - b).rem_euclid(360.0)
    }
    pub fn angle_dist(a: f32, b: f32) -> f32 {
        let a = Mathf::modulo(a, 360.0);
        let b = Mathf::modulo(b, 360.0);
        let ab = if a - b < 0.0 { a - b + 360.0 } else { a - b };
        let ba = if b - a < 0.0 { b - a + 360.0 } else { b - a };
        ab.min(ba)
    }
    pub fn within(a: f32, b: f32, margin: f32) -> bool {
        Self::angle_dist(a, b) <= margin
    }
    pub fn near(a: f32, b: f32, range: f32) -> bool {
        Self::angle_dist(a, b) < range
    }
    pub fn clamp_range(angle: f32, destination: f32, range: f32) -> f32 {
        let distance = Self::angle_dist(angle, destination);
        if distance <= range {
            angle
        } else {
            Self::move_toward(angle, destination, distance - range)
        }
    }
    pub fn move_toward(angle: f32, to: f32, speed: f32) -> f32 {
        if Self::angle_dist(angle, to).abs() < speed {
            return to;
        }
        let angle = Mathf::modulo(angle, 360.0);
        let to = Mathf::modulo(to, 360.0);
        if (angle > to) == (Self::backward_distance(angle, to) > Self::forward_distance(angle, to))
        {
            angle - speed
        } else {
            angle + speed
        }
    }
    pub fn angle(x: f32, y: f32) -> f32 {
        Self::angle_between(0.0, 0.0, x, y)
    }
    pub fn angle_between(x: f32, y: f32, x2: f32, y2: f32) -> f32 {
        Mathf::angle(x2 - x, y2 - y)
    }
    pub fn angle_rad(x: f32, y: f32, x2: f32, y2: f32) -> f32 {
        Mathf::atan2(x2 - x, y2 - y)
    }
    pub fn trnsx(angle: f32, length: f32) -> f32 {
        length * Mathf::cos_deg(angle)
    }
    pub fn trnsy(angle: f32, length: f32) -> f32 {
        length * Mathf::sin_deg(angle)
    }
    pub fn trnsx_xy(angle: f32, x: f32, y: f32) -> f32 {
        Vec2::new(x, y).rotate(angle).x
    }
    pub fn trnsy_xy(angle: f32, x: f32, y: f32) -> f32 {
        Vec2::new(x, y).rotate(angle).y
    }
    /// Camera projection is supplied by the renderer, and mouse coordinates by input.
    pub fn mouse_angle(projected_center: Vec2, mouse: Vec2) -> f32 {
        Self::angle_between(projected_center.x, projected_center.y, mouse.x, mouse.y)
    }
    pub fn circle_vectors(
        points: i32,
        length: f32,
        offset: f32,
        mut consumer: impl FnMut(f32, f32),
    ) {
        for i in 0..points {
            let f = i as f32 * 360.0 / points as f32 + offset;
            consumer(Self::trnsx(f, length), Self::trnsy(f, length));
        }
    }
    pub fn rand_vectors(seed: i64, amount: i32, length: f32, mut consumer: impl FnMut(f32, f32)) {
        let mut random = Rand::new(seed);
        let mut vector = Vec2::ZERO;
        for _ in 0..amount {
            vector.trns(random.random_max(360.0), length);
            consumer(vector.x, vector.y);
        }
    }
    pub fn rand_len_vectors(
        seed: i64,
        amount: i32,
        length: f32,
        mut consumer: impl FnMut(f32, f32),
    ) {
        let mut random = Rand::new(seed);
        let mut vector = Vec2::ZERO;
        for _ in 0..amount {
            vector.trns(random.random_max(360.0), random.random_max(length));
            consumer(vector.x, vector.y);
        }
    }
    pub fn rand_len_vectors_min(
        seed: i64,
        amount: i32,
        min_length: f32,
        length: f32,
        mut consumer: impl FnMut(f32, f32),
    ) {
        let mut random = Rand::new(seed);
        let mut vector = Vec2::ZERO;
        for _ in 0..amount {
            vector.trns(
                random.random_max(360.0),
                min_length + random.random_max(length),
            );
            consumer(vector.x, vector.y);
        }
    }
    pub fn rand_len_vectors_angle(
        seed: i64,
        amount: i32,
        length: f32,
        angle: f32,
        range: f32,
        mut consumer: impl FnMut(f32, f32),
    ) {
        let mut random = Rand::new(seed);
        let mut vector = Vec2::ZERO;
        for _ in 0..amount {
            vector.trns(angle + random.range(range), random.random_max(length));
            consumer(vector.x, vector.y);
        }
    }
    pub fn rand_len_vectors_spread(
        seed: i64,
        amount: i32,
        length: f32,
        angle: f32,
        range: f32,
        spread: f32,
        mut consumer: impl FnMut(f32, f32),
    ) {
        let mut random = Rand::new(seed);
        let mut vector = Vec2::ZERO;
        for _ in 0..amount {
            vector.trns(angle + random.range(range), random.random_max(length));
            consumer(
                vector.x + random.range(spread),
                vector.y + random.range(spread),
            );
        }
    }
    pub fn rand_len_particles(
        seed: i64,
        fin: f32,
        amount: i32,
        length: f32,
        mut consumer: impl FnMut(f32, f32, f32, f32),
    ) {
        let mut random = Rand::new(seed);
        let mut vector = Vec2::ZERO;
        for _ in 0..amount {
            let l = random.next_float();
            vector.trns(random.random_max(360.0), length * l * fin);
            consumer(vector.x, vector.y, fin * l, (1.0 - fin) * l);
        }
    }
    pub fn rand_len_particles_angle(
        seed: i64,
        fin: f32,
        amount: i32,
        length: f32,
        angle: f32,
        range: f32,
        mut consumer: impl FnMut(f32, f32, f32, f32),
    ) {
        let mut random = Rand::new(seed);
        let mut vector = Vec2::ZERO;
        for _ in 0..amount {
            vector.trns(angle + random.range(range), random.random_max(length * fin));
            consumer(vector.x, vector.y, fin * random.next_float(), 0.0);
        }
    }
}
