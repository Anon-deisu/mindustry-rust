// Source: core/src/mindustry/ui/fragments/HudFragment.java (coreinfo)
// Source: Arc/arc-core/src/arc/scene/ui/layout/Collapser.java (7445105cd2)
use std::{cell::RefCell, rc::Rc};
use crate::{
    EntityId,
    arc::{events::EventListener, graphics::Color, math::Mathf, scene::ui::tooltip::TooltipTarget},
    core::{Logic, simulation_events::{SimulationEventBus, SimulationEvents}},
    game::event_type::{ResetEvent, Trigger},
    graphics::{Pal, draw::{DrawList, FontKind, align}},
    ui::{Bundle, announcements::CoreInfoView, bar::Bar, core_items_display::CoreItemsDisplay,
        element::{Bounds, TextMetrics, WHITE, alpha}, fonts::ContentIcons},
    world::building_ref::BuildingRef,
};

/// The real coreinfo table, shared with showInfoToast rather than a copied height.
#[derive(Clone)]
pub struct CoreInfo(Rc<RefCell<CoreInfoState>>);

struct CoreInfoState {
    visible: bool,
    viewport: [f32; 2],
    scale: f32,
    margin: f32,
    core_items: CoreItemsDisplay,
    core: Option<BuildingRef>,
    core_size: [f32; 2],
    core_bounds: Bounds,
    core_open: bool,
    pause_height: f32,
    pause_disabled_duration: f32,
    pause_disabled_alpha: f32,
    pause_disabled_visible: bool,
    attack_time: f32,
    attack_collapsed: bool,
    attack_action: bool,
    attack_actions: usize,
    attack_height: f32,
    attack_size: [f32; 2],
    attack_bounds: Bounds,
    attack_label_bounds: Bounds,
    attack_color: Color,
    last_damaged_core: Option<BuildingRef>,
    pressed_attack: bool,
    boss: Bar,
    boss_visible: bool,
    boss_bounds: Bounds,
    hud_text: String,
    show_hud_text: bool,
    hud_alpha: f32,
    hud_size: [f32; 2],
    hud_bounds: Bounds,
    preferred_height: f32,
    targets: Vec<TooltipTarget>,
}

impl Default for CoreInfo {
    fn default() -> Self {
        let mut boss = Bar::new("", Pal::HEALTH, 0.0);
        boss.blink_color(WHITE);
        Self(Rc::new(RefCell::new(CoreInfoState {
            visible: true, viewport: [0.0, 0.0], scale: 1.0, margin: 0.0,
            core_items: CoreItemsDisplay::default(), core: None,
            core_size: [0.0, 0.0], core_bounds: Bounds::default(), core_open: false,
            pause_height: 0.0, pause_disabled_duration: 0.0,
            pause_disabled_alpha: 1.0, pause_disabled_visible: false,
            attack_time: 0.0, attack_collapsed: true, attack_action: false, attack_actions: 0,
            attack_height: 0.0, attack_size: [0.0, 0.0],
            attack_bounds: Bounds::default(), attack_label_bounds: Bounds::default(), attack_color: Color::ORANGE,
            last_damaged_core: None, pressed_attack: false,
            boss, boss_visible: false, boss_bounds: Bounds::default(),
            hud_text: String::new(), show_hud_text: false, hud_alpha: 0.0,
            hud_size: [0.0, 0.0], hud_bounds: Bounds::default(), preferred_height: 0.0, targets: Vec::new(),
        })))
    }
}

impl CoreInfoView for CoreInfo {
    fn visible(&self) -> bool { self.0.borrow().visible }
    fn preferred_height(&self) -> f32 { self.0.borrow().preferred_height }
    fn set_last_damaged_core(&self, core: BuildingRef) {
        self.0.borrow_mut().last_damaged_core = Some(core);
    }
}

impl CoreInfo {
    pub fn view(&self) -> Rc<dyn CoreInfoView> { Rc::new(self.clone()) }
    pub fn set_text(&self, text: String) {
        let mut state = self.0.borrow_mut();
        state.hud_text = text;
        state.show_hud_text = true;
    }
    pub fn show_text(&self, shown: bool) { self.0.borrow_mut().show_hud_text = shown; }
    pub fn reset_used(&self) { self.0.borrow_mut().core_items.reset_used(); }
    pub fn show_pause_disabled(&self) { self.0.borrow_mut().pause_disabled_duration = 60.0; }

