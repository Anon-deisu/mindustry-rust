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
use crate::arc::scene::ui::tooltip::{Tooltip, TooltipStyle, TooltipTarget};
use super::styles::Drawable;

struct ItemActors { name: Tooltip, amount: Tooltip }
impl ItemActors {
    fn new(item: &Item) -> Self {
        let style = TooltipStyle { background: Drawable::Tinted("whiteui", crate::arc::graphics::Color::new(0.0, 0.0, 0.0, 0.6)), font: FontKind::Outline, margin: 4.0 };
        Self { name: Tooltip::styled(&item.localized_name, style.clone()), amount: Tooltip::styled("0", style) }
    }
    fn detach(&self) { self.name.set_attached(false); self.amount.set_attached(false); }
}

#[derive(Default)]
pub struct CoreItemsDisplay {
    used_items: BTreeSet<ContentId>,
    visible_items: Vec<ContentId>,
    pub background: bool,
    actors: Vec<ItemActors>,
    margin: f32,
}

impl CoreItemsDisplay {
    pub fn reset_used(&mut self) {
        self.used_items.clear();
        self.background = false;
    }

    pub fn clear(&mut self) {
        for actor in &self.actors { actor.detach(); }
        self.actors.clear();
        self.visible_items.clear();
    }

    /// Original Table.act: update the one core first, then the current label actors.
    pub fn act(&mut self, items: &[Item], core: Option<&ItemModule>) {
        if self.update(items, core) {
            for actor in &self.actors { actor.detach(); }
            self.actors = self.visible_items.iter().map(|id| ItemActors::new(items.iter().find(|item| item.id == *id).unwrap())).collect();
        }
        for (id, actor) in self.visible_items.iter().zip(&self.actors) {
            actor.amount.set_text(core.map_or(0, |module| module.get(*id)).to_string());
        }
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
                    self.margin = 4.0;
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

    pub fn empty_preferred_size(&self, scale: f32) -> [f32; 2] {
        [2.0 * self.margin * scale; 2]
    }

    pub fn preferred_size(
        &self,
        core: Option<&ItemModule>,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        scale: f32,
    ) -> [f32; 2] {
        if self.visible_items.is_empty() {
            return self.empty_preferred_size(scale);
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
        let preferred_width = self.preferred_size(core, bundle, metrics, scale)[0];
        for (index, id) in self.visible_items.iter().enumerate() {
            let view = items
                .iter()
                .find(|view| view.id == *id)
                .expect("Visible core items belong to the content registry");
            let x = bounds.x + ((bounds.width - preferred_width) / 2.0).round()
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

    pub fn tooltip_targets(
        &self, bounds: Bounds, core: Option<&ItemModule>, bundle: &Bundle,
        metrics: &impl TextMetrics, scale: f32,
    ) -> Vec<TooltipTarget> {
        let columns = self.columns(core, bundle, metrics, scale);
        let label_height = metrics.line_height(FontKind::Default, scale);
        let row_height = (24.0 * scale).max(label_height);
        let width = self.preferred_size(core, bundle, metrics, scale)[0];
        let left = bounds.x + ((bounds.width - width) / 2.0).round() + 4.0 * scale;
        let mut targets = Vec::with_capacity(self.actors.len() * 2);
        for (index, actor) in self.actors.iter().enumerate() {
            let x = left + columns[..index % 4].iter().map(|width| width + 30.0 * scale).sum::<f32>();
            let center_y = bounds.y + bounds.height - 4.0 * scale - row_height * (index / 4) as f32 - row_height / 2.0;
            targets.push(TooltipTarget { tooltip: actor.name.clone(),
                bounds: Bounds::new(x, center_y - 12.0 * scale, 24.0 * scale, 24.0 * scale) });
            targets.push(TooltipTarget { tooltip: actor.amount.clone(),
                bounds: Bounds::new(x + 27.0 * scale, center_y - label_height / 2.0, columns[index % 4], label_height) });
        }
        targets
    }

    pub fn tooltip(
        &self, point: [f32; 2], bounds: Bounds, _items: &[Item],
        core: Option<&ItemModule>, bundle: &Bundle, metrics: &impl TextMetrics, scale: f32,
    ) -> Option<String> {
        self.tooltip_targets(bounds, core, bundle, metrics, scale).into_iter()
            .find(|target| target.bounds.contains(point[0], point[1]))
            .map(|target| target.tooltip.text().to_string())
    }
}
