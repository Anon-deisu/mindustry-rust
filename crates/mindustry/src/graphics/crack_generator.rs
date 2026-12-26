// Source: tools/src/mindustry/tools/Generators.java
//! The `cracks` image-packer pass, including its asymmetric radius-three median window.

use crate::arc::{math::Mathf, util::noise::Ridged};

use super::{block_renderer::BlockRenderer, unit_icons::RgbaImage};

pub fn generate_cracks() -> Vec<(String, RgbaImage)> {
    let mut regions = Vec::new();
    for size in 1..=BlockRenderer::MAX_CRACK_SIZE {
        let dim = size * 32;
        let steps = BlockRenderer::CRACK_REGIONS;
        for stage in 0..steps {
            let fract = stage as f32 / steps as f32;
            let mut image = RgbaImage::new(dim as u32, dim as u32);
            for x in 0..dim {
                for y in 0..dim {
                    let dst =
                        Mathf::dst(x as f32 / dim as f32, y as f32 / dim as f32, 0.5, 0.5) * 2.0;
                    if dst < 1.2
                        && Ridged::noise2d(1, x as f64, y as f64, 3, 0.5, (1.0f32 / 40.0) as f64)
                            - dst * (1.0 - fract)
                            > 0.16
                    {
                        image.set_raw(x as u32, y as u32, [255; 4]);
                    }
                }
            }

            let mut output = RgbaImage::new(image.width, image.height);
            let rad = 3;
            for x in 0..dim {
                for y in 0..dim {
                    let mut whites = 0;
                    let mut clears = 0;
                    for cx in -rad..rad {
                        for cy in -rad..rad {
                            let wx = (cx + x).clamp(0, dim - 1);
                            let wy = (cy + y).clamp(0, dim - 1);
                            if image.get_raw(wx as u32, wy as u32)[3] > 127 {
                                whites += 1;
                            } else {
                                clears += 1;
                            }
                        }
                    }
                    output.set_raw(
                        x as u32,
                        y as u32,
                        if whites >= clears { [255; 4] } else { [0; 4] },
                    );
                }
            }
            regions.push((format!("cracks-{size}-{stage}"), output));
        }
    }
    regions
}
