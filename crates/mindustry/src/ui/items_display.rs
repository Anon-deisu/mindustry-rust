// Source: core/src/mindustry/ui/ItemsDisplay.java
use super::{
    Bundle, Styles,
    element::{Bounds, TextMetrics, WHITE, alpha, lerp_color},
    fonts::icon_code,
    format::format_amount,
    menu_builder::MenuAssetSource,
};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::interp::{Interp, Interpolation},
        scene::ui::scroll_pane::ScrollPane,
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::{Item, ItemSeq},
};

pub struct DisplayRow {
    pub item: ContentId,
    pub amount: i32,
    pub shine_age: Option<f32>,
}

pub struct ItemsDisplay {
    pub collapsed: bool,
    pub rows: Vec<DisplayRow>,
    pub visible: bool,
    openness: f32,
    pub(super) header: Bounds,
    pane: Bounds,
    pub(super) scroll: ScrollPane,
}

impl Default for ItemsDisplay {
    fn default() -> Self {
        Self {
            collapsed: false,
            rows: Vec::new(),
            visible: true,
            openness: 1.0,
            header: Bounds::default(),
            pane: Bounds::default(),
            scroll: ScrollPane::default(),
        }
    }
}

impl ItemsDisplay {
    pub(super) fn pane_hit(&self, [x, y]: [f32; 2]) -> bool {
        self.visible && !self.collapsed && self.pane.contains(x, y)
    }
    pub(super) fn wheel(&mut self, amount: f32) -> bool {
        if self.scroll.max_y() > 0.0 {
            self.scroll.wheel(0.0, amount);
            true
        } else {
            false
        }
    }

