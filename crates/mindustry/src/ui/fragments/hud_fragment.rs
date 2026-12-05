// Source: core/src/mindustry/ui/fragments/HudFragment.java
//! Wave status, skip-wave controls, pause banner, status text, and the original player side bars.
//! Placement, minimap, mobile toolbar, and campaign notification actors are separate pending parts.
use crate::{
    arc::graphics::Color,
    core::Logic,
    graphics::{
        Drawf, Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    ui::{
        Bundle, UiAction, UiInput,
        core_items_display::CoreItemsDisplay,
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
    pub core_items: CoreItemsDisplay,
    hud_text: String,
    show_hud_text: bool,
    hud_alpha: f32,
    width: f32,
    height: f32,
    scale: f32,
    delta: f32,
    pointer: [f32; 2],
    pressed: bool,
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
            core_items: CoreItemsDisplay::default(),
            hud_text: String::new(),
            show_hud_text: false,
            hud_alpha: 0.0,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            delta: 1.0,
            pointer: [0.0, 0.0],
            pressed: false,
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
    pub fn toggle_menus(&mut self) {
        self.shown = !self.shown;
    }
    pub fn set_hud_text(&mut self, text: impl Into<String>) {
        self.show_hud_text = true;
        self.hud_text = text.into();
    }
    pub fn toggle_hud_text(&mut self, shown: bool) {
        self.show_hud_text = shown;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub fn update(&mut self, delta_seconds: f32) {
        self.delta = delta_seconds * 60.0;
        let target = if self.show_hud_text { 1.0 } else { 0.0 };
        self.hud_alpha += (target - self.hud_alpha) * (0.2 * self.delta).clamp(0.0, 1.0);
    }
    pub fn can_skip_wave(&self, logic: &Logic) -> bool {
        logic.state.rules.waves
            && logic.state.rules.wave_sending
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
        if let Some(mission) = &state.rules.mission {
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
        let activation = state.rules.unit_activation_delay(logic.player_team);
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
        if !state.rules.waves && state.rules.attack_mode {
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
        if !state.rules.waves && state.is_campaign() {
            result.push_str("[lightgray]");
            result.push_str(bundle.get("sector.curcapture").unwrap());
        }
        if !state.rules.waves {
            return result;
        }
        if state.rules.win_wave > 1 && state.rules.win_wave >= state.wave {
            result.push_str(&bundle.format(
                "wave.cap",
                &[&state.wave.to_string(), &state.rules.win_wave.to_string()],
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
        if state.rules.wave_timer {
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
    fn skip_bounds(&self) -> Bounds {
        Bounds::new(
            289.0 * self.scale,
            self.height - (if self.mobile { 149.0 } else { 80.0 }) * self.scale,
            40.0 * self.scale,
            80.0 * self.scale,
        )
    }
    /// makeStatusTable is touchable even without an enabled skip action; both
    /// the original wave pane and its button prevent clicks reaching the world.
    pub fn has_mouse(&self, point: [f32; 2], logic: &Logic) -> bool {
        if !self.shown() || logic.state.is_editor() || logic.state.is_menu() {
            return false;
        }
        let skip = self.skip_bounds();
        Bounds::new(0.0, skip.y, skip.x + skip.width, skip.height).contains(point[0], point[1])
    }
    /// The skip Button's ClickListener accepts left down even while disabled.
    /// The wave-status background is touchable but has no active click listener.
    pub fn consumes_pointer_down(&self, point: [f32; 2], logic: &Logic) -> bool {
        self.shown() && !logic.state.is_editor() && !logic.state.is_menu()
            && self.skip_bounds().contains(point[0], point[1])
    }
    pub fn input(&mut self, event: &UiInput, logic: &Logic) -> Vec<UiAction> {
        if !self.shown() || logic.state.is_editor() || logic.state.is_menu() {
            return Vec::new();
        }
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [*x, *y],
            UiInput::PointerDown => {
                self.pressed = self.skip_bounds().contains(self.pointer[0], self.pointer[1])
            }
            UiInput::PointerUp => {
                let pressed = std::mem::take(&mut self.pressed);
                if pressed
                    && self.can_skip_wave(logic)
                    && self
                        .skip_bounds()
                        .contains(self.pointer[0], self.pointer[1])
                {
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
        objective_texts: &[String],
        player: Option<&HudPlayerDisplay<'_>>,
    ) {
        if !self.shown() || logic.state.is_menu() {
            return;
        }
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        if !logic.state.is_editor() {
            let skip = self.skip_bounds();
            let y = skip.y;
            list.nine_patch(
                "wavepane",
                [0.0, y, 289.0 * self.scale, 80.0 * self.scale],
                self.scale,
            );
            if let Some(player) = player {
                let cx = 60.0 * self.scale;
                let cy = y + 40.0 * self.scale;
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
                    Bounds::new(0.0, y, 40.0 * self.scale, 80.0 * self.scale),
                    player.health_fraction,
                    true,
                    self.delta,
                    1.0,
                );
                if let Some(shield) = player.shield_fraction {
                    self.shields.draw_back = !player.has_payloads;
                    self.shields.draw(
                        list,
                        Bounds::new(0.0, y, 40.0 * self.scale, 80.0 * self.scale),
                        shield,
                        true,
                        self.delta,
                        1.0,
                    );
                }
                self.right.color = player.right_color;
                self.right.draw(
                    list,
                    Bounds::new(80.0 * self.scale, y, 40.0 * self.scale, 80.0 * self.scale),
                    player.right_fraction,
                    player.flash_right,
                    self.delta,
                    1.0,
                );
                list.color = WHITE;
                let fit = (54.0 * self.scale / player.icon.width)
                    .min(80.0 * self.scale / player.icon.height)
                    .min(1.0);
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
                self.status_text(logic, bundle, objective_texts),
                [132.0 * self.scale, y + 72.0 * self.scale],
                if self.can_skip_wave(logic) {
                    149.0 * self.scale
                } else {
                    199.0 * self.scale
                },
                self.scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            let enabled = self.can_skip_wave(logic);
            let region = if !enabled {
                "button-right-disabled"
            } else if self.pressed {
                "button-right-down"
            } else if skip.contains(self.pointer[0], self.pointer[1]) {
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
        if self.hud_alpha >= 0.001 {
            list.color = alpha(WHITE, self.hud_alpha);
            list.text(
                &self.hud_text,
                [self.width / 2.0, self.height - 70.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        list.reset();
    }
}
