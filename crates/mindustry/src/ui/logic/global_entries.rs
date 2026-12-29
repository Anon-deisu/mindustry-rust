// Source: core/src/mindustry/logic/GlobalVarsDialog.java
// Source: core/src/mindustry/logic/LogicDialog.java
pub use crate::logic::VarEntry as GlobalEntry;
use crate::{
    arc::graphics::Color,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Bundle,
        dialogs::logic_dialog::VariableRow,
        element::{Bounds, TextMetrics, WHITE, lerp_color},
    },
};

impl GlobalEntry {
    pub fn section(&self) -> bool {
        self.name.starts_with("section")
    }

    pub fn description<'a>(&'a self, bundle: &'a Bundle) -> &'a str {
        if self.section() || self.description.is_empty() {
            bundle.get(&format!("lglobal.{}", self.name)).unwrap_or("")
        } else {
            &self.description
        }
    }
}

/// The scroller and renderer use the same wrapped label heights and atlas
/// padding. The name column is shared across sections, as in the Arc table.
pub(crate) struct GlobalTable {
    pub height: f32,
    scale: f32,
    rows: Vec<f32>,
    name_width: f32,
    description_width: f32,
    padding: [f32; 4],
}

impl GlobalTable {
    pub fn measure(
        entries: &[GlobalEntry],
        bundle: &Bundle,
        screen_width: f32,
        scale: f32,
        padding: [f32; 4],
        metrics: &impl TextMetrics,
    ) -> Self {
        let description_width = (screen_width * 0.9 / scale - 240.0).min(600.0) * scale;
        let mut name_width = 0.0_f32;
        let mut height = 20.0 * scale;
        let rows = entries
            .iter()
            .map(|entry| {
                let row = if entry.section() {
                    metrics.line_height(FontKind::Default, scale) + 18.0 * scale
                } else {
                    name_width = name_width.max(label_width(&entry.name, metrics, scale));
                    let wrapped = metrics.wrapped_height(
                        entry.description(bundle),
                        FontKind::Outline,
                        scale,
                        description_width,
                    );
                    (wrapped + padding[2] + padding[3])
                        .max(metrics.line_height(FontKind::Outline, scale))
                        + 4.0 * scale
                };
                height += row;
                row
            })
            .collect();
        Self {
            height,
            scale,
            rows,
            name_width,
            description_width,
            padding,
        }
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        entries: &[GlobalEntry],
        bundle: &Bundle,
        pane: Bounds,
        scroll: f32,
    ) {
        let s = self.scale;
        let [left, right, top, bottom] = self.padding;
        let description = self.description_width + left + right + 4.0 * s;
        let width = self.name_width + description + 24.0 * s;
        let x = pane.x + (pane.width - width) / 2.0 - 3.0 * s;
        let mut y = pane.y + pane.height + scroll - 10.0 * s;
        list.push_clip(pane.rect());
        for (entry, height) in entries.iter().zip(&self.rows) {
            y -= height;
            if entry.section() {
                list.color = Pal::ACCENT;
                list.text(
                    bundle.resolve(&format!("@lglobal.{}", entry.name)),
                    [x + width / 2.0, y + height / 2.0 + 5.0 * s],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
                list.rect(x, y + 8.0 * s, width, 4.0 * s);
                continue;
            }
            let row = Bounds::new(x, y + 4.0 * s, self.name_width, height - 4.0 * s);
            let x = label_cell(list, row, s, &entry.name, Pal::GRAY, WHITE);
            let x = stub(list, x, row.y, row.height, s, Pal::GRAY);
            list.color = WHITE;
            list.nine_patch("pane", [x, row.y, description, row.height], s);
            list.text_wrapped(
                entry.description(bundle),
                [
                    x + left + 2.0 * s,
                    row.y + (row.height + bottom - top) / 2.0,
                ],
                self.description_width,
                s,
                align::LEFT,
                FontKind::Outline,
            );
        }
        list.pop_clip();
    }
}

fn label_width(label: &str, metrics: &impl TextMetrics, scale: f32) -> f32 {
    metrics.width(&format!(" {label} "), FontKind::Outline, scale)
}

fn stub(list: &mut DrawList, x: f32, y: f32, height: f32, scale: f32, mut color: Color) -> f32 {
    color.mul(0.5);
    list.color = color;
    list.rect(x, y, 8.0 * scale, height);
    x + 8.0 * scale
}

fn label_cell(
    list: &mut DrawList,
    cell: Bounds,
    scale: f32,
    text: &str,
    background: Color,
    color: Color,
) -> f32 {
    let x = stub(list, cell.x, cell.y, cell.height, scale, background);
    list.color = background;
    list.rect(x, cell.y, cell.width, cell.height);
    list.color = color;
    list.text(
        format!(" {text} "),
        [x, cell.y + cell.height / 2.0],
        scale,
        0.0,
        align::LEFT,
        FontKind::Outline,
    );
    x + cell.width + 4.0 * scale
}

pub(crate) struct VariableTable {
    pub height: f32,
    scale: f32,
    name_width: f32,
    type_width: f32,
    panel: [f32; 4],
    button: [f32; 4],
}

impl VariableTable {
    pub fn measure(
        rows: &[VariableRow],
        scale: f32,
        panel: [f32; 4],
        button: [f32; 4],
        metrics: &impl TextMetrics,
    ) -> Self {
        let mut name_width = 0.0_f32;
        let mut type_width = 120.0 * scale;
        for row in rows {
            name_width = name_width.max(label_width(&row.name, metrics, scale));
            type_width = type_width.max(label_width(row.type_name, metrics, scale));
        }
        Self {
            height: (20.0 + rows.len() as f32 * 49.0) * scale + button[2] + button[3],
            scale,
            name_width,
            type_width,
            panel,
            button,
        }
    }

    pub fn draw(&self, list: &mut DrawList, rows: &[VariableRow], pane: Bounds, scroll: f32) {
        let s = self.scale;
        let [left, right, top, bottom] = self.panel;
        let value_width = 148.0 * s + left + right;
        let width = self.name_width
            + self.type_width
            + value_width
            + 32.0 * s
            + self.button[0]
            + self.button[1];
        let height = self.height - 20.0 * s;
        let x = pane.x + (pane.width - width) / 2.0 - 3.0 * s;
        let y = pane.y + pane.height - 10.0 * s + scroll;
        list.push_clip(pane.rect());
        list.color = WHITE;
        list.nine_patch("button", [x, y - height, width, height], s);
        for (index, row) in rows.iter().enumerate() {
            let y = y - self.button[2] - (45.0 + index as f32 * 49.0) * s;
            let h = 45.0 * s;
            let name = Bounds::new(x + self.button[0], y, self.name_width, h);
            let x = label_cell(list, name, s, &row.name, Pal::GRAY, Pal::ACCENT);
            let x = stub(list, x, y, h, s, Pal::GRAY);
            list.color = WHITE;
            list.nine_patch("pane", [x, y, value_width, h], s);
            list.push_clip([x, y, value_width, h]);
            list.color = lerp_color(WHITE, Pal::ACCENT, row.changed_ticks / 12.0);
            list.text_wrapped(
                &row.value,
                [x + left + 4.0 * s, y + (h + bottom - top) / 2.0],
                140.0 * s,
                s,
                align::LEFT,
                FontKind::Outline,
            );
            list.pop_clip();
            let ty = Bounds::new(x + value_width + 4.0 * s, y, self.type_width, h);
            label_cell(list, ty, s, row.type_name, row.type_color, WHITE);
        }
        list.pop_clip();
    }
}
