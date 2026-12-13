// Source: core/src/mindustry/ui/fragments/HudFragment.java
//! In-game wave, editor, core and spawn-warning actors.
use std::{collections::HashSet, io, time::Instant};
use crate::{
    arc::{
        graphics::Color, math::{Mathf, Mat}, util::Time, settings::{Settings, SettingValue},
        scene::ui::{
            scroll_pane::{DrawableMetrics, ScrollPane},
            text_field::{TextField, TextFieldCommand, TextFieldStyle},
            tooltip::{Tooltip, TooltipTarget},
        },
    },
    content::{Blocks, Planets},
    ctype::ContentRef,
    input::Key,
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
        menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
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
        self.blink = Mathf::lerp_delta(self.blink, 0.0, 0.2, delta);
        self.value = Mathf::lerp_delta(self.value, amount, 0.15, delta);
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
    pub near_spawn: bool,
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
    pointer: [f32; 2],
    skip_focus: bool,
    skip_visual_until: i64,
    near_spawn_alpha: f32,
    pressed_team: Option<crate::TeamId>,
    pub editor_blocks: EditorBlocks,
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
            pointer: [0.0, 0.0],
            skip_focus: false,
            skip_visual_until: 0,
            near_spawn_alpha: 0.0,
            pressed_team: None,
            editor_blocks: EditorBlocks::default(),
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
            return !self.mobile && (self.editor_team_panel().contains(point[0], point[1])
                || self.editor_blocks.has_mouse(point));
        }
        let skip = self.skip_bounds();
        Bounds::new(0.0, skip.y, skip.x + skip.width, skip.height).contains(point[0], point[1])
    }
    /// The skip Button's ClickListener accepts left down even while disabled.
    /// The wave-status background is touchable but has no active click listener.
    pub fn consumes_pointer_down(&self, point: [f32; 2], logic: &Logic) -> bool {
        self.shown() && !logic.state.is_menu()
            && (self.core_info.attack_hit(point) || self.editor_team_at(point, logic).is_some()
                || (logic.state.is_editor() && self.editor_blocks.has_mouse(point))
                || (!logic.state.is_editor() && self.skip_bounds().contains(point[0], point[1])))
    }
    pub fn releases_over_skip(&self) -> bool {
        self.skip_focus && self.skip_bounds().contains(self.pointer[0], self.pointer[1])
    }
    pub fn cancel_skip_touch_focus(&mut self) {
        self.skip_focus = false;
        self.pressed_team = None;
        self.editor_blocks.cancel_touch();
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
        // SideBar and Bar both use the client-clamped Time.delta in Mathf.lerpDelta.
        let delta = logic.time.delta;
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
                    delta,
                    1.0,
                );
                if let Some(shield) = player.shield_fraction {
                    self.shields.draw_back = !player.has_payloads;
                    self.shields.draw(
                        list,
                        Bounds::new(4.0 * self.scale, y, 40.0 * self.scale, 80.0 * self.scale),
                        shield,
                        true,
                        delta,
                        1.0,
                    );
                }
                self.right.color = player.right_color;
                self.right.draw(
                    list,
                    Bounds::new(84.0 * self.scale, y, 40.0 * self.scale, 80.0 * self.scale),
                    player.right_fraction,
                    player.flash_right,
                    delta,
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
            let mut panel = self.editor_team_panel();
            if self.editor_blocks.open {
                panel.height += panel.y - self.editor_blocks.panel_bottom;
                panel.y = self.editor_blocks.panel_bottom;
            }
            list.nine_patch("button-edge-4", panel.rect(), self.scale);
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
            self.editor_blocks.draw(list, logic, bundle, styles, metrics, self.pointer);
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
        if self.waiting_for_players && logic.state.is_paused() {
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
        self.core_info.draw(list, logic, bundle, metrics, icons, delta, bar_top_width);
        list.reset();
    }

    // "nearpoint" is a sibling of the HUD's visibility-controlled children.
    pub(in crate::ui) fn draw_spawn_warning(
        &mut self, list: &mut DrawList, logic: &Logic, bundle: &Bundle,
        styles: &crate::ui::Styles, metrics: &impl TextMetrics, near: bool,
    ) {
        if logic.state.is_menu() { return; }
        self.near_spawn_alpha = Mathf::lerp_delta(
            self.near_spawn_alpha, if near { 1.0 } else { 0.0 }, 0.1, logic.time.delta,
        );
        if self.near_spawn_alpha < 0.001 { return; }
        let text = bundle.resolve("@nearpoint");
        let pad = 6.0 * self.scale;
        let width = metrics.width(text, FontKind::Default, self.scale) + 2.0 * pad;
        let height = metrics.wrapped_height(text, FontKind::Default, self.scale, f32::MAX) + 2.0 * pad;
        let bounds = Bounds::new(
            ((self.width - width) / 2.0).round(),
            self.height - ((self.height - height) / 2.0).round() - height.round(),
            width.round(), height.round(),
        );
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        styles.drawables["black6"].draw(list, bounds, self.scale, self.near_spawn_alpha);
        let flash = Mathf::absin(logic.time.time, 10.0, 1.0);
        list.color = alpha(lerp_color(WHITE, Color::SCARLET, flash), self.near_spawn_alpha);
        list.text(text, [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0],
            self.scale, 0.0, align::CENTER, FontKind::Default);
        list.reset();
    }
}

