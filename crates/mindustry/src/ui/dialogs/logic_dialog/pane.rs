// Source: core/src/mindustry/logic/LogicDialog.java (Table.pane)
// Source: Arc/arc-core/src/arc/scene/ui/ScrollPane.java
use crate::{
    arc::scene::ui::{
        scroll_pane::{DrawableMetrics, ScrollPane},
        text_field::TextFieldInput,
    },
    graphics::draw::DrawList,
    ui::{
        Styles, UiInput, element::Bounds,
        menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
    },
};
use std::time::Instant;

#[derive(Default)]
pub(super) struct LogicPane {
    bounds: Bounds,
    scroll: ScrollPane,
    gesture: Option<PaneGesture>,
}

impl LogicPane {
    pub fn set_style(&mut self, assets: &impl MenuAssetSource, scale: f32) {
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * scale,
                min_height: region.height * scale,
                ..Default::default()
            }
        };
        self.scroll.style.v_scroll = Some(metric("scroll"));
        self.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
    }

    pub fn fresh(&self) -> Self {
        Self { scroll: ScrollPane::new(self.scroll.style), ..Self::default() }
    }

    pub fn bar_width(&self) -> f32 {
        let style = &self.scroll.style;
        style.v_scroll.map_or(0.0, |track| track.min_width)
            .max(style.v_knob.map_or(0.0, |knob| knob.min_width))
    }

    pub fn layout(&mut self, bounds: Bounds, preferred: [f32; 2], horizontal: bool) {
        self.bounds = bounds;
        self.scroll.disable[0] = !horizontal;
        self.scroll.layout(bounds.width, bounds.height, preferred);
        self.scroll.prepare_draw();
    }

    pub fn pack(&mut self, area: Bounds, [width, height]: [f32; 2]) {
        let bar = if height > area.height { self.bar_width() } else { 0.0 };
        let w = (width + bar).min(area.width);
        let h = height.min(area.height);
        let bounds = Bounds::new(area.x + (area.width - w) / 2.0,
            area.y + (area.height - h) / 2.0, w, h);
        self.layout(bounds, [width, height], true);
    }

    pub fn viewport(&self) -> Bounds {
        pane_bounds(self.bounds, self.scroll.widget_area)
    }

    pub fn widget(&self) -> Bounds {
        let [x, y] = self.scroll.widget_position();
        let [w, h] = self.scroll.widget_size;
        Bounds::new(self.bounds.x + x, self.bounds.y + y, w, h)
    }

    pub fn update(&mut self, delta_ticks: f32) {
        self.scroll.act(delta_ticks / 60.0);
    }

    // A scrollbar capture or a pan cancels the child button's touch focus.
    pub fn input(&mut self, event: &UiInput, point: [f32; 2]) -> bool {
        let [x, y] = point;
        let local = [x - self.bounds.x, y - self.bounds.y];
        match event {
            UiInput::Scroll { amount } => return self.scroll.wheel(0.0, *amount),
            UiInput::PointerDown if self.bounds.contains(x, y) => {
                if self.scroll.pointer_down(local[0], local[1], 0, true) {
                    return true;
                }
                if self.scroll.scroll[0] || self.scroll.scroll[1] {
                    self.scroll.gesture_touch_down();
                    self.gesture = Some(PaneGesture::new(0, point, 0, Instant::now()));
                }
            }
            UiInput::PointerMoved { .. } => {
                if let Some(gesture) = &mut self.gesture {
                    if let Some([dx, dy]) = gesture.dragged(
                        point, 0, Instant::now(), self.scroll.half_tap_square_size,
                    ) {
                        self.scroll.panning = true;
                        return self.scroll.pan(dx, dy);
                    }
                } else {
                    return self.scroll.pointer_dragged(local[0], local[1], 0);
                }
            }
            UiInput::PointerUp => {
                if let Some(mut gesture) = self.gesture.take() {
                    return gesture.up(point, 0, Instant::now(), &mut self.scroll);
                }
                return self.scroll.pointer_up(0);
            }
            UiInput::TextField(TextFieldInput::NativeFocusLost) => {
                self.gesture = None;
                self.scroll.panning = false;
                self.scroll.cancel();
            }
            _ => {}
        }
        false
    }

    pub fn draw_bar(&self, list: &mut DrawList, styles: &Styles, scale: f32, alpha: f32) {
        if self.scroll.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, rect) in [
                ("vScroll", self.scroll.v_scroll_bounds),
                ("vScrollKnob", self.scroll.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, pane_bounds(self.bounds, rect), scale, alpha * self.scroll.draw_alpha(),
                );
            }
        }
    }
}
