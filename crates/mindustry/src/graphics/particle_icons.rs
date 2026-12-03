// Source: tools/src/mindustry/tools/Generators.java
// Source: Arc/arc-core/src/arc/graphics/Pixmap.java
// Source: Arc/arc-core/src/arc/math/Mathf.java
//! Original pack-time splash and bubble frames, with integer pixel centers.
use super::unit_icons::RgbaImage;
use crate::arc::math::Mathf;

pub fn generate_splashes() -> Vec<(String, RgbaImage)> {
    let frames = 12;
    let size = 32;
    let mut output = Vec::with_capacity(frames);
    for i in 0..frames {
        let fin = i as f32 / frames as f32;
        let fout = 1.0 - fin;
        let stroke = 3.5 * fout;
        let radius = (size as f32 / 2.0) * fin;
        let mut image = RgbaImage::new(size, size);
        for x in 0..image.width {
            for y in 0..image.height {
                let distance =
                    Mathf::dst(x as f32, y as f32, size as f32 / 2.0, size as f32 / 2.0);
                if (distance - radius).abs() <= stroke {
                    image.set_raw(x, y, [255; 4]);
                }
            }
        }
        output.push((format!("splash-{i}"), image));
    }
    output
}

pub fn generate_bubbles() -> Vec<(String, RgbaImage)> {
    let frames = 16;
    let size = 40;
    let sqrt2 = Mathf::sqrt(2.0);
    let mut output = Vec::with_capacity(frames);
    for i in 0..frames {
        let fin = i as f32 / frames as f32;
        let fout = 1.0 - fin;
        let stroke = 3.5 * fout;
        let radius = (size as f32 / 2.0) * fin;
        let shine_length = radius / 2.5;
        let shine_radius = stroke * 1.5 + 0.3;
        let shine_x = size as f32 / 2.0 + shine_length / sqrt2;
        let shine_y = size as f32 / 2.0 - shine_length / sqrt2;
        let mut image = RgbaImage::new(size, size);
        for y in 0..image.height {
            for x in 0..image.width {
                let distance =
                    Mathf::dst(x as f32, y as f32, size as f32 / 2.0, size as f32 / 2.0);
                if (distance - radius).abs() <= stroke
                    || Mathf::within(x as f32, y as f32, shine_x, shine_y, shine_radius)
                {
                    image.set_raw(x, y, [255; 4]);
                }
            }
        }
        output.push((format!("bubble-{i}"), image));
    }
    output
}