    pub fn rebuild(&mut self, content: &[Item], items: Option<&ItemSeq>, shine: Option<&[bool]>) {
        self.rows.clear();
        self.scroll = ScrollPane::default();
        self.scroll.set_scrolling_disabled(true, false);
        self.header = Bounds::default();
        self.pane = Bounds::default();
        self.visible = items.is_some();
        self.openness = if self.collapsed { 0.0 } else { 1.0 };
        if let Some(items) = items {
            for view in content {
                if items.has(view.id) {
                    self.rows.push(DisplayRow {
                        item: view.id,
                        amount: items.get(view.id),
                        shine_age: shine.filter(|flags| flags[view.id as usize]).map(|_| 0.0),
                    });
                }
            }
        }
    }
    pub fn toggle(&mut self) {
        self.collapsed = !self.collapsed;
    }
    pub fn update(&mut self, delta_seconds: f32) {
        self.scroll.act(delta_seconds);
        self.openness = (self.openness
            + if self.collapsed {
                -delta_seconds / 0.3
            } else {
                delta_seconds / 0.3
            })
        .clamp(0.0, 1.0);
        for row in &mut self.rows {
            if let Some(age) = &mut row.shine_age {
                *age += delta_seconds;
            }
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bounds: Bounds,
        items: &[Item],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        scale: f32,
        parent_alpha: f32,
        pointer: [f32; 2],
        pressed: bool,
    ) {
        if !self.visible {
            return;
        }
        let font = FontKind::Default;
        let mut numbers_width = 0.0f32;
        let mut names_width = 0.0f32;
        let mut content_height = 0.0;
        let mut rows = Vec::with_capacity(self.rows.len());
        for row in &self.rows {
            let item = &items[row.item as usize];
            let count = format_amount(row.amount as i64, bundle);
            numbers_width = numbers_width.max(metrics.width(&count, font, scale));
            names_width = names_width.max(metrics.width(&item.localized_name, font, scale));
            let height = metrics
                .wrapped_height(&item.localized_name, font, scale, 0.0)
                .max(24.0 * scale);
            content_height += height;
            rows.push((row, item, count, height));
        }
        // The pane's table has a 24px image with 4px on each side and a
        // separate 30px right margin. Its Collapser retains width when hidden.
        let content_width = numbers_width + names_width + 62.0 * scale;
        let pane_style = styles.get("defaultPane");
        self.scroll.set_style(pane_style, assets, scale);
        let [pane_width, _] = self.scroll.preferred_size([content_width, content_height]);
        let arrow = icon_code("downOpen").unwrap();
        let arrow_size = assets.glyph_min_size(arrow, FontKind::Icon);
        let label = bundle.resolve("@globalitems");
        let header_width = (200.0 * scale)
            .max(metrics.width(label, font, scale) + arrow_size + 24.0 * scale)
            .max(pane_width)
            .min(bounds.width - 24.0 * scale);
        let label_width = header_width - 24.0 * scale - arrow_size;
        let header_height = metrics
            .wrapped_height(label, font, scale, label_width)
            .max(arrow_size)
            + 24.0 * scale;
        let top = bounds.y + bounds.height;
        let header = Bounds::new(
            bounds.x + 12.0 * scale,
            top - 15.0 * scale - header_height,
            header_width,
            header_height,
        );
        self.header = header;
        let pane_width = pane_width.min(header.width);
        let shown_height = (content_height * self.openness)
            .min((header.y - bounds.y - 14.0 * scale).max(0.0));
        self.pane = Bounds::new(
            header.x + (header.width - pane_width) / 2.0,
            header.y - 4.0 * scale - shown_height,
            pane_width,
            shown_height,
        );
        let bottom = self.pane.y - 10.0 * scale;
        list.color = alpha(WHITE, parent_alpha);
        list.nine_patch(
            "button",
            [bounds.x, bottom, header.width + 24.0 * scale, top - bottom],
            scale,
        );
        let over = header.contains(pointer[0], pointer[1]);
        let state = if pressed && over {
            "down"
        } else if self.collapsed {
            "checked"
        } else if over {
            "over"
        } else {
            "up"
        };
        styles
            .get("flatTogglet")
            .drawable(state)
            .unwrap()
            .draw(list, header, scale, parent_alpha);
        list.color = alpha(WHITE, parent_alpha);
        let cy = header.y + header.height / 2.0;
        // Table.button reverses the image and label cells.
        crate::ui::icon_draw::centered(
            list,
            if self.collapsed {
                icon_code("upOpen").unwrap()
            } else {
                arrow
            },
            [header.x + 12.0 * scale + arrow_size / 2.0, cy],
        );
        list.text_wrapped(
            label,
            [header.x + (header.width + arrow_size) / 2.0, cy],
            label_width,
            scale,
            align::CENTER,
            font,
        );
        if shown_height <= 1.0 {
            list.reset();
            return;
        }
        let widget = self.scroll.layout(self.pane, [content_width, content_height]);
        list.push_clip(self.scroll.area.rect());
        let mut top = widget.y + widget.height;
        for (row, view, count, row_height) in rows {
            let x = widget.x;
            let y = top - row_height / 2.0;
            top -= row_height;
            let color = match row.shine_age {
                Some(age) => {
                    let p = (age / 0.75).clamp(0.0, 1.0);
                    lerp_color(Pal::ACCENT, WHITE, Interp::FADE.apply(p))
                }
                None => WHITE,
            };
            list.color = alpha(color, parent_alpha);
            list.text(
                count,
                [x, y],
                scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.color = alpha(WHITE, parent_alpha);
            let icon = view
                .ui_icon
                .as_ref()
                .expect("UI item icons are loaded before drawing");
            list.sprite(
                &icon.name,
                x + numbers_width + 16.0 * scale,
                y,
                24.0 * scale,
                24.0 * scale,
                0.0,
            );
            list.color = alpha(Color::LIGHT_GRAY, parent_alpha);
            list.text(
                &view.localized_name,
                [x + numbers_width + 32.0 * scale, y],
                scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.scroll
            .draw_bars(list, pane_style, scale, alpha(WHITE, parent_alpha));
        list.reset();
    }
}
