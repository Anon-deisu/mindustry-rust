//! Screen-space view of independently sampled process counters and completed swaps.
use crate::{
    frame_rate::{FrameRate, WINDOW_SECONDS},
    process_metrics::{MetricsStatus, ProcessMetrics},
};
use mindustry::{
    arc::{
        graphics::Color,
        settings::{SettingValue, Settings},
    },
    graphics::{
        Layer,
        draw::{DrawList, FontKind, align},
    },
    ui::element::TextMetrics,
};
use std::{collections::HashSet, time::Instant};
use winit::event::{ElementState, MouseButton, TouchPhase};

const SETTING: &str = "process-performance-stats";
const POSITION_X: &str = "process-performance-stats-x";
const POSITION_Y: &str = "process-performance-stats-y";
const ZOOM: &str = "process-performance-stats-scale";
const WIDTH: f32 = 350.0;
const HEIGHT: f32 = 307.0;
const MIN_ZOOM: f32 = 0.6;
const MAX_ZOOM: f32 = 2.5;

#[derive(Clone, Copy)]
struct Layout {
    origin: [f32; 2],
    free: [f32; 2],
    unit: f32,
    max_zoom: f32,
}

impl Layout {
    fn new([w, h]: [f32; 2], scale: f32, position: [f32; 2], zoom: f32) -> Self {
        let margin = (10.0 * scale).min(w.min(h) * 0.025);
        let fit = ((w - 2.0 * margin) / WIDTH).min((h - 2.0 * margin) / HEIGHT);
        let max_zoom = MAX_ZOOM.min(fit / scale);
        let unit = zoom.min(max_zoom) * scale;
        let free = [
            (w - 2.0 * margin - WIDTH * unit).max(0.0),
            (h - 2.0 * margin - HEIGHT * unit).max(0.0),
        ];
        let origin = [
            margin + position[0] * free[0],
            h - margin - position[1] * free[1],
        ];
        Self {
            origin,
            free,
            unit,
            max_zoom,
        }
    }

    // Local coordinates run down from the title bar, independent of window DPI.
    fn local(self, [x, y]: [f32; 2]) -> [f32; 2] {
        [
            (x - self.origin[0]) / self.unit,
            (self.origin[1] - y) / self.unit,
        ]
    }

    fn contains(self, point: [f32; 2]) -> bool {
        let [x, y] = self.local(point);
        (0.0..WIDTH).contains(&x) && (0.0..HEIGHT).contains(&y)
    }
}

#[derive(Default)]
pub struct PerformanceOverlay {
    metrics: ProcessMetrics,
    frame_rate: FrameRate,
    enabled: bool,
    position: [f32; 2],
    zoom: f32,
    layout: Option<Layout>,
    buttons: HashSet<MouseButton>,
    touch: Option<u64>,
    drag: Option<[f32; 2]>,
}

impl PerformanceOverlay {
    pub fn sync_settings(&mut self, settings: &Settings) {
        let enabled = settings.get_bool_or(SETTING, false);
        if self.enabled == enabled {
            return;
        }
        self.enabled = enabled;
        self.reset_frames();
        self.buttons.clear();
        self.touch = None;
        self.drag = None;
        self.layout = None;
        if enabled {
            self.position = [
                settings.get_float_or(POSITION_X, 0.0).clamp(0.0, 1.0),
                settings.get_float_or(POSITION_Y, 0.0).clamp(0.0, 1.0),
            ];
            self.zoom = settings.get_float_or(ZOOM, 1.0).clamp(MIN_ZOOM, MAX_ZOOM);
        }
        if let Err(error) = self.metrics.set_enabled(enabled) {
            eprintln!("[ProcessMetrics] {error}");
        }
    }

    pub fn reset_frames(&mut self) {
        self.frame_rate = FrameRate::default();
    }

    pub fn presented(&mut self) {
        if self.enabled {
            self.frame_rate.presented(Instant::now());
        }
    }