// Arc Json serializes an ObjectSet as an object with a "values" array.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Favorites {
    values: HashSet<String>,
}

#[derive(Default)]
pub struct EditorBlocks {
    active: bool,
    open: bool,
    toggle: Bounds,
    toggle_pressed: bool,
    search: TextField,
    filter: String,
    planet: Option<crate::ContentId>,
    favorites: Favorites,
    star: Option<(ContentRef, f32)>,
    entries: Vec<(ContentRef, Tooltip)>,
    selected: Option<ContentRef>,
    pane: Bounds,
    panel_bottom: f32,
    scroll: ScrollPane,
    gesture: Option<(Key, PaneGesture)>,
    pressed: Option<(Key, ContentRef)>,
}

impl HudFragment {
    pub fn update_editor_blocks(
        &mut self, logic: &Logic, selected: Option<&ContentRef>, settings: &Settings,
        styles: &crate::ui::Styles, bundle: &Bundle, metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource, delta: f32,
    ) {
        let toggle = self.editor_team_bounds(Team::base_teams().len());
        let active = self.shown() && !self.mobile && logic.state.is_game() && logic.state.is_editor();
        let blocks = &mut self.editor_blocks;
        blocks.active = active;
        if !active {
            blocks.search.set_focused(false);
            blocks.cancel_touch();
            if logic.state.is_menu() && blocks.planet.take().is_some() {
                blocks.search.clear_text(metrics);
            }
            return;
        }
        blocks.toggle = toggle;
        blocks.open = settings.get_bool("editor-blocks-shown");
        blocks.selected = selected.cloned();
        if !blocks.open { return; }
        let planet = logic.state.rules.borrow().planet;
        if blocks.planet != Some(planet) {
            blocks.planet = Some(planet);
            blocks.favorites = settings.get_json("editor-block-favorites", Favorites::default);
            blocks.filter.clear();
            blocks.rebuild(logic, assets);
        }
        let s = self.scale;
        blocks.search.scale = s;
        blocks.search.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        blocks.search.max_length = 40;
        blocks.search.message_text = Some(bundle.resolve("@players.search").to_owned());
        blocks.search.prepare(metrics);
        let zoom = assets.glyph_min_size(icon_code("zoom").unwrap(), FontKind::Icon);
        let field_height = blocks.search.pref_height();
        let search_x = 21.0 * s + zoom;
        let top = toggle.y + 2.0 * s;
        blocks.search.set_bounds(Bounds::new(search_x, top - field_height,
            324.0 * s - search_x, field_height), metrics);
        let pane_top = top - field_height.max(zoom) + 2.0 * s;
        let content_height = if blocks.entries.is_empty() {
            metrics.line_height(FontKind::Default, s) + 10.0 * s
        } else { blocks.entries.len().div_ceil(6) as f32 * 48.0 * s };
        let height = content_height.min((pane_top - 12.0 * s).max(0.0));
        let knob = assets.region("scroll-knob-vertical-thin");
        blocks.scroll.style.v_knob = Some(DrawableMetrics {
            min_width: knob.width * s, min_height: knob.height * s, ..Default::default()
        });
        let width = 288.0 * s + if content_height > height { knob.width * s } else { 0.0 };
        blocks.pane = Bounds::new(7.0 * s, pane_top - height, width, height);
        blocks.panel_bottom = blocks.pane.y - 12.0 * s;
        blocks.scroll.layout(width, height, [288.0 * s, content_height]);
        blocks.scroll.act(delta);
        blocks.scroll.prepare_draw();
        if let Some((_, age)) = &mut blocks.star {
            *age += delta;
            if *age >= 0.2 { blocks.star = None; }
        }
    }
}

