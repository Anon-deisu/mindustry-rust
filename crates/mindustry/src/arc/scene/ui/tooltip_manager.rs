// Source: Arc/arc-core/src/arc/scene/ui/Tooltip.java (Tooltip.Tooltips, 7445105cd2)
//! One scene manager, advanced by UI.update's real seconds. Containers are
//! non-touchable scene overlays; their listeners remain owned by their actors.
use super::tooltip::{Tooltip, TooltipData, TooltipTarget};
use crate::{
    arc::math::{
        Mat,
        interp::{Interp, Interpolation},
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        element::{Bounds, TextMetrics, WHITE},
        styles::Drawable,
    },
};
use std::rc::{Rc, Weak};

struct Action {
    elapsed: f32,
    duration: f32,
    start: Option<[f32; 2]>,
    end: [f32; 2],
    remove: bool,
    remove_ready: bool,
    complete: bool,
}

struct Container {
    listener: Weak<TooltipData>,
    bounds: Bounds,
    origin: [f32; 2],
    alpha: f32,
    scale: f32,
    attached: bool,
    actions: Vec<Action>,
}

impl Container {
    fn matches(&self, tooltip: &Tooltip) -> bool {
        self.listener.ptr_eq(&Rc::downgrade(&tooltip.0))
    }
    fn act(&mut self, delta: f32) {
        if !self.attached {
            return;
        }
        // Element.act executes actions in insertion order. hideAction appends
        // rather than cancelling an in-progress showAction.
        for action in &mut self.actions {
            // SequenceAction advances its child index, then waits for the next
            // act before running remove(). It does not carry over excess time.
            if action.remove_ready {
                self.attached = false;
                action.complete = true;
                continue;
            }
            let start = *action.start.get_or_insert([self.alpha, self.scale]);
            action.elapsed += delta;
            let fraction = (action.elapsed / action.duration).min(1.0);
            let progress = Interp::FADE.apply(fraction);
            self.alpha = start[0] + (action.end[0] - start[0]) * progress;
            self.scale = start[1] + (action.end[1] - start[1]) * progress;
            if fraction == 1.0 {
                if action.remove {
                    action.remove_ready = true;
                } else {
                    action.complete = true;
                }
            }
        }
        self.actions.retain(|action| !action.complete);
    }
}

pub struct TooltipManager {
    pub initial_time: f32,
    pub subsequent_time: f32,
    pub reset_time: f32,
    pub enabled: bool,
    pub animations: bool,
    pub offset_x: f32,
    pub offset_y: f32,
    pub edge_distance: f32,
    /// UI.loadSync's textProvider supplies these; plain Arc has no background.
    pub text_background: Option<Drawable>,
    pub text_margin: f32,
    time: f32,
    show_remaining: Option<f32>,
    reset_remaining: Option<f32>,
    show_tooltip: Option<Weak<TooltipData>>,
    hovered: Option<Weak<TooltipData>>,
    touch_focus: Vec<(Option<u64>, u8, Weak<TooltipData>)>,
    targets: Vec<TooltipTarget>,
    containers: Vec<Container>,
    viewport: [f32; 2],
    ui_scale: f32,
    pointer: [f32; 2],
    pointer_inside: bool,
    pointer_id: i32,
    touched: bool,
    mobile: bool,
    hover_enabled: bool,
}

impl Default for TooltipManager {
    fn default() -> Self {
        Self {
            initial_time: 2.0,
            subsequent_time: 0.0,
            reset_time: 1.5,
            enabled: true,
            animations: false,
            offset_x: 15.0,
            offset_y: 19.0,
            edge_distance: 7.0,
            text_background: None,
            text_margin: 0.0,
            time: 2.0,
            show_remaining: None,
            reset_remaining: None,
            show_tooltip: None,
            hovered: None,
            touch_focus: Vec::new(),
            targets: Vec::new(),
            containers: Vec::new(),
            viewport: [0.0; 2],
            ui_scale: 1.0,
            pointer: [0.0; 2],
            pointer_inside: false,
            pointer_id: -1,
            touched: false,
            mobile: false,
            hover_enabled: true,
        }
    }
}

