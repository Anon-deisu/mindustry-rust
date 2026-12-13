// Source: core/src/mindustry/logic/LogicDialog.java (showAddDialog)
// Source: core/src/mindustry/logic/LCategory.java
use super::{Hit, LogicDialog};
use crate::{
    arc::scene::ui::tooltip::{Tooltip, TooltipStyle, TooltipTarget},
    graphics::{Pal, draw::{DrawList, FontKind, align}},
    ui::{
        Bundle, Styles,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{icon_code, icon_font},
        icon_draw, logic::statement_editor,
    },
};

struct Instruction {
    opcode: &'static str,
    name: String,
    bounds: Bounds,
    tooltip: Option<Tooltip>,
}

struct Category {
    key: &'static str,
    icon: &'static str,
    label: String,
    bounds: Bounds,
    tooltip: Tooltip,
    buttons: Vec<Instruction>,
}

#[derive(Default)]
pub(super) struct Catalog {
    pub first: Option<&'static str>,
    frame: Bounds,
    categories: Vec<Category>,
}

impl Drop for Catalog {
    fn drop(&mut self) {
        for category in &self.categories {
            category.tooltip.set_attached(false);
            for button in &category.buttons {
                if let Some(tooltip) = &button.tooltip {
                    tooltip.set_attached(false);
                }
            }
        }
    }
}

impl Catalog {
    fn build(dialog: &LogicDialog, bundle: &Bundle) -> Self {
        let mut catalog = Self::default();
        // An unmatched surrogate cannot match a scalar instruction name.
        let Ok(search) = dialog.search_editor.as_ref().unwrap().text() else { return catalog };
        for spec in statement_editor::available(
            dialog.canvas.privileged, dialog.logic_unit_control, &search,
            bundle, dialog.canvas.localized,
        ) {
            // The first provider is selected before the entries are grouped by category.
            catalog.first.get_or_insert(spec.opcode);
            let key = statement_editor::category(spec.opcode);
            let index = catalog.categories.iter().position(|category| category.key == key)
                .unwrap_or_else(|| {
                    let icon = match key {
                        "io" => "logicSmall",
                        "block" => "effectSmall",
                        "operation" => "settingsSmall",
                        "control" => "rotateSmall",
                        "unit" => "unitsSmall",
                        "world" => "terrainSmall",
                        _ => unreachable!(),
                    };
                    catalog.categories.push(Category {
                        key, icon,
                        label: bundle.resolve(&format!("@lcategory.{key}")).to_owned(),
                        bounds: Bounds::default(),
                        tooltip: Tooltip::new(bundle.resolve(&format!("@lcategory.{key}.description"))),
                        buttons: Vec::new(),
                    });
                    catalog.categories.len() - 1
                });
            catalog.categories[index].buttons.push(Instruction {
                opcode: spec.opcode,
                name: statement_editor::localized_name(spec.opcode, bundle, dialog.canvas.localized),
                bounds: Bounds::default(),
                tooltip: None,
            });
        }
        catalog
    }

    pub fn instruction_at(&self, [x, y]: [f32; 2]) -> Option<&'static str> {
        self.categories.iter().flat_map(|category| &category.buttons)
            .find(|button| button.bounds.contains(x, y)).map(|button| button.opcode)
    }

    pub fn tooltip_targets(
        &mut self, pane: Bounds, bundle: &Bundle, styles: &Styles,
    ) -> Vec<TooltipTarget> {
        let mut targets = Vec::new();
        let mut publish = |tooltip: &Tooltip, bounds: Bounds| {
            let left = bounds.x.max(pane.x);
            let bottom = bounds.y.max(pane.y);
            let right = (bounds.x + bounds.width).min(pane.x + pane.width);
            let top = (bounds.y + bounds.height).min(pane.y + pane.height);
            if right > left && top > bottom {
                targets.push(TooltipTarget {
                    tooltip: tooltip.clone(),
                    bounds: Bounds::new(left, bottom, right - left, top - bottom),
                });
            }
        };
        for category in &mut self.categories {
            publish(&category.tooltip, category.bounds);
            for button in &mut category.buttons {
                if button.tooltip.is_none() {
                    let key = format!("lst.{}", statement_editor::type_name(button.opcode));
                    if let Some(key) = statement_editor::tooltip_key(&key, bundle) {
                        button.tooltip = Some(Tooltip::styled(
                            format!("[lightgray]{}", bundle.get(&key).unwrap()),
                            TooltipStyle {
                                background: styles.drawables["black8"].clone(),
                                font: FontKind::Outline,
                                margin: 4.0,
                            },
                        ));
                    }
                }
                if let Some(tooltip) = &button.tooltip { publish(tooltip, button.bounds); }
            }
        }
        targets
    }
}

