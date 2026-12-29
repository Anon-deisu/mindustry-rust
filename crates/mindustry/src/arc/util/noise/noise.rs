// Source: Arc/arc-core/src/arc/util/noise/Noise.java
//! The original seed-100 Perlin tables, including java.util.Random initialization.
use std::sync::{OnceLock, RwLock};

const B: usize = 256;
const M: i32 = 255;
const N: f64 = 256.0;
static TABLE: OnceLock<RwLock<NoiseTable>> = OnceLock::new();

pub struct Noise;
impl Noise {
    pub fn set_seed(seed: i32) {
        *TABLE
            .get_or_init(|| RwLock::new(NoiseTable::new(100)))
            .write()
            .unwrap() = NoiseTable::new(seed);
    }
    pub fn raw_noise(x: f64) -> f64 {
        let table = TABLE
            .get_or_init(|| RwLock::new(NoiseTable::new(100)))
            .read()
            .unwrap();
        let t = x + N;
        let bx0 = (t as i32 & M) as usize;
        let bx1 = (bx0 + 1) & M as usize;
        let rx0 = t - t as i32 as f64;
        let rx1 = rx0 - 1.0;
        lerp(
            curve(rx0),
            rx0 * table.g1[table.p[bx0]],
            rx1 * table.g1[table.p[bx1]],
        )
    }
    pub fn raw_noise2(x: f64, y: f64) -> f64 {
        let table = TABLE
            .get_or_init(|| RwLock::new(NoiseTable::new(100)))
            .read()
            .unwrap();
        let tx = x + N;
        let ty = y + N;
        let bx0 = (tx as i32 & M) as usize;
        let by0 = (ty as i32 & M) as usize;
        let bx1 = (bx0 + 1) & M as usize;
        let by1 = (by0 + 1) & M as usize;
        let rx0 = tx - tx as i32 as f64;
        let ry0 = ty - ty as i32 as f64;
        let rx1 = rx0 - 1.0;
        let ry1 = ry0 - 1.0;
        let i = table.p[bx0];
        let j = table.p[bx1];
        let q00 = table.g2[table.p[i + by0]];
        let q10 = table.g2[table.p[j + by0]];
        let q01 = table.g2[table.p[i + by1]];
        let q11 = table.g2[table.p[j + by1]];
        let sx = curve(rx0);
        let sy = curve(ry0);
        let a = lerp(sx, rx0 * q00[0] + ry0 * q00[1], rx1 * q10[0] + ry0 * q10[1]);
        let b = lerp(sx, rx0 * q01[0] + ry1 * q01[1], rx1 * q11[0] + ry1 * q11[1]);
        lerp(sy, a, b)
    }
    pub fn raw_noise3(x: f64, y: f64, z: f64) -> f64 {
        let table = TABLE
            .get_or_init(|| RwLock::new(NoiseTable::new(100)))
            .read()
            .unwrap();
        let mut bx = (x.floor() % B as f64) as i32;
        if bx < 0 {
            bx += B as i32;
        }
        let mut by = (y.floor() % B as f64) as i32;
        if by < 0 {
            by += B as i32;
        }
        let mut bz = (z.floor() % B as f64) as i32;
        if bz < 0 {
            bz += B as i32;
        }
        let rx0 = x - x.floor();
        let rx1 = rx0 - 1.0;
        let ry0 = y - y.floor();
        let ry1 = ry0 - 1.0;
        let rz = z - z.floor();
        let b0 = table.p[bx as usize];
        let b1 = table.p[bx as usize + 1];
        let b00 = table.p[b0 + by as usize];
        let b10 = table.p[b1 + by as usize];
        let b01 = table.p[b0 + by as usize + 1];
        let b11 = table.p[b1 + by as usize + 1];
        let sx = curve(rx0);
        let sy = curve(ry0);
        let sz = curve(rz);
        let dot = |index: usize, x: f64, y: f64, z: f64| {
            let q = table.points[index % 32];
            x * q[0] + y * q[1] + z * q[2]
        };
        let a = lerp(
            sx,
            dot(b00 + bz as usize, rx0, ry0, rz),
            dot(b10 + bz as usize, rx1, ry0, rz),
        );
        let b = lerp(
            sx,
            dot(b01 + bz as usize, rx0, ry1, rz),
            dot(b11 + bz as usize, rx1, ry1, rz),
        );
        let c = lerp(sy, a, b);
        let a = lerp(
            sx,
            dot(b00 + bz as usize + 1, rx0, ry0, rz - 1.0),
            dot(b10 + bz as usize + 1, rx1, ry0, rz - 1.0),
        );
        let b = lerp(
            sx,
            dot(b01 + bz as usize + 1, rx0, ry1, rz - 1.0),
            dot(b11 + bz as usize + 1, rx1, ry1, rz - 1.0),
        );
        lerp(sz, c, lerp(sy, a, b))
    }
    pub fn snoise(x: f32, y: f32, scale: f32, magnitude: f32) -> f32 {
        (Self::raw_noise2((x / scale) as f64, (y / scale) as f64) * magnitude as f64) as f32
    }
    pub fn snoise_exp(x: f32, y: f32, scale: f32, magnitude: f32, exponent: f32) -> f64 {
        (Self::raw_noise2((x / scale) as f64, (y / scale) as f64) * magnitude as f64)
            .powf(exponent as f64)
    }
    pub fn snoise3(x: f32, y: f32, z: f32, scale: f32, magnitude: f32) -> f32 {
        (Self::raw_noise3((x / scale) as f64, (y / scale) as f64, (z / scale) as f64)
            * magnitude as f64) as f32
    }
    pub fn nnoise(x: f32, y: f32, scale: f32, magnitude: f32) -> f32 {
        ((Self::snoise(x, y, scale, magnitude) + magnitude) as f64 / 2.0) as f32
    }
    pub fn noise(x: f32, y: f32, scale: f32, magnitude: f32) -> f32 {
        (Self::snoise(x, y, scale, magnitude) as f64 / 2.0) as f32
    }
    pub fn noise_exp(x: f32, y: f32, scale: f32, magnitude: f32, exponent: f32) -> f32 {
        (Self::snoise_exp(x, y, scale, magnitude, exponent) / 2.0) as f32
    }
    pub fn fnoise(x: f32, y: f32, scale: f32, magnitude: f32) -> f32 {
        Self::snoise(x, y, scale, magnitude)
    }
}
fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}
fn curve(t: f64) -> f64 {
    t * t * (3.0 - t - t)
}