    pub fn register(&self, events: &SimulationEventBus) {
        let actor = self.clone();
        events.on(&EventListener::<SimulationEvents, ResetEvent>::new(move |_, _, _| {
            let mut state = actor.0.borrow_mut();
            state.core_items.reset_used();
            state.core_items.clear();
            state.core_size = state.core_items.empty_preferred_size(state.scale);
            state.targets.clear();
            state.layout();
            state.hud_alpha = 0.0;
            state.show_hud_text = false;
            Ok(())
        }));
        let actor = self.clone();
        events.run(Trigger::TeamCoreDamage, move |_, _| {
            actor.0.borrow_mut().attack_time = 240.0;
            Ok(())
        });
        let actor = self.clone();
        events.on(&EventListener::<SimulationEvents, ResetEvent>::new(move |_, _, _| {
            actor.0.borrow_mut().attack_time = 0.0;
            Ok(())
        }));
    }

    /// This is the native Scene.act slot; hidden parent tables do not act children.
    pub fn act(
        &self, logic: &Logic, player_id: EntityId, bundle: &Bundle,
        metrics: &impl TextMetrics, shown: bool, mobile: bool, waiting: bool,
        show_items: bool, mac_notch: bool, viewport: [f32; 2], scale: f32,
        delta_seconds: f32,
    ) {
        let mut state = self.0.borrow_mut();
        state.visible = shown;
        state.viewport = viewport;
        state.scale = scale;
        state.margin = if mac_notch { 32.0 * scale } else { 0.0 };
        // Layout can be requested before the first game frame, as Table.getPrefHeight can.
        state.attack_size = [metrics.width(&bundle.resolve("@coreattack"), FontKind::Default, scale) + 16.0 * scale,
            metrics.line_height(FontKind::Default, scale) + 16.0 * scale];
        if shown && !logic.state.is_menu() {
            let ticks = logic.time.delta;
            state.pause_disabled_visible = state.pause_disabled_duration > 0.0 && !mobile && !waiting
                && !logic.state.is_paused() && !(logic.state.game_over && logic.state.is_campaign());
            if state.pause_disabled_visible {
                state.pause_disabled_alpha = if state.pause_disabled_alpha > 0.0 && state.pause_disabled_duration > 0.0 {
                    state.pause_disabled_alpha - ticks / state.pause_disabled_duration
                } else { 1.0 };
                if state.pause_disabled_alpha <= 0.0 { state.pause_disabled_duration = 0.0; }
            }
            state.pause_height = if !waiting && (logic.state.is_paused() || state.pause_disabled_duration > 0.0) {
                36.0 * scale
            } else { 0.0 };
            // Collapser's child table acts before its collapsed predicate is evaluated.
            let player = logic.players.player(player_id);
            state.core = player.core(&logic.state, &logic.world, &logic.units)
                .map(|core| core.reference.clone());
            let core = state.core.as_ref().map(|reference| logic.world.resolve_building_ref(&logic.units, reference, None));
            state.core_items.act(&logic.world.items, core.and_then(|core| core.items.as_ref()));
            state.core_open = show_items && !mobile;
            // Element.addAction permits the same CollapseAction in several slots.
            // Each entry operates on this same Collapser state before its predicate.
            let mut action_index = 0;
            while action_index < state.attack_actions {
                let step = delta_seconds * state.attack_size[1] / 0.4;
                if state.attack_collapsed {
                    state.attack_height -= step;
                    if state.attack_height <= 0.0 { state.attack_height = 0.0; state.attack_action = false; }
                } else {
                    state.attack_height += step;
                    if state.attack_height > state.attack_size[1] {
                        state.attack_height = state.attack_size[1]; state.attack_action = false;
                    }
                }
                if state.attack_action { action_index += 1; } else { state.attack_actions -= 1; }
            }
            state.attack_color = Color::ORANGE;
            state.attack_color.lerp(Color::SCARLET, Mathf::absin(logic.time.time, 2.0, 1.0));
            let has_core = logic.state.teams.get(player.team).is_some_and(|team| team.has_core());
            let attack_shown = if !has_core {
                state.attack_time = 0.0; false
            } else if logic.state.is_paused() { false } else {
                state.attack_time -= ticks;
                state.attack_time > 0.0
            };
            let collapsed = !attack_shown;
            if collapsed != state.attack_collapsed {
                state.attack_collapsed = collapsed;
                state.attack_action = true;
                state.attack_actions += 1;
            }
            state.boss_visible = logic.state.rules.borrow().waves && logic.state.boss().is_some()
                && !(mobile && viewport[1] > viewport[0]);
            state.hud_alpha = Mathf::lerp_delta(state.hud_alpha, if state.show_hud_text { 1.0 } else { 0.0 }, 0.2, ticks);
        }
        let core = state.core.as_ref().map(|reference| logic.world.resolve_building_ref(&logic.units, reference, None));
        state.core_size = state.core_items.preferred_size(core.and_then(|core| core.items.as_ref()), bundle, metrics, scale);
        state.hud_size = [metrics.width(&state.hud_text, FontKind::Outline, scale) + 8.0 * scale,
            metrics.wrapped_height(&state.hud_text, FontKind::Outline, scale, f32::MAX) + 8.0 * scale];
        state.layout();
        state.targets = if shown && state.core_open && !logic.state.is_menu() {
            state.core_items.tooltip_targets(state.core_bounds, core.and_then(|core| core.items.as_ref()), bundle, metrics, scale)
        } else { Vec::new() };
    }

