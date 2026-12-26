// Source: core/src/mindustry/graphics/LoadRenderer.java
// GPU resources and the actual asset queue are owned by the native startup host.
use super::{
    Pal,
    draw::{DrawList, FontKind, Primitive, align},
    g3d::{
        mesh_builder::{MeshData, build_planet_grid},
        planet_grid::PlanetGrid,
    },
};
use crate::arc::{
    graphics::Color,
    math::{Angles, Mathf, WindowedMean},
};
use std::sync::Arc;

/// Measurements of the loaded tech font's GlyphLayout, not Label preferred size.
pub trait LoadTextMetrics {
    fn width(&self, text: &str) -> f32;
    fn height(&self, text: &str) -> f32;
    fn line_height(&self) -> f32;
}

#[derive(Clone, Copy, Debug)]
pub struct LoadedAsset<'a> {
    pub name: &'a str,
    pub type_name: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadPlatform {
    Windows,
    Linux,
    Mac,
    Other,
}

/// All values come from the current startup process and the same asset manager.
pub struct LoadMetrics<'a> {
    pub cores: usize,
    pub gles: bool,
    /// The real process allocator's live bytes. No JVM heap exists in this port.
    /// None means that this native host has not supplied a heap counter.
    pub heap_bytes: Option<u64>,
    pub version_build: i32,
    pub version_modifier: &'a str,
    pub version_build_string: &'a str,
    pub platform: LoadPlatform,
    pub save_slots: Option<usize>,
    pub settings_keys: usize,
    pub mods_count: Option<usize>,
    pub gl_major: i32,
    pub gl_minor: i32,
}

pub struct LoadInput<'a> {
    pub size: [u32; 2],
    pub ui_scale: f32,
    pub now_millis: i64,
    pub assets_ready: bool,
    pub loaded_count: usize,
    pub loaded_assets: &'a [LoadedAsset<'a>],
    pub progress: f32,
    pub current_loading: Option<&'a str>,
    pub username: &'a str,
    pub metrics: LoadMetrics<'a>,
    pub render_stencil: bool,
    pub tech_font: Option<&'a dyn LoadTextMetrics>,
}

/// Steps preserve the original flush, viewport and stencil order. Draw geometry is
/// local to its viewport; the GPU must not scale it through the gameplay camera.
pub enum LoadStep {
    Draw {
        viewport: [i32; 4],
        list: DrawList,
    },
    StencilBegin {
        viewport: [i32; 4],
        polygon: Vec<[f32; 2]>,
    },
    StencilEnd,
    Planet {
        viewport: [i32; 4],
        mesh: Arc<MeshData>,
        camera_position: [f32; 3],
        fov: f32,
    },
}

pub struct LoadFrame {
    pub size: [u32; 2],
    pub steps: Vec<LoadStep>,
}

pub struct LoadRenderer {
    asset_text: String,
    last_length: Option<usize>,
    render_times: WindowedMean,
    last_frame_time: Option<i64>,
    mesh: Arc<MeshData>,
    tech_font_color: Color,
}

impl Default for LoadRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadRenderer {
    pub fn new() -> Self {
        let grid = PlanetGrid::create(2);
        Self {
            asset_text: String::new(),
            last_length: None,
            render_times: WindowedMean::new(20),
            last_frame_time: None,
            mesh: Arc::new(build_planet_grid(&grid, red_color(), 1.0)),
            tech_font_color: Color::WHITE,
        }
    }

    pub fn asset_text(&self) -> &str {
        &self.asset_text
    }

