// Source: core/src/mindustry/ui/ItemsDisplay.java
use super::{
    Bundle, Styles,
    element::{Bounds, TextMetrics, WHITE, alpha, rgba},
    fonts::icon_code,
    format::format_amount,
};
use crate::{
    arc::{
        graphics::Color,
        math::Interp,
        scene::{actions::ColorAction, ui::scroll_pane::{DrawableMetrics, ScrollPane}},
    },
    graphics::Pal,
    graphics::draw::{DrawList, FontKind, align},
    input::Key,
    type_::ItemSeq,
    ui::menu_builder::{MenuAssetSource, PaneGesture},
};
use std::time::Instant;

/// The amount labels in ItemsDisplay and ResearchDialog use the same shine.
pub(crate) struct AmountColor {
    pub value: Color,
    shine: Option<ColorAction>,
}

impl AmountColor {
    pub fn new(target: Color, shiny: bool) -> Self {
        Self {
            value: if shiny { Pal::ACCENT } else { target },
            shine: shiny.then(|| ColorAction::new(target, 0.75, Interp::FADE)),
        }
    }

    pub fn update(&mut self, delta: f32) {
        if self.shine.as_mut().is_some_and(|action| action.act(delta, &mut self.value)) {
            self.shine = None;
        }
    }
}

pub struct DisplayRow {
    pub item: crate::type_::ItemRef,
    pub amount: i32,
    color: AmountColor,
}

pub struct ItemsDisplay {
    pub collapsed: bool,
    pub rows: Vec<DisplayRow>,
    pub visible: bool,
    openness: f32,
    pane: ScrollPane,
    pane_bounds: Bounds,
    drag: Option<(Key, Option<PaneGesture>)>,
}

