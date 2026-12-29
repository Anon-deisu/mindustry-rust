// Source: tools/src/mindustry/tools/IconConverter.java
use crate::{Result, files};
use image::RgbaImage;
use std::{fmt::Write, fs, path::Path, process::Command, time::Instant};

/// Marching squares is evaluated bottom-up, whereas both PNG and SVG have
/// top-left origins. The SVG paths are offset by a half pixel on both axes.
pub fn convert(pixmap: &RgbaImage) -> String {
    let (width, height) = pixmap.dimensions();
    let mut out = format!("<svg width=\"{width}\" height=\"{height}\">\n");
    let sample = |x: i32, y: i32| -> u8 {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            return 0;
        }
        u8::from(pixmap.get_pixel(x as u32, height - 1 - y as u32)[3] != 0)
    };
    for x in -1..width as i32 {
        for y in -1..height as i32 {
            let index = sample(x, y) << 3
                | sample(x + 1, y) << 2
                | sample(x + 1, y + 1) << 1
                | sample(x, y + 1);
            let left = x as f32;
            let bottom = y as f32;
            let (right, top) = (left + 1.0, bottom + 1.0);
            let (mx, my) = (left + 0.5, bottom + 0.5);
            let tri = |out: &mut String, points: [[f32; 2]; 3]| {
                let [[a, b], [c, d], [e, f]] =
                    points.map(|[x, y]| [x + 0.5, height as f32 - (y + 0.5)]);
                writeln!(out, "<polygon points=\"{a:.1},{b:.1} {c:.1},{d:.1} {e:.1},{f:.1}\" style=\"fill:white\" />").unwrap();
            };
            let rect = |out: &mut String, x: f32, y: f32, w: f32, h: f32| {
                let (x, y) = (x + 0.5, height as f32 - (y + 0.5) - h);
                writeln!(out, "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" style=\"fill:white\" />").unwrap();
            };
            let tl = [[left, my], [left, top], [mx, top]];
            let tr = [[mx, top], [right, top], [right, my]];
            let br = [[mx, bottom], [right, bottom], [right, my]];
            let bl = [[left, bottom], [left, my], [mx, bottom]];
            let inv_bl = [[left, my], [mx, my], [mx, bottom]];
            let inv_br = [[mx, bottom], [mx, my], [right, my]];
            let inv_tl = [[left, my], [mx, my], [mx, top]];
            let inv_tr = [[mx, top], [mx, my], [right, my]];
            match index {
                0 => {}
                1 => tri(&mut out, tl),
                2 => tri(&mut out, tr),
                3 => rect(&mut out, left, my, 1.0, 0.5),
                4 => tri(&mut out, br),
                5 => {
                    tri(&mut out, inv_bl);
                    tri(&mut out, inv_tr);
                    rect(&mut out, left, my, 0.5, 0.5);
                    rect(&mut out, mx, bottom, 0.5, 0.5);
                }
                6 => rect(&mut out, mx, bottom, 0.5, 1.0),
                7 => {
                    tri(&mut out, inv_bl);
                    rect(&mut out, left, my, 1.0, 0.5);
                    rect(&mut out, mx, bottom, 0.5, 0.5);
                }
                8 => tri(&mut out, bl),
                9 => rect(&mut out, left, bottom, 0.5, 1.0),
                10 => {
                    tri(&mut out, inv_br);
                    tri(&mut out, inv_tl);
                    rect(&mut out, mx, my, 0.5, 0.5);
                    rect(&mut out, left, bottom, 0.5, 0.5);
                }
                11 => {
                    tri(&mut out, inv_br);
                    rect(&mut out, left, my, 1.0, 0.5);
                    rect(&mut out, left, bottom, 0.5, 0.5);
                }
                12 => rect(&mut out, left, bottom, 1.0, 0.5),
                13 => {
                    tri(&mut out, inv_tr);
                    rect(&mut out, left, bottom, 1.0, 0.5);
                    rect(&mut out, left, my, 0.5, 0.5);
                }
                14 => {
                    tri(&mut out, inv_tl);
                    rect(&mut out, left, bottom, 1.0, 0.5);
                    rect(&mut out, mx, my, 0.5, 0.5);
                }
                15 => rect(&mut out, left, bottom, 1.0, 1.0),
                _ => unreachable!(),
            }
        }
    }
    out.push_str("</svg>");
    out
}

pub fn convert_all(raw: &Path) -> Result<()> {
    let start = Instant::now();
    println!("Converting icons...");
    let input = fs::read_dir(raw.join("icons"))?;
    let fontgen = std::path::absolute(raw.join("fontgen"))?;
    let icons = fontgen.join("icons");
    let parts = fontgen.join("icon_parts");
    for output in [&icons, &parts] {
        if output.exists() {
            fs::remove_dir_all(output)?;
        }
        fs::create_dir_all(output)?;
    }
    let mut inkscape = Command::new("inkscape");
    inkscape.args([
        "--batch-process",
        "--actions",
        "select-all; path-union; fit-canvas-to-selection; export-overwrite; export-do",
    ]);
    for file in input {
        let path = file?.path();
        if path.extension().is_some_and(|ext| ext == "png") {
            let name = path
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap()
                .replace("icon-", "")
                + ".svg";
            let dst = icons.join(&name);
            fs::write(&dst, convert(&image::open(&path)?.into_rgba8()))?;
            fs::copy(&dst, parts.join(&name))?;
            inkscape.arg(dst);
        }
    }
    let extra = fontgen.join("extra");
    if extra.is_dir() {
        for path in files(&extra)? {
            fs::copy(&path, icons.join(path.file_name().unwrap()))?;
        }
    }
    println!("Merging paths...");
    let status = inkscape.status()?;
    if !status.success() {
        return Err(format!("Inkscape: {status}").into());
    }
    println!(
        "Done converting icons in {}s.",
        start.elapsed().as_secs_f32()
    );
    Ok(())
}