    pub fn draw(&self, draw: &mut DrawList, logic: &Logic, bundle: &Bundle,
        metrics: &impl TextMetrics, icons: &ContentIcons, delta: f32, bar_top_width: f32) {
        let mut state = self.0.borrow_mut();
        if !state.visible || logic.state.is_menu() { return; }
        let scale = state.scale;
        let core = state.core.as_ref().map(|reference| logic.world.resolve_building_ref(&logic.units, reference, None));
        if state.core_open {
            state.core_items.draw(draw, state.core_bounds, &logic.world.items,
                core.and_then(|core| core.items.as_ref()), bundle, metrics, scale, 1.0);
        }
        if state.attack_height > 1.0 {
            let bounds = state.attack_bounds;
            draw.push_clip([bounds.x, bounds.y, bounds.width, state.attack_height]);
            draw.color = Color::new(0.0, 0.0, 0.0, 0.6);
            draw.rect(bounds.x, bounds.y, bounds.width, bounds.height);
            draw.color = state.attack_color;
            let label = state.attack_label_bounds;
            draw.text(bundle.resolve("@coreattack"), [label.x + label.width / 2.0, label.y + label.height / 2.0],
                scale, 0.0, align::CENTER, FontKind::Default);
            draw.pop_clip();
        }
        if state.boss_visible {
            let mut name = String::new();
            for reference in logic.state.teams.bosses.iter().take(6) {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                name.push_str(icons.unicode_str(&logic.units.resolve_unit_type(unit.type_ref()).name));
            }
            if logic.state.teams.bosses.len() > 6 { name.push_str("[accent]+[]"); }
            name.push(' ');
            name.push_str(&bundle.resolve("@guardian"));
            let (mut maximum, mut health) = (0.0, 0.0);
            for reference in &logic.state.teams.bosses {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                maximum += unit.max_health;
                health += unit.health;
            }
            let fraction = if maximum == 0.0 { 0.0 } else { health / maximum };
            let bounds = state.boss_bounds;
            state.boss.name = name;
            state.boss.outline(Color::new(0.0, 0.0, 0.0, 0.6), 7.0, scale);
            state.boss.draw(draw, Bounds::new(bounds.x + 10.0 * scale, bounds.y + 10.0 * scale,
                bounds.width - 20.0 * scale, bounds.height - 20.0 * scale), fraction, delta, 1.0, scale, bar_top_width);
        }
        if state.hud_alpha >= 0.001 {
            let bounds = state.hud_bounds;
            draw.color = Color::new(0.0, 0.0, 0.0, 0.3 * state.hud_alpha);
            draw.rect(bounds.x, bounds.y, bounds.width, bounds.height);
            draw.color = alpha(WHITE, state.hud_alpha);
            draw.text(&state.hud_text, [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0],
                scale, 0.0, align::CENTER, FontKind::Outline);
        }
        if state.pause_disabled_visible {
            let bounds = Bounds::new(0.0, state.viewport[1] - 36.0 * scale, state.viewport[0], 36.0 * scale);
            draw.color = Color::new(0.0, 0.0, 0.0, 0.6 * state.pause_disabled_alpha);
            draw.rect(bounds.x, bounds.y, bounds.width, bounds.height);
            draw.color = alpha(WHITE, state.pause_disabled_alpha);
            draw.text(bundle.resolve("@pause.disabled"), [bounds.width / 2.0, bounds.y + bounds.height / 2.0],
                scale, 0.0, align::CENTER, FontKind::Outline);
        }
        draw.reset();
    }

