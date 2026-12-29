// Source: core/src/mindustry/ui/fragments/HudFragment.java
// Source: Arc/arc-core/src/arc/scene/ui/layout/Collapser.java
use super::{HudFragment, label_text};
use crate::{
    EntityId,
    arc::{events::EventListener, graphics::Color, math::Mathf, scene::ui::tooltip::TooltipTarget},
    core::{
        Logic,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    game::event_type::{ResetEvent, Trigger},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Bundle,
        bar::Bar,
        element::{Bounds, TextMetrics, WHITE, alpha, lerp_color},
        fonts::ContentIcons,
    },
};
use std::{cell::Cell, rc::Rc};

pub(super) struct CoreInfo {
    pub(super) notch: f32,
    preferred_height: f32,
    attack_time: Rc<Cell<f32>>,
    attack_visible: bool,
    attack_fraction: f32,
    attack_bounds: Bounds,
    attack_label: Bounds,
    items_bounds: Bounds,
    boss_bar: Bar,
    boss_bounds: Bounds,
}

impl Default for CoreInfo {
    fn default() -> Self {
        let mut boss_bar = Bar::dynamic("", Pal::HEALTH, 0.0);
        boss_bar.blink_color(WHITE);
        Self {
            notch: 0.0,
            preferred_height: 0.0,
            attack_time: Rc::default(),
            attack_visible: false,
            attack_fraction: 0.0,
            attack_bounds: Bounds::default(),
            attack_label: Bounds::default(),
            items_bounds: Bounds::default(),
            boss_bar,
            boss_bounds: Bounds::default(),
        }
    }
}

impl CoreInfo {
    pub(super) fn reset(&mut self) {
        self.preferred_height = 0.0;
        self.attack_time.set(0.0);
        self.attack_visible = false;
        self.attack_fraction = 0.0;
        self.attack_bounds = Bounds::default();
        self.attack_label = Bounds::default();
        self.items_bounds = Bounds::default();
        self.boss_bounds = Bounds::default();
    }

    pub(super) fn has_mouse(&self, [x, y]: [f32; 2]) -> bool {
        self.items_bounds.contains(x, y)
            || self.attack_visible && self.attack_bounds.contains(x, y)
            || self.boss_bounds.contains(x, y)
    }
}

impl HudFragment {
    pub fn core_info_preferred_height(&self) -> f32 {
        if self.shown() {
            self.core_info.preferred_height
        } else {
            0.0
        }
    }

    pub fn register_core_events(&self, events: &SimulationEventBus) {
        let timer = self.core_info.attack_time.clone();
        events.run(Trigger::TeamCoreDamage, move |_, _| {
            timer.set(240.0);
            Ok(())
        });
        let timer = self.core_info.attack_time.clone();
        events.on(&EventListener::<SimulationEvents, ResetEvent>::new(
            move |_, _, _| {
                timer.set(0.0);
                Ok(())
            },
        ));
    }

    pub fn core_attack_hit(&self, [x, y]: [f32; 2]) -> bool {
        self.shown()
            && self.core_info.attack_visible
            && self.core_info.attack_label.contains(x, y)
            && self.core_info.attack_bounds.contains(x, y)
    }

    pub fn core_tooltip_targets(&self) -> &[TooltipTarget] {
        if self.shown() && self.core_info.items_bounds.height > 0.0 {
            self.core_items.tooltip_targets()
        } else {
            &[]
        }
    }

    pub fn act_core_info(&mut self, logic: &Logic, player_id: EntityId) {
        if logic.state.is_menu() {
            self.core_info.reset();
            self.near_alpha = 0.0;
            return;
        }
        let player = logic.players.player(player_id);
        let core = player.core(&logic.state, &logic.world, &logic.units);
        self.core_items.update(
            &logic.world.items,
            core.and_then(|building| building.items.as_ref()),
        );
        let shown = self.shown();
        let info = &mut self.core_info;
        // The Collapser advances the existing action before polling the new condition.
        let step = self.delta / (60.0 * 0.4);
        info.attack_fraction = if info.attack_visible {
            (info.attack_fraction + step).min(1.0)
        } else {
            (info.attack_fraction - step).max(0.0)
        };
        info.attack_visible = if core.is_none() {
            info.attack_time.set(0.0);
            false
        } else if !shown || logic.state.is_paused() {
            false
        } else {
            info.attack_time
                .set(info.attack_time.get() - logic.time.delta);
            info.attack_time.get() > 0.0
        };
        let near = logic.spawner.player_near(
            &logic.world,
            &logic.state,
            player.dead(&logic.world, &logic.units),
            player.team,
            player.x,
            player.y,
        );
        self.near_alpha = Mathf::lerp_delta(
            self.near_alpha,
            if near { 1.0 } else { 0.0 },
            0.1,
            logic.time.delta,
        );
    }

