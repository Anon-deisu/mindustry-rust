// Source: core/src/mindustry/ui/fragments/HudFragment.java
//! Wave status, skip-wave controls, pause banner, status text, and the original player side bars.
//! Placement, minimap, mobile toolbar, and campaign notification actors are separate pending parts.
use crate::{
    arc::{graphics::Color, util::Time},
    core::Logic,
    game::Team,
    graphics::{
        Drawf, Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    ui::{
        Bundle, UiAction, UiInput,
        fonts::ContentIcons,
        element::TextMetrics,
        element::{Bounds, WHITE, alpha, lerp_color},
        fonts::icon_code,
        format::format_time,
    },
};

pub struct SideBar {
    pub flip: bool,
    pub draw_back: bool,
    pub color: Color,
    last: f32,
    blink: f32,
    value: f32,
}
impl SideBar {
    pub fn new(flip: bool, draw_back: bool, color: Color) -> Self {
        Self {
            flip,
            draw_back,
            color,
            last: 0.0,
            blink: 0.0,
            value: 0.0,
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bounds: Bounds,
        mut amount: f32,
        flash: bool,
        delta: f32,
        parent_alpha: f32,
    ) {
        if amount.is_nan() || amount.is_infinite() {
            amount = 1.0;
        }
        if amount < self.last && flash {
            self.blink = 1.0;
        }
        self.blink += (0.0 - self.blink) * (0.2 * delta).clamp(0.0, 1.0);
        self.value += (amount - self.value) * (0.15 * delta).clamp(0.0, 1.0);
        self.last = amount;
        if self.value.is_nan() || self.value.is_infinite() {
            self.value = 1.0;
        }
        if self.draw_back {
            self.draw_inner(list, bounds, Pal::DARKISH_GRAY, 1.0, parent_alpha);
        }
        self.draw_inner(
            list,
            bounds,
            lerp_color(self.color, WHITE, self.blink),
            self.value,
            parent_alpha,
        );
    }
    fn draw_inner(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        color: Color,
        fraction: f32,
        parent_alpha: f32,
    ) {
        if fraction < 0.0 {
            return;
        }
        let fraction = fraction.clamp(0.0, 1.0);
        let Bounds {
            mut x,
            y,
            mut width,
            height,
        } = bounds;
        if self.flip {
            x += width;
            width = -width;
        }
        let stroke = width * 0.35;
        let half_height = height / 2.0;
        list.color = alpha(color, parent_alpha);
        let first = (fraction * 2.0).min(1.0);
        let second = (fraction - 0.5) * 2.0;
        let offset = -(1.0 - first) * (width - stroke);
        list.quad([
            [x, y],
            [x + stroke, y],
            [x + width + offset, y + half_height * first],
            [x + width - stroke + offset, y + half_height * first],
        ]);
        if second > 0.0 {
            let bx = x + (width - stroke) * (1.0 - second);
            list.quad([
                [x + width, y + half_height],
                [x + width - stroke, y + half_height],
                [bx, y + height * fraction],
                [bx + stroke, y + height * fraction],
            ]);
        }
        list.reset();
    }
}

/// Presentation sampled from the controlled canonical unit; no substitute player is constructed.
pub struct HudPlayerDisplay<'a> {
    pub team: crate::TeamId,
    pub icon: &'a TextureRegion,
    pub health_fraction: f32,
    pub shield_fraction: Option<f32>,
    pub right_fraction: f32,
    pub right_color: Color,
    pub flash_right: bool,
    pub has_payloads: bool,
}

pub struct HudFragment {
    pub shown: bool,
    pub cutscene: crate::input::LogicCutscene,
    pub mobile: bool,
    pub network_active: bool,
    pub network_server: bool,
    pub player_admin: bool,
    pub waiting_for_players: bool,
    pub core_info: super::hud_core_info::CoreInfo,
    width: f32,
    height: f32,
    wave_height: f32,
    scale: f32,
    delta: f32,
    pointer: [f32; 2],
    skip_focus: bool,
    skip_visual_until: i64,
    pressed_team: Option<crate::TeamId>,
    health: SideBar,
    shields: SideBar,
    right: SideBar,
}
impl Default for HudFragment {
    fn default() -> Self {
        Self {
            shown: true,
            cutscene: crate::input::LogicCutscene::default(),
            mobile: false,
            network_active: false,
            network_server: false,
            player_admin: false,
            waiting_for_players: false,
            core_info: super::hud_core_info::CoreInfo::default(),
            width: 0.0,
            height: 0.0,
            wave_height: 84.0,
            scale: 1.0,
            delta: 1.0,
            pointer: [0.0, 0.0],
            skip_focus: false,
            skip_visual_until: 0,
            pressed_team: None,
            health: SideBar::new(true, true, Pal::HEALTH),
            shields: SideBar::new(true, false, Pal::ACCENT),
            right: SideBar::new(false, true, Pal::HEALTH),
        }
    }
}
impl HudFragment {
    pub fn shown(&self) -> bool {
        self.shown && !self.cutscene.hide_hud()
    }
    pub fn core_info_view(&self) -> std::rc::Rc<dyn crate::ui::announcements::CoreInfoView> { self.core_info.view() }
    pub fn toggle_menus(&mut self) {
        self.shown = !self.shown;
    }
    pub fn set_hud_text(&mut self, text: impl Into<String>) {
        self.core_info.set_text(text.into());
    }
    pub fn toggle_hud_text(&mut self, shown: bool) {
        self.core_info.show_text(shown);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub fn update(&mut self, delta_seconds: f32) {
        self.delta = delta_seconds * 60.0;
    }
    pub fn can_skip_wave(&self, logic: &Logic) -> bool {
        logic.state.rules.borrow().waves
            && logic.state.rules.borrow().wave_sending
            && (self.network_server || self.player_admin || !self.network_active)
            && logic.state.enemies == 0
            && !logic.spawner.is_spawning(logic.network_client)
    }
    /// `objective_texts` are qualified/non-hidden objective text after UI.formatIcons.
    pub fn status_text(
        &self,
        logic: &Logic,
        bundle: &Bundle,
        objective_texts: &[String],
    ) -> String {
        let state = &logic.state;
        if let Some(mission) = &state.rules.borrow().mission {
            if !mission.is_empty() {
                return mission.clone();
            }
        }
        let objectives = objective_texts
            .iter()
            .filter(|text| !text.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n[white]");
        if !objectives.is_empty() {
            return objectives;
        }
        let mut result = String::new();
        let activation = state.rules.borrow().unit_activation_delay(logic.player_team);
        if state.tick < f64::from(activation) {
            result.push_str("[lightgray]");
            result.push_str(&bundle.format(
                "rules.unitfactoryactivation.objective",
                &[&format!(
                    "[accent]{}",
                    format_time((f64::from(activation) - state.tick).max(0.0) as f32)
                )],
            ));
            result.push_str("[white]\n");
        }
        if !state.rules.borrow().waves && state.rules.borrow().attack_mode {
            let count = state
                .teams
                .present
                .iter()
                .filter(|team| **team != logic.player_team)
                .map(|team| state.teams.cores(*team).len())
                .sum::<usize>()
                .max(1);
            result.push_str(&bundle.format(
                if count > 1 {
                    "wave.enemycores"
                } else {
                    "wave.enemycore"
                },
                &[&count.to_string()],
            ));
            return result;
        }
        if state.after_game_over && state.is_campaign() {
            return result;
        }
        if !state.rules.borrow().waves && state.is_campaign() {
            result.push_str("[lightgray]");
            result.push_str(bundle.get("sector.curcapture").unwrap());
        }
        if !state.rules.borrow().waves {
            return result;
        }
        if state.rules.borrow().win_wave > 1 && state.rules.borrow().win_wave >= state.wave {
            result.push_str(&bundle.format(
                "wave.cap",
                &[&state.wave.to_string(), &state.rules.borrow().win_wave.to_string()],
            ));
        } else {
            result.push_str(&bundle.format("wave", &[&state.wave.to_string()]));
        }
        result.push('\n');
        if state.enemies > 0 {
            result.push_str(&bundle.format(
                if state.enemies == 1 {
                    "wave.enemy"
                } else {
                    "wave.enemies"
                },
                &[&state.enemies.to_string()],
            ));
            result.push('\n');
        }
        if state.rules.borrow().wave_timer {
            if logic.is_waiting_wave() {
                result.push_str(bundle.get("wave.waveInProgress").unwrap());
            } else {
                let seconds = (state.wavetime / 60.0) as i32;
                let minutes = seconds / 60;
                let rest = seconds % 60;
                let value = if minutes > 0 {
                    format!("{minutes}:{}{rest}", if rest < 10 { "0" } else { "" })
                } else {
                    rest.to_string()
                };
                result.push_str(&bundle.format("wave.waiting", &[&value]));
            }
        } else if state.enemies == 0 {
            result.push_str(bundle.get("waiting").unwrap());
        }
        result
    }
    pub(crate) fn wave_bottom(&self) -> f32 {
        let toolbar = if self.mobile { 69.0 } else { 0.0 };
        self.height - (toolbar + self.wave_height) * self.scale
    }
    fn skip_bounds(&self) -> Bounds {
        Bounds::new(
            289.0 * self.scale,
            self.wave_bottom(),
            40.0 * self.scale,
            self.wave_height * self.scale,
        )
    }
    fn editor_team_panel(&self) -> Bounds {
        // The editor table replaces the wave pane. button-edge-4 has 12px
        // top and bottom insets around the 45px button row.
        Bounds::new(0.0, self.height - 69.0 * self.scale, 329.0 * self.scale, 69.0 * self.scale)
    }
    fn editor_team_bounds(&self, index: usize) -> Bounds {
        // Six base teams precede the block-selector column in the original row.
        let panel = self.editor_team_panel();
        let side = 45.0 * self.scale;
        let left = (panel.width - (Team::base_teams().len() + 1) as f32 * side) / 2.0;
        Bounds::new(left + index as f32 * side, panel.y + 12.0 * self.scale, side, side)
    }
    fn editor_team_at(&self, point: [f32; 2], logic: &Logic) -> Option<crate::TeamId> {
        if self.mobile || !logic.state.is_editor() { return None; }
        Team::base_teams().iter().enumerate()
            .find(|(index, _)| self.editor_team_bounds(*index).contains(point[0], point[1]))
            .map(|(_, team)| team.id)
    }
    /// makeStatusTable is touchable even without an enabled skip action; both
    /// the original wave pane and its button prevent clicks reaching the world.
    pub fn has_mouse(&self, point: [f32; 2], logic: &Logic) -> bool {
        if !self.shown() || logic.state.is_menu() { return false; }
        if self.core_info.has_mouse(point) { return true; }
        if logic.state.is_editor() {
            return !self.mobile && self.editor_team_panel().contains(point[0], point[1]);
        }
        let skip = self.skip_bounds();
        Bounds::new(0.0, skip.y, skip.x + skip.width, skip.height).contains(point[0], point[1])
    }
    /// The skip Button's ClickListener accepts left down even while disabled.
    /// The wave-status background is touchable but has no active click listener.
    pub fn consumes_pointer_down(&self, point: [f32; 2], logic: &Logic) -> bool {
        self.shown() && !logic.state.is_menu()
            && (self.core_info.attack_hit(point) || self.editor_team_at(point, logic).is_some()
                || (!logic.state.is_editor() && self.skip_bounds().contains(point[0], point[1])))
    }
    pub fn releases_over_skip(&self) -> bool {
        self.skip_focus && self.skip_bounds().contains(self.pointer[0], self.pointer[1])
    }
    pub fn cancel_skip_touch_focus(&mut self) {
        self.skip_focus = false;
    }
    pub fn sync_pointer(&mut self, point: [f32; 2]) {
        self.pointer = point;
    }
    pub fn input(&mut self, event: &UiInput, logic: &Logic) -> Vec<UiAction> {
        if !self.shown() || logic.state.is_menu() { return Vec::new(); }
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [*x, *y],
            UiInput::PointerDown => {
                self.core_info.pointer_down(self.pointer);
                self.pressed_team = self.editor_team_at(self.pointer, logic);
                self.skip_focus = !logic.state.is_editor()
                    && self.skip_bounds().contains(self.pointer[0], self.pointer[1]);
                if self.skip_focus && !self.mobile {
                    // Arc ClickListener keeps a fast press visible for 100 ms from touchDown.
                    self.skip_visual_until = Time::millis() + 100;
                }
            }
            UiInput::PointerUp => {
                let pressed_team = self.pressed_team.take();
                if let Some(core) = self.core_info.pointer_up(self.pointer) {
                    return vec![UiAction::PanToCore(core)];
                }
                let skip_clicked = self.releases_over_skip();
                self.skip_focus = false;
                if let Some(team) = pressed_team {
                    if self.editor_team_at(self.pointer, logic) == Some(team) {
                        return vec![UiAction::SetPlayerTeamEditor(team)];
                    }
                }
                if skip_clicked && self.can_skip_wave(logic) {
                    return vec![if logic.network_client && self.player_admin {
                        UiAction::RequestAdminWave
                    } else {
                        UiAction::SkipWave
                    }];
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        logic: &Logic,
        bundle: &Bundle,
        styles: &crate::ui::Styles,
        objective_texts: &[String],
        player: Option<&HudPlayerDisplay<'_>>,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
        bar_top_width: f32,
    ) {
        if !self.shown() || logic.state.is_menu() {
            return;
        }
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        if !logic.state.is_editor() {
            let enabled = self.can_skip_wave(logic);
            let status = self.status_text(logic, bundle, objective_texts);
            // Arc Label.setText looks up the entire supplied string, after joining objectives.
            let status = status
                .strip_prefix(['@', '$'])
                .and_then(|key| bundle.get(key))
                .unwrap_or(&status);
            // makeStatusTable: 4 left margin, 120 player stack, 4 gap, 8 label padding.
            // wavepane.9 leaves 12 on the right. Disabled skip allows a negative label pad.
            let label_x = (4.0 + 120.0 + 4.0 + 8.0) * self.scale;
            let pad_right = if enabled { 8.0 } else { -42.0 };
            let label_width = (289.0 - 12.0 - pad_right) * self.scale - label_x;
            let text_height = metrics.wrapped_height(status, FontKind::Default, self.scale, label_width);
            self.wave_height = 4.0 + (text_height / self.scale + 16.0).max(80.0);
            let skip = self.skip_bounds();
            // The skip button is sent to the back so its disabled background cannot tint the text.
            let over = skip.contains(self.pointer[0], self.pointer[1]);
            let down = if self.mobile {
                self.skip_focus
            } else {
                (self.skip_focus && over) || Time::millis() < self.skip_visual_until
            };
            let region = if !enabled {
                "button-right-disabled"
            } else if down {
                "button-right-down"
            } else if over {
                "button-right-over"
            } else {
                "button-right"
            };
            list.nine_patch(region, skip.rect(), self.scale);
            if enabled {
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("play").unwrap(),
                    [skip.x + skip.width / 2.0, skip.y + skip.height / 2.0],
                );
            }
            list.color = WHITE;
            list.nine_patch("wavepane", [0.0, skip.y, skip.x, skip.height], self.scale);
            let cy = skip.y + (skip.height + 4.0 * self.scale) / 2.0;
            if let Some(player) = player {
                let cx = 64.0 * self.scale;
                let y = cy - 40.0 * self.scale;
                let radius = 80.0 * self.scale / 3.0_f32.sqrt();
                list.color = Pal::DARKER_GRAY;
                list.push(crate::graphics::draw::Primitive::Polygon(
                    (0..6)
                        .map(|index| {
                            let angle = index as f32 * 60.0 * crate::arc::math::Mathf::DEG_RAD;
                            [
                                cx + crate::arc::math::Mathf::cos(angle) * radius,
                                cy + crate::arc::math::Mathf::sin(angle) * radius,
                            ]
                        })
                        .collect(),
                ));
                Drawf::shadow(list, cx, cy, 80.0 * self.scale * 1.13, 1.0);
                self.health.draw(
                    list,
                    Bounds::new(4.0 * self.scale, y, 40.0 * self.scale, 80.0 * self.scale),
                    player.health_fraction,
                    true,
                    self.delta,
                    1.0,
                );
                if let Some(shield) = player.shield_fraction {
                    self.shields.draw_back = !player.has_payloads;
                    self.shields.draw(
                        list,
                        Bounds::new(4.0 * self.scale, y, 40.0 * self.scale, 80.0 * self.scale),
                        shield,
                        true,
                        self.delta,
                        1.0,
                    );
                }
                self.right.color = player.right_color;
                self.right.draw(
                    list,
                    Bounds::new(84.0 * self.scale, y, 40.0 * self.scale, 80.0 * self.scale),
                    player.right_fraction,
                    player.flash_right,
                    self.delta,
                    1.0,
                );
                list.color = WHITE;
                // TextureRegionDrawable.setRegion scales both preferred dimensions
                // before the player Image applies Scaling.bounded.
                let fit = (54.0 * self.scale / player.icon.width)
                    .min(80.0 * self.scale / player.icon.height)
                    .min(self.scale);
                list.sprite(
                    &player.icon.name,
                    cx,
                    cy,
                    player.icon.width * fit,
                    player.icon.height * fit,
                    0.0,
                );
            }
            list.color = WHITE;
            list.text_wrapped(
                status,
                [label_x, cy],
                label_width,
                self.scale,
                align::LEFT,
                FontKind::Default,
            );
        } else if !self.mobile {
            list.nine_patch("button-edge-4", self.editor_team_panel().rect(), self.scale);
            let style = styles.get("clearNoneTogglei");
            for (index, team) in Team::base_teams().iter().enumerate() {
                let bounds = self.editor_team_bounds(index);
                let over = bounds.contains(self.pointer[0], self.pointer[1]);
                let state = if over && self.pressed_team == Some(team.id) { "down" }
                    else if player.is_some_and(|player| player.team == team.id) { "checked" }
                    else if over { "over" } else { "up" };
                style.drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
                list.color = team.color;
                let pad = 6.0 * self.scale;
                list.rect(bounds.x + pad, bounds.y + pad, 33.0 * self.scale, 33.0 * self.scale);
            }
            list.color = WHITE;
        }
        if logic.state.is_paused()
            && !self.waiting_for_players
            && !(self.mobile && self.height > self.width)
        {
            list.color = Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.6,
            };
            list.rect(
                329.0 * self.scale,
                self.height - 36.0 * self.scale,
                self.width - 329.0 * self.scale,
                36.0 * self.scale,
            );
            list.color = WHITE;
            list.text(
                bundle.resolve(if logic.state.game_over && logic.state.is_campaign() {
                    "@sector.curlost"
                } else {
                    "@paused"
                }),
                [self.width / 2.0, self.height - 18.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        if !self.mobile && self.waiting_for_players && logic.state.is_paused() {
            let text = bundle.resolve("@waiting.players");
            let pad = 18.0 * self.scale;
            let width = metrics.width(text, FontKind::Outline, self.scale) + 2.0 * pad;
            let height = metrics.line_height(FontKind::Outline, self.scale) + 2.0 * pad;
            // Arc Table rounds the top offset before converting to bottom-left coordinates.
            let bounds = Bounds::new(
                ((self.width - width) / 2.0).round(),
                self.height - ((self.height - height) / 2.0).round() - height.round(),
                width.round(),
                height.round(),
            );
            styles.drawables["black6"].draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                text,
                [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        self.core_info.draw(list, logic, bundle, metrics, icons, self.delta, bar_top_width);
        list.reset();
    }
}
