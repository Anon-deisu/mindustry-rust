// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/GameOverDialog.java
// Source: reference/Mindustry/core/src/mindustry/core/UI.java (ui.restart)
use super::network_widgets::DialogFrame;
use crate::{
    ContentId, TeamId,
    arc::math::{Interp, Mat, interp::Interpolation},
    content::{Planets, SectorPresets},
    game::{GameState, Saves, Team},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::SectorId,
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, lerp_color, rgba},
        fonts::icon_code,
    },
};

/// The live application-owned state used by the source game-over screen.
pub struct RestartView<'a> {
    pub state: &'a GameState,
    pub saves: &'a Saves,
    pub planets: &'a Planets,
    pub presets: &'a SectorPresets,
    pub network_client: bool,
    pub high_score: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestartCommand {
    /// Fire the source WinEvent, after showing the dialog.
    Won,
    /// Fire the source LoseEvent, after showing the dialog.
    Lost,
    /// Show the planet dialog; the owner performs the source difficulty-guide check/10-tick task.
    ContinueCampaign(SectorId),
    /// Source ordering: logic.reset(), net.reset(), hide(), state.set(menu).
    Disconnect,
    /// Source ordering: hide(), paused.checkPlaytest(), otherwise logic.reset().
    Menu,
}

#[derive(Default)]
pub struct RestartDialog {
    pub shown: bool,
    pub winner: Option<TeamId>,
    frame: DialogFrame,
    hud_before_show: Option<bool>,
    elapsed_seconds: f32,
    scroll_y: f32,
    scrollbar_drag: Option<f32>,
    pan_pointer: Option<f32>,
}

impl RestartDialog {
    pub const SHOULD_PAUSE: bool = false;

    /// Called by the real UI time queue after Logic.gameOver's 180-tick delay.
    pub fn show(
        &mut self,
        winner: TeamId,
        state: &mut GameState,
        player_team: TeamId,
        hud_shown: &mut bool,
    ) -> RestartCommand {
        self.winner = Some(winner);
        state.after_game_over = true;
        self.hud_before_show = Some(*hud_shown);
        *hud_shown = false;
        self.elapsed_seconds = 0.0;
        self.scroll_y = 0.0;
        self.scrollbar_drag = None;
        self.pan_pointer = None;
        self.frame.pressed = None;
        self.shown = true;
        if winner == player_team {
            RestartCommand::Won
        } else {
            RestartCommand::Lost
        }
    }

    /// The owning Ui invokes this after a hide action and on ResetEvent.
    pub fn restore_hud(&mut self, hud_shown: &mut bool) {
        if let Some(shown) = self.hud_before_show.take() {
            *hud_shown = shown;
        }
    }

    pub fn hide(&mut self, hud_shown: &mut bool) {
        self.shown = false;
        self.frame.pressed = None;
        self.scrollbar_drag = None;
        self.pan_pointer = None;
        self.restore_hud(hud_shown);
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scrollbar_drag = None;
        self.pan_pointer = None;
    }

    /// Arc Scene animation time continues during game over and while game logic is paused.
    pub fn update(&mut self, delta_seconds: f32) {
        self.elapsed_seconds += delta_seconds;
    }

    fn title(&self, view: &RestartView<'_>, bundle: &Bundle) -> String {
        if view.state.rules.pvp && self.winner.is_some() {
            let winner = Team::get(i32::from(self.winner.unwrap()));
            bundle.format(
                "gameover.pvp",
                &[&winner.colored_name(winner.localized(bundle))],
            )
        } else if let Some(key) = view.state.rules.sector {
            let planet = &view.planets.all[key.planet as usize];
            let sector = &planet.sectors[key.id as usize];
            let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
            bundle.format("sector.lost", &[&sector.name(planet, preset)])
        } else {
            bundle.resolve("@gameover").to_owned()
        }
    }