pub(super) struct JavaRandom(u64);
impl JavaRandom {
    pub(super) fn new(seed: i64) -> Self {
        Self((seed as u64 ^ 0x5deece66d) & ((1 << 48) - 1))
    }
    fn next(&mut self, bits: u32) -> u32 {
        self.0 = self.0.wrapping_mul(0x5deece66d).wrapping_add(11) & ((1 << 48) - 1);
        (self.0 >> (48 - bits)) as u32
    }
    fn next_double(&mut self) -> f64 {
        (((self.next(26) as u64) << 27) + self.next(27) as u64) as f64 / (1u64 << 53) as f64
    }
    pub(super) fn next_long(&mut self) -> i64 {
        ((self.next(32) as i32 as i64) << 32).wrapping_add(self.next(32) as i32 as i64)
    }
}
struct NoiseTable {
    p: [usize; B + B + 2],
    g2: [[f64; 2]; B + B + 2],
    g1: [f64; B + B + 2],
    points: [[f64; 3]; 32],
}
impl NoiseTable {
    fn new(seed: i32) -> Self {
        let mut table = Self {
            p: [0; B + B + 2],
            g2: [[0.0; 2]; B + B + 2],
            g1: [0.0; B + B + 2],
            points: [[0.0; 3]; 32],
        };
        let mut random = JavaRandom::new(seed as i64);
        for i in 0..B {
            table.p[i] = i;
            table.g1[i] = 2.0 * random.next_double() - 1.0;
            let (u, v) = loop {
                let u = 2.0 * random.next_double() - 1.0;
                let v = 2.0 * random.next_double() - 1.0;
                if !(u * u + v * v > 1.0
                    || u.abs() > 2.5 * v.abs()
                    || v.abs() > 2.5 * u.abs()
                    || (u.abs() - v.abs()).abs() < 0.4)
                {
                    break (u, v);
                }
            };
            let length = (u * u + v * v).sqrt();
            table.g2[i] = [u / length, v / length];
            // These discarded draws are intentional: the upstream initializer
            // samples 3D gradients but fills its final 3D table geometrically.
            loop {
                let u = 2.0 * random.next_double() - 1.0;
                let v = 2.0 * random.next_double() - 1.0;
                let w = 2.0 * random.next_double() - 1.0;
                let (au, av, aw) = (u.abs(), v.abs(), w.abs());
                let low = au.min(av.min(aw));
                let high = au.max(av.max(aw));
                if !(u * u + v * v + w * w > 1.0
                    || high > 4.0 * low
                    || (au - av).abs().min((au - aw).abs().min((av - aw).abs())) < 0.2)
                {
                    break;
                }
            }
        }
        for i in (1..B).rev() {
            let j = (random.next_long() & M as i64) as usize;
            table.p.swap(i, j);
        }
        for i in 0..B + 2 {
            table.p[B + i] = table.p[i];
            table.g1[B + i] = table.g1[i];
            table.g2[B + i] = table.g2[i];
        }
        table.points[3] = [(1.0f64 / 3.0).sqrt(); 3];
        let r2 = (1.0f64 / 2.0).sqrt();
        let s = (2.0 + r2 + r2).sqrt();
        for i in 0..3 {
            for j in 0..3 {
                table.points[i][j] = if i == j { 1.0 + r2 + r2 } else { r2 } / s;
            }
        }
        for i in 0..=1 {
            for j in 0..=1 {
                for k in 0..=1 {
                    let n = i + j * 2 + k * 4;
                    if n > 0 {
                        for m in 0..4 {
                            table.points[4 * n + m][0] =
                                (if i == 0 { 1.0 } else { -1.0 }) * table.points[m][0];
                            table.points[4 * n + m][1] =
                                (if j == 0 { 1.0 } else { -1.0 }) * table.points[m][1];
                            table.points[4 * n + m][2] =
                                (if k == 0 { 1.0 } else { -1.0 }) * table.points[m][2];
                        }
                    }
                }
            }
        }
        table
    }
}
