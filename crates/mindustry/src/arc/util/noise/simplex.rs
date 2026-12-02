// Source: Arc/arc-core/src/arc/util/noise/Simplex.java

const GRAD3: [[i32; 3]; 12] = [
    [1, 1, 0],
    [-1, 1, 0],
    [1, -1, 0],
    [-1, -1, 0],
    [1, 0, 1],
    [-1, 0, 1],
    [1, 0, -1],
    [-1, 0, -1],
    [0, 1, 1],
    [0, -1, 1],
    [0, 1, -1],
    [0, -1, -1],
];
const GRAD4: [[i32; 4]; 32] = [
    [0, 1, 1, 1],
    [0, 1, 1, -1],
    [0, 1, -1, 1],
    [0, 1, -1, -1],
    [0, -1, 1, 1],
    [0, -1, 1, -1],
    [0, -1, -1, 1],
    [0, -1, -1, -1],
    [1, 0, 1, 1],
    [1, 0, 1, -1],
    [1, 0, -1, 1],
    [1, 0, -1, -1],
    [-1, 0, 1, 1],
    [-1, 0, 1, -1],
    [-1, 0, -1, 1],
    [-1, 0, -1, -1],
    [1, 1, 0, 1],
    [1, 1, 0, -1],
    [1, -1, 0, 1],
    [1, -1, 0, -1],
    [-1, 1, 0, 1],
    [-1, 1, 0, -1],
    [-1, -1, 0, 1],
    [-1, -1, 0, -1],
    [1, 1, 1, 0],
    [1, 1, -1, 0],
    [1, -1, 1, 0],
    [1, -1, -1, 0],
    [-1, 1, 1, 0],
    [-1, 1, -1, 0],
    [-1, -1, 1, 0],
    [-1, -1, -1, 0],
];
const SIMPLEX: [[i32; 4]; 64] = [
    [0, 1, 2, 3],
    [0, 1, 3, 2],
    [0, 0, 0, 0],
    [0, 2, 3, 1],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [1, 2, 3, 0],
    [0, 2, 1, 3],
    [0, 0, 0, 0],
    [0, 3, 1, 2],
    [0, 3, 2, 1],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [1, 3, 2, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [1, 2, 0, 3],
    [0, 0, 0, 0],
    [1, 3, 0, 2],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [2, 3, 0, 1],
    [2, 3, 1, 0],
    [1, 0, 2, 3],
    [1, 0, 3, 2],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [2, 0, 3, 1],
    [0, 0, 0, 0],
    [2, 1, 3, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [2, 0, 1, 3],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [3, 0, 1, 2],
    [3, 0, 2, 1],
    [0, 0, 0, 0],
    [3, 1, 2, 0],
    [2, 1, 0, 3],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [3, 1, 0, 2],
    [0, 0, 0, 0],
    [3, 2, 0, 1],
    [3, 2, 1, 0],
];

pub struct Simplex;
impl Simplex {
    pub fn raw2d(seed: i32, x: f64, y: f64) -> f64 {
        let f2 = 0.5 * (3.0_f64.sqrt() - 1.0);
        let s = (x + y) * f2;
        let (i, j) = (fastfloor(x + s), fastfloor(y + s));
        let g2 = (3.0 - 3.0_f64.sqrt()) / 6.0;
        let t = i.wrapping_add(j) as f64 * g2;
        let (x0, y0) = (x - (i as f64 - t), y - (j as f64 - t));
        let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
        let (x1, y1) = (x0 - i1 as f64 + g2, y0 - j1 as f64 + g2);
        let (x2, y2) = (x0 - 1.0 + 2.0 * g2, y0 - 1.0 + 2.0 * g2);
        let (ii, jj) = (i & 255, j & 255);
        let gi0 = perm(seed, ii + perm(seed, jj)) as usize % 12;
        let gi1 = perm(seed, ii + i1 + perm(seed, jj + j1)) as usize % 12;
        let gi2 = perm(seed, ii + 1 + perm(seed, jj + 1)) as usize % 12;
        let corner = |x: f64, y: f64, index: usize| {
            let mut t = 0.5 - x * x - y * y;
            if t < 0.0 {
                0.0
            } else {
                t *= t;
                t * t * (GRAD3[index][0] as f64 * x + GRAD3[index][1] as f64 * y)
            }
        };
        70.0 * (corner(x0, y0, gi0) + corner(x1, y1, gi1) + corner(x2, y2, gi2))
    }
    pub fn raw3d(seed: i32, x: f64, y: f64, z: f64) -> f64 {
        let s = (x + y + z) * (1.0 / 3.0);
        let (i, j, k) = (fastfloor(x + s), fastfloor(y + s), fastfloor(z + s));
        let g3 = 1.0 / 6.0;
        let t = i.wrapping_add(j).wrapping_add(k) as f64 * g3;
        let (x0, y0, z0) = (x - (i as f64 - t), y - (j as f64 - t), z - (k as f64 - t));
        let (c1, c2) = if x0 >= y0 {
            if y0 >= z0 {
                ([1, 0, 0], [1, 1, 0])
            } else if x0 >= z0 {
                ([1, 0, 0], [1, 0, 1])
            } else {
                ([0, 0, 1], [1, 0, 1])
            }
        } else if y0 < z0 {
            ([0, 0, 1], [0, 1, 1])
        } else if x0 < z0 {
            ([0, 1, 0], [0, 1, 1])
        } else {
            ([0, 1, 0], [1, 1, 0])
        };
        let (ii, jj, kk) = (i & 255, j & 255, k & 255);
        let mut result = 0.0;
        for (corner, [a, b, c]) in [[0, 0, 0], c1, c2, [1, 1, 1]].into_iter().enumerate() {
            let (x, y, z) = if corner == 0 {
                (x0, y0, z0)
            } else {
                (
                    x0 - a as f64 + corner as f64 * g3,
                    y0 - b as f64 + corner as f64 * g3,
                    z0 - c as f64 + corner as f64 * g3,
                )
            };
            let index = perm(seed, ii + a + perm(seed, jj + b + perm(seed, kk + c))) as usize % 12;
            let mut t = 0.6 - x * x - y * y - z * z;
            let n = if t < 0.0 {
                0.0
            } else {
                t *= t;
                t * t
                    * (GRAD3[index][0] as f64 * x
                        + GRAD3[index][1] as f64 * y
                        + GRAD3[index][2] as f64 * z)
            };
            result += n;
        }
        32.0 * result
    }
    pub fn raw4d(x: f64, y: f64, z: f64, w: f64) -> f64 {
        let f4 = (5.0_f64.sqrt() - 1.0) / 4.0;
        let g4 = (5.0 - 5.0_f64.sqrt()) / 20.0;
        let s = (x + y + z + w) * f4;
        let (i, j, k, l) = (
            fastfloor(x + s),
            fastfloor(y + s),
            fastfloor(z + s),
            fastfloor(w + s),
        );
        let t = i.wrapping_add(j).wrapping_add(k).wrapping_add(l) as f64 * g4;
        let (x0, y0, z0, w0) = (
            x - (i as f64 - t),
            y - (j as f64 - t),
            z - (k as f64 - t),
            w - (l as f64 - t),
        );
        let index = usize::from(x0 > y0) * 32
            + usize::from(x0 > z0) * 16
            + usize::from(y0 > z0) * 8
            + usize::from(x0 > w0) * 4
            + usize::from(y0 > w0) * 2
            + usize::from(z0 > w0);
        let ranks = SIMPLEX[index];
        let (ii, jj, kk, ll) = (i & 255, j & 255, k & 255, l & 255);
        let mut result = 0.0;
        for corner in 0..5 {
            let offsets: [i32; 4] = if corner == 0 {
                [0; 4]
            } else if corner == 4 {
                [1; 4]
            } else {
                ranks.map(|rank| i32::from(rank >= 4 - corner))
            };
            let [a, b, c, d] = offsets;
            let (x, y, z, w) = if corner == 0 {
                (x0, y0, z0, w0)
            } else {
                (
                    x0 - a as f64 + corner as f64 * g4,
                    y0 - b as f64 + corner as f64 * g4,
                    z0 - c as f64 + corner as f64 * g4,
                    w0 - d as f64 + corner as f64 * g4,
                )
            };
            let gi = ((ii + a + (jj + b + (kk + c + (ll + d)))) % 32) as usize;
            let mut t = 0.6 - x * x - y * y - z * z - w * w;
            let n = if t < 0.0 {
                0.0
            } else {
                t *= t;
                t * t
                    * (GRAD4[gi][0] as f64 * x
                        + GRAD4[gi][1] as f64 * y
                        + GRAD4[gi][2] as f64 * z
                        + GRAD4[gi][3] as f64 * w)
            };
            result += n;
        }
        27.0 * result
    }
    pub fn noise2d(seed: i32, octaves: f64, persistence: f64, scale: f64, x: f64, y: f64) -> f32 {
        octave(octaves, persistence, scale, |frequency| {
            (Self::raw2d(seed, x * frequency, y * frequency) + 1.0) / 2.0
        })
    }
    pub fn noise3d(
        seed: i32,
        octaves: f64,
        persistence: f64,
        scale: f64,
        x: f64,
        y: f64,
        z: f64,
    ) -> f32 {
        octave(octaves, persistence, scale, |frequency| {
            (Self::raw3d(seed, x * frequency, y * frequency, z * frequency) + 1.0) / 2.0
        })
    }
    pub fn noise4d(
        octaves: f64,
        persistence: f64,
        scale: f64,
        x: f64,
        y: f64,
        z: f64,
        w: f64,
    ) -> f32 {
        octave(octaves, persistence, scale, |frequency| {
            Self::raw4d(x * frequency, y * frequency, z * frequency, w * frequency)
        })
    }
    pub fn raw_tiled(
        mut x: f64,
        mut y: f64,
        x1: f64,
        y1: f64,
        mut w: f64,
        mut h: f64,
        scl: f64,
    ) -> f64 {
        x /= scl;
        y /= scl;
        w /= scl;
        h /= scl;
        let (x2, y2) = (x1 + w, y1 + h);
        let (s, t) = (x / w, y / h);
        let (dx, dy) = (x2 - x1, y2 - y1);
        let pi = std::f32::consts::PI as f64;
        let pi2 = (std::f32::consts::PI * 2.0) as f64;
        Self::raw4d(
            x1 + (s * 2.0 * pi).cos() * dx / pi2,
            y1 + (t * 2.0 * pi).cos() * dy / pi2,
            x1 + (s * 2.0 * pi).sin() * dx / pi2,
            y1 + (t * 2.0 * pi).sin() * dy / pi2,
        )
    }
}
fn octave(octaves: f64, persistence: f64, mut frequency: f64, noise: impl Fn(f64) -> f64) -> f32 {
    let (mut total, mut amplitude, mut max_amplitude) = (0.0, 1.0, 0.0);
    let mut i = 0i32;
    while (i as f64) < octaves {
        total += noise(frequency) * amplitude;
        frequency *= 2.0;
        max_amplitude += amplitude;
        amplitude *= persistence;
        i = i.wrapping_add(1);
    }
    (total / max_amplitude) as f32
}
fn perm(seed: i32, x: i32) -> i32 {
    let mut x = (x & 255).wrapping_mul(0x45d9f3b);
    x = (((x as u32) >> 16) as i32 ^ x).wrapping_mul(0x45d9f3b_i32.wrapping_add(seed));
    x = (((x as u32) >> 16) as i32) ^ x;
    x & 255
}
fn fastfloor(x: f64) -> i32 {
    if x > 0.0 {
        x as i32
    } else {
        (x as i32).wrapping_sub(1)
    }
}