    pub fn trace(&self, label: &str) {
        if !self.enabled {
            return;
        }
        let Some(s) = &self.frame_rate.stats else {
            eprintln!("[FrameTrace] label={label:?} sampling");
            return;
        };
        eprintln!(
            "[FrameTrace] label={label:?} pid={} fps={:.2} avg_fps={:.2} low={:?} frames={} seconds={:.6} mean_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3} over_33={} over_50={}",
            std::process::id(),
            s.fps,
            s.average_fps,
            s.low,
            s.count,
            s.seconds,
            s.mean_ms,
            s.p95_ms,
            s.p99_ms,
            s.max_ms,
            s.over_33,
            s.over_50,
        );
    }

    pub fn cancel_pointer(&mut self, settings: &mut Settings) {
        self.finish_drag(settings);
        self.buttons.clear();
        self.touch = None;
    }

    pub fn captures_pointer(&self, point: [f32; 2]) -> bool {
        !self.buttons.is_empty()
            || self.touch.is_some()
            || self.layout.is_some_and(|l| l.contains(point))
    }

    fn resize(&mut self, amount: f32, settings: &mut Settings) {
        let max = self.layout.unwrap().max_zoom;
        self.zoom = (self.zoom.min(max) + amount * 0.1).clamp(MIN_ZOOM, max.max(MIN_ZOOM));
        settings.put(ZOOM, SettingValue::Float(self.zoom));
    }

    pub fn scroll(&mut self, point: [f32; 2], amount: f32, settings: &mut Settings) -> bool {
        if !self.captures_pointer(point) {
            return false;
        }
        self.resize(amount, settings);
        true
    }

    fn press(&mut self, point: [f32; 2], settings: &mut Settings) {
        let layout = self.layout.unwrap();
        let [x, y] = layout.local(point);
        if (10.0..38.0).contains(&y) && (312.0..340.0).contains(&x) {
            self.resize(1.0, settings);
        } else if (10.0..38.0).contains(&y) && (280.0..308.0).contains(&x) {
            self.resize(-1.0, settings);
        } else if (10.0..38.0).contains(&y) && (218.0..276.0).contains(&x) {
            self.reset_frames();
        } else if y < 43.0 {
            self.drag = Some([point[0] - layout.origin[0], point[1] - layout.origin[1]]);
        }
    }

    fn move_drag(&mut self, point: [f32; 2]) {
        let Some(offset) = self.drag else { return };
        let layout = self.layout.as_mut().unwrap();
        // An axis completely occupied by the panel has no movement range.
        for i in 0..2 {
            if layout.free[i] > 0.0 {
                let displacement = point[i] - offset[i] - layout.origin[i];
                let delta = if i == 0 { displacement } else { -displacement };
                let before = self.position[i];
                self.position[i] = (before + delta / layout.free[i]).clamp(0.0, 1.0);
                let moved = (self.position[i] - before) * layout.free[i];
                layout.origin[i] += if i == 0 { moved } else { -moved };
            }
        }
    }

    // Persist once per drag, not on each motion event: settings autosave is
    // part of the frame whose duration we are measuring.
    fn finish_drag(&mut self, settings: &mut Settings) {
        if self.drag.take().is_some() {
            settings.put(POSITION_X, SettingValue::Float(self.position[0]));
            settings.put(POSITION_Y, SettingValue::Float(self.position[1]));
        }
    }

    // Only consume releases whose presses started here. A world drag may
    // cross the overlay and must still reach its original input handler.
    pub fn button(
        &mut self,
        point: [f32; 2],
        button: MouseButton,
        state: ElementState,
        settings: &mut Settings,
    ) -> bool {
        if state == ElementState::Released {
            let owned = self.buttons.remove(&button);
            if owned && button == MouseButton::Left {
                self.finish_drag(settings);
            }
            return owned;
        }
        if !self.captures_pointer(point) {
            return false;
        }
        if button == MouseButton::Left && self.touch.is_none() {
            self.press(point, settings);
        }
        self.buttons.insert(button);
        true
    }

