// Source: core/src/mindustry/ui/CoreItemsDisplay.java
use super::{
    Bundle,
    element::{Bounds, TextMetrics, WHITE, alpha},
    format::format_amount,
};
use crate::{
    ContentId,
    graphics::draw::{DrawList, FontKind, align},
    type_::Item,
    world::modules::ItemModule,
};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct CoreItemsDisplay {
    used_items: BTreeSet<ContentId>,
    visible_items: Vec<ContentId>,
    pub background: bool,
}

impl CoreItemsDisplay {
    pub fn reset_used(&mut self) {
        self.used_items.clear();
        self.background = false;
    }

    /// `Seq.contains` in the source stops after the first newly seen item each update.
    pub fn update(&mut self, items: &[Item], core: Option<&ItemModule>) -> bool {
        if let Some(core) = core {
            for item in items {
                if core.get(item.id) > 0 && self.used_items.insert(item.id) {
                    self.visible_items = items
                        .iter()
                        .filter(|item| self.used_items.contains(&item.id))
                        .map(|item| item.id)
                        .collect();
                    self.background = !self.used_items.is_empty();
                    return true;
                }
            }
        }
        false
    }

    pub fn visible_items(&self) -> &[ContentId] {
        &self.visible_items
    }

    fn columns(
        &self,
        core: Option<&ItemModule>,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        scale: f32,
    ) -> [f32; 4] {
        let mut columns = [52.0 * scale; 4];
        for (index, id) in self.visible_items.iter().enumerate() {
            let count = core.map_or(0, |items| items.get(*id));
            let width = metrics.width(
                &format_amount(count as i64, bundle),
                FontKind::Default,
                scale,
            );
            columns[index % 4] = columns[index % 4].max(width);
        }
        columns
    }

    pub fn preferred_size(
        &self,
        core: Option<&ItemModule>,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        scale: f32,
    ) -> [f32; 2] {
        if self.visible_items.is_empty() {
            return [0.0, 0.0];
        }
        let columns = self.columns(core, bundle, metrics, scale);
        let count = self.visible_items.len().min(4);
        let width = 8.0 * scale
            + columns[..count]
                .iter()
                .map(|width| width + 30.0 * scale)
                .sum::<f32>();
        let row_height = (24.0 * scale).max(metrics.line_height(FontKind::Default, scale));
        [
            width,
            8.0 * scale + self.visible_items.len().div_ceil(4) as f32 * row_height,
        ]
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        items: &[Item],
        core: Option<&ItemModule>,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        scale: f32,
        parent_alpha: f32,
    ) {
        if self.background {
            list.color = crate::arc::graphics::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.6 * parent_alpha,
            };
            list.rect(bounds.x, bounds.y, bounds.width, bounds.height);
        }
        let columns = self.columns(core, bundle, metrics, scale);
        let row_height = (24.0 * scale).max(metrics.line_height(FontKind::Default, scale));
        for (index, id) in self.visible_items.iter().enumerate() {
            let view = items
                .iter()
                .find(|view| view.id == *id)
                .expect("Visible core items belong to the content registry");
            let x = bounds.x
                + 4.0 * scale
                + columns[..index % 4]
                    .iter()
                    .map(|width| width + 30.0 * scale)
                    .sum::<f32>();
            let y =
                bounds.y + bounds.height - 4.0 * scale - row_height * ((index / 4) as f32 + 0.5);
            list.color = alpha(WHITE, parent_alpha);
            let icon = view
                .ui_icon
                .as_ref()
                .expect("UI item icons are loaded before drawing");
            let fit = (24.0 * scale / icon.width).min(24.0 * scale / icon.height);
            list.sprite(
                &icon.name,
                x + 12.0 * scale,
                y,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            let amount = core.map_or(0, |items| items.get(*id));
            list.text(
                format_amount(amount as i64, bundle),
                [x + 27.0 * scale, y],
                scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.reset();
    }

    pub fn tooltip(
        &self,
        point: [f32; 2],
        bounds: Bounds,
        items: &[Item],
        core: Option<&ItemModule>,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        scale: f32,
    ) -> Option<String> {
        let columns = self.columns(core, bundle, metrics, scale);
        let row_height = (24.0 * scale).max(metrics.line_height(FontKind::Default, scale));
        for (index, id) in self.visible_items.iter().enumerate() {
            let x = bounds.x
                + 4.0 * scale
                + columns[..index % 4]
                    .iter()
                    .map(|width| width + 30.0 * scale)
                    .sum::<f32>();
            let y = bounds.y + bounds.height - 4.0 * scale - row_height * ((index / 4 + 1) as f32);
            if Bounds::new(x, y, 24.0 * scale, row_height).contains(point[0], point[1]) {
                return Some(
                    items
                        .iter()
                        .find(|view| view.id == *id)
                        .unwrap()
                        .localized_name
                        .clone(),
                );
            }
            if Bounds::new(x + 27.0 * scale, y, columns[index % 4], row_height)
                .contains(point[0], point[1])
            {
                return Some(core.map_or(0, |items| items.get(*id)).to_string());
            }
        }
        None
    }
}
