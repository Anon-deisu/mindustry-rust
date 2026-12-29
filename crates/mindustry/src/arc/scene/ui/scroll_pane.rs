// Source: Arc/arc-core/src/arc/scene/ui/ScrollPane.java
// Source: Arc/arc-core/src/arc/scene/event/ElementGestureListener.java
//! ScrollPane with Arc's non-fading, variable-size scrollbars and flick scrolling.
//! The caller lays its single child out at the returned widget bounds and clips it to area.
use super::text_field::drawable_metrics;
use crate::{
    arc::{graphics::Color, util::Time},
    graphics::draw::DrawList,
    input::mobile_input::{Gesture, GestureDetector, TouchEvent, TouchPhase},
    ui::{element::Bounds, menu_builder::MenuAssetSource, styles::Style},
};

const OVER_SCROLL: f32 = 50.0;
const BARS: [(&str, &str); 2] = [("hScroll", "hScrollKnob"), ("vScroll", "vScrollKnob")];

#[derive(Default)]
struct Axis {
    disabled: bool,
    overscroll: bool,
    thickness: f32,
    knob_min: [f32; 2],
    track: Bounds,
    knob: Bounds,
    visible: f32,
    max: f32,
    amount: f32,
    visual: f32,
    velocity: f32,
}
impl Axis {
    fn shift(&mut self, pixels: f32) {
        self.amount = (self.amount + pixels).clamp(0.0, self.max);
    }
    fn pan(&mut self, pixels: f32) {
        if self.overscroll {
            self.amount = (self.amount + pixels).clamp(-OVER_SCROLL, self.max + OVER_SCROLL);
        } else {
            self.shift(pixels);
        }
    }
    fn smooth(&mut self, delta: f32) {
        let remaining = self.amount - self.visual;
        let step = (200.0 * delta).max(remaining.abs() * 7.0 * delta);
        self.visual += remaining.clamp(-step, step);
    }
    fn rebound(&mut self, delta: f32) {
        let remaining = self.amount.clamp(0.0, self.max) - self.amount;
        if self.overscroll && self.max > 0.0 && remaining != 0.0 {
            let step = (30.0 + 170.0 * remaining.abs() / OVER_SCROLL) * delta;
            self.amount += remaining.clamp(-step, step);
        }
    }
}

#[derive(Clone, Copy)]
struct KnobDrag {
    axis: usize,
    grab: f32,
}

pub struct ScrollPane {
    pub area: Bounds,
    bounds: Bounds,
    axes: [Axis; 2],
    drag: Option<KnobDrag>,
    gestures: GestureDetector,
    flick_scroll: bool,
    panning: bool,
    fling: f32,
}

impl Default for ScrollPane {
    fn default() -> Self {
        Self {
            area: Bounds::default(),
            bounds: Bounds::new(0.0, 0.0, 150.0, 150.0),
            axes: std::array::from_fn(|_| Axis {
                overscroll: true,
                ..Axis::default()
            }),
            drag: None,
            gestures: GestureDetector::default(),
            flick_scroll: true,
            panning: false,
            fling: 0.0,
        }
    }
}

impl ScrollPane {
    pub fn set_overscroll(&mut self, x: bool, y: bool) {
        self.axes[0].overscroll = x;
        self.axes[1].overscroll = y;
    }

    pub fn set_flick_scroll(&mut self, flick: bool) {
        self.flick_scroll = flick;
    }

    pub fn set_scrolling_disabled(&mut self, x: bool, y: bool) {
        self.axes[0].disabled = x;
        self.axes[1].disabled = y;
    }

    pub fn scroll_x(&self) -> f32 {
        self.axes[0].amount
    }

    pub fn scroll_y(&self) -> f32 {
        self.axes[1].amount
    }

    pub fn visual_scroll_x(&self) -> f32 {
        if self.max_x() > 0.0 { self.axes[0].visual } else { 0.0 }
    }

    pub fn visual_scroll_y(&self) -> f32 {
        if self.max_y() > 0.0 { self.axes[1].visual } else { 0.0 }
    }

    /// A layout with known vertical knob dimensions can use the same
    /// non-fading scroll mechanics without a reference to the texture atlas.
    pub(crate) fn set_vertical_knob_size(&mut self, width: f32, height: f32) {
        self.axes[1].knob_min = [width, height];
        self.axes[1].thickness = width;
    }

    pub fn max_x(&self) -> f32 {
        self.axes[0].max
    }

