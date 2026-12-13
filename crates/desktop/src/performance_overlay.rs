//! Screen-space process samples and actual presentation FPS.
use crate::{
    frame_rate::FrameRate,
    process_metrics::{MetricsStatus, ProcessMetrics},
};
use mindustry::{
    arc::{graphics::Color, settings::{SettingValue, Settings}},
    graphics::{Layer, draw::{DrawList, FontKind, align}},
    ui::{UiInput, element::TextMetrics},
};

pub const SETTING: &str = "process-performance-stats";
const POSITION_X: &str = "process-performance-stats-x";
const POSITION_Y: &str = "process-performance-stats-y";
const ZOOM: &str = "process-performance-stats-scale";
const MIN_ZOOM: f32 = 0.6;
const MAX_ZOOM: f32 = 2.5;

#[derive(Clone, Copy, Default)]
struct Rect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl Rect {
    fn contains(self, point: [f32; 2]) -> bool {
        point[0] >= self.x && point[0] <= self.x + self.width
            && point[1] >= self.y && point[1] <= self.y + self.height
    }

    fn top(self) -> f32 {
        self.y + self.height
    }
}

struct Layout {
    bounds: Rect,
    header: Rect,
    minus: Rect,
    plus: Rect,
    margin: f32,
    pad: f32,
    gap: f32,
    font_scale: f32,
    text_width: f32,
    maximum_zoom: f32,
    heights: Vec<f32>,
}

pub struct PerformanceOverlay {
    metrics: ProcessMetrics,
    frame_rate: FrameRate,
    requested: bool,
    settings_loaded: bool,
    position: [f32; 2],
    zoom: f32,
    layout: Option<Layout>,
    pointer: [f32; 2],
    drag: Option<[f32; 2]>,
    buttons: u8,
    dirty: bool,
}

impl Default for PerformanceOverlay {
    fn default() -> Self {
        Self {
            metrics: ProcessMetrics::default(),
            frame_rate: FrameRate::default(),
            requested: false,
            settings_loaded: false,
            position: [0.0; 2],
            zoom: 1.0,
            layout: None,
            pointer: [0.0; 2],
            drag: None,
            buttons: 0,
            dirty: false,
        }
    }
}

impl PerformanceOverlay {
    /// Setting transitions run in the presentation loop, including menus/pause.
    pub fn sync_settings(&mut self, settings: &Settings) {
        if !self.settings_loaded {
            self.position = [
                settings.get_float_or(POSITION_X, 0.0).clamp(0.0, 1.0),
                settings.get_float_or(POSITION_Y, 0.0).clamp(0.0, 1.0),
            ];
            self.zoom = settings.get_float_or(ZOOM, 1.0).clamp(MIN_ZOOM, MAX_ZOOM);
            self.settings_loaded = true;
        }
        let enabled = settings.get_bool_or(SETTING, false);
        if self.requested != enabled {
            self.requested = enabled;
            self.frame_rate.reset();
            self.drag = None;
            self.buttons = 0;
            self.layout = None;
            if let Err(error) = self.metrics.set_enabled(enabled) {
                eprintln!("[ProcessMetrics] {error}");
            }
        }
    }

    /// Called only after the native surface has successfully swapped buffers.
    pub fn presented(&mut self) {
        if self.requested {
            self.frame_rate.presented();
        }
    }