    fn stats(&self, state: &GameState) -> Vec<(&'static str, i32, f32)> {
        let mut rows = Vec::with_capacity(6);
        if state.rules.waves {
            rows.push(("@stats.wave", state.stats.waves_lasted, 0.0));
        }
        rows.extend([
            ("@stats.unitsCreated", state.stats.units_created, 0.05),
            (
                "@stats.enemiesDestroyed",
                state.stats.enemy_units_destroyed,
                0.1,
            ),
            ("@stats.built", state.stats.buildings_built, 0.15),
            ("@stats.destroyed", state.stats.buildings_destroyed, 0.2),
            (
                "@stats.deconstructed",
                state.stats.buildings_deconstructed,
                0.25,
            ),
        ]);
        rows
    }

    fn panel(&self) -> Bounds {
        let mut panel = self.frame.center(600.0, 550.0);
        panel.y += 30.0 * self.frame.scale;
        panel
    }

    fn pane(&self, view: &RestartView<'_>, bundle: &Bundle, metrics: &impl TextMetrics) -> Bounds {
        let panel = self.panel();
        let s = self.frame.scale;
        let title_height = metrics.wrapped_height(
            &self.title(view, bundle),
            FontKind::Default,
            s,
            panel.width - 12.0 * s,
        ) + 12.0 * s;
        let score_height = if view.high_score {
            metrics.line_height(FontKind::Default, s) + 12.0 * s
        } else {
            0.0
        };
        let waiting_height = if view.state.is_campaign() && view.network_client {
            metrics.line_height(FontKind::Default, s) + 20.0 * s
        } else {
            0.0
        };
        Bounds::new(
            panel.x + 12.0 * s,
            panel.y + 12.0 * s + waiting_height,
            panel.width - 24.0 * s,
            panel.height - title_height - score_height - 24.0 * s - waiting_height,
        )
    }

    fn scroll_max(&self, pane: Bounds, view: &RestartView<'_>, metrics: &impl TextMetrics) -> f32 {
        let s = self.frame.scale;
        let playtime_height = if view.saves.get_current().is_some() {
            metrics.line_height(FontKind::Default, s) + 10.0 * s
        } else {
            0.0
        };
        (self.stats(view.state).len() as f32 * 60.0 * s + playtime_height + 26.0 * s - pane.height)
            .max(0.0)
    }

    fn button(&self, view: &RestartView<'_>) -> Bounds {
        let s = self.frame.scale;
        let width = if view.state.is_campaign() {
            170.0
        } else {
            140.0
        } * s;
        Bounds::new((self.frame.width - width) / 2.0, 10.0 * s, width, 60.0 * s)
    }

    fn scroll_track(&self, pane: Bounds) -> Bounds {
        let width = 12.0 * self.frame.scale;
        Bounds::new(pane.x + pane.width - width, pane.y, width, pane.height)
    }

    fn scroll_knob(&self, pane: Bounds, maximum: f32) -> Bounds {
        let track = self.scroll_track(pane);
        let height = track.height * pane.height / (pane.height + maximum);
        Bounds::new(
            track.x,
            track.y + (1.0 - self.scroll_y.min(maximum) / maximum) * (track.height - height),
            track.width,
            height,
        )
    }