impl TooltipManager {
    pub fn resize(&mut self, viewport: [f32; 2], ui_scale: f32) {
        self.viewport = viewport;
        self.ui_scale = ui_scale;
    }

    /// The layout publishes all visible listener actors, not just the one
    /// under the pointer. Covered actors remain alive but receive an exit.
    pub fn sync_targets(
        &mut self,
        targets: Vec<TooltipTarget>,
        hover_enabled: bool,
        metrics: &dyn TextMetrics,
    ) {
        self.targets = targets;
        self.hover_enabled = hover_enabled;
        self.remove_detached();
        self.sync_hover(self.pointer_id, metrics);
    }

    pub fn pointer_moved(
        &mut self,
        point: [f32; 2],
        pointer: i32,
        touched: bool,
        mobile: bool,
        metrics: &dyn TextMetrics,
    ) {
        self.pointer = point;
        self.pointer_inside = true;
        self.pointer_id = pointer;
        self.touched = touched;
        self.mobile = mobile;
        self.sync_hover(pointer, metrics);
        if let Some(target) = self.hit().cloned() {
            let attached = self
                .containers
                .iter()
                .any(|c| c.matches(&target.tooltip) && c.attached);
            if !attached {
                self.position(&target, metrics);
            }
        }
    }

    pub fn pointer_left(&mut self) {
        self.pointer_inside = false;
        if let Some(tooltip) = self.hovered.take().and_then(|weak| weak.upgrade()) {
            if !(self.mobile && tooltip.allow_mobile.get()) {
                self.hide(&Tooltip(tooltip));
            }
        }
    }

    pub fn mouse_over_scene(&self) -> bool {
        self.pointer_inside && self.pointer_id == -1
    }
    pub fn set_touched(&mut self, touched: bool) {
        self.touched = touched;
    }

    fn hit(&self) -> Option<&TooltipTarget> {
        if !self.pointer_inside || !self.hover_enabled {
            return None;
        }
        self.targets.iter().rev().find(|target| {
            target.tooltip.0.attached.get()
                && target.bounds.contains(self.pointer[0], self.pointer[1])
        })
    }

