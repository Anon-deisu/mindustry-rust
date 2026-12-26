// Source: arc-core/src/arc/util/noise/Ridged.java
use super::vector_table::RANDOM_VECTORS;

pub struct Ridged;

impl Ridged {
    pub fn noise2d(
        seed: i32,
        x: f64,
        y: f64,
        octaves: i32,
        persistence: f64,
        frequency: f64,
    ) -> f32 {
        let (mut x1, mut y1) = (x * frequency, y * frequency);
        let (mut value, mut weight, mut spectral_weight) = (0.0, 1.0, 1.0);
        for octave in 0..octaves {
            let (nx, ny) = (range(x1), range(y1));
            let x0 = if nx > 0.0 {
                nx as i32
            } else {
                (nx as i32).wrapping_sub(1)
            };
            let y0 = if ny > 0.0 {
                ny as i32
            } else {
                (ny as i32).wrapping_sub(1)
            };
            let (x2, y2) = (x0.wrapping_add(1), y0.wrapping_add(1));
            let (xs, ys) = (scurve5(nx - x0 as f64), scurve5(ny - y0 as f64));
            let octave_seed = seed.wrapping_add(octave) & 0x7fffffff;
            let ix0 = lerp(
                gradient2d(nx, ny, x0, y0, octave_seed),
                gradient2d(nx, ny, x2, y0, octave_seed),
                xs,
            );
            let ix1 = lerp(
                gradient2d(nx, ny, x0, y2, octave_seed),
                gradient2d(nx, ny, x2, y2, octave_seed),
                xs,
            );
            let mut signal = 1.0 - lerp(ix0, ix1, ys).abs();
            signal *= signal;
            signal *= weight;
            weight = (signal * 2.0).clamp(0.0, 1.0);
            value += signal * spectral_weight;
            spectral_weight *= persistence;
            x1 *= 2.0;
            y1 *= 2.0;
        }
        (value * 1.25 - 1.0) as f32
    }

    pub fn noise3d(seed: i32, x: f64, y: f64, z: f64, octaves: i32, frequency: f32) -> f32 {
        let (mut x1, mut y1, mut z1) = (
            x * frequency as f64,
            y * frequency as f64,
            z * frequency as f64,
        );
        let (mut value, mut weight, mut spectral_weight) = (0.0, 1.0, 1.0);
        for octave in 0..octaves {
            let (nx, ny, nz) = (range(x1), range(y1), range(z1));
            let x0 = if nx > 0.0 {
                nx as i32
            } else {
                (nx as i32).wrapping_sub(1)
            };
            let y0 = if ny > 0.0 {
                ny as i32
            } else {
                (ny as i32).wrapping_sub(1)
            };
            let z0 = if nz > 0.0 {
                nz as i32
            } else {
                (nz as i32).wrapping_sub(1)
            };
            let (x2, y2, z2) = (x0.wrapping_add(1), y0.wrapping_add(1), z0.wrapping_add(1));
            let (xs, ys, zs) = (
                scurve5(nx - x0 as f64),
                scurve5(ny - y0 as f64),
                scurve5(nz - z0 as f64),
            );
            let octave_seed = seed.wrapping_add(octave) & 0x7fffffff;
            let ix0 = lerp(
                gradient3d(nx, ny, nz, x0, y0, z0, octave_seed),
                gradient3d(nx, ny, nz, x2, y0, z0, octave_seed),
                xs,
            );
            let ix1 = lerp(
                gradient3d(nx, ny, nz, x0, y2, z0, octave_seed),
                gradient3d(nx, ny, nz, x2, y2, z0, octave_seed),
                xs,
            );
            let iy0 = lerp(ix0, ix1, ys);
            let ix0 = lerp(
                gradient3d(nx, ny, nz, x0, y0, z2, octave_seed),
                gradient3d(nx, ny, nz, x2, y0, z2, octave_seed),
                xs,
            );
            let ix1 = lerp(
                gradient3d(nx, ny, nz, x0, y2, z2, octave_seed),
                gradient3d(nx, ny, nz, x2, y2, z2, octave_seed),
                xs,
            );
            let iy1 = lerp(ix0, ix1, ys);
            let mut signal = 1.0 - lerp(iy0, iy1, zs).abs();
            signal *= signal;
            signal *= weight;
            weight = (signal * 2.0).clamp(0.0, 1.0);
            value += signal * spectral_weight;
            spectral_weight *= 0.5;
            x1 *= 2.0;
            y1 *= 2.0;
            z1 *= 2.0;
        }
        (value * 1.25 - 1.0) as f32
    }
}

fn range(value: f64) -> f64 {
    if value >= 1073741824.0 {
        2.0 * (value % 1073741824.0) - 1073741824.0
    } else if value <= -1073741824.0 {
        2.0 * (value % 1073741824.0) + 1073741824.0
    } else {
        value
    }
}

fn gradient2d(fx: f64, fy: f64, ix: i32, iy: i32, seed: i32) -> f64 {
    let mut index = 1619i32
        .wrapping_mul(ix)
        .wrapping_add(31337i32.wrapping_mul(iy))
        .wrapping_add(1013i32.wrapping_mul(seed));
    index ^= index >> 8;
    let index = ((index & 0xff) * 3) as usize;
    (RANDOM_VECTORS[index] * (fx - ix as f64) + RANDOM_VECTORS[index + 1] * (fy - iy as f64)) * 2.12
}

fn gradient3d(fx: f64, fy: f64, fz: f64, ix: i32, iy: i32, iz: i32, seed: i32) -> f64 {
    let mut index = 1619i32
        .wrapping_mul(ix)
        .wrapping_add(31337i32.wrapping_mul(iy))
        .wrapping_add(6971i32.wrapping_mul(iz))
        .wrapping_add(1013i32.wrapping_mul(seed));
    index ^= index >> 8;
    let index = ((index & 0xff) * 3) as usize;
    (RANDOM_VECTORS[index] * (fx - ix as f64)
        + RANDOM_VECTORS[index + 1] * (fy - iy as f64)
        + RANDOM_VECTORS[index + 2] * (fz - iz as f64))
        * 2.12
}

fn lerp(from: f64, to: f64, alpha: f64) -> f64 {
    (1.0 - alpha) * from + alpha * to
}
fn scurve5(value: f64) -> f64 {
    let a3 = value * value * value;
    let a4 = a3 * value;
    let a5 = a4 * value;
    6.0 * a5 - 15.0 * a4 + 10.0 * a3
}
