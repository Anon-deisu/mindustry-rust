// Source: core/src/mindustry/ui/fragments/PlacementFragment.java:443-666
//! The command-mode replacement for the placement fragment's building pane.
//! View data comes from the current selection; actions retain original type
//! identities and are dispatched through the ordinary unit command RPC path.
use crate::{
    ContentId,
    arc::{graphics::Color, scene::ui::tooltip::{Tooltip, TooltipTarget}},
    ctype::ContentRef,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    input::Binding,
    ui::{Bundle, Styles, UiInput, element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code, styles::Drawable},
};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct CommandUnitTypeView {
    pub unit_type: ContentRef,
    pub icon: TextureRegion,
    pub name: String,
    pub count: usize,
}

#[derive(Clone, Debug)]
pub struct CommandButtonView {
    pub id: ContentId,
    pub icon: Drawable,
    pub tooltip: String,
    pub checked: bool,
    pub enabled: bool,
    pub keybind: Option<Binding>,
}

#[derive(Clone, Debug, Default)]
pub struct CommandPanelView {
    /// Ascending original unit type ID order, as in the Java counts array.
    pub units: Vec<CommandUnitTypeView>,
    /// First-seen type.commands order, with each command represented once.
    pub commands: Vec<CommandButtonView>,
    /// First-seen selected-unit stance order, with each stance represented once.
    pub stances: Vec<CommandButtonView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandPanelAction {
    KeepType(ContentRef),
    RemoveType(ContentRef),
    SetCommand(ContentId),
    SetStance { stance: ContentId, enabled: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Hit {
    Unit(ContentRef),
    Command(ContentId),
    Stance(ContentId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Press {
    hit: Hit,
    right: bool,
}

struct Listener {
    hit: Hit,
    tooltip: Tooltip,
    press_until: Option<Instant>,
}

pub struct CommandPanel {
    width: f32,
    scale: f32,
    label_height: f32,
    pointer: [f32; 2],
    pressed: Option<Press>,
    listeners: Vec<Listener>,
}

impl Default for CommandPanel {
    fn default() -> Self {
        Self {
            width: 0.0,
            scale: 1.0,
            label_height: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
            listeners: Vec::new(),
        }
    }
}

impl CommandPanel {
    pub fn resize(&mut self, width: f32, _height: f32, scale: f32) {
        self.width = width;
        self.scale = scale;
    }

    /// Called with the native label font before publishing the selection view.
    pub fn set_text_metrics(&mut self, metrics: &dyn TextMetrics) {
        self.label_height = metrics.line_height(FontKind::Default, self.scale);
    }

    pub fn clear(&mut self) {
        for listener in self.listeners.drain(..) {
            listener.tooltip.set_attached(false);
        }
        self.pressed = None;
    }

    /// Rebuilding Java's command table replaces actors only when the selected
    /// types/available commands change. Count/checked updates retain listeners.
    pub fn sync_view(&mut self, view: &CommandPanelView) {
        let entries = self.actor_labels(view);
        let same_actors = self.listeners.iter().map(|entry| &entry.hit)
            .eq(entries.iter().map(|(hit, _, _)| hit));
        if same_actors {
            for (listener, (_, text, _)) in self.listeners.iter().zip(entries) {
                listener.tooltip.set_text(text);
            }
            return;
        }
        self.clear();
        self.listeners = entries.into_iter().map(|(hit, text, mobile)| {
            let tooltip = Tooltip::new(text);
            tooltip.set_allow_mobile(mobile);
            Listener { hit, tooltip, press_until: None }
        }).collect();
    }

    fn actor_labels(&self, view: &CommandPanelView) -> Vec<(Hit, String, bool)> {
        let mut entries: Vec<_> = view.units.iter().map(|unit| {
            (Hit::Unit(unit.unit_type.clone()), unit.name.clone(), false)
        }).collect();
        if !view.units.is_empty() && view.commands.len() > 1 {
            entries.extend(view.commands.iter().map(|button| {
                (Hit::Command(button.id), button.tooltip.clone(), true)
            }));
        }
        if !view.units.is_empty() && view.stances.len() > 1 {
            entries.extend(view.stances.iter().map(|button| {
                (Hit::Stance(button.id), button.tooltip.clone(), true)
            }));
        }
        entries
    }

    fn unit_height(&self, view: &CommandPanelView) -> f32 {
        view.units.len().div_ceil(7) as f32 * 40.0 * self.scale
    }

    fn command_height(&self, view: &CommandPanelView) -> f32 {
        if view.commands.len() > 1 {
            (4.0 + view.commands.len().div_ceil(6) as f32 * 50.0) * self.scale
        } else { 0.0 }
    }

    fn stance_height(&self, view: &CommandPanelView) -> f32 {
        if view.stances.len() > 1 {
            (4.0 + view.stances.len().div_ceil(6) as f32 * 50.0
                + if view.commands.len() > 1 { 17.0 } else { 0.0 }) * self.scale
        } else { 0.0 }
    }

    /// The gray four-unit separator is above this pane and not in its height.
    pub fn frame(&self, view: &CommandPanelView) -> Bounds {
        let body = if view.units.is_empty() {
            self.label_height + 12.0 * self.scale
        } else {
            self.unit_height(view) + self.command_height(view) + self.stance_height(view)
        };
        Bounds::new(self.width - 302.0 * self.scale, 0.0, 302.0 * self.scale,
            self.label_height + 5.0 * self.scale + body)
    }

    pub fn has_mouse(&self, point: [f32; 2], view: &CommandPanelView) -> bool {
        let frame = self.frame(view);
        Bounds::new(frame.x, frame.y, frame.width, frame.height + 4.0 * self.scale)
            .contains(point[0], point[1])
    }

    fn unit_bounds(&self, view: &CommandPanelView, index: usize) -> Bounds {
        let frame = self.frame(view);
        let top = frame.height - self.label_height - 5.0 * self.scale;
        Bounds::new(frame.x + (index % 7) as f32 * 40.0 * self.scale + 4.0 * self.scale,
            top - (index / 7 + 1) as f32 * 40.0 * self.scale + 4.0 * self.scale,
            32.0 * self.scale, 32.0 * self.scale)
    }

    fn command_bounds(&self, view: &CommandPanelView, index: usize) -> Bounds {
        let frame = self.frame(view);
        let top = frame.height - self.label_height - 5.0 * self.scale
            - self.unit_height(view) - 4.0 * self.scale;
        Bounds::new(frame.x + (index % 6) as f32 * 50.0 * self.scale,
            top - (index / 6 + 1) as f32 * 50.0 * self.scale,
            50.0 * self.scale, 50.0 * self.scale)
    }

    fn stance_bounds(&self, view: &CommandPanelView, index: usize) -> Bounds {
        let frame = self.frame(view);
        let top = frame.height - self.label_height - 5.0 * self.scale
            - self.unit_height(view) - self.command_height(view)
            - if view.commands.len() > 1 { 17.0 * self.scale } else { 0.0 }
            - 4.0 * self.scale;
        Bounds::new(frame.x + (index % 6) as f32 * 50.0 * self.scale,
            top - (index / 6 + 1) as f32 * 50.0 * self.scale,
            50.0 * self.scale, 50.0 * self.scale)
    }

    fn hit_at(&self, point: [f32; 2], view: &CommandPanelView) -> Option<Hit> {
        for (index, unit) in view.units.iter().enumerate() {
            if self.unit_bounds(view, index).contains(point[0], point[1]) {
                return Some(Hit::Unit(unit.unit_type.clone()));
            }
        }
        if !view.units.is_empty() && view.commands.len() > 1 {
            for (index, button) in view.commands.iter().enumerate() {
                if button.enabled && self.command_bounds(view, index).contains(point[0], point[1]) {
                    return Some(Hit::Command(button.id));
                }
            }
        }
        if !view.units.is_empty() && view.stances.len() > 1 {
            for (index, button) in view.stances.iter().enumerate() {
                if button.enabled && self.stance_bounds(view, index).contains(point[0], point[1]) {
                    return Some(Hit::Stance(button.id));
                }
            }
        }
        None
    }

    pub fn hand_cursor_at(&self, point: [f32; 2], view: &CommandPanelView) -> bool {
        self.hit_at(point, view).is_some()
    }

    pub fn input(&mut self, event: UiInput, view: &CommandPanelView) -> Vec<CommandPanelAction> {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown | UiInput::PointerRightDown => {
                let right = matches!(event, UiInput::PointerRightDown);
                self.pressed = self.hit_at(self.pointer, view)
                    .filter(|hit| !right || matches!(hit, Hit::Unit(_)))
                    .map(|hit| Press { hit, right });
                // Arc ClickListener starts its visual press on touchDown.
                if let Some(press) = &self.pressed && !matches!(press.hit, Hit::Unit(_)) {
                    let listener = self.listeners.iter_mut().find(|entry| entry.hit == press.hit).unwrap();
                    listener.press_until = Some(Instant::now() + Duration::from_millis(100));
                }
            }
            UiInput::PointerUp | UiInput::PointerRightUp => {
                let right = matches!(event, UiInput::PointerRightUp);
                if let Some(press) = self.pressed.take() {
                    if press.right == right && self.hit_at(self.pointer, view).as_ref() == Some(&press.hit) {
                        let action = match press.hit {
                            Hit::Unit(unit_type) if right => CommandPanelAction::RemoveType(unit_type),
                            Hit::Unit(unit_type) => CommandPanelAction::KeepType(unit_type),
                            Hit::Command(command) => CommandPanelAction::SetCommand(command),
                            Hit::Stance(stance) => CommandPanelAction::SetStance {
                                stance,
                                enabled: !view.stances.iter().find(|button| button.id == stance).unwrap().checked,
                            },
                        };
                        return vec![action];
                    }
                }
            }
            _ => {},
        }
        Vec::new()
    }

    pub fn tooltip_targets(&self, view: &CommandPanelView) -> Vec<TooltipTarget> {
        self.listeners.iter().map(|listener| {
            let bounds = match &listener.hit {
                Hit::Unit(unit_type) => self.unit_bounds(view,
                    view.units.iter().position(|unit| &unit.unit_type == unit_type).unwrap()),
                Hit::Command(id) => self.command_bounds(view,
                    view.commands.iter().position(|button| button.id == *id).unwrap()),
                Hit::Stance(id) => self.stance_bounds(view,
                    view.stances.iter().position(|button| button.id == *id).unwrap()),
            };
            TooltipTarget { tooltip: listener.tooltip.clone(), bounds }
        }).collect()
    }

    pub fn draw(&self, list: &mut DrawList, view: &CommandPanelView, bundle: &Bundle, styles: &Styles) {
        let frame = self.frame(view);
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        list.nine_patch("pane-2", frame.rect(), self.scale);
        list.color = rgba(0x454545ff);
        list.rect(frame.x, frame.height, frame.width, 4.0 * self.scale);
        list.color = WHITE;
        list.text(bundle.resolve("@commandmode.name"),
            [frame.x + frame.width / 2.0, frame.height - self.label_height / 2.0],
            self.scale, 0.0, align::CENTER, FontKind::Default);
        list.color = rgba(0xffd37fff);
        list.rect(frame.x + 20.0 * self.scale, frame.height - self.label_height - self.scale,
            frame.width - 40.0 * self.scale, self.scale);
        if view.units.is_empty() {
            list.color = Color::LIGHT_GRAY;
            list.text(bundle.resolve("@commandmode.nounits"),
                [frame.x + frame.width / 2.0, (self.label_height + 12.0 * self.scale) / 2.0],
                self.scale, 0.0, align::CENTER, FontKind::Default);
            list.reset();
            return;
        }
        for (index, unit) in view.units.iter().enumerate() {
            let bounds = self.unit_bounds(view, index);
            list.color = if bounds.contains(self.pointer[0], self.pointer[1]) {
                Color::LIGHT_GRAY
            } else { WHITE };
            let fit = (bounds.width / unit.icon.width).min(bounds.height / unit.icon.height);
            list.sprite(&unit.icon.name, bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0, unit.icon.width * fit, unit.icon.height * fit, 0.0);
            list.color = WHITE;
            // The original rebuild replaces StatValues.formatAmount with the
            // live raw count string, so large selections keep exact counts.
            list.text(unit.count.to_string(), [bounds.x, bounds.y], self.scale, 0.0,
                align::LEFT | align::BOTTOM, FontKind::Outline);
        }
        if view.commands.len() > 1 {
            for (index, button) in view.commands.iter().enumerate() {
                self.draw_button(list, button, Hit::Command(button.id), self.command_bounds(view, index), styles);
            }
        }
        if view.stances.len() > 1 {
            if view.commands.len() > 1 {
                let top = frame.height - self.label_height - 5.0 * self.scale
                    - self.unit_height(view) - self.command_height(view);
                list.color = rgba(0x454545ff);
                list.rect(frame.x + 7.0 * self.scale, top - 10.0 * self.scale,
                    frame.width - 14.0 * self.scale, 3.0 * self.scale);
            }
            for (index, button) in view.stances.iter().enumerate() {
                self.draw_button(list, button, Hit::Stance(button.id), self.stance_bounds(view, index), styles);
            }
        }
        list.reset();
    }

    fn draw_button(&self, list: &mut DrawList, button: &CommandButtonView, hit: Hit,
        bounds: Bounds, styles: &Styles)
    {
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        let held = self.pressed.as_ref().is_some_and(|press| press.hit == hit && !press.right);
        let pressed = (held && over) || self.listeners.iter().any(|entry| {
            entry.hit == hit && entry.press_until.is_some_and(|until| Instant::now() < until)
        });
        let state = if pressed { "down" } else if button.checked { "checked" }
            else if over { "over" } else { "up" };
        styles.get("clearNoneTogglei").drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
        list.color = WHITE;
        let center = [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0];
        match &button.icon {
            Drawable::Glyph(character) => crate::ui::icon_draw::centered(list, *character, center),
            Drawable::Icon(name) => crate::ui::icon_draw::centered(list, icon_code(name).unwrap(), center),
            Drawable::Region(region) => {
                let fit = self.scale.min(bounds.width / region.width).min(bounds.height / region.height);
                list.sprite(&region.name, center[0], center[1], region.width * fit, region.height * fit, 0.0);
            }
            icon => icon.draw(list, bounds, self.scale, 1.0),
        }
    }
}

impl Drop for CommandPanel {
    fn drop(&mut self) { self.clear(); }
}