    fn sync_hover(&mut self, pointer: i32, metrics: &dyn TextMetrics) {
        let next = self.hit().cloned();
        let same = match (&self.hovered, &next) {
            (Some(old), Some(next)) => old.ptr_eq(&Rc::downgrade(&next.tooltip.0)),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        if let Some(old) = self.hovered.take().and_then(|weak| weak.upgrade()) {
            if !(self.mobile && old.allow_mobile.get()) {
                self.hide(&Tooltip(old));
            }
        }
        self.hovered = next.as_ref().map(|target| Rc::downgrade(&target.tooltip.0));
        if let Some(target) = next {
            if self.mobile
                || ((pointer != -1 || self.touched) && !target.tooltip.0.allow_mobile.get())
            {
                return;
            }
            self.show(&target, metrics);
        }
    }

    pub fn touch_down(
        &mut self,
        pointer: Option<u64>,
        button: u8,
        mobile: bool,
        metrics: &dyn TextMetrics,
    ) -> bool {
        self.touched = true;
        self.mobile = mobile;
        let Some(target) = self.hit().cloned() else {
            return false;
        };
        self.touch_focus
            .push((pointer, button, Rc::downgrade(&target.tooltip.0)));
        if mobile && target.tooltip.0.allow_mobile.get() {
            self.show(&target, metrics);
        }
        if target.tooltip.0.instant.get() {
            self.to_front(&target.tooltip);
            return true;
        }
        self.show_remaining = None;
        if let Some(container) = self
            .containers
            .iter_mut()
            .find(|c| c.matches(&target.tooltip))
        {
            if container.attached {
                container.attached = false;
                self.reset_remaining = None;
            }
        }
        self.time = self.initial_time;
        if self.enabled || target.tooltip.0.always.get() {
            self.show_tooltip = Some(Rc::downgrade(&target.tooltip.0));
            self.show_remaining = Some(self.time);
        }
        true
    }

    pub fn touch_up(&mut self, pointer: Option<u64>, button: u8, touched: bool) {
        let mut released = Vec::new();
        self.touch_focus.retain(|(owner, key, tooltip)| {
            if *owner == pointer && *key == button {
                if let Some(tooltip) = tooltip.upgrade() {
                    released.push(Tooltip(tooltip));
                }
                false
            } else {
                true
            }
        });
        self.touched = touched
            || self
                .touch_focus
                .iter()
                .any(|(pointer, _, _)| pointer.is_some());
        for tooltip in released {
            if self.mobile && tooltip.0.allow_mobile.get() {
                self.hide(&tooltip);
            }
        }
    }

    pub fn cancel_touch_focus(&mut self) {
        let focus = std::mem::take(&mut self.touch_focus);
        self.touched = false;
        for (_, _, tooltip) in focus {
            if let Some(tooltip) = tooltip.upgrade() {
                if self.mobile && tooltip.allow_mobile.get() {
                    self.hide(&Tooltip(tooltip));
                }
            }
        }
    }

    pub fn show(&mut self, target: &TooltipTarget, metrics: &dyn TextMetrics) {
        self.position(target, metrics);
        self.show_tooltip = Some(Rc::downgrade(&target.tooltip.0));
        self.show_remaining = None;
        if self.enabled || target.tooltip.0.always.get() {
            if self.time == 0.0 || target.tooltip.0.instant.get() {
                self.run_show();
            } else {
                self.show_remaining = Some(self.time);
            }
        }
    }

    pub fn hide(&mut self, tooltip: &Tooltip) {
        self.show_tooltip = None;
        self.show_remaining = None;
        if let Some(container) = self
            .containers
            .iter_mut()
            .find(|c| c.matches(tooltip) && c.attached)
        {
            container.actions.push(Action {
                elapsed: 0.0,
                duration: 0.2,
                start: None,
                end: [0.2, 0.05],
                remove: true,
                remove_ready: false,
                complete: false,
            });
            self.reset_remaining = Some(self.reset_time);
        }
    }

    pub fn instant(&mut self) {
        self.time = 0.0;
        self.run_show();
        self.show_remaining = None;
    }

    fn label_style<'a>(&'a self, tooltip: &'a TooltipData) -> (FontKind, Option<&'a Drawable>, f32) {
        match &tooltip.label {
            Some(label) => (label.font, label.background.as_ref(), label.margin * self.ui_scale),
            None => (FontKind::Default, self.text_background.as_ref(), self.text_margin * self.ui_scale),
        }
    }

    fn position(&mut self, target: &TooltipTarget, metrics: &dyn TextMetrics) {
        let (font, _, margin) = self.label_style(&target.tooltip.0);
        let text = target.tooltip.0.text.borrow();
        let width = metrics.width(&text, font, self.ui_scale) + margin * 2.0;
        let height = metrics.wrapped_height(&text, font, self.ui_scale, 0.0) + margin * 2.0;
        let (point, origin) = if let Some(actor) = target.tooltip.0.below_actor.get() {
            // UI.addDescTooltip calls setPosition(..., Align.topLeft) and
            // setOrigin(0, element.getHeight()) instead of Arc's pointer path.
            ([actor.x, actor.y - height], [0.0, actor.height])
        } else {
            let mut point = [
                self.pointer[0] + self.offset_x,
                self.pointer[1] - self.offset_y - height,
            ];
            let dist = self.edge_distance;
            if point[1] < dist {
                point[1] = self.pointer[1] + self.offset_y;
            }
            if point[0] < dist {
                point[0] = dist;
            }
            if point[0] + width > self.viewport[0] - dist {
                point[0] = self.viewport[0] - dist - width;
            }
            if point[1] + height > self.viewport[1] - dist {
                point[1] = self.viewport[1] - dist - height;
            }
            let origin = [
                target.bounds.x + target.bounds.width / 2.0 - point[0],
                target.bounds.y + target.bounds.height / 2.0 - point[1],
            ];
            (point, origin)
        };
        let bounds = Bounds::new(point[0], point[1], width, height);
        if let Some(container) = self
            .containers
            .iter_mut()
            .find(|c| c.matches(&target.tooltip))
        {
            container.bounds = bounds;
            container.origin = origin;
        } else {
            self.containers.push(Container {
                listener: Rc::downgrade(&target.tooltip.0),
                bounds,
                origin,
                alpha: 0.2,
                scale: 0.05,
                attached: false,
                actions: Vec::new(),
            });
        }
    }