impl Default for ItemsDisplay {
    fn default() -> Self {
        Self {
            collapsed: false,
            rows: Vec::new(),
            visible: true,
            openness: 1.0,
            pane: ScrollPane { disable: [true, false], ..ScrollPane::default() },
            pane_bounds: Bounds::default(),
            drag: None,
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
    pub fn rebuild(&mut self, content: &crate::type_::ItemStore, items: Option<&ItemSeq>, shine: Option<&[bool]>) {
        self.rows.clear();
        // ItemsDisplay.rebuild creates a new ScrollPane even after a partial spend.
        self.pane.set_scroll_force(1, 0.0);
        self.pane_bounds = Bounds::default();
        self.drag = None;
        self.visible = items.is_some();
        self.openness = if self.collapsed { 0.0 } else { 1.0 };
        if let Some(items) = items {
            for view in content {
                if items.has(view.id()) {
                    self.rows.push(DisplayRow {
                        item: view.reference(),
                        amount: items.get(view.id()),
                        color: AmountColor::new(
                            WHITE, shine.is_some_and(|flags| flags[view.id() as usize]),
                        ),
                    });
                }
            }
        }
    }
    pub(crate) fn contains_rows(&self, x: f32, y: f32) -> bool {
        self.visible && self.pane_bounds.contains(x, y)
    }
    pub(crate) fn scroll_rows(&mut self, amount: f32) -> bool {
        self.pane.wheel(0.0, amount)
    }
    pub(crate) fn pointer_down(&mut self, button: Key, point: [f32; 2]) {
        if !self.pane_bounds.contains(point[0], point[1]) || self.drag.is_some() {
            return;
        }
        let local = [point[0] - self.pane_bounds.x, point[1] - self.pane_bounds.y];
        if self.pane.pointer_down(local[0], local[1], 0, button == Key::MouseLeft) {
            self.drag = Some((button, None));
        } else if self.pane.scroll[1] {
            self.pane.gesture_touch_down();
            self.drag = Some((button, Some(PaneGesture::new(0, point, 0, Instant::now()))));
        }
    }
    pub(crate) fn pointer_moved(&mut self, point: [f32; 2]) -> bool {
        let Some((_, gesture)) = &mut self.drag else {
            return self.pane.pointer_dragged(
                point[0] - self.pane_bounds.x,
                point[1] - self.pane_bounds.y,
                0,
            );
        };
        if let Some(gesture) = gesture {
            if let Some([dx, dy]) = gesture.dragged(
                point,
                0,
                Instant::now(),
                self.pane.half_tap_square_size,
            ) {
                self.pane.panning = true;
                return self.pane.pan(dx, dy);
            }
        }
        false
    }
    pub(crate) fn pointer_up(&mut self, button: Key, point: [f32; 2]) -> bool {
        let Some((owner, gesture)) = self.drag.take() else {
            self.pane.pointer_up(0);
            return false;
        };
        if owner != button {
            self.drag = Some((owner, gesture));
            return false;
        }
        self.pane.pointer_up(0);
        gesture.is_some_and(|mut gesture| {
            gesture.up(point, 0, Instant::now(), &mut self.pane)
        })
    }
    pub(crate) fn cancel_drag(&mut self) {
        self.drag = None;
        self.pane.panning = false;
        self.pane.cancel();
    }
    pub fn toggle(&mut self) {
        self.collapsed = !self.collapsed;
    }
    pub fn update(&mut self, delta_seconds: f32) {
        self.pane.act(delta_seconds);
        self.openness = (self.openness
            + if self.collapsed {
                -delta_seconds / 0.3
            } else {
                delta_seconds / 0.3
            })
        .clamp(0.0, 1.0);
        for row in &mut self.rows {
            row.color.update(delta_seconds);
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bounds: Bounds,
        items: &crate::type_::ItemStore,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        scale: f32,
        parent_alpha: f32,
    ) {
        if !self.visible {
            return;
        }
        let header = Self::header_bounds(bounds, metrics, scale);
        let row_height = metrics
            .line_height(FontKind::Default, scale)
            .max(24.0 * scale);
        let content_height = row_height * self.rows.len() as f32;
        let pane_height = header.y - bounds.y - 14.0 * scale;
        let shown_height = (content_height * self.openness).min(pane_height);
        // The button table wraps its header and collapser, not the whole tree stack.
        let bottom = header.y - 14.0 * scale - shown_height;
        let panel = Bounds::new(bounds.x, bottom, bounds.width, bounds.y + bounds.height - bottom);
        list.color = alpha(WHITE, parent_alpha);
        list.nine_patch("button", panel.rect(), scale);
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
        if shown_height <= 1.0 {
            self.pane_bounds = Bounds::default();
            return;
        }
        self.pane_bounds = Bounds::new(
            bounds.x + 12.0 * scale,
            header.y - 4.0 * scale - shown_height,
            bounds.width - 24.0 * scale,
            shown_height,
        );
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * scale,
                min_height: region.height * scale,
                ..Default::default()
            }
        };
        self.pane.style.v_scroll = Some(metric("scroll"));
        self.pane.style.v_knob = Some(metric("scroll-knob-vertical-black"));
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
        let width = self.pane_bounds.width;
        self.pane.layout(width, pane_height.min(content_height), [width, content_height]);
        self.pane.prepare_draw();
        list.push_clip(self.pane_bounds.rect());
        for (index, row) in self.rows.iter().enumerate() {
            let view = items.resolve(&row.item);
            let x = bounds.x + 12.0 * scale;
            let y = header.y - 4.0 * scale - row_height * (index as f32 + 0.5) + self.pane.visual_scroll(1);
            list.color = alpha(row.color.value, parent_alpha);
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
        if self.pane.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, rect) in [
                ("vScroll", self.pane.v_scroll_bounds),
                ("vScrollKnob", self.pane.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list,
                    Bounds::new(
                        self.pane_bounds.x + rect.x,
                        self.pane_bounds.y + rect.y,
                        rect.width,
                        rect.height,
                    ),
                    scale,
                    self.pane.draw_alpha() * parent_alpha,
                );
            }
        }
        list.reset();
    }
}
