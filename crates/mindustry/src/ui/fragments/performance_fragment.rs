// Source: core/src/mindustry/ui/fragments/PerformanceFragment.java
use crate::{
    arc::{graphics::Color, util::strings},
    core::perf_counter::{PerfCounter, PerfCounters},
    graphics::{
        Layer, Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Styles,
        element::{Bounds, TextMetrics},
    },
};

/// The original stage-timing panel. It is deliberately absent from the input
/// routing and hit-target lists, matching its parent table's Touchable.disabled.
#[derive(Default)]
pub struct PerformanceFragment;

impl PerformanceFragment {
    pub fn draw(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        metrics: &impl TextMetrics,
        counters: &mut PerfCounters,
        show_performance: bool,
        viewport: [f32; 2],
        pointer: [f32; 2],
        scale: f32,
    ) {
        if !show_performance {
            return;
        }
        let values = PerfCounter::ALL.map(|counter| counters[counter].value_ms());
        let rows: Vec<_> = PerfCounter::DISPLAYED
            .into_iter()
            .chain(
                PerfCounter::ALL
                    .into_iter()
                    .filter(|counter| !PerfCounter::DISPLAYED.contains(counter)),
            )
            .map(|counter| {
                (
                    counter,
                    format!(
                        "{}: {}",
                        counter.name(),
                        strings::fixed(values[counter as usize], 1)
                    ),
                )
            })
            .collect();
        let row_height = metrics.line_height(FontKind::Outline, scale);
        let text_width = rows
            .iter()
            .map(|(_, text)| metrics.width(text, FontKind::Outline, scale))
            .fold(0.0_f32, f32::max);
        let outer_width = 412.0 * scale;
        let outer_height = 62.0 * scale;
        let text_panel_width = text_width + 6.0 * scale;
        let table_width = outer_width.max(text_panel_width);
        let text_top = viewport[1] - outer_height - 8.0 * scale;
        let text_panel_height = row_height * PerfCounter::ALL.len() as f32 + 36.0 * scale;
        let outer = Bounds::new(
            (table_width - outer_width) / 2.0,
            viewport[1] - outer_height,
            outer_width,
            outer_height,
        );
        let bar = Bounds::new(
            outer.x + 6.0 * scale,
            outer.y + 6.0 * scale,
            400.0 * scale,
            50.0 * scale,
        );

        let mut panel = DrawList::new();
        // toFront() above the original scene; the separate user OS overlay keeps
        // its existing MAX + 100 Z and its drag/resize input priority.
        panel.z = Layer::MAX + 99.0;
        panel.text_integer_positions = true;
        panel.text_markup = false;
        styles.drawables["black8"].draw(
            &mut panel,
            Bounds::new(
                0.0,
                text_top - text_panel_height,
                text_panel_width,
                text_panel_height,
            ),
            scale,
            1.0,
        );
        let mut y = text_top - 3.0 * scale;
        for (index, (counter, text)) in rows.iter().enumerate() {
            if index == PerfCounter::DISPLAYED.len() {
                y -= 30.0 * scale;
            }
            panel.color = counter_color(*counter);
            panel.text(
                text,
                [3.0 * scale, y - row_height / 2.0],
                scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
            y -= row_height;
        }

        // The source moves the bar's outer table to the front so its tooltip
        // remains above the lower counter table when the mouse is near its edge.
        styles.drawables["black8"].draw(&mut panel, outer, scale, 1.0);
        panel.color = Color::DARK_GRAY;
        panel.rect(bar.x, bar.y, bar.width, bar.height);
        let sum: f32 = PerfCounter::DISPLAYED
            .iter()
            .map(|counter| values[*counter as usize])
            .sum();
        let total = sum.max(values[PerfCounter::Frame as usize]);
        let mut accumulator = 0.0;
        let mut hovered = None;
        // Before the first timed frame there are no segments, only the empty bar.
        if total != 0.0 {
            for counter in PerfCounter::DISPLAYED {
                let value = values[counter as usize];
                let x = bar.x + accumulator / total * bar.width;
                let width = bar.width * value / total;
                panel.color = counter_color(counter);
                panel.rect(x, bar.y, width, bar.height);
                // Arc Rect.contains includes the far edges. At a shared edge,
                // the later displayed counter replaces the earlier one.
                if x <= pointer[0]
                    && x + width >= pointer[0]
                    && bar.y <= pointer[1]
                    && bar.y + bar.height >= pointer[1]
                {
                    hovered = Some(counter);
                }
                accumulator += value;
            }
        }
        if let Some(counter) = hovered {
            let text = format!(
                "{}: {}",
                display_name(counter),
                strings::fixed(values[counter as usize], 1)
            );
            let width = metrics.width(&text, FontKind::Outline, scale);
            let height = metrics
                .text_field_layout(&[], FontKind::Outline, scale)
                .cap_height;
            let x = pointer[0] + 30.0 * scale;
            let y = pointer[1] - 30.0 * scale;
            let pad = 4.0 * scale;
            panel.color = Color::new(0.0, 0.0, 0.0, 0.5);
            panel.rect(
                x - pad,
                y - height - pad,
                width + pad * 2.0,
                height + pad * 2.0,
            );
            panel.color = Color::WHITE;
            panel.text(
                text,
                [x, y - height / 2.0],
                scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
        }
        list.commands.append(&mut panel.commands);
    }
}

fn counter_color(counter: PerfCounter) -> Color {
    match counter {
        PerfCounter::BuildingUpdate => Pal::ITEMS,
        PerfCounter::PowerUpdate => Pal::POWER_LIGHT,
        PerfCounter::UnitUpdate => Color::ROYAL,
        PerfCounter::Ui => Pal::REMOVE,
        PerfCounter::Render => Pal::REACTOR_PURPLE,
        PerfCounter::StateUpdate => Color::CYAN,
        PerfCounter::Other => Color::PINK,
        PerfCounter::EntityMisc => Color::SKY,
        PerfCounter::BulletUpdate => Pal::RED_DUST,
        _ => Color::WHITE,
    }
}

/// Strings.insertSpaces(Strings.capitalize(counter.name())) for the enum's ASCII names.
fn display_name(counter: PerfCounter) -> String {
    let mut text = String::new();
    for (index, character) in counter.name().chars().enumerate() {
        if index == 0 {
            text.push(character.to_ascii_uppercase());
        } else {
            if character.is_ascii_uppercase() {
                text.push(' ');
            }
            text.push(character);
        }
    }
    text
}