    pub fn max_y(&self) -> f32 {
        self.axes[1].max
    }

    pub fn set_scroll_x(&mut self, pixels: f32) {
        self.axes[0].amount = pixels.clamp(0.0, self.max_x());
    }

    pub fn set_scroll_y(&mut self, pixels: f32) {
        self.axes[1].amount = pixels.clamp(0.0, self.max_y());
    }

    pub fn set_scroll_x_force(&mut self, pixels: f32) {
        self.axes[0].amount = pixels;
        self.axes[0].visual = pixels;
    }

    pub fn set_scroll_y_force(&mut self, pixels: f32) {
        self.axes[1].amount = pixels;
        self.axes[1].visual = pixels;
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn is_panning(&self) -> bool {
        self.panning
    }

    pub fn is_flinging(&self) -> bool {
        self.fling > 0.0
    }

    pub fn update_visual_scroll(&mut self) {
        for axis in &mut self.axes {
            axis.visual = axis.amount;
        }
    }

    pub fn set_style(&mut self, style: &Style, atlas: &impl MenuAssetSource, scale: f32) {
        let size = |name| {
            style.drawable(name).map_or([0.0; 2], |drawable| {
                drawable_metrics(drawable, atlas, scale).1
            })
        };
        for (axis, (track, knob)) in BARS.into_iter().enumerate() {
            let state = &mut self.axes[axis];
            state.knob_min = size(knob);
            state.thickness = size(track)[1 - axis].max(state.knob_min[1 - axis]);
        }
    }

    fn area_size(&self, bounds: Bounds, [width, height]: [f32; 2]) -> [f32; 2] {
        let (mut w, mut h) = (bounds.width, bounds.height);
        let vertical = height > h && !self.axes[1].disabled;
        if vertical {
            w -= self.axes[1].thickness;
        }
        if width > w && !self.axes[0].disabled {
            h -= self.axes[0].thickness;
            if !vertical && height > h && !self.axes[1].disabled {
                w -= self.axes[1].thickness;
            }
        }
        [w, h]
    }

    pub fn preferred_size(&self, content: [f32; 2]) -> [f32; 2] {
        let [w, h] = self.area_size(self.bounds, content);
        [
            content[0] + self.bounds.width - w,
            content[1] + self.bounds.height - h,
        ]
    }

    pub fn layout(&mut self, bounds: Bounds, content: [f32; 2]) -> Bounds {
        let [w, h] = self.area_size(bounds, content);
        self.bounds = bounds;
        self.area = Bounds::new(bounds.x, bounds.y + bounds.height - h, w, h);
        let mut widget = self.area;
        for (axis, state) in self.axes.iter_mut().enumerate() {
            let visible = [w, h][axis];
            let max = if state.disabled {
                0.0
            } else {
                (content[axis] - visible).max(0.0)
            };
            if axis == 0 && (max != state.max || visible != state.visible) {
                state.amount = state.amount.clamp(0.0, max);
            }
            state.visible = visible;
            state.max = max;
            state.track = Bounds::default();
            state.knob = Bounds::default();
            if max == 0.0 {
                continue;
            }
            let percent = (state.visual / max).clamp(0.0, 1.0);
            let [kw, kh] = state.knob_min;
            let length = (visible * visible / content[axis])
                .trunc()
                .max(state.knob_min[axis]);
            if axis == 0 {
                widget.x -= state.visual.trunc();
                widget.width = content[axis];
                state.track = Bounds::new(bounds.x, bounds.y, w, kh);
                let x = bounds.x + ((w - length) * percent).trunc();
                state.knob = Bounds::new(x, bounds.y, length, kh);
            } else {
                widget.y -= (max - state.visual).trunc();
                widget.height = content[axis];
                let x = bounds.x + bounds.width - kw;
                state.track = Bounds::new(x, self.area.y, kw, h);
                let y = self.area.y + ((h - length) * (1.0 - percent)).trunc();
                state.knob = Bounds::new(x, y, kw, length);
            }
        }
        widget
    }

    pub fn draw_bars(&self, list: &mut DrawList, style: &Style, scale: f32, color: Color) {
        for (axis, (track, knob)) in BARS.into_iter().enumerate() {
            let state = &self.axes[axis];
            if state.max > 0.0 {
                if let Some(image) = style.drawable(track) {
                    image.draw_tinted(list, state.track, scale, color, 1.0);
                }
                if let Some(image) = style.drawable(knob) {
                    image.draw_tinted(list, state.knob, scale, color, 1.0);
                }
            }
        }
    }

    pub fn wheel(&mut self, horizontal: f32, vertical: f32) {
        // Winit delivers a positive-up Y; Arc's scene Y scroll is positive-down.
        for (state, delta) in self.axes.iter_mut().zip([horizontal, -vertical]) {
            if state.max > 0.0 {
                state.shift(state.visible * 0.9 / 4.0 * delta);
            }
        }
    }

    fn travel(&self, axis: usize) -> f32 {
        let state = &self.axes[axis];
        if axis == 0 {
            state.track.width - state.knob.width
        } else {
            state.track.height - state.knob.height
        }
    }

    /// A track press is captured before dispatch to the content. Fields and sliders
    /// keep touch focus when dragged, rather than starting a flick on their parent.
    pub fn press(&mut self, point: [f32; 2], flick: bool) -> bool {
        let [x, y] = point;
        for (axis, state) in self.axes.iter_mut().enumerate() {
            if state.track.contains(x, y) {
                let position = [state.knob.x, state.knob.y][axis];
                if state.knob.contains(x, y) {
                    self.drag = Some(KnobDrag {
                        axis,
                        grab: point[axis] - position,
                    });
                } else if (point[axis] < position) == (axis == 0) {
                    state.shift(-state.visible);
                } else {
                    state.shift(state.visible);
                }
                return true;
            }
        }
        if self.flick_scroll && flick && self.area.contains(x, y) {
            self.fling = 0.0;
            self.touch(point, TouchPhase::Down);
        }
        false
    }

    pub fn drag(&mut self, point: [f32; 2]) -> bool {
        if let Some(KnobDrag { axis, grab }) = self.drag {
            let travel = self.travel(axis);
            let state = &mut self.axes[axis];
            if travel != 0.0 {
                let start = [state.track.x, state.track.y][axis];
                let percent = ((point[axis] - grab - start) / travel).clamp(0.0, 1.0);
                state.amount = state.max * if axis == 0 { percent } else { 1.0 - percent };
            }
            true
        } else {
            self.gestures.touched(0) && self.touch(point, TouchPhase::Drag)
        }
    }

    pub fn release(&mut self, point: [f32; 2]) -> bool {
        self.drag = None;
        self.gestures.touched(0) && self.touch(point, TouchPhase::Up)
    }

    pub fn cancel(&mut self) {
        self.drag = None;
        self.panning = false;
        self.gestures.reset();
    }

    fn touch(&mut self, position: [f32; 2], phase: TouchPhase) -> bool {
        let mut cancel_focus = false;
        for gesture in self.gestures.handle(TouchEvent {
            position,
            time_ns: Time::nanos() as u64,
            phase,
            pointer: 0,
        }) {
            match gesture {
                Gesture::Pan { delta: [x, y], .. } => {
                    self.panning = true;
                    for (state, delta) in self.axes.iter_mut().zip([-x, y]) {
                        state.pan(delta);
                        cancel_focus |= state.max > 0.0 && delta != 0.0;
                    }
                }
                Gesture::PanStop => self.panning = false,
                Gesture::Fling { velocity: [x, y] } => {
                    for (state, velocity) in self.axes.iter_mut().zip([-x, y]) {
                        if state.max > 0.0 && velocity.abs() > 150.0 {
                            state.velocity = velocity;
                            self.fling = 1.0;
                            cancel_focus = true;
                        }
                    }
                }
                _ => {}
            }
        }
        cancel_focus
    }

    pub fn act(&mut self, delta: f32) {
        if self.fling > 0.0 {
            for state in &mut self.axes {
                state.pan(state.velocity * self.fling * delta);
                if state.amount == -OVER_SCROLL || state.amount >= state.max + OVER_SCROLL {
                    state.velocity = 0.0;
                }
            }
            self.fling -= delta;
            if self.fling <= 0.0 {
                for state in &mut self.axes {
                    state.velocity = 0.0;
                }
            }
        }
        let smooth = !self.panning
            && self.fling <= 0.0
            && self.drag.as_ref().is_none_or(|drag| {
                let state = &self.axes[drag.axis];
                state.max > 0.0 && state.max / self.travel(drag.axis) > state.visible * 0.1
            });
        for state in &mut self.axes {
            if smooth {
                state.smooth(delta);
            } else {
                state.visual = state.amount;
            }
            if !self.panning {
                state.rebound(delta);
            }
        }
    }
}