    pub fn draw(&mut self, input: &LoadInput<'_>) -> LoadFrame {
        let previous = self.last_frame_time.unwrap_or(input.now_millis);
        self.render_times
            .add(input.now_millis.wrapping_sub(previous) as f32 / 1000.0);
        self.last_frame_time = Some(input.now_millis);
        let color = orange_color();
        let color_red = red_color();
        let red = format!("[#{color_red}]");
        let orange = format!("[#{color}]");
        if self.last_length != Some(input.loaded_count) {
            self.asset_text.clear();
            for asset in input.loaded_assets {
                let is_red = asset.name.to_lowercase().contains("mod")
                    || asset.type_name.to_lowercase().contains("mod")
                    || asset.name.contains("preview");
                self.asset_text
                    .push_str(if is_red { &red } else { &orange });
                self.asset_text.push_str(
                    &asset
                        .name
                        .replace(input.username, "<<host>>")
                        .replace('/', "::"),
                );
                self.asset_text.push_str(&red);
                self.asset_text.push_str("::[]");
                self.asset_text.push_str(asset.type_name);
                self.asset_text.push('\n');
            }
            self.last_length = Some(input.loaded_count);
        }

        let [screen_w, screen_h] = input.size.map(|n| n as f32);
        let screen = [0, 0, input.size[0] as i32, input.size[1] as i32];
        let s = input.ui_scale;
        let stroke = 5.0 * s;
        let mut frame = LoadFrame {
            size: input.size,
            steps: Vec::new(),
        };
        let mut draw = fresh(stroke, color);
        let light_rad = screen_w.max(screen_h) * 0.6;
        let center_color = Color { a: 0.15, ..color };
        draw.color = Color::WHITE;
        for i in (0..20).step_by(2) {
            let outer = |n: i32| {
                [
                    screen_w / 2.0 + Angles::trnsx(18.0 * n as f32, light_rad),
                    screen_h / 2.0 + Angles::trnsy(18.0 * n as f32, light_rad),
                ]
            };
            draw.textured_quad(
                "white",
                [
                    [screen_w / 2.0, screen_h / 2.0],
                    outer(i),
                    outer(i + 1),
                    outer(i + 2),
                ],
                [center_color, Color::CLEAR, Color::CLEAR, Color::CLEAR],
            );
        }
        let space = s * 60.0;
        let dotw = (screen_w / space) as i32 / 2 + 1;
        let doth = (screen_h / space) as i32 / 2 + 1;
        draw.color = lerp(Pal::ACCENT, Color::BLACK, 0.9);
        for cx in -dotw..=dotw {
            for cy in -doth..=doth {
                line_poly(
                    &mut draw,
                    cx as f32 * space + screen_w / 2.0,
                    cy as f32 * space + screen_h / 2.0,
                    4,
                    space / 2.0,
                    0.0,
                );
            }
        }
        flush(&mut frame, screen, &mut draw);

        let source_h = screen_w / 1.94;
        let scale = if screen_h / screen_w > source_h / screen_w {
            1.0
        } else {
            screen_h / source_h
        };
        let size = [screen_w * scale, source_h * scale];
        let viewport = if screen_h > screen_w {
            screen
        } else {
            [
                (screen_w / 2.0 - size[0] / 2.0) as i32,
                (screen_h / 2.0 - size[1] / 2.0) as i32,
                size[0] as i32,
                size[1] as i32,
            ]
        };
        let w = viewport[2] as f32;
        let h = viewport[3] as f32;
        let rads = 110.0 * s;
        let rad = (w.min(h) / 3.1).min(w.min(h) / 2.0 - rads);
        let rad2 = rad + rads;
        let epad = 60.0 * s;
        let mpad = 100.0 * s;
        draw = fresh(stroke, color);
        line_poly(&mut draw, w / 2.0, h / 2.0, 4, rad, 0.0);
        line_poly(&mut draw, w / 2.0, h / 2.0, 4, rad2, 0.0);

        if let Some(font) = input.tech_font.filter(|_| input.render_stencil) {
            let mut pane_index = 0;
            for sx in [-1.0_f32, 1.0] {
                for sy in [-1.0_f32, 1.0] {
                    let y1 = h / 2.0 + sy * rad2;
                    let y2 = h / 2.0 + sy * 120.0;
                    let polygon = if w > h {
                        vec![
                            [w / 2.0 + sx * mpad, y1],
                            [w / 2.0 + (w / 2.0 - epad) * sx, y1],
                            [w / 2.0 + (w / 2.0 - epad) * sx, y2],
                            [w / 2.0 + sx * mpad + sx * (y2 - y1).abs(), y2],
                        ]
                    } else {
                        let py2 = h / 2.0 + (h / 2.0 - epad) * sy;
                        let testval = if sy < 0.0 { y2.min(y1) } else { y2.max(y1) };
                        if py2 * sy < testval * sy {
                            continue;
                        }
                        let edge = Mathf::clamp_range(
                            w / 2.0 + sx * (mpad + (y2 - y1).abs()),
                            stroke / 2.0,
                            w - stroke / 2.0,
                        );
                        vec![
                            [w / 2.0 + sx * mpad, y1],
                            [w / 2.0 + sx * mpad, py2],
                            [edge, py2],
                            [edge, y2],
                        ]
                    };
                    let minx = polygon.iter().fold(f32::MAX, |a, p| a.min(p[0]));
                    let miny = polygon.iter().fold(f32::MAX, |a, p| a.min(p[1]));
                    let maxx = polygon.iter().fold(0.0_f32, |a, p| a.max(p[0]));
                    let maxy = polygon.iter().fold(0.0_f32, |a, p| a.max(p[1]));
                    flush(&mut frame, viewport, &mut draw);
                    frame.steps.push(LoadStep::StencilBegin {
                        viewport,
                        polygon: polygon.clone(),
                    });
                    draw = fresh(stroke, color);
                    match pane_index {
                        0 => {
                            let height = font.height(&self.asset_text);
                            let previous = draw.color;
                            draw.color = self.tech_font_color;
                            text(
                                &mut draw,
                                &self.asset_text,
                                minx + 4.0,
                                maxy - 4.0 + (height - (maxy - miny)).max(0.0),
                                align::LEFT,
                            );
                            draw.color = previous;
                        }
                        1 => draw_bars(
                            &mut draw,
                            input,
                            font,
                            [minx, miny, maxx, maxy],
                            color,
                            color_red,
                        ),
                        2 => {
                            let barw = 30.0 * s;
                            let barspace = 40.0 * s;
                            let barpad = 10.0 * s;
                            // Preserve the original division precedence, not (maxx-minx)/barspace.
                            let bars = (maxx - minx / barspace) as i32 + 1;
                            let barmax = ((maxy - miny) / barspace) as i32;
                            for i in 0..bars {
                                let index = i % self.render_times.get_window_size() as i32;
                                let value = self.render_times.get(index);
                                let scale = Mathf::clamp(if !self.render_times.has_enough_data() {
                                    Mathf::random_seed(i as i64)
                                } else {
                                    value / self.render_times.mean() - 0.5
                                });
                                let dst = if scale > 0.8 { color_red } else { color };
                                let height = ((scale * barmax as f32) as i32).max(1);
                                let cx = maxx - barw / 2.0 - barpad - i as f32 * barspace;
                                for j in 0..barmax {
                                    draw.color = if j >= height {
                                        lerp(color, Color::BLACK, 0.7)
                                    } else {
                                        dst
                                    };
                                    fill_square(
                                        &mut draw,
                                        cx,
                                        miny + j as f32 * barspace + barw / 2.0 + barpad,
                                        barw / 2.0,
                                        0.0,
                                    );
                                }
                            }
                        }
                        3 => self.draw_planet_pane(
                            &mut frame, &mut draw, input, font, viewport, &polygon, maxx, maxy,
                            color, color_red,
                        ),
                        _ => unreachable!(),
                    }
                    flush(&mut frame, viewport, &mut draw);
                    frame.steps.push(LoadStep::StencilEnd);
                    draw = fresh(stroke, color);
                    draw.push(Primitive::Polyline {
                        points: polygon,
                        stroke,
                        closed: true,
                    });
                    pane_index += 1;
                }
            }
        }
        flush(&mut frame, viewport, &mut draw);

        draw = fresh(stroke, Color::BLACK);
        let bspace = s * 100.0;
        let bsize = s * 80.0;
        let bars = (screen_w / bspace / 2.0) as i32 + 1;
        let pscale = 1.0 / bars as f32;
        center_rect(
            &mut draw,
            screen_w / 2.0,
            screen_h / 2.0,
            screen_w,
            bsize * 1.5,
        );
        draw.color = color;
        line_rect(
            &mut draw,
            -10.0,
            screen_h / 2.0 - bsize * 1.5 / 2.0,
            screen_w + 20.0,
            bsize * 1.5,
        );
        for i in 1..bars {
            let cx = i as f32 * bspace;
            let fract = 1.0 - (i - 1) as f32 / (bars - 1) as f32;
            let alpha = if input.progress >= fract {
                1.0
            } else {
                Mathf::clamp((pscale - (fract - input.progress)) / pscale)
            };
            draw.color = lerp(Color::BLACK, color, alpha);
            for dir in [-1.0_f32, 1.0] {
                let width = bsize / 1.7;
                let skew = bsize / 2.0;
                let v = screen_w / 2.0 + cx * dir - width / 2.0;
                skew_rect(
                    &mut draw,
                    v + dir * skew,
                    screen_h / 2.0,
                    width,
                    bsize / 2.0,
                    -dir * skew,
                );
                skew_rect(
                    &mut draw,
                    v,
                    screen_h / 2.0 - bsize / 2.0,
                    width,
                    bsize / 2.0,
                    dir * skew,
                );
            }
        }
        let fract = 1.0 - (-1.0) / (bars - 1) as f32;
        let alpha = if input.progress >= fract {
            1.0
        } else {
            Mathf::clamp((pscale - (fract - input.progress)) / pscale)
        };
        draw.color = lerp(Color::BLACK, color, alpha);
        fill_square(&mut draw, screen_w / 2.0, screen_h / 2.0, bsize / 3.0, 45.0);
        if input.tech_font.is_some() {
            let name = input.current_loading.unwrap_or("system").to_lowercase();
            let key = if name.contains("script") {
                "scripts"
            } else if name.contains("content") {
                "content"
            } else if name.contains("mod") {
                "mods"
            } else if name.contains("msav") || name.contains("maps") {
                "map"
            } else if name.contains("ogg") || name.contains("mp3") {
                "sound"
            } else if name.contains("png") {
                "image"
            } else {
                "system"
            };
            let build = if input.metrics.version_build == 0 {
                "[init]"
            } else {
                input.metrics.version_build_string
            };
            let label = format!(
                "{red}[[[[ {key} ]]\n{orange}<{}  {build}>",
                input.metrics.version_modifier
            );
            draw.color = Pal::ACCENT;
            text(
                &mut draw,
                &label,
                screen_w / 2.0,
                screen_h / 2.0 + 110.0 * s,
                align::CENTER,
            );
            self.tech_font_color = Pal::ACCENT;
        }
        flush(&mut frame, screen, &mut draw);
        frame
    }

