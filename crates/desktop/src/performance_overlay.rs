//! User-requested developer feature: presentation of OS process samples.
//! Sampling and its clock belong to ProcessMetrics, never to simulation ticks.
use crate::process_metrics::{MetricsStatus, ProcessMetrics};
use mindustry::{
    arc::graphics::Color,
    graphics::{
        Layer,
        draw::{DrawList, FontKind, align},
    },
    ui::element::TextMetrics,
};

pub const SETTING: &str = "process-performance-stats";

#[derive(Default)]
pub struct PerformanceOverlay {
    metrics: ProcessMetrics,
    requested: bool,
}

impl PerformanceOverlay {
    /// Apply only setting transitions, including when the game is paused or in menus.
    /// A failed start remains visible until the user toggles the option again.
    pub fn sync_enabled(&mut self, enabled: bool) {
        if self.requested != enabled {
            self.requested = enabled;
            if let Err(error) = self.metrics.set_enabled(enabled) {
                // The backend also preserves the error as MetricsStatus::Failed.
                eprintln!("[ProcessMetrics] {error}");
            }
        }
    }

    pub fn draw(
        &self,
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
        let label = |en: &str, cn: &str| if zh { cn.to_owned() } else { en.to_owned() };
        let mut rows = vec![label("Process performance", "进程性能统计")];
        let pending = label("Sampling…", "采样中…");
        match self.metrics.status() {
            MetricsStatus::Disabled | MetricsStatus::Sampling => rows.push(pending),
            MetricsStatus::Failed(error) => {
                rows.push(label("Sampling unavailable", "采样不可用"));
                rows.push(error);
            }
            MetricsStatus::Ready(sample) => {
                rows.push(format!("PID: {}", sample.process_id));
                let cpu = sample
                    .cpu_percent_total_capacity
                    .map(|value| format!("{value:.1}%"))
                    .unwrap_or_else(|| pending.clone());
                rows.push(format!(
                    "CPU: {cpu} ({} {})",
                    sample.logical_processors,
                    label("logical CPUs total", "逻辑核总容量")
                ));
                rows.push(format!(
                    "{}: {:.1} MiB",
                    label("Working set", "驻留内存"),
                    sample.working_set_bytes as f64 / 1_048_576.0
                ));
                rows.push(format!(
                    "{}: {:.1} MiB",
                    label("Private committed", "私有提交内存"),
                    sample.private_bytes as f64 / 1_048_576.0
                ));
                rows.push(format!(
                    "{}: {}",
                    label("Threads", "线程数"),
                    sample.thread_count
                ));
                for (name, rate) in [
                    (
                        label("Process I/O read", "进程 I/O 读取"),
                        sample.read_bytes_per_second,
                    ),
                    (
                        label("Process I/O write", "进程 I/O 写入"),
                        sample.write_bytes_per_second,
                    ),
                ] {
                    let rate = rate
                        .map(|value| format!("{:.1} KiB/s", value / 1024.0))
                        .unwrap_or_else(|| pending.clone());
                    rows.push(format!("{name}: {rate}"));
                }
                rows.push(label(
                    "I/O includes cache and device traffic",
                    "I/O 包含缓存和设备流量",
                ));
                rows.push(format!(
                    "{}: {:.1} s · {}",
                    label("Sample age", "样本时间距今"),
                    sample.sampled_at.elapsed().as_secs_f64(),
                    label("1 Hz OS sampler", "1 Hz 系统采样")
                ));
            }
        }
        let scale = ui_scale * 0.8;
        let pad = 10.0 * ui_scale;
        let gap = 3.0 * ui_scale;
        let line_height = metrics.line_height(FontKind::Default, scale);
        let available_width = (viewport[0] - pad * 4.0).max(1.0);
        let text_width = rows
            .iter()
            .map(|row| metrics.width(row, FontKind::Default, scale))
            .fold(0.0_f32, f32::max)
            .min(available_width);
        let heights: Vec<_> = rows
            .iter()
            .map(|row| {
                metrics
                    .wrapped_height(row, FontKind::Default, scale, text_width)
                    .max(line_height)
            })
            .collect();
        let height = heights.iter().sum::<f32>() + gap * (rows.len() - 1) as f32 + pad * 2.0;
        let x = pad;
        let top = viewport[1] - pad;
        // Submit screen-space commands without changing the caller's drawing
        // state, including its private transform stack and Z transform.
        let mut overlay = DrawList::new();
        overlay.text_markup = false;
        overlay.z = Layer::MAX + 100.0;
        overlay.color = Color::new(0.035, 0.045, 0.06, 0.92);
        overlay.rect(x, top - height, text_width + pad * 2.0, height);
        let mut y = top - pad;
        for (index, (row, height)) in rows.into_iter().zip(heights).enumerate() {
            overlay.color = if index == 0 {
                Color::new(0.6, 0.85, 1.0, 1.0)
            } else {
                Color::WHITE
            };
            overlay.text_wrapped(
                row,
                [x + pad, y],
                text_width,
                scale,
                align::TOP | align::LEFT,
                FontKind::Default,
            );
            y -= height + gap;
        }
        list.commands.append(&mut overlay.commands);
    }
}