    pub fn motion(&mut self, point: [f32; 2]) -> bool {
        if self.buttons.contains(&MouseButton::Left) && self.touch.is_none() {
            self.move_drag(point);
        }
        self.captures_pointer(point)
    }

    pub fn touch(
        &mut self,
        id: u64,
        phase: TouchPhase,
        point: [f32; 2],
        settings: &mut Settings,
    ) -> bool {
        if phase == TouchPhase::Started {
            if self.touch.is_some() || !self.buttons.is_empty() || !self.captures_pointer(point) {
                return false;
            }
            self.touch = Some(id);
            self.press(point, settings);
            return true;
        }
        if self.touch != Some(id) {
            return false;
        }
        if phase == TouchPhase::Moved {
            self.move_drag(point);
        } else {
            self.finish_drag(settings);
            self.touch = None;
        }
        true
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        metrics: &impl TextMetrics,
        viewport: [f32; 2],
        ui_scale: f32,
        locale: &str,
    ) {
        if !self.enabled {
            return;
        }
        let layout = Layout::new(viewport, ui_scale, self.position, self.zoom);
        self.layout = Some(layout);
        let [x, top] = layout.origin;
        let u = layout.unit;
        let zh = locale.starts_with("zh");
        let label = |en: &'static str, cn: &'static str| if zh { cn } else { en };
        let muted = Color::new(0.67, 0.75, 0.81, 1.0);
        let accent = Color::new(0.60, 0.85, 1.0, 1.0);
        let mut overlay = DrawList::new();
        overlay.text_markup = false;
        overlay.z = Layer::MAX + 100.0;
        overlay.color = Color::new(0.035, 0.045, 0.06, 0.94);
        overlay.rect(x, top - HEIGHT * u, WIDTH * u, HEIGHT * u);
        overlay.color = Color::new(0.075, 0.105, 0.14, 1.0);
        overlay.rect(x, top - 43.0 * u, WIDTH * u, 43.0 * u);
        overlay.color = Color::new(0.13, 0.20, 0.27, 1.0);
        overlay.rect(x + 218.0 * u, top - 38.0 * u, 58.0 * u, 28.0 * u);
        for left in [280.0, 312.0] {
            overlay.rect(x + left * u, top - 38.0 * u, 28.0 * u, 28.0 * u);
        }
        for y in [98.0, 180.0, 279.0] {
            overlay.rect(x + 10.0 * u, top - y * u, 330.0 * u, u);
        }
        let mut text =
            |s: &str, cx: f32, cy: f32, width: f32, size: f32, alignment: i32, color: Color| {
                let scale = size * u;
                let measured = metrics.width(s, FontKind::Default, scale);
                let scale = if measured > width * u {
                    scale * width * u / measured
                } else {
                    scale
                };
                overlay.color = color;
                overlay.text(
                    s,
                    [x + cx * u, top - cy * u],
                    scale,
                    0.0,
                    alignment,
                    FontKind::Default,
                );
            };
        text(
            label("Process performance", "进程性能统计"),
            12.0,
            23.0,
            200.0,
            0.8,
            align::LEFT,
            accent,
        );
        text(
            label("Reset", "重置"),
            247.0,
            24.0,
            50.0,
            0.7,
            align::CENTER,
            Color::WHITE,
        );
        text("−", 294.0, 24.0, 25.0, 0.8, align::CENTER, Color::WHITE);
        text("+", 326.0, 24.0, 25.0, 0.8, align::CENTER, Color::WHITE);
        let stats = self.frame_rate.stats.as_ref();
        let number = |v: Option<f64>| v.map_or_else(|| "…".to_owned(), |n| format!("{n:.1}"));
        let low = match stats {
            Some(s) if s.low.is_none() => format!("{}/100", s.count),
            _ => number(stats.and_then(|s| s.low)),
        };
        for (cx, title, value, color) in [
            (
                64.0,
                label("Render FPS", "渲染 FPS"),
                number(stats.map(|s| s.fps)),
                Color::new(0.68, 0.96, 0.72, 1.0),
            ),
            (
                175.0,
                label("Avg FPS", "平均 FPS"),
                number(stats.map(|s| s.average_fps)),
                Color::WHITE,
            ),
            (286.0, "1% Low", low, Color::new(1.0, 0.81, 0.45, 1.0)),
        ] {
            text(title, cx, 55.0, 100.0, 0.7, align::CENTER, muted);
            text(&value, cx, 79.0, 103.0, 1.03, align::CENTER, color);
        }
        let mut pair = |cy: f32, left: &str, right: &str, color: Color| {
            text(left, 12.0, cy, 166.0, 0.72, align::LEFT, color);
            text(right, 338.0, cy, 155.0, 0.72, align::RIGHT, color);
        };
        if let Some(s) = stats {
            pair(
                110.0,
                &format!("{} {:.2} ms", label("Mean", "平均帧时"), s.mean_ms),
                &format!("{} {:.2} ms", label("Peak", "最长"), s.max_ms),
                Color::WHITE,
            );
            pair(
                129.0,
                &format!("P95  {:.2} ms", s.p95_ms),
                &format!("P99  {:.2} ms", s.p99_ms),
                Color::WHITE,
            );
            pair(
                148.0,
                &format!(">33.3 ms   {}", s.over_33),
                &format!(">50 ms   {}", s.over_50),
                Color::WHITE,
            );
            pair(
                167.0,
                &format!("{} {WINDOW_SECONDS} s", label("Rolling", "滚动窗口")),
                &format!("{} {} / {:.1} s", s.count, label("frames", "帧"), s.seconds),
                muted,
            );
        } else {
            pair(
                136.0,
                label("Sampling frames…", "正在采集帧时间…"),
                "",
                muted,
            );
        }
        match self.metrics.status() {
            MetricsStatus::Ready(s) => {
                let rate = |v: Option<f64>| number(v.map(|n| n / 1024.0));
                pair(
                    193.0,
                    &format!(
                        "CPU  {}%  ({} {})",
                        number(s.cpu_percent_total_capacity),
                        s.logical_processors,
                        label("logical", "逻辑核")
                    ),
                    &format!("PID  {}", s.process_id),
                    accent,
                );
                pair(
                    212.0,
                    &format!(
                        "{} {:.1} MiB",
                        label("Resident", "驻留"),
                        s.working_set_bytes as f64 / 1048576.0
                    ),
                    &format!(
                        "{} {:.1} MiB",
                        label("Private", "私有提交"),
                        s.private_bytes as f64 / 1048576.0
                    ),
                    Color::WHITE,
                );
                pair(
                    231.0,
                    &format!(
                        "{} {} KiB/s",
                        label("Read", "读取"),
                        rate(s.read_bytes_per_second)
                    ),
                    &format!(
                        "{} {} KiB/s",
                        label("Write", "写入"),
                        rate(s.write_bytes_per_second)
                    ),
                    Color::WHITE,
                );
                pair(
                    250.0,
                    &format!("{}  {}", label("Threads", "线程"), s.thread_count),
                    &format!(
                        "1 Hz  /  {:.1} s {}",
                        s.sampled_at.elapsed().as_secs_f64(),
                        label("ago", "前")
                    ),
                    muted,
                );
                text(
                    label(
                        "Process I/O includes cache and device traffic",
                        "进程 I/O 包含缓存与设备流量",
                    ),
                    12.0,
                    268.0,
                    326.0,
                    0.65,
                    align::LEFT,
                    muted,
                );
            }
            MetricsStatus::Failed(error) => {
                text(
                    label("OS sampling unavailable", "系统采样不可用"),
                    12.0,
                    200.0,
                    326.0,
                    0.72,
                    align::LEFT,
                    accent,
                );
                text(&error, 12.0, 222.0, 326.0, 0.65, align::LEFT, muted);
            }
            _ => pair(
                220.0,
                label("Sampling process…", "正在采集进程数据…"),
                "",
                muted,
            ),
        }
        text(
            label(
                "Drag title to move · Wheel or − / + to resize",
                "拖动标题移动 · 滚轮或 − / + 缩放",
            ),
            175.0,
            293.0,
            326.0,
            0.68,
            align::CENTER,
            muted,
        );
        list.commands.append(&mut overlay.commands);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled() -> (Settings, PerformanceOverlay) {
        let mut settings = Settings::new();
        settings.put(SETTING, SettingValue::Bool(true));
        let mut overlay = PerformanceOverlay::default();
        overlay.sync_settings(&settings);
        overlay.layout = Some(Layout::new(
            [900.0, 700.0],
            1.0,
            overlay.position,
            overlay.zoom,
        ));
        (settings, overlay)
    }

    #[test]
    fn reset_and_reenable_discard_fps_history_without_affecting_os_sampling() {
        let (mut settings, mut panel) = enabled();
        let start = Instant::now();
        let populate = |panel: &mut PerformanceOverlay| {
            for i in 0..=100 {
                panel
                    .frame_rate
                    .presented(start + std::time::Duration::from_millis(i * 10));
            }
            assert_eq!(panel.frame_rate.stats.as_ref().unwrap().low, Some(100.0));
        };
        populate(&mut panel);
        assert!(panel.button(
            [255.0, 666.0],
            MouseButton::Left,
            ElementState::Pressed,
            &mut settings
        ));
        assert!(panel.frame_rate.stats.is_none());
        assert!(panel.metrics.is_enabled());
        assert!(panel.button(
            [890.0, 20.0],
            MouseButton::Left,
            ElementState::Released,
            &mut settings
        ));
        populate(&mut panel);
        settings.put(SETTING, SettingValue::Bool(false));
        panel.sync_settings(&settings);
        assert!(!panel.metrics.is_enabled());
        assert!(!panel.captures_pointer([34.0, 654.0]));
        panel.presented();
        settings.put(SETTING, SettingValue::Bool(true));
        panel.sync_settings(&settings);
        assert!(panel.frame_rate.stats.is_none());
        assert!(panel.metrics.is_enabled());
    }

    #[test]
    fn drag_and_zoom_follow_the_original_pointer_and_persist_on_release() {
        let (mut settings, mut panel) = enabled();
        let header = [75.0, 665.0];
        assert!(!panel.button(
            header,
            MouseButton::Left,
            ElementState::Released,
            &mut settings
        ));
        assert!(!panel.scroll([500.0, 650.0], 1.0, &mut settings));
        assert!(panel.touch(7, TouchPhase::Started, header, &mut settings));
        assert!(!panel.touch(6, TouchPhase::Moved, [310.0, 525.0], &mut settings));
        assert!(panel.touch(7, TouchPhase::Moved, [250.0, 565.0], &mut settings));
        assert!(panel.touch(7, TouchPhase::Moved, [340.0, 478.5], &mut settings));
        assert_eq!(panel.position, [0.5, 0.5]);
        assert!(panel.touch(7, TouchPhase::Ended, [340.0, 478.5], &mut settings));
        assert!(panel.scroll([340.0, 478.5], 2.0, &mut settings));
        let mut second = PerformanceOverlay::default();
        second.sync_settings(&settings);
        assert_eq!(second.position, [0.5, 0.5]);
        assert_eq!(second.zoom, 1.2);
        let layout = Layout::new([360.0, 240.0], 2.0, [1.0; 2], 2.5);
        assert!(layout.origin[0] + WIDTH * layout.unit <= 360.0);
        assert!(layout.origin[1] - HEIGHT * layout.unit >= 0.0);
    }
}