    fn draw_planet_pane(
        &self,
        frame: &mut LoadFrame,
        draw: &mut DrawList,
        input: &LoadInput<'_>,
        font: &dyn LoadTextMetrics,
        viewport: [i32; 4],
        polygon: &[[f32; 2]],
        maxx: f32,
        maxy: f32,
        color: Color,
        color_red: Color,
    ) {
        let s = input.ui_scale;
        let [vx, vy] = polygon[3];
        let vw = maxx - vx;
        let vh = maxy - vy;
        let cx = vx + vw / 2.0;
        let cy = vy + vh / 2.0;
        let vpad = 30.0 * s;
        let vcont = vw.min(vh);
        let vsize = vcont - vpad * 2.0;
        let rx = (vx + vw / 2.0 - vsize / 2.0) as i32;
        let ry = (vy + vh / 2.0 - vsize / 2.0) as i32;
        let rw = vsize as i32;
        let rh = vsize as i32;
        let vrad = vsize / 2.0 + vpad;
        if input.size[1] <= input.size[0] {
            let label = "<<ready>>";
            let text_width = font.width(label);
            let text_height = font.height(label);
            if text_width * 1.5 < vw {
                line_poly(
                    draw,
                    cx,
                    cy,
                    11 + (vsize / 2.0 * 0.4) as i32,
                    vsize / 2.0,
                    0.0,
                );
                if rw > 0 && rh > 0 {
                    // Mesh.render is immediate, while the circle remains in the
                    // SpriteBatch until the pane's final flush after viewport restore.
                    frame.steps.push(LoadStep::Planet {
                        viewport: [viewport[0] + rx, viewport[1] + ry, rw, rh],
                        mesh: self.mesh.clone(),
                        camera_position: [2.0, 0.0, 2.0],
                        fov: 42.0,
                    });
                }
                for i in 0..4 {
                    let angle = i as f32 * 90.0 + 45.0;
                    fill_poly(
                        draw,
                        cx + Angles::trnsx(angle, vrad),
                        cy + Angles::trnsy(angle, vrad),
                        3,
                        20.0 * s,
                        angle,
                    );
                }
                draw.color = Color::BLACK;
                center_rect(draw, cx, cy, text_width + 14.0 * s, text_height + 14.0 * s);
                draw.color = color;
                text(
                    draw,
                    label,
                    cx - text_width / 2.0,
                    cy + text_height / 2.0,
                    align::LEFT,
                );
                line_rect(draw, cx - vcont / 2.0, cy - vcont / 2.0, vcont, vcont);
                draw.line([vx, vy], [vx, vy + vh]);
                let pspace = 70.0 * s;
                let pcount = (vh / pspace / 2.0) as i32 + 2;
                let pw = (vw - vcont) / 2.0;
                let slope = pw / 2.0;
                for i in [-1.0_f32, 1.0] {
                    let px = cx + i * (vcont / 2.0 + pw / 2.0);
                    let xleft = px - pw / 2.0;
                    let xright = px + pw / 2.0;
                    for j in -2..pcount * 2 {
                        let py = vy + j as f32 * pspace * 2.0;
                        let ybot = py - slope;
                        let ytop = py + slope;
                        draw.quad([
                            [xleft, ybot],
                            [xleft, ybot + pspace],
                            [xright, ytop + pspace],
                            [xright, ytop],
                        ]);
                    }
                }
            } else {
                draw.line([vx, vy], [vx + vw, vy + vh]);
                draw.line([vx, vy + vh], [vx + vw, vy]);
            }
        }
        let trispace = 70.0 * s;
        let tpad = 5.0 * s;
        let tris = (vh / trispace) as i32 + 1;
        for tx in 0..tris {
            for ty in 0..tris {
                let x = vx - trispace / 2.0 - trispace * tx as f32 - tpad;
                let y = vy + vh - trispace / 2.0 - trispace * ty as f32 - tpad;
                let seed =
                    ((tx.wrapping_add(91) as i64) << 32) | (ty.wrapping_add(55) as u32 as i64);
                draw.color = if Mathf::random_seed(seed) < 0.5 * (1.0 - input.progress) {
                    color_red
                } else {
                    color
                };
                fill_square(draw, x, y, trispace / 2.5, 0.0);
                draw.color = Color::BLACK;
                fill_square(draw, x, y, trispace / 2.5 / std::f32::consts::SQRT_2, 0.0);
            }
        }
        draw.color = color;
    }
}