    pub fn draw_core_info(
        &mut self,
        list: &mut DrawList,
        logic: &Logic,
        player_id: EntityId,
        show_items: bool,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
        bar_top_width: f32,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        let scale = self.scale;
        let [cx, cy] = self.center();
        if self.shown() {
            let info = &mut self.core_info;
            let mut top = self.height - self.margin_top - info.notch * scale;
            if !self.waiting_for_players && (logic.state.is_paused() || self.pause_disabled) {
                top -= 36.0 * scale;
            }
            let core = logic
                .players
                .player(player_id)
                .core(&logic.state, &logic.world, &logic.units)
                .and_then(|building| building.items.as_ref());
            let [items_width, items_height] =
                self.core_items.preferred_size(core, bundle, metrics, scale);
            let warning = bundle.resolve("@coreattack");
            let label_width = metrics.width(warning, FontKind::Default, scale);
            let label_height = metrics.line_height(FontKind::Default, scale);
            // Even a collapsed Arc table still contributes its preferred width.
            let width = items_width.max(label_width + 16.0 * scale);
            info.items_bounds = Bounds::default();
            if show_items && !self.mobile && items_height > 0.0 {
                top -= items_height;
                info.items_bounds = Bounds::new(cx - width / 2.0, top, width, items_height);
                self.core_items.draw(
                    list,
                    info.items_bounds,
                    &logic.world.items,
                    core,
                    bundle,
                    metrics,
                    scale,
                    1.0,
                );
            }
            let attack_height = (label_height + 16.0 * scale) * info.attack_fraction;
            top -= attack_height;
            info.attack_bounds = Bounds::new(cx - width / 2.0, top, width, attack_height);
            let middle = top + attack_height / 2.0;
            info.attack_label = Bounds::new(
                cx - label_width / 2.0,
                middle - label_height / 2.0,
                label_width,
                label_height,
            );
            if attack_height > 1.0 {
                list.push_clip(info.attack_bounds.rect());
                list.color = alpha(Color::BLACK, 0.6);
                list.rect(info.attack_bounds.x, top, width, attack_height);
                list.color = lerp_color(
                    Color::ORANGE,
                    Color::SCARLET,
                    Mathf::absin(logic.time.time, 2.0, 1.0),
                );
                list.text(
                    warning,
                    [cx, middle],
                    scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
                list.pop_clip();
            }
            info.boss_bounds = Bounds::default();
            top -= 67.0 * scale;
            if logic.state.rules.waves
                && logic.state.boss().is_some()
                && !(self.mobile && self.height > self.width)
            {
                let bar = &mut info.boss_bar;
                let bosses = &logic.state.teams.bosses;
                bar.name.clear();
                let (mut current, mut total) = (0.0, 0.0);
                for (i, reference) in bosses.iter().enumerate() {
                    let boss = logic.units.resolve_ref(&logic.world, reference, None);
                    if i < 6 {
                        bar.name
                            .push_str(icons.unicode_str(&logic.units.unit_type(boss.type_id).name));
                    }
                    current += boss.health_comp.health;
                    total += boss.health_comp.max_health;
                }
                if bosses.len() > 6 {
                    bar.name.push_str("[accent]+[]");
                }
                bar.name.push(' ');
                bar.name.push_str(bundle.resolve("@guardian"));
                bar.outline(alpha(Color::BLACK, 0.6), 7.0, scale);
                info.boss_bounds = Bounds::new(
                    cx - 150.0 * scale,
                    top + 10.0 * scale,
                    300.0 * scale,
                    40.0 * scale,
                );
                bar.draw(
                    list,
                    info.boss_bounds,
                    if total == 0.0 { 0.0 } else { current / total },
                    logic.time.delta,
                    1.0,
                    scale,
                    bar_top_width,
                );
            }
            let text = label_text(bundle, &self.hud_text);
            let height = metrics.line_height(FontKind::Outline, scale)
                * text.split('\n').count() as f32
                + 8.0 * scale;
            // Arc Table keeps the space of invisible rows. Include the lower notch margin.
            info.preferred_height =
                self.height - self.margin_top - top + height + info.notch * scale;
            if self.hud_alpha >= 0.001 {
                let width = text
                    .split('\n')
                    .map(|line| metrics.width(line, FontKind::Outline, scale))
                    .fold(0.0, f32::max)
                    + 8.0 * scale;
                list.color = alpha(Color::BLACK, 0.3 * self.hud_alpha);
                list.rect(cx - width / 2.0, top - height, width, height);
                list.color = alpha(WHITE, self.hud_alpha);
                list.text(
                    text,
                    [cx, top - height / 2.0],
                    scale,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
        }
        // The spawn warning belongs to the whole game scene, not just the hideable HUD.
        if self.near_alpha > 0.0 {
            let text = bundle.resolve("@nearpoint");
            let width = metrics.width(text, FontKind::Default, scale) + 12.0 * scale;
            let height = metrics.line_height(FontKind::Default, scale) + 12.0 * scale;
            list.color = alpha(Color::BLACK, 0.6 * self.near_alpha);
            list.rect(cx - width / 2.0, cy - height / 2.0, width, height);
            let color = lerp_color(
                WHITE,
                Color::SCARLET,
                Mathf::absin(logic.time.time, 10.0, 1.0),
            );
            list.color = alpha(color, self.near_alpha);
            list.text(text, [cx, cy], scale, 0.0, align::CENTER, FontKind::Default);
        }
        list.reset();
    }
}