    pub fn pointer_down(&self, point: [f32; 2]) -> bool {
        let mut state = self.0.borrow_mut();
        state.pressed_attack = state.visible && !state.attack_collapsed
            && state.attack_label_bounds.contains(point[0], point[1]);
        state.pressed_attack
    }
    pub fn pointer_up(&self, point: [f32; 2]) -> Option<BuildingRef> {
        let mut state = self.0.borrow_mut();
        let pressed = std::mem::take(&mut state.pressed_attack);
        (pressed && state.visible && !state.attack_collapsed && state.attack_label_bounds.contains(point[0], point[1]))
            .then(|| state.last_damaged_core.clone()).flatten()
    }
    pub fn attack_hit(&self, point: [f32; 2]) -> bool {
        let state = self.0.borrow();
        state.visible && !state.attack_collapsed && state.attack_label_bounds.contains(point[0], point[1])
    }
    pub fn targets(&self) -> Vec<TooltipTarget> { self.0.borrow().targets.clone() }
    pub fn has_mouse(&self, point: [f32; 2]) -> bool {
        let state = self.0.borrow();
        if !state.visible { return false; }
        let s = state.scale;
        let boss = state.boss_bounds;
        (state.core_open && state.core_bounds.contains(point[0], point[1]))
            || (!state.attack_collapsed && (state.attack_bounds.contains(point[0], point[1])
                || state.attack_label_bounds.contains(point[0], point[1])))
            || (state.boss_visible && Bounds::new(boss.x + 10.0 * s, boss.y + 10.0 * s,
                boss.width - 20.0 * s, boss.height - 20.0 * s).contains(point[0], point[1]))
    }

}

impl CoreInfoState {
    fn layout(&mut self) {
        let s = self.scale;
        let items_height = if self.core_open { self.core_size[1] } else { 0.0 };
        let attack_height = if self.attack_action { self.attack_height }
            else if self.attack_collapsed { 0.0 } else { self.attack_size[1] };
        self.attack_height = attack_height;
        // Collapser.getPrefWidth remains its table's width while collapsed.
        let core_width = self.core_size[0].max(self.attack_size[0]);
        let grid_width = core_width.max(320.0 * s).max(self.hud_size[0]);
        let mut top = self.viewport[1] - self.margin - self.pause_height;
        self.core_bounds = Bounds::new(((self.viewport[0] - core_width) / 2.0).round(),
            (top - items_height).round(), core_width.round(), items_height.round());
        top -= items_height;
        self.attack_bounds = Bounds::new(((self.viewport[0] - core_width) / 2.0).round(),
            (top - attack_height).round(), core_width.round(), attack_height.round());
        let label_width = self.attack_size[0] - 16.0 * s;
        let label_height = self.attack_size[1] - 16.0 * s;
        self.attack_label_bounds = Bounds::new(
            self.attack_bounds.x + ((self.attack_bounds.width - label_width) / 2.0).round(),
            self.attack_bounds.y + ((self.attack_bounds.height - label_height) / 2.0).round(),
            label_width.round(), label_height.round(),
        );
        top -= attack_height + 7.0 * s;
        self.boss_bounds = Bounds::new(((self.viewport[0] - grid_width) / 2.0).round(),
            (top - 60.0 * s).round(), grid_width.round(), (60.0 * s).round());
        top -= 60.0 * s;
        self.hud_bounds = Bounds::new(((self.viewport[0] - self.hud_size[0]) / 2.0).round(),
            (top - self.hud_size[1]).round(), self.hud_size[0].round(), self.hud_size[1].round());
        // Boss and HUD label use visible(), not Collapser: their cells retain size.
        self.preferred_height = 2.0 * self.margin + self.pause_height + items_height + attack_height
            + 67.0 * s + self.hud_size[1];
    }
}