impl LogicDialog {
    pub(super) fn layout_add(&mut self, area: Bounds, bundle: &Bundle, metrics: &impl TextMetrics) {
        if self.catalog.is_none() {
            self.catalog = Some(Catalog::build(self, bundle));
        }
        let catalog = self.catalog.as_mut().unwrap();
        let editor = self.search_editor.as_mut().unwrap();
        let s = self.scale;
        let [left, right, top, bottom] = self.button_padding.map(|p| p * s);
        let label_height = metrics.line_height(FontKind::Default, s);
        let heading_height = label_height.max(15.0 * s);
        let mut width = 0.0_f32;
        let mut height = 0.0;
        for category in &mut catalog.categories {
            category.bounds.width = metrics.width(&category.label, FontKind::Default, s);
            category.bounds.height = label_height;
            width = width.max(category.bounds.width + 45.0 * s)
                .max(category.buttons.len().min(3) as f32 * 130.0 * s);
            height += heading_height + (15.0 + category.buttons.len().div_ceil(3) as f32 * 50.0) * s;
        }
        let zoom = self.icon_sizes["zoom"];
        let search_height = editor.pref_height().max(zoom);
        let header = search_height + 4.0 * s;
        // Cell.maxHeight scales the graphics-height argument through Scl.scl.
        let frame_height = (top + header + height + bottom).min(self.height * 0.8 * s).min(area.height);
        let pane_height = (frame_height - top - bottom - header).max(0.0);
        let bar = if height > pane_height { self.pane.bar_width() } else { 0.0 };
        let inner_width = (width + bar).max(editor.pref_width() + zoom + 8.0 * s);
        let frame_width = (inner_width + left + right).min(area.width);
        let frame = Bounds::new(
            area.x + (area.width - frame_width) / 2.0,
            area.y + (area.height - frame_height) / 2.0,
            frame_width, frame_height,
        );
        catalog.frame = frame;
        let pane = Bounds::new(
            frame.x + left, frame.y + bottom, frame.width - left - right, pane_height,
        );
        let inset = zoom + 8.0 * s;
        editor.message_text = Some(bundle.resolve("@players.search").to_owned());
        editor.set_bounds(Bounds::new(
            pane.x + inset, pane.y + pane.height + 4.0 * s, pane.width - inset, search_height,
        ), metrics);
        self.pane.layout(pane, [width, height], true);
        let widget = self.pane.widget();
        let mut y = widget.y + (widget.height + height) / 2.0;
        for category in &mut catalog.categories {
            y -= 10.0 * s + heading_height;
            category.bounds.x = widget.x + 30.0 * s;
            category.bounds.y = y + (heading_height - label_height) / 2.0;
            y -= 5.0 * s;
            for row in category.buttons.chunks_mut(3) {
                y -= 50.0 * s;
                for (column, button) in row.iter_mut().enumerate() {
                    button.bounds = Bounds::new(
                        widget.x + column as f32 * 130.0 * s, y, 130.0 * s, 50.0 * s,
                    );
                }
            }
        }
    }

    pub(super) fn draw_add(&mut self, list: &mut DrawList, styles: &Styles, metrics: &impl TextMetrics) {
        let catalog = self.catalog.as_ref().unwrap();
        let s = self.scale;
        list.color = WHITE;
        list.nine_patch("button", catalog.frame.rect(), s);
        let editor = self.search_editor.as_mut().unwrap();
        let search = editor.bounds;
        icon_draw::centered(list, icon_code("zoom").unwrap(), [
            search.x - 8.0 * s - self.icon_sizes["zoom"] / 2.0, search.y + search.height / 2.0,
        ]);
        editor.draw(list, metrics, 1.0);
        let viewport = self.pane.viewport();
        let widget = self.pane.widget();
        list.push_clip(viewport.rect());
        for category in &catalog.categories {
            let label = category.bounds;
            let center = label.y + label.height / 2.0;
            list.color = Pal::DARKISH_GRAY;
            icon_draw::centered_font(list, icon_code(category.icon).unwrap(), icon_font(category.icon),
                [label.x - 17.5 * s, center]);
            list.text(&category.label, [label.x, center], s, 0.0, align::LEFT, FontKind::Default);
            let line = label.x + label.width + 10.0 * s;
            list.rect(line, center - 2.5 * s, widget.x + widget.width - 5.0 * s - line, 5.0 * s);
            for button in &category.buttons {
                let b = button.bounds;
                let [x, y] = self.pointer;
                let state = if viewport.contains(x, y) && b.contains(x, y) {
                    if self.pressed == Some(Hit::Instruction(button.opcode)) { "down" } else { "over" }
                } else { "up" };
                styles.get("flatt").drawable(state).unwrap().draw(list, b, s, 1.0);
                list.color = statement_editor::color(button.opcode);
                list.text_wrapped(&button.name, [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    b.width, s, align::CENTER, FontKind::Outline);
            }
        }
        list.pop_clip();
    }
}
