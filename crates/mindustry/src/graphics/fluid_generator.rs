// Source: tools/src/mindustry/tools/Generators.java (fluid, gasFrame, liquidFrame, gas-frames)
use super::unit_icons::RgbaImage;
use crate::{
    arc::{math::Mathf, util::noise::Simplex},
    type_::Liquid,
};

/// Generates the original fluid atlas regions from the raw fluid stencil.
pub fn generate_fluid_frames(base: &RgbaImage) -> Vec<(String, RgbaImage)> {
    let mut frames = Vec::with_capacity(Liquid::ANIMATION_FRAMES as usize * 2);
    for (kind, gas) in [("liquid", false), ("gas", true)] {
        for index in 0..Liquid::ANIMATION_FRAMES {
            let frame = index as f32 / Liquid::ANIMATION_FRAMES as f32;
            let mut image = base.clone();
            for x in 0..image.width {
                for y in 0..image.height {
                    if image.get_raw(x, y)[3] > 128 {
                        let alpha = fluid(gas, x as f64, y as f64, frame);
                        // Color.rgba8888 truncates alpha * 255 to a Java int.
                        image.set_raw(x, y, [255, 255, 255, (alpha * 255.0) as i32 as u8]);
                    }
                }
            }
            frames.push((format!("fluid-{kind}-{index}"), image));
        }
    }
    frames
}

fn fluid(gas: bool, x: f64, y: f64, frame: f32) -> f32 {
    let keyframes = if gas { 4 } else { 3 };
    let current = (frame * keyframes as f32) as i32;
    let next = (current + 1) % keyframes;
    let progress = (frame * keyframes as f32) % 1.0;
    if gas {
        let minimum = 0.56_f32;
        let interpolated = Mathf::lerp(
            gas_frame(x, y, current) as f32,
            gas_frame(x, y, next) as f32,
            progress,
        );
        minimum + (1.0 - minimum) * interpolated
    } else {
        let minimum = 0.84_f32;
        // Java evaluates frame * 32 as float before promoting it to double.
        let offset = (frame * 32.0) as f64;
        let rx = (x + offset) % 32.0;
        let ry = (y + offset) % 32.0;
        let interpolated = liquid_frame(rx, ry, 2) as f32;
        minimum + if interpolated >= 0.3 { 1.0 - minimum } else { 0.0 }
    }
}

fn gas_frame(x: f64, y: f64, frame: i32) -> f64 {
    let ox = Mathf::random_seed_max(frame as i64, 200_000.0) as f64;
    let oy = Mathf::random_seed_max(frame as i64, 200_000.0) as f64;
    let scale = 21.0;
    let second = 0.3;
    (Simplex::raw_tiled(x, y, ox, oy, 31.0, 31.0, scale)
        + Simplex::raw_tiled(x, y, ox, oy, 31.0, 31.0, scale / 1.5) * second)
        / (1.0 + second)
}

fn liquid_frame(x: f64, y: f64, frame: i32) -> f64 {
    let ox = Mathf::random_seed_max(frame as i64, 1.0) as f64;
    let oy = Mathf::random_seed_max(frame as i64, 1.0) as f64;
    let scale = 26.0;
    let second = 0.5;
    (Simplex::raw_tiled(x, y, ox, oy, 31.0, 31.0, scale)
        + Simplex::raw_tiled(x, y, ox, oy, 31.0, 31.0, scale / 1.5) * second)
        / (1.0 + second)
}
