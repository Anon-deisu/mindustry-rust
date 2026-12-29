// Source: Arc/arc-core/src/arc/util/noise/VoronoiNoise.java
use super::noise::JavaRandom;
use crate::arc::math::Rand;

pub struct VoronoiNoise {
    pub seed: i64,
    pub use_distance: bool,
    use_manhattan: bool,
}

impl VoronoiNoise {
    pub fn new(seed: i64, use_manhattan: bool) -> Self {
        Self {
            seed,
            use_distance: false,
            use_manhattan,
        }
    }

    fn value_noise(coordinates: i32, seed: i64) -> f64 {
        let n = (i64::from(coordinates).wrapping_add(seed.wrapping_mul(1013))) & 0x7fff_ffff;
        let n = (n >> 13) ^ n;
        let coefficient = n
            .wrapping_mul(n)
            .wrapping_mul(60_493)
            .wrapping_add(19_990_303);
        let value = n.wrapping_mul(coefficient).wrapping_add(1_376_312_589);
        1.0 - (value & 0x7fff_ffff) as f64 / 1_073_741_824.0
    }

    pub fn value_noise_2d(x: i32, z: i32, seed: i64) -> f64 {
        Self::value_noise(x.wrapping_mul(1619).wrapping_add(z.wrapping_mul(6971)), seed)
    }

    pub fn value_noise_3d(x: i32, y: i32, z: i32, seed: i64) -> f64 {
        Self::value_noise(
            x.wrapping_mul(1619)
                .wrapping_add(y.wrapping_mul(31_337))
                .wrapping_add(z.wrapping_mul(6971)),
            seed,
        )
    }

    fn cells(value: f64) -> std::ops::RangeInclusive<i32> {
        let center = if value > 0.0 {
            value as i32
        } else {
            (value as i32).wrapping_sub(1)
        };
        center.wrapping_sub(2)..=center.wrapping_add(2)
    }

    pub fn noise2d(&self, x: f64, z: f64, frequency: f64) -> f64 {
        let (x, z) = (x * frequency, z * frequency);
        let z_seed = Rand::new(self.seed).next_long();
        let mut minimum = 32_000_000.0;
        let mut candidate = [0.0, 0.0];
        for cz in Self::cells(z) {
            for cx in Self::cells(x) {
                let px = cx as f64 + Self::value_noise_2d(cx, cz, self.seed);
                let pz = cz as f64 + Self::value_noise_2d(cx, cz, z_seed);
                let (dx, dz) = (px - x, pz - z);
                let distance = dx * dx + dz * dz;
                if distance < minimum {
                    minimum = distance;
                    candidate = [px, pz];
                }
            }
        }
        let [px, pz] = candidate;
        if !self.use_distance {
            Self::value_noise_2d(px.floor() as i32, pz.floor() as i32, self.seed)
        } else if self.use_manhattan {
            (px - x) + (pz - z)
        } else {
            let (dx, dz) = (px - x, pz - z);
            (dx * dx + dz * dz).sqrt() / std::f64::consts::SQRT_2
        }
    }

    pub fn noise3d(&self, x: f64, y: f64, z: f64, frequency: f64) -> f64 {
        let (x, y, z) = (x * frequency, y * frequency, z * frequency);
        // Unlike the 2D overload, the 3D path advances java.util.Random for each cell.
        let mut random = JavaRandom::new(self.seed);
        let mut minimum = 32_000_000.0;
        let mut candidate = [0.0, 0.0, 0.0];
        for cz in Self::cells(z) {
            for cy in Self::cells(y) {
                for cx in Self::cells(x) {
                    let px = cx as f64 + Self::value_noise_3d(cx, cy, cz, self.seed);
                    let py = cy as f64 + Self::value_noise_3d(cx, cy, cz, random.next_long());
                    let pz = cz as f64 + Self::value_noise_3d(cx, cy, cz, random.next_long());
                    let (dx, dy, dz) = (px - x, py - y, pz - z);
                    let distance = dx * dx + dy * dy + dz * dz;
                    if distance < minimum {
                        minimum = distance;
                        candidate = [px, py, pz];
                    }
                }
            }
        }
        let [px, py, pz] = candidate;
        if !self.use_distance {
            Self::value_noise_3d(px.floor() as i32, py.floor() as i32, pz.floor() as i32, self.seed)
        } else if self.use_manhattan {
            (px - x) + (py - y) + (pz - z)
        } else {
            let (dx, dy, dz) = (px - x, py - y, pz - z);
            (dx * dx + dy * dy + dz * dz).sqrt() / 3.0_f64.sqrt()
        }
    }
}