fn draw_bars(
    draw: &mut DrawList,
    input: &LoadInput<'_>,
    font: &dyn LoadTextMetrics,
    bounds: [f32; 4],
    color: Color,
    color_red: Color,
) {
    let m = &input.metrics;
    let heap = m.heap_bytes.map(|bytes| bytes as f32);
    let bars = [
        ("s_proc#", true, m.cores as f32 / 16.0, m.cores < 4),
        ("c_aprog", input.assets_ready, input.progress, false),
        ("g_vtype", true, if m.gles { 0.5 } else { 1.0 }, m.gles),
        (
            "s_mem#",
            heap.is_some(),
            heap.map_or(0.0, |n| n / 1024.0 / 1024.0 / 200.0),
            m.heap_bytes.is_some_and(|n| n > 1024 * 1024 * 110),
        ),
        (
            "v_ver#",
            m.version_build != 0,
            if m.version_build == -1 {
                0.3
            } else {
                (m.version_build as f32 - 103.0) / 10.0
            },
            m.version_modifier != "release",
        ),
        (
            "s_osv",
            true,
            match m.platform {
                LoadPlatform::Windows => 0.35,
                LoadPlatform::Linux => 0.9,
                LoadPlatform::Mac => 0.5,
                LoadPlatform::Other => 0.2,
            },
            m.platform == LoadPlatform::Mac,
        ),
        (
            "v_worlds#",
            m.save_slots.is_some(),
            m.save_slots.map_or(0.0, |n| n as f32 / 30.0),
            m.save_slots.is_some_and(|n| n > 30),
        ),
        (
            "c_datas#",
            m.settings_keys > 0,
            m.settings_keys as f32 / 50.0,
            m.settings_keys > 20,
        ),
        (
            "v_alterc",
            m.mods_count.is_some(),
            m.mods_count.map_or(0.0, |n| (n + 1) as f32 / 6.0),
            m.mods_count.is_some_and(|n| n > 0),
        ),
        (
            "g_vcomp#",
            true,
            (m.gl_major as f32 + m.gl_minor as f32 / 10.0) / 4.6,
            m.gl_major < 3 || (m.gl_major == 3 && m.gl_minor < 2),
        ),
    ];
    let [minx, miny, maxx, maxy] = bounds;
    let height = maxy - miny;
    let pad = input.ui_scale * 8.0;
    let used = (((height - pad) / (font.line_height() * 1.4)) as i32).min(bars.len() as i32);
    let space = (height - pad) / used as f32;
    let barheight = space * 0.8;
    for i in 0..used {
        let (label, valid, value, red) = bars[i as usize];
        if !valid {
            continue;
        }
        draw.color = if red { color_red } else { color };
        let y = maxy - i as f32 * space - pad - barheight;
        let width = Mathf::clamp(value);
        let base_width = if input.size[1] > input.size[0] {
            maxx - minx
        } else {
            maxx - minx - (maxy - y) - pad * 2.0 - input.ui_scale * 4.0
        };
        let cx = minx + pad;
        let top = y + barheight;
        line_rect(draw, cx, y, barheight, barheight);
        draw.quad([
            [cx + barheight, y],
            [cx + barheight, top],
            [cx + width * base_width + barheight, top],
            [cx + width * base_width, y],
        ]);
        draw.color = Color::BLACK;
        draw.quad([
            [cx + width * base_width + barheight, top],
            [cx + width * base_width, y],
            [cx + base_width, y],
            [cx + base_width + barheight, top],
        ]);
        text(
            draw,
            label,
            cx + barheight * 1.5,
            y + barheight / 2.0 + font.height(label) / 2.0,
            align::LEFT,
        );
    }
    draw.color = color;
}