    fn rows(&self, zh: bool) -> Vec<String> {
        let label = |en: &str, cn: &str| if zh { cn.to_owned() } else { en.to_owned() };
        let pending = label("Sampling…", "采样中…");
        let fps = self.frame_rate.fps()
            .map(|value| format!("{value:.1}"))
            .unwrap_or_else(|| pending.clone());
        let mut rows = vec![format!("{}: {fps}", label("Render FPS", "渲染帧率 FPS"))];
        match self.metrics.status() {
            MetricsStatus::Disabled | MetricsStatus::Sampling => rows.push(pending),
            MetricsStatus::Failed(error) => {
                rows.push(label("Sampling unavailable", "采样不可用"));
                rows.push(error);
            }
            MetricsStatus::Ready(sample) => {
                rows.push(format!("PID: {}", sample.process_id));
                let cpu = sample.cpu_percent_total_capacity
                    .map(|value| format!("{value:.1}%"))
                    .unwrap_or_else(|| pending.clone());
                rows.push(format!(
                    "CPU: {cpu} ({} {})", sample.logical_processors,
                    label("logical CPUs total", "逻辑核总容量")
                ));
                rows.push(format!(
                    "{}: {:.1} MiB", label("Working set", "驻留内存"),
                    sample.working_set_bytes as f64 / 1_048_576.0
                ));
                rows.push(format!(
                    "{}: {:.1} MiB", label("Private committed", "私有提交内存"),
                    sample.private_bytes as f64 / 1_048_576.0
                ));
                rows.push(format!("{}: {}", label("Threads", "线程数"), sample.thread_count));
                for (name, rate) in [
                    (label("Process I/O read", "进程 I/O 读取"), sample.read_bytes_per_second),
                    (label("Process I/O write", "进程 I/O 写入"), sample.write_bytes_per_second),
                ] {
                    let rate = rate.map(|value| format!("{:.1} KiB/s", value / 1024.0))
                        .unwrap_or_else(|| pending.clone());
                    rows.push(format!("{name}: {rate}"));
                }
                rows.push(label("I/O includes cache and device traffic", "I/O 包含缓存和设备流量"));
                rows.push(format!(
                    "{}: {:.1} s · {}", label("Sample age", "样本时间距今"),
                    sample.sampled_at.elapsed().as_secs_f64(),
                    label("1 Hz OS sampler", "1 Hz 系统采样")
                ));
            }
        }
        rows.push(label("Drag title · Wheel or − / + to resize", "拖动标题移动 · 滚轮或 − / + 缩放"));
        rows
    }

