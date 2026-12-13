// Source: core/src/mindustry/logic/LCanvas.java (tooltip)
// Source: core/src/mindustry/logic/LStatement.java (param, showSelect)
use super::{LCanvas, StatementId, statement_editor};
use crate::{
    arc::scene::ui::tooltip::{Tooltip, TooltipStyle, TooltipTarget},
    graphics::draw::FontKind,
    ui::{Bundle, Styles, element::{Bounds, TextMetrics}},
};
use std::collections::{BTreeMap, BTreeSet};

type ListenerKey = (StatementId, usize, bool, String);

#[derive(Default)]
pub(super) struct TooltipCache(BTreeMap<ListenerKey, Tooltip>);

impl LCanvas {
    /// Listeners belong to the real label/choice actors across layout frames.
    /// Hidden canvas actors remain retained while their select popup is open.
    pub fn tooltip_targets(
        &mut self,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) -> Vec<TooltipTarget> {
        let mut actors = Vec::new();
        for (id, card) in self.cards() {
            let statement = &self.statement(id).statement;
            for (position, field) in self.fields(statement).iter().enumerate() {
                let Some(key) = statement_editor::parameter_tooltip_key(
                    statement, field, bundle, self.localized,
                ) else { continue; };
                let field_bounds = self.field_bounds(statement, card, position);
                let label = if self.localized {
                    bundle.get(&format!("name.token.{}", field.label)).unwrap_or(field.label)
                } else { field.label };
                let scale = self.scale * 0.8;
                let height = metrics.line_height(FontKind::Default, scale);
                let bounds = Bounds::new(
                    field_bounds.x + 4.0 * self.scale,
                    field_bounds.y + 48.0 * self.scale - height / 2.0,
                    metrics.width(label, FontKind::Default, scale),
                    height,
                );
                let bounds = if !self.has_popup() {
                    clipped(bounds, self.bounds)
                } else { None };
                actors.push(((id, field.index, false, key), bounds));
            }
        }
        if let Some(selection) = &self.selection && selection.closing.is_none() {
            let statement = &self.statement(selection.statement).statement;
            for (index, value) in selection.values.iter().enumerate() {
                let Some(key) = statement_editor::enum_tooltip_key(
                    statement, selection.field, value, bundle,
                ) else { continue; };
                actors.push((
                    (selection.statement, selection.field, true, key),
                    clipped(self.choice_bounds(index), self.selection_pane()),
                ));
            }
        }

        let keys: BTreeSet<_> = actors.iter().map(|(key, _)| key.clone()).collect();
        self.tooltip_cache.0.retain(|key, tooltip| {
            let present = keys.contains(key);
            if !present { tooltip.set_attached(false); }
            present
        });
        actors.into_iter().filter_map(|(key, bounds)| {
            let tooltip = self.tooltip_cache.0.entry(key.clone()).or_insert_with(|| {
                Tooltip::styled(format!("[lightgray]{}", bundle.get(&key.3).unwrap()), TooltipStyle {
                    background: styles.drawables["black8"].clone(),
                    font: FontKind::Outline,
                    margin: 4.0,
                })
            });
            bounds.map(|bounds| TooltipTarget { tooltip: tooltip.clone(), bounds })
        }).collect()
    }

    /// Call when the canvas is removed/rebuilt or covered by another dialog.
    pub fn clear_tooltips(&mut self) {
        for tooltip in self.tooltip_cache.0.values() { tooltip.set_attached(false); }
        self.tooltip_cache.0.clear();
    }
}

fn clipped(bounds: Bounds, clip: Bounds) -> Option<Bounds> {
    let left = bounds.x.max(clip.x);
    let bottom = bounds.y.max(clip.y);
    let right = (bounds.x + bounds.width).min(clip.x + clip.width);
    let top = (bounds.y + bounds.height).min(clip.y + clip.height);
    (right > left && top > bottom).then(|| Bounds::new(left, bottom, right - left, top - bottom))
}
