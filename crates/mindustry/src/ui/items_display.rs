// Source: core/src/mindustry/ui/ItemsDisplay.java
use super::{
    Bundle, Styles,
    element::{Bounds, TextMetrics, WHITE, alpha, lerp_color, rgba},
    fonts::icon_code,
    format::format_amount,
};
use crate::{
    ContentId,
    graphics::draw::{DrawList, FontKind, align},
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
    pub scroll_y: f32,
    pub visible: bool,
    openness: f32,
}

impl Default for ItemsDisplay {
    fn default() -> Self {
        Self {
            collapsed: false,
            rows: Vec::new(),
            scroll_y: 0.0,
            visible: true,
            openness: 1.0,
        }
    }
}

impl ItemsDisplay {
    pub fn header_bounds(bounds: Bounds, metrics: &impl TextMetrics, scale: f32) -> Bounds {
        let height = metrics.line_height(FontKind::Default, scale) + 24.0 * scale;
        Bounds::new(
            bounds.x + 12.0 * scale,
            bounds.y + bounds.height - 15.0 * scale - height,
            (bounds.width - 24.0 * scale).max(200.0 * scale),
            height,
        )
    }
    pub fn rebuild(&mut self, content: &[Item], items: Option<&ItemSeq>, shine: Option<&[bool]>) {
        self.rows.clear();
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
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        items: &[Item],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        scale: f32,
        parent_alpha: f32,
    ) {
        if !self.visible {
            return;
        }
        list.color = alpha(WHITE, parent_alpha);
        list.nine_patch("button", bounds.rect(), scale);
        let header = Self::header_bounds(bounds, metrics, scale);
        let style = styles.get("flatTogglet");
        style
            .drawable(if self.collapsed { "checked" } else { "up" })
            .unwrap()
            .draw(list, header, scale, parent_alpha);
        list.color = alpha(WHITE, parent_alpha);
        list.text(
            bundle.resolve("@globalitems"),
            [header.x + 12.0 * scale, header.y + header.height / 2.0],
            scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        crate::ui::icon_draw::centered(
            list,
            icon_code(if self.collapsed { "upOpen" } else { "downOpen" }).unwrap(),
            [
                header.x + header.width - 27.0 * scale,
                header.y + header.height / 2.0,
            ],
        );
        let row_height = metrics
            .line_height(FontKind::Default, scale)
            .max(24.0 * scale);
        let content_height = row_height * self.rows.len() as f32;
        let shown_height = (content_height * self.openness).min(header.y - bounds.y - 14.0 * scale);
        if shown_height <= 1.0 {
            return;
        }
        let numbers_width = self
            .rows
            .iter()
            .map(|row| {
                metrics.width(
                    &format_amount(row.amount as i64, bundle),
                    FontKind::Default,
                    scale,
                )
            })
            .fold(0.0, f32::max);
        list.push_clip([
            bounds.x + 12.0 * scale,
            header.y - 4.0 * scale - shown_height,
            bounds.width - 24.0 * scale,
            shown_height,
        ]);
        for (index, row) in self.rows.iter().enumerate() {
            let view = items
                .iter()
                .find(|view| view.id == row.item)
                .expect("Displayed items belong to the content registry");
            let x = bounds.x + 12.0 * scale;
            let y = header.y - 4.0 * scale - row_height * (index as f32 + 0.5) + self.scroll_y;
            let color = match row.shine_age {
                Some(age) => {
                    let p = (age / 0.75).clamp(0.0, 1.0);
                    let fade = p * p * p * (p * (p * 6.0 - 15.0) + 10.0);
                    lerp_color(rgba(0xffd37fff), WHITE, fade)
                }
                None => WHITE,
            };
            list.color = alpha(color, parent_alpha);
            list.text(
                format_amount(row.amount as i64, bundle),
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
            let fit = (24.0 * scale / icon.width).min(24.0 * scale / icon.height);
            list.sprite(
                &icon.name,
                x + numbers_width + 16.0 * scale,
                y,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            list.color = alpha(rgba(0xbfbfbfff), parent_alpha);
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
        list.reset();
    }
}
