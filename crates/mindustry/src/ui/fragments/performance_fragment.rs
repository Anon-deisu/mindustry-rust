// Source: core/src/mindustry/ui/fragments/PerformanceFragment.java
use crate::{
    arc::{graphics::Color, math::Rect, util::strings::fixed},
    core::{PerfCounter, PerfCounters},
    graphics::{
        Layer, Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Ui,
        element::{Bounds, TextMetrics},
    },
};

/// Original developer overlay. It has no pointer listeners: the mouse only
/// selects a readout over the timing bar, even when a dialog is open.
pub struct PerformanceFragment;

impl PerformanceFragment {
    fn color(counter: PerfCounter) -> Color {
        use PerfCounter::*;
        match counter {
            BuildingUpdate => Pal::ITEMS,
            PowerUpdate => Pal::POWER_LIGHT,
            UnitUpdate => Color::ROYAL,
            Ui => Pal::REMOVE,
            Render => Pal::REACTOR_PURPLE,
            StateUpdate => Color::CYAN,
            Other => Color::PINK,
            EntityMisc => Color::SKY,
            BulletUpdate => Pal::RED_DUST,
            Frame | Update | EntityUpdate | UnitPhysicsAsync | UnitPhysicsWait => Color::WHITE,
        }
    }

    pub fn draw(
        list: &mut DrawList,
        counters: &mut PerfCounters,
        ui: &Ui,
        metrics: &impl TextMetrics,
        height: f32,
        scale: f32,
        mouse: [f32; 2],
    ) {
        if !ui.settings.settings.get_bool("showperformance") {
            return;
        }
        let z = list.z;
        list.z = Layer::MAX + 3.0;
        let values = PerfCounter::ALL.map(|counter| counters[counter].value_ms());
        let displayed = PerfCounter::DISPLAYED;
        let rows = displayed.into_iter().chain(
            PerfCounter::ALL
                .into_iter()
                .filter(|counter| !displayed.contains(counter)),
        );
        let labels: Vec<_> = rows
            .map(|counter| {
                let label = format!("{}: {}", counter.name(), fixed(values[counter as usize], 1));
                (counter, label)
            })
            .collect();
        let font = FontKind::Outline;
        let line = metrics.line_height(font, scale);
        let label_width = labels
            .iter()
            .map(|(_, label)| metrics.width(label, font, scale))
            .fold(0.0f32, f32::max);
        let x = ui.menu.platform.margin_left;
        let top = height - ui.menu.platform.margin_top;
        let bar = Bounds::new(x, top - 62.0 * scale, 412.0 * scale, 62.0 * scale);
        let label_top = bar.y - 8.0 * scale;
        let label_height = line * labels.len() as f32 + 36.0 * scale;
        let table = Bounds::new(
            x,
            label_top - label_height,
            label_width + 6.0 * scale,
            label_height,
        );
        let background = &ui.styles.drawables["black8"];
        background.draw(list, table, scale, 1.0);
        let mut y = label_top - 3.0 * scale - line * 0.5;
        for (index, (counter, label)) in labels.into_iter().enumerate() {
            if index == displayed.len() {
                y -= 30.0 * scale;
            }
            list.color = Self::color(counter);
            list.text(label, [x + 3.0 * scale, y], scale, 0.0, align::LEFT, font);
            y -= line;
        }

        // outer.get().toFront() also places the hover text over the labels.
        background.draw(list, bar, scale, 1.0);
        let bar = Rect::new(
            x + 6.0 * scale,
            bar.y + 6.0 * scale,
            400.0 * scale,
            50.0 * scale,
        );
        list.color = Color::DARK_GRAY;
        list.rect(bar.x, bar.y, bar.width, bar.height);
        let sum: f32 = displayed
            .iter()
            .map(|&counter| values[counter as usize])
            .sum();
        let total = sum.max(values[PerfCounter::Frame as usize]);
        let mut hovered = None;
        if total > 0.0 {
            let mut accumulated = 0.0;
            for counter in displayed {
                let value = values[counter as usize];
                let region = Rect::new(
                    bar.x + accumulated / total * bar.width,
                    bar.y,
                    bar.width * value / total,
                    bar.height,
                );
                list.color = Self::color(counter);
                list.rect(region.x, region.y, region.width, region.height);
                if region.contains(mouse[0], mouse[1]) {
                    hovered = Some(counter);
                }
                accumulated += value;
            }
        }
        if let Some(counter) = hovered {
            let mut title = String::new();
            for (index, ch) in counter.name().chars().enumerate() {
                if index != 0 && ch.is_uppercase() {
                    title.push(' ');
                }
                title.push(if index == 0 {
                    ch.to_ascii_uppercase()
                } else {
                    ch
                });
            }
            let label = format!("{title}: {}", fixed(values[counter as usize], 1));
            let offset = 30.0 * scale;
            let pad = 4.0 * scale;
            let x = mouse[0] + offset;
            let y = mouse[1] - offset;
            let width = metrics.width(&label, font, scale);
            let height = metrics.text_field_layout(&[], font, scale).cap_height;
            ui.styles.drawables["black5"].draw(
                list,
                Bounds::new(
                    x - pad,
                    y - height - pad,
                    width + pad * 2.0,
                    height + pad * 2.0,
                ),
                scale,
                1.0,
            );
            list.color = Color::WHITE;
            list.text(label, [x, y], scale, 0.0, align::LEFT | align::TOP, font);
        }
        list.reset();
        list.z = z;
    }
}