    pub fn input(
        &mut self,
        event: UiInput,
        view: &RestartView<'_>,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Vec<RestartCommand> {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                let pane = self.pane(view, bundle, metrics);
                let maximum = self.scroll_max(pane, view, metrics);
                if let Some(offset) = self.scrollbar_drag {
                    let track = self.scroll_track(pane);
                    let knob = self.scroll_knob(pane, maximum);
                    self.scroll_y = ((track.y + track.height - knob.height - (y - offset))
                        / (track.height - knob.height)
                        * maximum)
                        .clamp(0.0, maximum);
                } else if let Some(previous_y) = self.pan_pointer {
                    self.scroll_y = (self.scroll_y + y - previous_y).clamp(0.0, maximum);
                    self.pan_pointer = Some(y);
                }
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits([(0, self.button(view), true)]);
                let pane = self.pane(view, bundle, metrics);
                let maximum = self.scroll_max(pane, view, metrics);
                if maximum > 0.0 && pane.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    let track = self.scroll_track(pane);
                    if track.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                        let knob = self.scroll_knob(pane, maximum);
                        if knob.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                            self.scrollbar_drag = Some(self.frame.pointer[1] - knob.y);
                        } else {
                            let direction = if self.frame.pointer[1] < knob.y {
                                1.0
                            } else {
                                -1.0
                            };
                            self.scroll_y =
                                (self.scroll_y + direction * pane.height).clamp(0.0, maximum);
                        }
                    } else {
                        self.pan_pointer = Some(self.frame.pointer[1]);
                    }
                }
            }
            UiInput::PointerUp => {
                self.scrollbar_drag = None;
                self.pan_pointer = None;
                let pressed = self.frame.pressed.take();
                if pressed == Some(0) && self.frame.hits([(0, self.button(view), true)]) == Some(0)
                {
                    let command = match view.state.rules.sector {
                        Some(_) if view.network_client => RestartCommand::Disconnect,
                        Some(sector) => RestartCommand::ContinueCampaign(sector),
                        None => RestartCommand::Menu,
                    };
                    if command != RestartCommand::Disconnect {
                        self.shown = false;
                    }
                    return vec![command];
                }
            }
            UiInput::Scroll { amount } => {
                let pane = self.pane(view, bundle, metrics);
                if pane.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    self.scroll_y = (self.scroll_y + amount * 30.0 * self.frame.scale)
                        .clamp(0.0, self.scroll_max(pane, view, metrics));
                }
            }
            // GameOverDialog does not install BaseDialog's close-on-back listener.
            _ => {}
        }
        Vec::new()
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        view: &RestartView<'_>,
    ) {
        let s = self.frame.scale;
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                s,
                1.0,
            );
        // GameOverDialog removes titleTable: no BaseDialog heading or accent rule.
        let panel = self.panel();
        let title = self.title(view, bundle);
        list.color = WHITE;
        list.text_wrapped(
            &title,
            [self.frame.width / 2.0, panel.y + panel.height - 6.0 * s],
            panel.width - 12.0 * s,
            s,
            align::TOP | align::CENTER,
            FontKind::Default,
        );
        if view.high_score {
            let title_height =
                metrics.wrapped_height(&title, FontKind::Default, s, panel.width - 12.0 * s);
            list.text(
                bundle.resolve("@highscore"),
                [
                    self.frame.width / 2.0,
                    panel.y + panel.height - title_height - 18.0 * s,
                ],
                s,
                0.0,
                align::TOP | align::CENTER,
                FontKind::Default,
            );
        }
        let pane = self.pane(view, bundle, metrics);
        list.push_clip(pane.rect());
        list.color = rgba(0x0000004d); // Styles.black3
        list.rect(pane.x, pane.y, pane.width, pane.height);
        let scroll = self.scroll_y.min(self.scroll_max(pane, view, metrics));
        let rows = self.stats(view.state);
        let mut y = pane.y + pane.height + scroll - 18.0 * s;
        for (key, value, delay) in rows {
            let bounds = Bounds::new(
                pane.x + 18.0 * s,
                y - 50.0 * s,
                pane.width - 36.0 * s,
                50.0 * s,
            );
            let tween =
                Interp::POW3_OUT.apply(((self.elapsed_seconds - delay) / 0.3).clamp(0.0, 1.0));
            if tween > 0.0 {
                let mut transform = Mat::new();
                transform
                    .translate(bounds.x, bounds.y)
                    .scale(tween, 1.0)
                    .translate(-bounds.x, -bounds.y);
                list.push_transform(transform);
                list.push_clip(bounds.rect());
                list.color = lerp_color(Pal::ACCENT, Pal::DARKEST_GRAY, tween);
                list.rect(bounds.x, bounds.y, bounds.width, bounds.height);
                if self.elapsed_seconds >= delay + 0.3 {
                    let progress = (self.elapsed_seconds - delay - 0.3).min(1.0);
                    let value_progress = if value < 10 {
                        progress
                    } else {
                        Interp::SLOW_FAST.apply(progress)
                    };
                    list.color = WHITE;
                    list.text_wrapped(
                        typed_label(bundle.resolve(key), self.elapsed_seconds - delay - 0.3),
                        [bounds.x + 7.0 * s, bounds.y + bounds.height / 2.0],
                        (bounds.width - 14.0 * s) / 2.0,
                        s,
                        align::LEFT | align::CENTER,
                        FontKind::Outline,
                    );
                    list.text(
                        ((value as f32 * value_progress) as i32).to_string(),
                        [
                            bounds.x + bounds.width - 7.0 * s,
                            bounds.y + bounds.height / 2.0,
                        ],
                        s,
                        0.0,
                        align::RIGHT | align::CENTER,
                        FontKind::Outline,
                    );
                }
                list.pop_clip();
                list.pop_transform();
            }
            y -= 60.0 * s;
        }
        if let Some(slot) = view.saves.get_current() {
            let playtime = slot.play_time(Some(slot.id), view.saves.get_total_playtime());
            let line_height = metrics.line_height(FontKind::Default, s);
            let y = y - 5.0 * s - line_height / 2.0;
            list.color = WHITE;
            list.text(
                typed_label(bundle.resolve("@stats.playtime"), self.elapsed_seconds),
                [pane.x + 18.0 * s, y],
                s,
                0.0,
                align::LEFT | align::CENTER,
                FontKind::Default,
            );
            list.color = Pal::ACCENT;
            list.text(
                typed_label(&playtime, self.elapsed_seconds),
                [pane.x + pane.width - 18.0 * s, y],
                s,
                0.0,
                align::RIGHT | align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        let maximum = self.scroll_max(pane, view, metrics);
        if maximum > 0.0 {
            let style = styles.get("defaultPane");
            style
                .drawable("vScroll")
                .unwrap()
                .draw(list, self.scroll_track(pane), s, 1.0);
            style.drawable("vScrollKnob").unwrap().draw(
                list,
                self.scroll_knob(pane, maximum),
                s,
                1.0,
            );
        }
        if view.state.is_campaign() && view.network_client {
            list.color = WHITE;
            list.text(
                bundle.resolve("@gameover.waiting"),
                [self.frame.width / 2.0, panel.y],
                s,
                0.0,
                align::BOTTOM | align::CENTER,
                FontKind::Default,
            );
        }
        let text = match view.state.rules.sector {
            Some(_) if view.network_client => "@gameover.disconnect",
            Some(_) => "@continue",
            None => "@menu",
        };
        self.frame
            .button(list, bundle, styles, 0, self.button(view), text, true);
        list.reset();
    }
}