impl EditorBlocks {
    fn rebuild(&mut self, logic: &Logic, assets: &impl MenuAssetSource) {
        use crate::world::{BlockClass, meta::BuildVisibility};
        for (_, tooltip) in self.entries.drain(..) { tooltip.set_attached(false); }
        let mut blocks: Vec<_> = logic.world.blocks.iter().filter(|block| {
            let remove = matches!(block.id(), Blocks::REMOVE_ORE | Blocks::REMOVE_WALL);
            (block.in_editor || matches!(logic.world.blocks.class(&block.reference()),
                BlockClass::RemoveOre | BlockClass::RemoveWall))
                && block.is_on_planet(self.planet, Planets::SUN)
                && !matches!(block.build_visibility, BuildVisibility::DebugOnly)
                && block.ui_icon.as_ref().is_some_and(|icon| assets.is_found(icon))
                && (remove || block.localized_name.to_lowercase().contains(&self.filter))
        }).collect();
        blocks.sort_by_key(|block| {
            let rank = match block.id() { Blocks::REMOVE_ORE => 0, Blocks::REMOVE_WALL => 1, _ => 2 };
            (rank, !self.favorites.values.contains(&block.name), block.synthetic(), block.is_overlay(), block.id())
        });
        self.entries = blocks.into_iter().map(|block| {
            (block.reference(), Tooltip::new(block.localized_name.clone()))
        }).collect();
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.active && self.open && self.search.focused()).then(|| self.search.instance_id())
    }
    pub fn cancel_native_repeat(&mut self, id: u64) { self.search.cancel_native_repeat(id); }
    fn cancel_touch(&mut self) {
        self.toggle_pressed = false;
        self.pressed = None;
        self.gesture = None;
        self.scroll.cancel();
        self.scroll.panning = false;
    }
    pub fn has_scroll_focus(&self, [x, y]: [f32; 2]) -> bool {
        self.active && self.open && self.pane.contains(x, y)
    }
    fn has_mouse(&self, point: [f32; 2]) -> bool {
        self.active && (self.toggle.contains(point[0], point[1]) || self.has_scroll_focus(point)
            || self.open && self.search.bounds.contains(point[0], point[1]))
    }
    fn cell(&self, index: usize) -> Bounds {
        let side = 48.0 * self.search.scale;
        let top = self.pane.y + self.scroll.widget_position()[1] + self.scroll.widget_size[1];
        Bounds::new(self.pane.x + (index % 6) as f32 * side,
            top - (index / 6 + 1) as f32 * side, side, side)
    }
    fn at(&self, [x, y]: [f32; 2]) -> Option<ContentRef> {
        if !pane_bounds(self.pane, self.scroll.widget_area).contains(x, y) { return None; }
        self.entries.iter().enumerate().find(|(i, _)| self.cell(*i).contains(x, y))
            .map(|(_, (block, _))| block.clone())
    }
    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        if !self.active || !self.open { return Vec::new(); }
        let top = self.pane.y + self.pane.height;
        self.entries.iter().enumerate().filter_map(|(i, (_, tooltip))| {
            let mut bounds = self.cell(i);
            let upper = (bounds.y + bounds.height).min(top);
            bounds.y = bounds.y.max(self.pane.y);
            bounds.height = upper - bounds.y;
            (bounds.height > 0.0).then(|| TooltipTarget { tooltip: tooltip.clone(), bounds })
        }).collect()
    }

    pub fn input(
        &mut self, event: &UiInput, point: [f32; 2], logic: &Logic, selected: &mut Option<ContentRef>,
        settings: &mut Settings, metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
        actions: &mut Vec<UiAction>, clicked: &mut bool,
    ) -> io::Result<Option<bool>> {
        let [x, y] = point;
        let toggle = self.toggle.contains(x, y);
        if matches!(event, UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown)
            && !self.search.bounds.contains(x, y) {
            self.search.set_focused(false);
        }
        if matches!(event, UiInput::PointerDown) { self.toggle_pressed = toggle; }
        if matches!(event, UiInput::PointerUp) && std::mem::take(&mut self.toggle_pressed) && toggle {
            self.open = !self.open;
            settings.put("editor-blocks-shown", SettingValue::Bool(self.open));
            *clicked = true;
            return Ok(None);
        }
        if !self.open || !self.active { return Ok(None); }
        if matches!(event, UiInput::PointerDown) {
            self.search.input(&UiInput::PointerMoved { x, y }, metrics);
        }
        let response = self.search.input(event, metrics);
        actions.extend(response.commands.into_iter().filter_map(|command| match command {
            TextFieldCommand::Typed(_) => None,
            TextFieldCommand::TraverseFocus { .. } => Some(UiAction::TextFieldCommand(TextFieldCommand::OnscreenKeyboard(false))),
            command => Some(UiAction::TextFieldCommand(command)),
        }));
        if response.changed {
            self.filter = self.search.text().map_err(io::Error::other)?.trim().split(' ')
                .filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ").to_lowercase();
            self.rebuild(logic, assets);
        }
        let button = match event {
            UiInput::PointerRightDown | UiInput::PointerRightUp => Key::MouseRight,
            UiInput::PointerMiddleDown | UiInput::PointerMiddleUp => Key::MouseMiddle,
            _ => Key::MouseLeft,
        };
        match event {
            UiInput::Scroll { amount } if self.has_scroll_focus(point) => {
                self.scroll.wheel(0.0, *amount);
            }
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown
                if self.has_scroll_focus(point) => {
                if self.scroll.pointer_down(x - self.pane.x, y - self.pane.y, 0, button == Key::MouseLeft) {
                    self.pressed = None;
                } else {
                    self.scroll.gesture_touch_down();
                    self.gesture = Some((button, PaneGesture::new(0, point, 0, Instant::now())));
                    self.pressed = self.at(point).map(|block| (button, block));
                }
            }
            UiInput::PointerMoved { .. } => {
                if !self.scroll.pointer_dragged(x - self.pane.x, y - self.pane.y, 0)
                    && let Some((_, gesture)) = &mut self.gesture
                    && let Some([dx, dy]) = gesture.dragged(point, 0, Instant::now(), self.scroll.half_tap_square_size)
                {
                    self.scroll.panning = true;
                    if self.scroll.pan(dx, dy) { self.pressed = None; }
                }
            }
            UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                if button == Key::MouseLeft { self.scroll.pointer_up(0); }
                if self.gesture.as_ref().is_some_and(|(key, _)| *key == button) {
                    let (_, mut gesture) = self.gesture.take().unwrap();
                    if gesture.up(point, 0, Instant::now(), &mut self.scroll) { self.pressed = None; }
                }
                if let Some((key, block)) = self.pressed.take()
                    && key == button && self.at(point).as_ref() == Some(&block)
                {
                    if key == Key::MouseLeft {
                        *clicked = true;
                        *selected = Some(block);
                    } else if key == Key::MouseRight && !matches!(block.id(), Blocks::REMOVE_ORE | Blocks::REMOVE_WALL) {
                        let name = &logic.world.resolve_block(&block).name;
                        let added = !self.favorites.values.remove(name);
                        if added {
                            self.favorites.values.insert(name.clone());
                            self.star = Some((block.clone(), 0.0));
                        }
                        settings.put_json("editor-block-favorites", &self.favorites)?;
                        self.rebuild(logic, assets);
                        *selected = Some(block);
                        return Ok(Some(added));
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, list: &mut DrawList, logic: &Logic, bundle: &Bundle,
        styles: &crate::ui::Styles, metrics: &impl TextMetrics, [x, y]: [f32; 2]) {
        let over = self.toggle.contains(x, y);
        let color = if over && self.toggle_pressed { "imageDownColor" }
            else if over { "imageOverColor" } else { "imageUpColor" };
        list.color = styles.get("emptyi").color(color).unwrap();
        crate::ui::icon_draw::centered(list, icon_code(if self.open { "upOpen" } else { "downOpen" }).unwrap(),
            [self.toggle.x + self.toggle.width / 2.0, self.toggle.y + self.toggle.height / 2.0]);
        list.color = WHITE;
        if !self.open { return; }
        let s = self.search.scale;
        let field = self.search.bounds;
        crate::ui::icon_draw::centered(list, icon_code("zoom").unwrap(),
            [(field.x + 5.0 * s) / 2.0, field.y + field.height / 2.0]);
        self.search.draw(list, metrics, 1.0);
        let clip = pane_bounds(self.pane, self.scroll.widget_area);
        list.push_clip(clip.rect());
        let over = self.at([x, y]);
        if self.entries.is_empty() {
            list.color = WHITE;
            list.text(bundle.resolve("@none.found"), [clip.x + 54.0 * s, clip.y + (clip.height - 10.0 * s) / 2.0],
                s, 0.0, align::LEFT, FontKind::Default);
        }
        for (i, (block, _)) in self.entries.iter().enumerate() {
            let cell = self.cell(i);
            if cell.y + cell.height <= clip.y || cell.y >= clip.y + clip.height { continue; }
            let hover = over.as_ref() == Some(block);
            let state = if hover && self.pressed.as_ref().is_some_and(|(key, b)| *key == Key::MouseLeft && b == block) { "down" }
                else if self.selected.as_ref() == Some(block) { "checked" }
                else if hover { "over" } else { "up" };
            styles.get("clearNoneTogglei").drawable(state).unwrap().draw(list, cell, s, 1.0);
            let content = logic.world.resolve_block(block);
            let icon = content.ui_icon.as_ref().unwrap();
            let factor = 32.0 * s / icon.width.max(icon.height);
            list.color = WHITE;
            list.sprite(&icon.name, cell.x + 24.0 * s, cell.y + 24.0 * s,
                icon.width * factor, icon.height * factor, 0.0);
            if self.favorites.values.contains(&content.name) {
                let progress = self.star.as_ref().filter(|(b, _)| b == block).map_or(1.0, |(_, age)| age / 0.2);
                let mut transform = Mat::new();
                transform.translate(cell.x + 35.0 * s, cell.y + 35.0 * s).scale(0.7 * progress, 0.7 * progress);
                list.push_transform(transform);
                list.color = alpha(Color::GOLD, progress);
                crate::ui::icon_draw::centered(list, icon_code("star").unwrap(), [0.0, 0.0]);
                list.pop_transform();
            }
        }
        list.pop_clip();
        if self.scroll.scroll[1] {
            styles.get("smallPane").drawable("vScrollKnob").unwrap().draw(list,
                pane_bounds(self.pane, self.scroll.v_knob_bounds), s, 1.0);
        }
    }
}
