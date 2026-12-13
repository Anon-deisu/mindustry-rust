// Source: core/src/mindustry/ui/fragments/HintsFragment.java
//! The original left-side hint queue and its retained scene actors.
use std::{cell::{Cell, RefCell}, rc::Rc};

use crate::{
    arc::{graphics::Color, settings::{SettingValue, Settings}},
    core::simulation_events::SimulationEventBus,
    graphics::draw::{DrawList, FontKind, align},
    ui::{Bundle, UiAction, UiInput, element::{Bounds, TextMetrics, WHITE, alpha},
        fonts::ContentIcons, format::format_icons},
};
pub use super::hint_conditions::{DefaultHintKind, HintContext, HintEvents};

pub const VISIBLE_DESKTOP: u8 = 1;
pub const VISIBLE_MOBILE: u8 = 2;
pub const VISIBLE_ALL: u8 = VISIBLE_DESKTOP | VISIBLE_MOBILE;
const FADE_OUT_TIME: f32 = 0.6;

/// A custom Hint joins the same ordered queue and uses the same preference store.
pub trait Hint {
    fn name(&self) -> &str;
    fn text(&self, mobile: bool, bundle: &Bundle, icons: &ContentIcons) -> String;
    fn complete(&self, context: &HintContext<'_>, events: &HintEvents, settings: &Settings) -> bool;
    fn show(&self, context: &HintContext<'_>, events: &HintEvents, settings: &Settings) -> bool;
    fn order(&self) -> i32;
    fn valid(&self, mobile: bool) -> bool;
    fn finish(&self, settings: &mut Settings) {
        settings.put(format!("{}-hint-done", self.name()), SettingValue::Bool(true));
    }
    fn finished(&self, settings: &Settings) -> bool {
        settings.get_bool_or(&format!("{}-hint-done", self.name()), false)
    }
}

pub struct DefaultHint {
    pub kind: DefaultHintKind,
    pub dependencies: Vec<Rc<dyn Hint>>,
    text: RefCell<Option<String>>,
    finished: Cell<bool>,
    cached: Cell<bool>,
}
impl DefaultHint {
    pub fn new(kind: DefaultHintKind) -> Self {
        Self { kind, dependencies: Vec::new(), text: RefCell::new(None),
            finished: Cell::new(false), cached: Cell::new(false) }
    }
}
impl Hint for DefaultHint {
    fn name(&self) -> &str { self.kind.name() }
    fn text(&self, mobile: bool, bundle: &Bundle, icons: &ContentIcons) -> String {
        let mut cached = self.text.borrow_mut();
        let text = cached.get_or_insert_with(|| {
            let key = format!("hint.{}", self.name());
            let mobile_key = format!("{key}.mobile");
            let key = if mobile && bundle.get(&mobile_key).is_some() { &mobile_key } else { &key };
            let text = bundle.get(key).unwrap().to_owned();
            if mobile { text } else { text.replace("tap", "click").replace("Tap", "Click") }
        });
        format_icons(text, icons)
    }
    fn complete(&self, context: &HintContext<'_>, events: &HintEvents, settings: &Settings) -> bool {
        self.kind.complete(context, events, settings)
    }
    fn show(&self, context: &HintContext<'_>, events: &HintEvents, settings: &Settings) -> bool {
        self.kind.show(context, events) && self.dependencies.iter().all(|hint| hint.finished(settings))
    }
    fn order(&self) -> i32 { self.kind as i32 }
    fn valid(&self, mobile: bool) -> bool { self.kind.valid(mobile) }
    fn finish(&self, settings: &mut Settings) {
        self.finished.set(true);
        settings.put(format!("{}-hint-done", self.name()), SettingValue::Bool(true));
    }
    fn finished(&self, settings: &Settings) -> bool {
        if !self.cached.replace(true) {
            self.finished.set(settings.get_bool_or(&format!("{}-hint-done", self.name()), false));
        }
        self.finished.get()
    }
}

/// Each display creates one Table. Outgoing tables keep their own actions and
/// click listener until Actions.remove, including when a new hint is displayed.
struct HintTable {
    id: u64,
    text: String,
    fade_in: Option<f32>,
    fade_out: Option<f32>,
    label: Bounds,
    panel: Bounds,
    skip: Bounds,
}
impl HintTable {
    fn layout(&mut self, viewport: [f32; 2], scale: f32, mobile: bool, metrics: &impl TextMetrics) {
        let width = if mobile { 270.0 } else { 400.0 } * scale;
        let text_height = metrics.wrapped_height(&self.text, FontKind::Default, scale, width);
        let margin = 6.0 * scale;
        let panel_height = text_height + margin * 2.0;
        let skip_height = 40.0 * scale;
        let top = (viewport[1] - panel_height - skip_height) / 2.0;
        if mobile {
            self.skip = Bounds::new(0.0, top.round(), 112.0 * scale, skip_height);
            self.panel = Bounds::new(0.0, self.skip.y + skip_height, width + margin * 2.0, panel_height);
            self.label = Bounds::new(margin, self.panel.y + margin, width, text_height);
        } else {
            // Table.layout rounds the top-down cell position and size separately
            // before converting to scene coordinates, also for the inner Label.
            let cell = |parent_top: f32, x: f32, y: f32, w: f32, h: f32| {
                Bounds::new(x.round(), parent_top - y.round() - h.round(), w.round(), h.round())
            };
            self.panel = cell(viewport[1], 0.0, top, width + margin * 2.0, panel_height);
            self.skip = cell(viewport[1], 0.0, top + panel_height, 112.0 * scale, skip_height);
            self.label = cell(self.panel.y + self.panel.height, margin, margin, width, text_height);
        }
    }
    fn progress(&self) -> f32 { self.fade_out.map_or(0.0, |time| smooth(time / FADE_OUT_TIME)) }
    fn translated(&self, mut bounds: Bounds, scale: f32) -> Bounds {
        bounds.y -= 200.0 * scale * self.progress();
        bounds
    }
    fn hit(&self, pointer: [f32; 2], scale: f32) -> bool {
        self.translated(self.label, scale).contains(pointer[0], pointer[1])
            || self.translated(self.skip, scale).contains(pointer[0], pointer[1])
    }
}

pub struct HintsFragment {
    pub hints: Vec<Rc<dyn Hint>>,
    pub events: Rc<RefCell<HintEvents>>,
    current: Option<Rc<dyn Hint>>,
    last: Option<u64>,
    tables: Vec<HintTable>,
    next_table: u64,
    built: bool,
    visible: bool,
    mobile: bool,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    input_uncovered: bool,
    pressed: Option<u64>,
}
impl Default for HintsFragment {
    fn default() -> Self {
        Self {
            hints: DefaultHintKind::ALL.into_iter().map(|kind| Rc::new(DefaultHint::new(kind)) as Rc<dyn Hint>).collect(),
            events: Rc::new(RefCell::new(HintEvents::default())), current: None, last: None,
            tables: Vec::new(), next_table: 0, built: false, visible: false, mobile: false,
            viewport: [0.0, 0.0], scale: 1.0, pointer: [0.0, 0.0], input_uncovered: true, pressed: None,
        }
    }
}
impl HintsFragment {
    pub fn register(&self, events: &SimulationEventBus) {
        super::hint_conditions::register(events, self.events.clone());
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
    }
    pub fn shown(&self) -> bool { self.current.is_some() }
    pub fn current(&self) -> Option<&dyn Hint> { self.current.as_deref() }

    pub fn act(&mut self, context: &HintContext<'_>, settings: &mut Settings, bundle: &Bundle,
        icons: &ContentIcons, metrics: &impl TextMetrics, hud_shown: bool, delta_seconds: f32,
    ) {
        // HintsFragment.build runs checkNext even while the HUD parent is hidden.
        if !self.built {
            self.built = true;
            self.check_next(context, settings, bundle, icons);
        }
        self.visible = context.logic.state.is_game() && hud_shown && settings.get_bool_or("hints", true);
        if self.visible {
            if let Some(current) = self.current.clone() {
                if current.complete(context, &self.events.borrow(), settings) {
                    self.complete(context, settings, bundle, icons);
                } else if !current.show(context, &self.events.borrow(), settings) {
                    self.hide(context, settings, bundle, icons);
                }
            } else if !self.hints.is_empty() {
                let hint = self.hints.iter().find(|hint| hint.show(context, &self.events.borrow(), settings)).cloned();
                if hint.as_ref().is_some_and(|hint| hint.complete(context, &self.events.borrow(), settings)) {
                    self.remove(hint.as_ref().unwrap());
                } else if let Some(hint) = hint.filter(|_| !context.is_cutscene && context.logic.state.is_game()
                    && context.total_playtime_millis > 8000) {
                    self.display(hint, context.mobile, bundle, icons);
                } else {
                    let world = &context.logic.world;
                    if world.tile_world(context.mouse_world[0], context.mouse_world[1])
                        .and_then(|tile| tile.build.as_ref())
                        .is_some_and(|reference| world.resolve_building_ref(&context.logic.units, reference, None).team
                            == crate::game::team::DERELICT)
                    {
                        self.events.borrow_mut().events.insert("derelictmouse".into());
                    }
                }
            }
            // Group.act calls its update callback before acting the child tables.
            // SequenceAction advances one child per act: alpha(0) occupies its
            // first act, and remove runs one act after the parallel fade ends.
            self.tables.retain(|table| table.fade_out.is_none_or(|time| time < FADE_OUT_TIME));
            if self.pressed.is_some_and(|id| !self.tables.iter().any(|table| table.id == id)) {
                self.pressed = None;
            }
            for table in &mut self.tables {
                table.fade_in = Some(table.fade_in.map_or(0.0, |time| (time + delta_seconds).min(1.0)));
                if let Some(time) = &mut table.fade_out { *time = (*time + delta_seconds).min(FADE_OUT_TIME); }
            }
        }
        self.prepare(context.mobile, metrics);
    }
    pub fn prepare(&mut self, mobile: bool, metrics: &impl TextMetrics) {
        self.mobile = mobile;
        for table in &mut self.tables { table.layout(self.viewport, self.scale, mobile, metrics); }
    }

    fn remove(&mut self, hint: &Rc<dyn Hint>) {
        if let Some(index) = self.hints.iter().position(|candidate| Rc::ptr_eq(candidate, hint)) {
            self.hints.remove(index);
        }
    }
    fn check_next(&mut self, context: &HintContext<'_>, settings: &Settings, bundle: &Bundle, icons: &ContentIcons) {
        if self.current.is_some() { return; }
        self.hints.retain(|hint| hint.valid(context.mobile) && !hint.finished(settings)
            && !(hint.show(context, &self.events.borrow(), settings) && hint.complete(context, &self.events.borrow(), settings)));
        self.hints.sort_by_key(|hint| hint.order());
        let first = self.hints.iter().find(|hint| hint.show(context, &self.events.borrow(), settings)).cloned();
        if let Some(first) = first.filter(|_| !context.is_cutscene && context.logic.state.is_game()) {
            self.remove(&first);
            self.display(first, context.mobile, bundle, icons);
        }
    }
    fn display(&mut self, hint: Rc<dyn Hint>, mobile: bool, bundle: &Bundle, icons: &ContentIcons) {
        if self.current.is_some() { return; }
        let id = self.next_table;
        self.next_table += 1;
        self.tables.push(HintTable { id, text: hint.text(mobile, bundle, icons), fade_in: None, fade_out: None,
            label: Bounds::default(), panel: Bounds::default(), skip: Bounds::default() });
        self.last = Some(id);
        self.current = Some(hint);
    }
    pub fn complete(&mut self, context: &HintContext<'_>, settings: &mut Settings, bundle: &Bundle, icons: &ContentIcons) {
        let Some(current) = self.current.clone() else { return; };
        current.finish(settings);
        self.remove(&current);
        self.hide(context, settings, bundle, icons);
    }
    pub fn hide(&mut self, context: &HintContext<'_>, settings: &Settings, bundle: &Bundle, icons: &ContentIcons) {
        if let Some(last) = self.last.take() {
            self.tables.iter_mut().find(|table| table.id == last).unwrap().fade_out = Some(0.0);
        }
        self.current = None;
        self.check_next(context, settings, bundle, icons);
    }

    /// Table margins are not hit actors. The Label and skip TextButton are.
    pub fn has_mouse(&self, pointer: [f32; 2]) -> bool {
        self.visible && self.tables.iter().rev().any(|table| table.hit(pointer, self.scale))
    }
    fn skip_at(&self, pointer: [f32; 2]) -> Option<u64> {
        self.tables.iter().rev().find(|table| table.hit(pointer, self.scale))
            .filter(|table| table.translated(table.skip, self.scale).contains(pointer[0], pointer[1]))
            .map(|table| table.id)
    }
    pub fn consumes_pointer_down(&self, pointer: [f32; 2]) -> bool {
        self.visible && self.input_uncovered && self.skip_at(pointer).is_some()
    }
    pub fn has_touch_focus(&self) -> bool { self.pressed.is_some() }
    pub fn sync_pointer(&mut self, pointer: [f32; 2], uncovered: bool) {
        self.pointer = pointer;
        self.input_uncovered = uncovered;
    }
    pub fn input(&mut self, event: &UiInput) -> Option<Vec<UiAction>> {
        if let UiInput::PointerMoved { x, y } = event { self.pointer = [*x, *y]; }
        if !self.visible || !self.input_uncovered {
            if *event == UiInput::PointerUp { self.pressed = None; }
            return None;
        }
        if !matches!(event, UiInput::PointerMoved { .. } | UiInput::PointerDown | UiInput::PointerUp
            | UiInput::PointerRightDown | UiInput::PointerRightUp | UiInput::PointerMiddleDown | UiInput::PointerMiddleUp)
        {
            return None;
        }
        let hit = self.has_mouse(self.pointer);
        let skip = self.skip_at(self.pointer);
        match event {
            UiInput::PointerDown => self.pressed = skip,
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed.is_some() && pressed == skip {
                    return Some(vec![UiAction::SkipHint]);
                }
                if pressed.is_some() { return Some(Vec::new()); }
            }
            _ => {}
        }
        if hit { Some(Vec::new()) } else { None }
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle) {
        if !self.visible { return; }
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        let hovered = self.input_uncovered.then(|| self.skip_at(self.pointer)).flatten();
        for table in &self.tables {
            let opacity = 1.0 - table.progress();
            let panel = table.translated(table.panel, self.scale);
            let label = table.translated(table.label, self.scale);
            let skip = table.translated(table.skip, self.scale);
            let text_opacity = opacity * table.fade_in.map_or(1.0, smooth);
            list.color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.5 * text_opacity };
            list.rect(panel.x, panel.y, panel.width, panel.height);
            list.color = alpha(WHITE, text_opacity);
            // Label.labelAlign(left) centers the glyph block in its preferred
            // height, which includes the font descent on both sides.
            let (y, alignment) = if self.mobile {
                (label.y + label.height, align::TOP | align::LEFT)
            } else {
                (label.y + label.height / 2.0, align::LEFT)
            };
            list.text_wrapped(&table.text, [label.x, y], label.width, self.scale, alignment, FontKind::Default);
            let color = if hovered == Some(table.id) {
                crate::ui::element::rgba(0xffd37fff)
            } else { crate::ui::element::rgba(0xbfbfbfff) };
            list.color = alpha(color, opacity);
            list.text(bundle.resolve("@hint.skip"), [skip.x + skip.width / 2.0, skip.y + skip.height / 2.0],
                self.scale, 0.0, align::CENTER, FontKind::Outline);
        }
        list.reset();
    }
}

fn smooth(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}