/// The non-fill-parent BaseDialog created by GameOverDialog's delayed campaign
/// difficulty guide. Its owner evaluates getBoolOnce and schedules show at 10 ticks.
#[derive(Default)]
pub struct DifficultyGuideDialog {
    pub shown: bool,
    pub mobile: bool,
    pub planet: Option<ContentId>,
    frame: DialogFrame,
}

impl DifficultyGuideDialog {
    pub const SHOULD_PAUSE: bool = false;

    pub fn show(&mut self, planet: ContentId) {
        self.planet = Some(planet);
        self.frame.pressed = None;
        self.shown = true;
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }

    fn text_width(&self) -> f32 {
        (if self.mobile { 400.0 } else { 500.0 }) * self.frame.scale
    }

    fn panel(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> Bounds {
        let s = self.frame.scale;
        let width = self.text_width() + 20.0 * s;
        let height = metrics.wrapped_height(
            bundle.resolve("@difficulty.guide"),
            FontKind::Default,
            s,
            self.text_width(),
        ) + 150.0 * s;
        Bounds::new(
            (self.frame.width - width) / 2.0,
            (self.frame.height - height) / 2.0,
            width,
            height,
        )
    }

    fn button(&self, panel: Bounds, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width / 2.0 - 202.0 * s + index as f32 * 204.0 * s,
            panel.y + 8.0 * s,
            200.0 * s,
            60.0 * s,
        )
    }

    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Vec<UiAction> {
        let panel = self.panel(bundle, metrics);
        let buttons = [
            (0, self.button(panel, 0), true),
            (1, self.button(panel, 1), true),
        ];
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = self.frame.hits(buttons),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.frame.hits(buttons).filter(|id| Some(*id) == pressed) {
                    self.hide();
                    if id == 1 {
                        return vec![UiAction::PlanetCommand(
                            super::planet_dialog::PlanetCommand::CampaignRules(
                                self.planet.unwrap(),
                            ),
                        )];
                    }
                }
            }
            UiInput::KeyEscape => self.hide(),
            _ => {}
        }
        Vec::new()
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = self.frame.scale;
        let panel = self.panel(bundle, metrics);
        let style = styles.get("defaultDialog");
        style.drawable("stageBackground").unwrap().draw(
            list,
            Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
            s,
            1.0,
        );
        style
            .drawable("background")
            .unwrap()
            .draw(list, panel, s, 1.0);
        list.color = Pal::ACCENT;
        list.text(
            bundle.resolve("@difficulty.guide.title"),
            [self.frame.width / 2.0, panel.y + panel.height - 26.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            panel.x + 4.0 * s,
            panel.y + panel.height - 50.0 * s,
            panel.width - 8.0 * s,
            3.0 * s,
        );
        list.color = WHITE;
        list.text_wrapped(
            bundle.resolve("@difficulty.guide"),
            [self.frame.width / 2.0, panel.y + panel.height - 64.0 * s],
            self.text_width(),
            s,
            align::TOP | align::CENTER,
            FontKind::Default,
        );
        for (index, (text, icon)) in [("@hide", "cancel"), ("@difficulty.guide.confirm", "book")]
            .into_iter()
            .enumerate()
        {
            let button = self.button(panel, index);
            self.frame
                .button(list, bundle, styles, index, button, "", true);
            let text = bundle.resolve(text);
            let text_width = metrics.width(text, FontKind::Default, s);
            let x = button.x + button.width / 2.0;
            let y = button.y + button.height / 2.0;
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [x - text_width / 2.0 - 2.0 * s, y],
            );
            list.text(
                text,
                [x + 18.0 * s, y],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}

/// FLabel's default 0.035-second glyph cadence and punctuation intervals. The
/// transparent suffix retains the complete GlyphLayout, including word wraps
/// and right alignment, while the visible glyph range advances.
fn typed_label(text: &str, elapsed_seconds: f32) -> String {
    use crate::arc::graphics::Colors;
    let mut remaining = elapsed_seconds - 0.07;
    let mut index = 0;
    let mut hidden = false;
    let mut output = String::with_capacity(text.len() + 16);
    while index < text.len() {
        let tail = &text[index..];
        if tail.starts_with('[') && !tail.starts_with("[[") {
            if let Some(end) = tail.find(']') {
                let tag = &tail[1..end];
                let is_color = tag.is_empty()
                    || Colors::get(tag).is_some()
                    || tag.strip_prefix('#').is_some_and(|hex| {
                        matches!(hex.len(), 1..=6 | 8)
                            && hex.bytes().all(|digit| digit.is_ascii_hexdigit())
                    });
                if is_color {
                    if !hidden {
                        output.push_str(&tail[..=end]);
                    }
                    index += end + 1;
                    continue;
                }
            }
        }
        let character = tail.chars().next().unwrap();
        if remaining <= 0.0 && !hidden {
            output.push_str("[#00000000]");
            hidden = true;
        }
        let length = if tail.starts_with("[[") {
            2
        } else {
            character.len_utf8()
        };
        output.push_str(&tail[..length]);
        index += length;
        remaining -= 0.035
            * match character {
                ' ' => 0.0,
                ':' => 1.5,
                ',' | '.' => 2.5,
                '!' | '?' => 5.0,
                '\n' => 20.0,
                _ => 1.0,
            };
    }
    output
}