    fn title(zh: bool) -> &'static str {
        if zh { "进程性能统计" } else { "Process performance" }
    }

    fn measure(
        &self,
        metrics: &impl TextMetrics,
        viewport: [f32; 2],
        ui_scale: f32,
        zh: bool,
        rows: &[String],
    ) -> Layout {
        let base_font = ui_scale * 0.8;
        let base_line = metrics.line_height(FontKind::Default, base_font);
        let title_width = metrics.width(Self::title(zh), FontKind::Default, base_font);
        let base_text_width = rows.iter()
            .map(|row| metrics.width(row, FontKind::Default, base_font))
            .fold(330.0 * ui_scale, f32::max)
            .min(420.0 * ui_scale)
            .max(title_width + 64.0 * ui_scale);
        let base_heights: Vec<_> = rows.iter().map(|row| {
            metrics.wrapped_height(row, FontKind::Default, base_font, base_text_width).max(base_line)
        }).collect();
        let base_header_height = base_line.max(28.0 * ui_scale);
        let base_width = base_text_width + 20.0 * ui_scale;
        let base_height = 20.0 * ui_scale + base_header_height
            + base_heights.iter().sum::<f32>() + 3.0 * ui_scale * rows.len() as f32;
        let margin = (10.0 * ui_scale).min(viewport[0].min(viewport[1]) * 0.025);
        // Fit the entire panel, including its controls, when the viewport or UI scale changes.
        let maximum_zoom = MAX_ZOOM.min((viewport[0] - 2.0 * margin) / base_width)
            .min((viewport[1] - 2.0 * margin) / base_height);
        let fit = self.zoom.min(maximum_zoom);
        let unit = ui_scale * fit;
        let width = base_width * fit;
        let font_scale = base_font * fit;
        let text_width = base_text_width * fit;
        let line_height = metrics.line_height(FontKind::Default, font_scale);
        let heights: Vec<_> = rows.iter().map(|row| {
            metrics.wrapped_height(row, FontKind::Default, font_scale, text_width).max(line_height)
        }).collect();
        let header_height = line_height.max(28.0 * unit);
        let height = 20.0 * unit + header_height
            + heights.iter().sum::<f32>() + 3.0 * unit * rows.len() as f32;
        let bounds = Rect {
            x: margin + (viewport[0] - 2.0 * margin - width) * self.position[0],
            y: viewport[1] - margin - height
                - (viewport[1] - 2.0 * margin - height) * self.position[1],
            width,
            height,
        };
        let pad = 10.0 * unit;
        let button = 28.0 * unit;
        let header = Rect {
            x: bounds.x + pad,
            y: bounds.top() - pad - header_height,
            width: text_width,
            height: header_height,
        };
        let plus = Rect { x: bounds.x + width - pad - button, y: header.y, width: button, height: header.height };
        let minus = Rect { x: plus.x - button - 4.0 * unit, ..plus };
        Layout {
            bounds, header, minus, plus, margin, pad,
            gap: 3.0 * unit,
            font_scale, text_width, maximum_zoom, heights,
        }
    }

    pub fn captures_pointer(&self, pointer: [f32; 2]) -> bool {
        self.requested && (self.drag.is_some() || self.buttons != 0
            || self.layout.as_ref().is_some_and(|layout| layout.bounds.contains(pointer)))
    }

    fn persist(&mut self, settings: &mut Settings) {
        if self.dirty {
            settings.put(POSITION_X, SettingValue::Float(self.position[0]));
            settings.put(POSITION_Y, SettingValue::Float(self.position[1]));
            settings.put(ZOOM, SettingValue::Float(self.zoom));
            self.dirty = false;
        }
    }

    pub fn cancel_pointer(&mut self, settings: &mut Settings) {
        self.drag = None;
        self.buttons = 0;
        self.persist(settings);
    }

    fn change_zoom(&mut self, amount: f32, maximum_zoom: f32) {
        let current = self.zoom.min(maximum_zoom);
        let zoom = (current + amount).clamp(MIN_ZOOM.min(maximum_zoom), maximum_zoom);
        // A viewport-limited no-op must keep the user's preferred scale.
        if zoom != current {
            self.dirty = true;
            self.zoom = zoom;
        }
    }

    pub fn input(
        &mut self,
        event: &UiInput,
        pointer: [f32; 2],
        metrics: &impl TextMetrics,
        viewport: [f32; 2],
        ui_scale: f32,
        locale: &str,
        settings: &mut Settings,
    ) -> bool {
        if !self.requested || !matches!(event,
            UiInput::PointerMoved { .. } | UiInput::PointerDown | UiInput::PointerUp
            | UiInput::PointerRightDown | UiInput::PointerRightUp
            | UiInput::PointerMiddleDown | UiInput::PointerMiddleUp | UiInput::Scroll { .. }) {
            return false;
        }
        self.pointer = pointer;
        let zh = locale.starts_with("zh");
        let rows = self.rows(zh);
        let layout = self.measure(metrics, viewport, ui_scale, zh, &rows);
        let hovered = layout.bounds.contains(pointer);
        let captured = self.buttons != 0;
        let consumed = match event {
            UiInput::PointerMoved { .. } => {
                if let Some(offset) = self.drag {
                    let free_x = (viewport[0] - 2.0 * layout.margin - layout.bounds.width).max(0.0);
                    let free_y = (viewport[1] - 2.0 * layout.margin - layout.bounds.height).max(0.0);
                    let position = [
                        if free_x == 0.0 { 0.0 } else {
                            ((pointer[0] - offset[0] - layout.margin) / free_x).clamp(0.0, 1.0)
                        },
                        if free_y == 0.0 { 0.0 } else {
                            ((viewport[1] - layout.margin - pointer[1] - offset[1]) / free_y).clamp(0.0, 1.0)
                        },
                    ];
                    self.dirty |= self.position != position;
                    self.position = position;
                }
                hovered || captured
            }
            UiInput::PointerDown if hovered || captured => {
                self.buttons |= 1;
                if layout.minus.contains(pointer) {
                    self.change_zoom(-0.1, layout.maximum_zoom);
                } else if layout.plus.contains(pointer) {
                    self.change_zoom(0.1, layout.maximum_zoom);
                } else if layout.header.contains(pointer) {
                    self.drag = Some([pointer[0] - layout.bounds.x, layout.bounds.top() - pointer[1]]);
                }
                true
            }
            UiInput::PointerRightDown if hovered || captured => { self.buttons |= 2; true }
            UiInput::PointerMiddleDown if hovered || captured => { self.buttons |= 4; true }
            UiInput::PointerUp => {
                let owned = self.buttons & 1 != 0;
                self.buttons &= !1;
                self.drag = None;
                self.persist(settings);
                hovered || owned
            }
            UiInput::PointerRightUp => {
                let owned = self.buttons & 2 != 0;
                self.buttons &= !2;
                hovered || owned
            }
            UiInput::PointerMiddleUp => {
                let owned = self.buttons & 4 != 0;
                self.buttons &= !4;
                hovered || owned
            }
            UiInput::Scroll { amount } if hovered || captured => {
                self.change_zoom(-*amount * 0.1, layout.maximum_zoom);
                self.persist(settings);
                true
            }
            _ => false,
        };
        self.layout = Some(self.measure(metrics, viewport, ui_scale, zh, &rows));
        consumed
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        metrics: &impl TextMetrics,
        viewport: [f32; 2],
        ui_scale: f32,
        locale: &str,
    ) {
        if !self.requested {
            return;
        }
        let zh = locale.starts_with("zh");
        let rows = self.rows(zh);
        let layout = self.measure(metrics, viewport, ui_scale, zh, &rows);
        let mut overlay = DrawList::new();
        overlay.text_markup = false;
        overlay.z = Layer::MAX + 100.0;
        overlay.color = Color::new(0.035, 0.045, 0.06, 0.94);
        overlay.rect(layout.bounds.x, layout.bounds.y, layout.bounds.width, layout.bounds.height);
        overlay.color = Color::new(0.075, 0.105, 0.14, 1.0);
        overlay.rect(layout.bounds.x, layout.header.y - layout.gap,
            layout.bounds.width, layout.header.height + layout.pad + layout.gap);
        overlay.color = Color::new(0.6, 0.85, 1.0, 1.0);
        overlay.text(Self::title(zh),
            [layout.header.x, layout.header.y + layout.header.height * 0.5],
            layout.font_scale, 0.0, align::LEFT, FontKind::Default);
        for (bounds, label, enabled) in [
            (layout.minus, "−", self.zoom.min(layout.maximum_zoom) > MIN_ZOOM),
            (layout.plus, "+", self.zoom < layout.maximum_zoom),
        ] {
            overlay.color = if enabled && bounds.contains(self.pointer) {
                Color::new(0.23, 0.37, 0.48, 1.0)
            } else {
                Color::new(0.13, 0.20, 0.27, 1.0)
            };
            overlay.rect(bounds.x, bounds.y, bounds.width, bounds.height);
            overlay.color = if enabled { Color::WHITE } else { Color::new(0.45, 0.5, 0.55, 1.0) };
            overlay.text(label, [bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5],
                layout.font_scale, 0.0, align::CENTER, FontKind::Default);
        }
        let mut y = layout.header.y - layout.gap;
        for (index, (row, height)) in rows.iter().zip(&layout.heights).enumerate() {
            overlay.color = if index == 0 {
                Color::new(0.7, 0.95, 0.75, 1.0)
            } else if index == rows.len() - 1 {
                Color::new(0.65, 0.73, 0.8, 1.0)
            } else { Color::WHITE };
            overlay.text_wrapped(row, [layout.bounds.x + layout.pad, y], layout.text_width,
                layout.font_scale, align::TOP | align::LEFT, FontKind::Default);
            y -= height + layout.gap;
        }
        list.commands.append(&mut overlay.commands);
        self.layout = Some(layout);
    }
}