fn fresh(stroke: f32, color: Color) -> DrawList {
    let mut draw = DrawList::new();
    draw.stroke = stroke;
    draw.color = color;
    draw
}
fn flush(frame: &mut LoadFrame, viewport: [i32; 4], draw: &mut DrawList) {
    let replacement = fresh(draw.stroke, draw.color);
    frame.steps.push(LoadStep::Draw {
        viewport,
        list: std::mem::replace(draw, replacement),
    });
}
fn text(draw: &mut DrawList, value: &str, x: f32, y: f32, halign: i32) {
    draw.text(value, [x, y], 1.0, 0.0, halign | align::TOP, FontKind::Tech);
}
fn orange_color() -> Color {
    lerp(Pal::ACCENT, Color::BLACK, 0.5)
}
fn red_color() -> Color {
    lerp(Pal::BREAK_INVALID, Color::BLACK, 0.3)
}
fn lerp(mut a: Color, b: Color, alpha: f32) -> Color {
    a.lerp(b, alpha);
    a
}
fn center_rect(draw: &mut DrawList, x: f32, y: f32, w: f32, h: f32) {
    draw.rect(x - w / 2.0, y - h / 2.0, w, h);
}
fn line_rect(draw: &mut DrawList, x: f32, y: f32, w: f32, h: f32) {
    let stroke = draw.stroke;
    draw.rect(x, y, w, stroke);
    draw.rect(x, y + h, w, -stroke);
    draw.rect(x + w, y, -stroke, h);
    draw.rect(x, y, stroke, h);
}
fn line_poly(draw: &mut DrawList, x: f32, y: f32, sides: i32, radius: f32, angle: f32) {
    let space = 360.0 / sides as f32;
    let hstep = draw.stroke / 2.0 / Mathf::cos_deg(space / 2.0);
    let r1 = radius - hstep;
    let r2 = radius + hstep;
    for i in 0..sides {
        let a = space * i as f32 + angle;
        let cos = Mathf::cos_deg(a);
        let sin = Mathf::sin_deg(a);
        let cos2 = Mathf::cos_deg(a + space);
        let sin2 = Mathf::sin_deg(a + space);
        draw.quad([
            [x + r1 * cos, y + r1 * sin],
            [x + r1 * cos2, y + r1 * sin2],
            [x + r2 * cos2, y + r2 * sin2],
            [x + r2 * cos, y + r2 * sin],
        ]);
    }
}
fn fill_poly(draw: &mut DrawList, x: f32, y: f32, sides: i32, radius: f32, rotation: f32) {
    draw.push(Primitive::Polygon(
        (0..sides)
            .map(|i| {
                let angle = i as f32 * (360.0 / sides as f32) + rotation;
                [
                    x + Angles::trnsx(angle, radius),
                    y + Angles::trnsy(angle, radius),
                ]
            })
            .collect(),
    ));
}
fn fill_square(draw: &mut DrawList, x: f32, y: f32, radius: f32, angle: f32) {
    let cos = Mathf::cos_deg(angle);
    let sin = Mathf::sin_deg(angle);
    draw.quad(
        [
            [-radius, -radius],
            [radius, -radius],
            [radius, radius],
            [-radius, radius],
        ]
        .map(|[px, py]| [x + px * cos - py * sin, y + px * sin + py * cos]),
    );
}
fn skew_rect(draw: &mut DrawList, x: f32, y: f32, w: f32, h: f32, skew: f32) {
    draw.quad([[x, y], [x + w, y], [x + w + skew, y + h], [x + skew, y + h]]);
}
