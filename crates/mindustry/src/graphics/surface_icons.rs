// Source: tools/src/mindustry/tools/Generators.java (gas-frames, scorches)
// Source: Arc/arc-core/src/arc/graphics/Pixmaps.java (median)
use super::unit_icons::RgbaImage;
use crate::{
    arc::{
        math::{Angles, Mathf, Rand, geom::Geometry},
        util::noise::Simplex,
    },
    type_::Liquid,
};

fn fluid_frame(gas: bool, x: f64, y: f64, key: i64) -> f32 {
    let (range, scale, second) = if gas {
        (200_000.0, 21.0, 0.3)
    } else {
        (1.0, 26.0, 0.5)
    };
    // Both axes reseed the same generator with the same key.
    let offset = Mathf::random_seed_max(key, range) as f64;
    let noise = |scale| Simplex::raw_tiled(x, y, offset, offset, 31.0, 31.0, scale);
    ((noise(scale) + noise(scale / 1.5) * second) / (1.0 + second)) as f32
}

fn fluid(gas: bool, x: f64, y: f64, frame: f32) -> f32 {
    if gas {
        let progress = frame * 4.0;
        let key = progress as i64;
        let alpha = Mathf::lerp(
            fluid_frame(true, x, y, key),
            fluid_frame(true, x, y, (key + 1) % 4),
            progress % 1.0,
        );
        0.56 + (1.0 - 0.56) * alpha
    } else {
        let slide = (frame * 32.0) as f64;
        let alpha = fluid_frame(false, (x + slide) % 32.0, (y + slide) % 32.0, 2);
        if alpha >= 0.3 { 1.0 } else { 0.84 }
    }
}

pub fn generate_fluid_frames(stencil: &RgbaImage) -> Vec<(String, RgbaImage)> {
    let mut frames = Vec::new();
    for (name, gas) in [("liquid", false), ("gas", true)] {
        for index in 0..Liquid::ANIMATION_FRAMES {
            let frame = index as f32 / Liquid::ANIMATION_FRAMES as f32;
            let mut image = stencil.clone();
            for x in 0..image.width {
                for y in 0..image.height {
                    if stencil.get_raw(x, y)[3] > 128 {
                        let alpha = fluid(gas, x as f64, y as f64, frame);
                        image.set_raw(x, y, [255, 255, 255, (alpha * 255.0) as i32 as u8]);
                    }
                }
            }
            frames.push((format!("fluid-{name}-{index}"), image));
        }
    }
    frames
}

struct ScorchGenerator {
    size: i32,
    seed: i32,
    scale: f64,
    octaves: f64,
    persistence: f64,
    noise_scale: f64,
}

impl ScorchGenerator {
    fn new(level: i32, random: &mut Rand) -> Self {
        let size = 80 + level * 30;
        let ss = level as f64 * 30.0 / 20.0;
        Self {
            size,
            seed: random.random_int_max(100_000),
            scale: (size as f32 / 80.0 * 18.0) as f64 + random.random(-3.0, 3.0) as f64
                - ss * 2.0,
            octaves: 4.0 + ss / 3.0,
            persistence: 0.4 + ss / 10.0 / 5.0,
            noise_scale: 4.5 - random.random_max(1.0) as f64,
        }
    }

    fn noise(&self, angle: f32) -> f64 {
        let radius = self.size as f32 / 2.0;
        let value = Simplex::noise2d(
            self.seed,
            self.octaves,
            self.persistence,
            1.0 / self.scale,
            (Angles::trnsx(angle, radius) + radius) as f64,
            (Angles::trnsy(angle, radius) + radius) as f64,
        ) as f64;
        value.powi(2)
    }

    fn generate(&self) -> RgbaImage {
        let mut image = RgbaImage::new(self.size as u32, self.size as u32);
        let half = (self.size / 2) as f32;
        for x in 0..self.size {
            for y in 0..self.size {
                let dst = (Mathf::dst(x as f32, y as f32, half, half) / half) as f64;
                let angle = Angles::angle_between(x as f32, y as f32, half, half);
                let scaled = (dst - 0.5).abs() * 5.0 + 2.0 - self.noise(angle) * self.noise_scale;
                if scaled < 1.5 {
                    image.set_raw(x as u32, y as u32, [255; 4]);
                }
            }
        }
        image
    }
}

/// Pixmaps.median(out, 2, 0.75) sorts signed RGBA integers: white (-1)
/// precedes transparent (0), so the selected rank is white iff inside its run.
fn scorch_median(input: &RgbaImage) -> RgbaImage {
    let mut output = RgbaImage::new(input.width, input.height);
    let (width, height) = (input.width as i32, input.height as i32);
    for x in 0..width {
        for y in 0..height {
            let (mut white, mut count) = (0, 0);
            Geometry::circle_bounded(x, y, width, height, 2, |cx, cy| {
                count += 1;
                if input.get_raw(cx as u32, cy as u32)[3] != 0 {
                    white += 1;
                }
            });
            if white > count * 3 / 4 {
                output.set_raw(x as u32, y as u32, [255; 4]);
            }
        }
    }
    output
}

pub fn generate_scorches() -> Vec<(String, RgbaImage)> {
    // The image packer has its own random stream, separate from simulation RNG.
    let mut random = Rand::default();
    let mut images = Vec::new();
    for level in 0..10 {
        for variant in 0..3 {
            let image = ScorchGenerator::new(level, &mut random).generate();
            images.push((format!("scorch-{level}-{variant}"), scorch_median(&image)));
        }
    }
    images
}
