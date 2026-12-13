// Source: Arc/arc-core/src/arc/scene/ui/ScrollPane.java
// Revision: 7445105cd2683daf5b9ac7033ebb07265d3e814d
// Geometry uses the Arc local coordinate system (origin at bottom left).
// The host owns the child, drawables, gesture detector, and scene touch focus.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PaneRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl PaneRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawableMetrics {
    pub min_width: f32,
    pub min_height: f32,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollPaneStyle {
    pub background: Option<DrawableMetrics>,
    pub corner: Option<DrawableMetrics>,
    pub h_scroll: Option<DrawableMetrics>,
    pub h_knob: Option<DrawableMetrics>,
    pub v_scroll: Option<DrawableMetrics>,
    pub v_knob: Option<DrawableMetrics>,
}

impl ScrollPaneStyle {
    /// Arc's style copy constructor deliberately does not copy the corner.
    pub fn copy_style(style: &Self) -> Self {
        Self {
            corner: None,
            ..*style
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScrollPane {
    pub style: ScrollPaneStyle,
    pub disable: [bool; 2],
    pub scroll: [bool; 2],
    pub force_scroll: [bool; 2],
    pub v_scroll_on_right: bool,
    pub h_scroll_on_bottom: bool,
    pub amount: [f32; 2],
    pub visual_amount: [f32; 2],
    pub max: [f32; 2],
    pub area: [f32; 2],
    pub widget_size: [f32; 2],
    pub widget_area: PaneRect,
    pub h_scroll_bounds: PaneRect,
    pub v_scroll_bounds: PaneRect,
    pub h_knob_bounds: PaneRect,
    pub v_knob_bounds: PaneRect,
    pub touch_scroll: [bool; 2],
    pub dragging_pointer: i32,
    pub last_point: [f32; 2],
    pub handle_position: f32,
    pub fade_alpha: f32,
    pub fade_alpha_seconds: f32,
    pub fade_delay: f32,
    pub fade_delay_seconds: f32,
    pub cancel_touch_focus: bool,
    pub flick_scroll: bool,
    /// GestureDetector tap-square half-size, in input pixels.
    pub half_tap_square_size: f32,
    pub velocity: [f32; 2],
    pub fling_timer: f32,
    pub fling_time: f32,
    pub fade_scroll_bars: bool,
    pub smooth_scrolling: bool,
    pub overscroll: [bool; 2],
    pub overscroll_distance: f32,
    pub overscroll_speed_min: f32,
    pub overscroll_speed_max: f32,
    pub clamp: bool,
    pub scrollbars_on_top: bool,
    pub variable_size_knobs: bool,
    pub clip: bool,
    /// Set by the host's gesture detector, as in ElementGestureListener.
    pub panning: bool,
}

impl Default for ScrollPane {
    fn default() -> Self {
        Self {
            style: ScrollPaneStyle::default(),
            disable: [false; 2],
            scroll: [false; 2],
            force_scroll: [false; 2],
            v_scroll_on_right: true,
            h_scroll_on_bottom: true,
            amount: [0.0; 2],
            visual_amount: [0.0; 2],
            max: [0.0; 2],
            area: [0.0; 2],
            widget_size: [0.0; 2],
            widget_area: PaneRect::default(),
            h_scroll_bounds: PaneRect::default(),
            v_scroll_bounds: PaneRect::default(),
            h_knob_bounds: PaneRect::default(),
            v_knob_bounds: PaneRect::default(),
            touch_scroll: [false; 2],
            dragging_pointer: -1,
            last_point: [0.0; 2],
            handle_position: 0.0,
            fade_alpha: 1.0,
            fade_alpha_seconds: 1.0,
            fade_delay: 0.0,
            fade_delay_seconds: 1.0,
            cancel_touch_focus: true,
            flick_scroll: true,
            half_tap_square_size: 20.0,
            velocity: [0.0; 2],
            fling_timer: 0.0,
            fling_time: 1.0,
            fade_scroll_bars: false,
            smooth_scrolling: true,
            overscroll: [true; 2],
            overscroll_distance: 50.0,
            overscroll_speed_min: 30.0,
            overscroll_speed_max: 200.0,
            clamp: true,
            scrollbars_on_top: false,
            variable_size_knobs: true,
            clip: true,
            panning: false,
        }
    }
}

// Mathf.clamp preserves NaN and allows inverted bounds; f32::clamp does not.
fn arc_clamp(value: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        value
    } else {
        value.min(max).max(min)
    }
}

// Java's float-to-int conversion truncates, maps NaN to zero, and saturates.
fn java_int(value: f32) -> f32 {
    (value as i32) as f32
}

impl ScrollPane {
    pub fn new(style: ScrollPaneStyle) -> Self {
        Self {
            style,
            ..Self::default()
        }
    }

    pub fn reset_fade(&mut self) {
        self.fade_alpha = self.fade_alpha_seconds;
        self.fade_delay = self.fade_delay_seconds;
    }

    pub fn mouse_moved(&mut self) {
        if !self.flick_scroll {
            self.reset_fade();
        }
    }

    pub fn set_fade_scroll_bars(&mut self, fade: bool) {
        if self.fade_scroll_bars == fade {
            return;
        }
        self.fade_scroll_bars = fade;
        if !fade {
            self.fade_alpha = self.fade_alpha_seconds;
        }
    }

    pub fn scroll_bar_height(&self) -> f32 {
        if self.scroll[0] {
            self.horizontal_bar_height()
        } else {
            0.0
        }
    }

    pub fn scroll_bar_width(&self) -> f32 {
        if self.scroll[1] {
            self.vertical_bar_width()
        } else {
            0.0
        }
    }

    fn horizontal_bar_height(&self) -> f32 {
        self.style
            .h_knob
            .map_or(0.0, |d| d.min_height)
            .max(self.style.h_scroll.map_or(0.0, |d| d.min_height))
    }

    fn vertical_bar_width(&self) -> f32 {
        self.style
            .v_knob
            .map_or(0.0, |d| d.min_width)
            .max(self.style.v_scroll.map_or(0.0, |d| d.min_width))
    }

    /// Called when the pane or its child preferred size/style changes.
    pub fn layout(&mut self, width: f32, height: f32, pref: [f32; 2]) {
        let bg = self.style.background.unwrap_or_default();
        let bar_height = self.horizontal_bar_height();
        let bar_width = self.vertical_bar_width();
        self.area = [width - bg.left - bg.right, height - bg.top - bg.bottom];
        self.scroll = [
            self.force_scroll[0] || (pref[0] > self.area[0] && !self.disable[0]),
            self.force_scroll[1] || (pref[1] > self.area[1] && !self.disable[1]),
        ];
        if !self.fade_scroll_bars {
            if self.scroll[1] {
                self.area[0] -= bar_width;
                if !self.scroll[0] && pref[0] > self.area[0] && !self.disable[0] {
                    self.scroll[0] = true;
                }
            }
            if self.scroll[0] {
                self.area[1] -= bar_height;
                if !self.scroll[1] && pref[1] > self.area[1] && !self.disable[1] {
                    self.scroll[1] = true;
                    self.area[0] -= bar_width;
                }
            }
        }
        self.widget_area = PaneRect::new(bg.left, bg.bottom, self.area[0], self.area[1]);
        if self.fade_scroll_bars {
            if self.scroll[0] && self.scroll[1] {
                self.area[1] -= bar_height;
                self.area[0] -= bar_width;
            }
        } else if self.scrollbars_on_top {
            if self.scroll[0] {
                self.widget_area.height += bar_height;
            }
            if self.scroll[1] {
                self.widget_area.width += bar_width;
            }
        } else {
            if self.scroll[0] && self.h_scroll_on_bottom {
                self.widget_area.y += bar_height;
            }
            if self.scroll[1] && !self.v_scroll_on_right {
                self.widget_area.x += bar_width;
            }
        }
        self.widget_size = [
            if self.disable[0] {
                self.area[0]
            } else {
                self.area[0].max(pref[0])
            },
            if self.disable[1] {
                self.area[1]
            } else {
                self.area[1].max(pref[1])
            },
        ];
        self.max = [
            self.widget_size[0] - self.area[0],
            self.widget_size[1] - self.area[1],
        ];
        if self.fade_scroll_bars && self.scroll[0] && self.scroll[1] {
            self.max[1] -= bar_height;
            self.max[0] -= bar_width;
        }
        // The fixed Arc revision intentionally leaves amountY unclamped here.
        self.amount[0] = arc_clamp(self.amount[0], 0.0, self.max[0]);
        if self.scroll[0] {
            if let Some(knob) = self.style.h_knob {
                let x = if self.v_scroll_on_right {
                    bg.left
                } else {
                    bg.left + bar_width
                };
                let y = if self.h_scroll_on_bottom {
                    bg.bottom
                } else {
                    height - bg.top - knob.min_height
                };
                self.h_scroll_bounds = PaneRect::new(x, y, self.area[0], knob.min_height);
                let knob_width = if self.variable_size_knobs {
                    knob.min_width.max(java_int(
                        self.h_scroll_bounds.width * self.area[0] / self.widget_size[0],
                    ))
                } else {
                    knob.min_width
                };
                self.h_knob_bounds = PaneRect::new(
                    x + java_int(
                        (self.h_scroll_bounds.width - knob_width) * self.scroll_percent(0),
                    ),
                    y,
                    knob_width,
                    knob.min_height,
                );
            } else {
                self.h_scroll_bounds = PaneRect::default();
                self.h_knob_bounds = PaneRect::default();
            }
        }
        if self.scroll[1] {
            if let Some(knob) = self.style.v_knob {
                let x = if self.v_scroll_on_right {
                    width - bg.right - knob.min_width
                } else {
                    bg.left
                };
                let y = if self.h_scroll_on_bottom {
                    height - bg.top - self.area[1]
                } else {
                    bg.bottom
                };
                self.v_scroll_bounds = PaneRect::new(x, y, knob.min_width, self.area[1]);
                let knob_height = if self.variable_size_knobs {
                    knob.min_height.max(java_int(
                        self.v_scroll_bounds.height * self.area[1] / self.widget_size[1],
                    ))
                } else {
                    knob.min_height
                };
                self.v_knob_bounds = PaneRect::new(
                    x,
                    y + java_int(
                        (self.v_scroll_bounds.height - knob_height)
                            * (1.0 - self.scroll_percent(1)),
                    ),
                    knob.min_width,
                    knob_height,
                );
            } else {
                self.v_scroll_bounds = PaneRect::default();
                self.v_knob_bounds = PaneRect::default();
            }
        }
    }

    /// Arc draw updates knob positions from the visual, not logical, amounts.
    pub fn prepare_draw(&mut self) {
        if self.scroll[0] {
            self.h_knob_bounds.x = self.h_scroll_bounds.x
                + java_int(
                    (self.h_scroll_bounds.width - self.h_knob_bounds.width)
                        * self.visual_scroll_percent(0),
                );
        }
        if self.scroll[1] {
            self.v_knob_bounds.y = self.v_scroll_bounds.y
                + java_int(
                    (self.v_scroll_bounds.height - self.v_knob_bounds.height)
                        * (1.0 - self.visual_scroll_percent(1)),
                );
        }
    }

    pub fn widget_position(&self) -> [f32; 2] {
        let mut x = self.widget_area.x;
        let mut y = self.widget_area.y
            - java_int(if self.scroll[1] {
                self.max[1] - self.visual_amount[1]
            } else {
                self.max[1]
            });
        if self.scroll[0] {
            x -= java_int(self.visual_amount[0]);
        }
        if !self.fade_scroll_bars && self.scrollbars_on_top {
            if self.scroll[0] && self.h_scroll_on_bottom {
                y += self.horizontal_bar_height();
            }
            if self.scroll[1] && !self.v_scroll_on_right {
                // Arc uses horizontal drawable widths in this particular draw branch.
                x += self
                    .style
                    .h_knob
                    .map_or(0.0, |d| d.min_width)
                    .max(self.style.h_scroll.map_or(0.0, |d| d.min_width));
            }
        }
        [x, y]
    }

    pub fn widget_culling_area(&self) -> PaneRect {
        let [x, y] = self.widget_position();
        PaneRect::new(
            self.widget_area.x - x,
            self.widget_area.y - y,
            self.widget_area.width,
            self.widget_area.height,
        )
    }

    pub fn corner_bounds(&self) -> PaneRect {
        PaneRect::new(
            self.h_scroll_bounds.x + self.h_scroll_bounds.width,
            self.h_scroll_bounds.y,
            self.v_scroll_bounds.width,
            self.v_scroll_bounds.y,
        )
    }

    pub fn draw_alpha(&self) -> f32 {
        let a = self.fade_alpha / self.fade_alpha_seconds;
        a * a * a * (a * (a * 6.0 - 15.0) + 10.0)
    }

    pub fn pref_size(&self, child_pref: [f32; 2]) -> [f32; 2] {
        let bg = self.style.background.unwrap_or_default();
        [
            child_pref[0] + bg.left + bg.right + self.scroll_bar_width(),
            child_pref[1] + bg.top + bg.bottom + self.scroll_bar_height(),
        ]
    }

    pub fn minimum_size(&self) -> [f32; 2] {
        [0.0; 2]
    }

    pub fn mouse_wheel(&self, axis: usize) -> f32 {
        self.area[axis].min(self.area[axis] * 0.9 / 4.0)
    }

    pub fn wheel(&mut self, sx: f32, sy: f32) -> bool {
        self.reset_fade();
        if self.scroll[1] {
            self.set_scroll(1, self.amount[1] + self.mouse_wheel(1) * sy);
        }
        if self.scroll[0] {
            self.set_scroll(0, self.amount[0] + self.mouse_wheel(0) * sx);
        }
        self.scroll[0] || self.scroll[1]
    }

    /// Capturing listener: only knobs begin dragging; track clicks page by area.
    pub fn pointer_down(&mut self, x: f32, y: f32, pointer: i32, left_button: bool) -> bool {
        if self.dragging_pointer != -1 {
            return false;
        }
        if pointer == 0 && !left_button {
            return false;
        }
        if !self.flick_scroll {
            self.reset_fade();
        }
        if self.fade_alpha == 0.0 {
            return false;
        }
        if self.scroll[0] && self.h_scroll_bounds.contains(x, y) {
            self.reset_fade();
            if self.h_knob_bounds.contains(x, y) {
                self.last_point = [x, y];
                self.handle_position = self.h_knob_bounds.x;
                self.touch_scroll[0] = true;
                self.dragging_pointer = pointer;
            } else {
                self.set_scroll(
                    0,
                    self.amount[0]
                        + self.area[0] * if x < self.h_knob_bounds.x { -1.0 } else { 1.0 },
                );
            }
            return true;
        }
        if self.scroll[1] && self.v_scroll_bounds.contains(x, y) {
            self.reset_fade();
            if self.v_knob_bounds.contains(x, y) {
                self.last_point = [x, y];
                self.handle_position = self.v_knob_bounds.y;
                self.touch_scroll[1] = true;
                self.dragging_pointer = pointer;
            } else {
                self.set_scroll(
                    1,
                    self.amount[1]
                        + self.area[1] * if y < self.v_knob_bounds.y { 1.0 } else { -1.0 },
                );
            }
            return true;
        }
        false
    }

    pub fn pointer_dragged(&mut self, x: f32, y: f32, pointer: i32) -> bool {
        if pointer != self.dragging_pointer {
            return false;
        }
        if self.touch_scroll[0] {
            self.handle_position += x - self.last_point[0];
            let scroll = self.handle_position.max(self.h_scroll_bounds.x).min(
                self.h_scroll_bounds.x + self.h_scroll_bounds.width - self.h_knob_bounds.width,
            );
            let total = self.h_scroll_bounds.width - self.h_knob_bounds.width;
            if total != 0.0 {
                self.set_scroll_percent(0, (scroll - self.h_scroll_bounds.x) / total);
            }
            self.last_point = [x, y];
        } else if self.touch_scroll[1] {
            self.handle_position += y - self.last_point[1];
            let scroll = self.handle_position.max(self.v_scroll_bounds.y).min(
                self.v_scroll_bounds.y + self.v_scroll_bounds.height - self.v_knob_bounds.height,
            );
            let total = self.v_scroll_bounds.height - self.v_knob_bounds.height;
            if total != 0.0 {
                self.set_scroll_percent(1, 1.0 - (scroll - self.v_scroll_bounds.y) / total);
            }
            self.last_point = [x, y];
        }
        true
    }

    pub fn pointer_up(&mut self, pointer: i32) -> bool {
        if pointer != self.dragging_pointer {
            return false;
        }
        self.cancel();
        true
    }

    /// The host also cancels its gesture detector (Arc cancel suppresses fling).
    pub fn cancel(&mut self) {
        self.dragging_pointer = -1;
        self.touch_scroll = [false; 2];
    }

    /// ElementGestureListener cancels an active fling on a handled touch down.
    pub fn gesture_touch_down(&mut self) {
        if self.flick_scroll {
            self.fling_timer = 0.0;
        }
    }

    /// Gesture deltas are in pane-local y-up coordinates. The return value asks
    /// the host to cancel touch focus for child listeners, retaining this pane.
    pub fn pan(&mut self, dx: f32, dy: f32) -> bool {
        if !self.flick_scroll {
            return false;
        }
        self.reset_fade();
        self.amount[0] -= dx;
        self.amount[1] += dy;
        self.clamp_amounts();
        self.cancel_touch_focus && ((self.scroll[0] && dx != 0.0) || (self.scroll[1] && dy != 0.0))
    }

    /// Gesture velocity is pane-local y-up; Arc reverses vertical velocity.
    pub fn fling_gesture(&mut self, vx: f32, vy: f32) -> bool {
        if !self.flick_scroll {
            return false;
        }
        let mut cancel = false;
        if vx.abs() > 150.0 && self.scroll[0] {
            self.fling_timer = self.fling_time;
            self.velocity[0] = vx;
            cancel = self.cancel_touch_focus;
        }
        if vy.abs() > 150.0 && self.scroll[1] {
            self.fling_timer = self.fling_time;
            self.velocity[1] = -vy;
            cancel = self.cancel_touch_focus;
        }
        cancel
    }

    /// Direct API uses already-oriented scroll velocities, matching Arc fling.
    pub fn fling(&mut self, time: f32, vx: f32, vy: f32) {
        self.fling_timer = time;
        self.velocity = [vx, vy];
    }

    pub fn clamp_amounts(&mut self) {
        if !self.clamp {
            return;
        }
        for axis in 0..2 {
            self.amount[axis] = if self.overscroll[axis] {
                arc_clamp(
                    self.amount[axis],
                    -self.overscroll_distance,
                    self.max[axis] + self.overscroll_distance,
                )
            } else {
                arc_clamp(self.amount[axis], 0.0, self.max[axis])
            };
        }
    }

    /// Returns Arc's request-rendering condition; animation ordering is retained.
    pub fn act(&mut self, delta: f32) -> bool {
        let mut animating = false;
        if self.fade_alpha > 0.0
            && self.fade_scroll_bars
            && !self.panning
            && !self.touch_scroll[0]
            && !self.touch_scroll[1]
        {
            self.fade_delay -= delta;
            if self.fade_delay <= 0.0 {
                self.fade_alpha = (self.fade_alpha - delta).max(0.0);
            }
            animating = true;
        }
        if self.fling_timer > 0.0 {
            self.reset_fade();
            let alpha = self.fling_timer / self.fling_time;
            for axis in 0..2 {
                self.amount[axis] -= self.velocity[axis] * alpha * delta;
            }
            self.clamp_amounts();
            for axis in 0..2 {
                if self.amount[axis] == -self.overscroll_distance
                    || self.amount[axis] >= self.max[axis] + self.overscroll_distance
                {
                    self.velocity[axis] = 0.0;
                }
            }
            self.fling_timer -= delta;
            if self.fling_timer <= 0.0 {
                self.velocity = [0.0; 2];
            }
            animating = true;
        }
        let smooth_h = !self.touch_scroll[0]
            || (self.scroll[0]
                && self.max[0] / (self.h_scroll_bounds.width - self.h_knob_bounds.width)
                    > self.area[0] * 0.1);
        let smooth_v = !self.touch_scroll[1]
            || (self.scroll[1]
                && self.max[1] / (self.v_scroll_bounds.height - self.v_knob_bounds.height)
                    > self.area[1] * 0.1);
        if self.smooth_scrolling && self.fling_timer <= 0.0 && !self.panning && smooth_h && smooth_v
        {
            for axis in 0..2 {
                let amount = self.amount[axis];
                let visual = self.visual_amount[axis];
                if visual != amount {
                    self.visual_amount[axis] = if visual < amount {
                        amount.min(visual + (200.0 * delta).max((amount - visual) * 7.0 * delta))
                    } else {
                        amount.max(visual - (200.0 * delta).max((visual - amount) * 7.0 * delta))
                    };
                    animating = true;
                }
            }
        } else {
            self.visual_amount = self.amount;
        }
        if !self.panning {
            for axis in 0..2 {
                if self.overscroll[axis] && self.scroll[axis] {
                    if self.amount[axis] < 0.0 {
                        self.reset_fade();
                        self.amount[axis] += (self.overscroll_speed_min
                            + (self.overscroll_speed_max - self.overscroll_speed_min)
                                * -self.amount[axis]
                                / self.overscroll_distance)
                            * delta;
                        if self.amount[axis] > 0.0 {
                            self.amount[axis] = 0.0;
                        }
                        animating = true;
                    } else if self.amount[axis] > self.max[axis] {
                        self.reset_fade();
                        self.amount[axis] -= (self.overscroll_speed_min
                            + (self.overscroll_speed_max - self.overscroll_speed_min)
                                * -(self.max[axis] - self.amount[axis])
                                / self.overscroll_distance)
                            * delta;
                        if self.amount[axis] < self.max[axis] {
                            self.amount[axis] = self.max[axis];
                        }
                        animating = true;
                    }
                }
            }
        }
        animating
    }

    pub fn set_scroll(&mut self, axis: usize, pixels: f32) {
        self.amount[axis] = arc_clamp(pixels, 0.0, self.max[axis]);
    }

    pub fn set_scroll_force(&mut self, axis: usize, pixels: f32) {
        self.amount[axis] = pixels;
        self.visual_amount[axis] = pixels;
    }

    pub fn update_visual_scroll(&mut self) {
        self.visual_amount = self.amount;
    }

    pub fn visual_scroll(&self, axis: usize) -> f32 {
        if self.scroll[axis] {
            self.visual_amount[axis]
        } else {
            0.0
        }
    }

    pub fn visual_scroll_percent(&self, axis: usize) -> f32 {
        arc_clamp(self.visual_amount[axis] / self.max[axis], 0.0, 1.0)
    }

    pub fn scroll_percent(&self, axis: usize) -> f32 {
        let percent = self.amount[axis] / self.max[axis];
        if percent.is_nan() {
            1.0
        } else {
            arc_clamp(percent, 0.0, 1.0)
        }
    }

    pub fn set_scroll_percent(&mut self, axis: usize, percent: f32) {
        self.amount[axis] = self.max[axis] * arc_clamp(percent, 0.0, 1.0);
    }

    pub fn scroll_to(&mut self, rect: PaneRect, center_horizontal: bool, center_vertical: bool) {
        let mut x = self.amount[0];
        if center_horizontal {
            x = rect.x - self.area[0] / 2.0 + rect.width / 2.0;
        } else {
            if rect.x + rect.width > x + self.area[0] {
                x = rect.x + rect.width - self.area[0];
            }
            if rect.x < x {
                x = rect.x;
            }
        }
        self.set_scroll(0, x);
        let mut y = self.amount[1];
        if center_vertical {
            y = self.max[1] - rect.y + self.area[1] / 2.0 - rect.height / 2.0;
        } else {
            if y > self.max[1] - rect.y - rect.height + self.area[1] {
                y = self.max[1] - rect.y - rect.height + self.area[1];
            }
            if y < self.max[1] - rect.y {
                y = self.max[1] - rect.y;
            }
        }
        self.set_scroll(1, y);
    }

    pub fn is_left_edge(&self) -> bool {
        !self.scroll[0] || self.amount[0] <= 0.0
    }
    pub fn is_right_edge(&self) -> bool {
        !self.scroll[0] || self.amount[0] >= self.max[0]
    }
    pub fn is_top_edge(&self) -> bool {
        !self.scroll[1] || self.amount[1] <= 0.0
    }
    pub fn is_bottom_edge(&self) -> bool {
        !self.scroll[1] || self.amount[1] >= self.max[1]
    }
    pub fn is_dragging(&self) -> bool {
        self.dragging_pointer != -1
    }
    pub fn is_panning(&self) -> bool {
        self.panning
    }
    pub fn is_flinging(&self) -> bool {
        self.fling_timer > 0.0
    }
}