    fn to_front(&mut self, tooltip: &Tooltip) {
        if let Some(index) = self.containers.iter().position(|c| c.matches(tooltip)) {
            let container = self.containers.remove(index);
            self.containers.push(container);
        }
    }

    fn run_show(&mut self) {
        let Some(tooltip) = self
            .show_tooltip
            .as_ref()
            .and_then(Weak::upgrade)
            .map(Tooltip)
        else {
            return;
        };
        if !tooltip.0.attached.get() {
            return;
        }
        self.to_front(&tooltip);
        let container = self
            .containers
            .iter_mut()
            .find(|c| c.matches(&tooltip))
            .unwrap();
        container.attached = true;
        container.actions.clear();
        let duration = if self.animations {
            if self.time > 0.0 { 0.5 } else { 0.15 }
        } else {
            0.1
        };
        container.actions.push(Action {
            elapsed: 0.0,
            duration,
            start: None,
            end: [1.0, 1.0],
            remove: false,
            remove_ready: false,
            complete: false,
        });
        if !tooltip.0.instant.get() {
            self.time = self.subsequent_time;
            self.reset_remaining = None;
        }
    }

    pub fn update(&mut self, delta_seconds: f32) {
        for container in &mut self.containers {
            container.act(delta_seconds);
        }
        if let Some(remaining) = &mut self.reset_remaining {
            *remaining -= delta_seconds;
            if *remaining <= 0.0 {
                self.time = self.initial_time;
                self.reset_remaining = None;
            }
        }
        if let Some(remaining) = &mut self.show_remaining {
            *remaining -= delta_seconds;
            if *remaining <= 0.0 {
                self.show_remaining = None;
                self.run_show();
            }
        }
        self.remove_detached();
    }

    fn remove_detached(&mut self) {
        self.containers.retain_mut(|container| {
            let Some(listener) = container.listener.upgrade() else {
                return false;
            };
            if !listener.attached.get() {
                container.attached = false;
            }
            true
        });
    }

    pub fn draw(&self, list: &mut DrawList) {
        let previous_color = list.color;
        for container in self
            .containers
            .iter()
            .filter(|container| container.attached)
        {
            let Some(tooltip) = container.listener.upgrade() else {
                continue;
            };
            let bounds = container.bounds;
            let origin = [
                bounds.x + container.origin[0],
                bounds.y + container.origin[1],
            ];
            let mut transform = Mat::new();
            transform.set_affine(
                container.scale,
                0.0,
                origin[0] * (1.0 - container.scale),
                0.0,
                container.scale,
                origin[1] * (1.0 - container.scale),
            );
            list.push_transform(transform);
            let (font, background, margin) = self.label_style(&tooltip);
            if let Some(background) = background {
                background.draw(list, bounds, self.ui_scale, container.alpha);
            }
            list.color = crate::arc::graphics::Color {
                a: container.alpha,
                ..WHITE
            };
            // Table.layout rounds child bounds, not the table's stage position.
            let label_x = margin.round();
            let label_y = margin.round();
            let label_height = (bounds.height - 2.0 * margin).round();
            list.text(
                tooltip.text.borrow().as_str(),
                [bounds.x + label_x, bounds.y + label_y + label_height / 2.0],
                self.ui_scale,
                0.0,
                align::LEFT,
                font,
            );
            list.pop_transform();
        }
        list.color = previous_color;
    }
}
