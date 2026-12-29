// Source: core/src/mindustry/ui/dialogs/GameOverDialog.java
// Source: core/src/mindustry/core/UI.java (ui.restart)
// Source: Arc/arc-core/src/arc/scene/actions/SequenceAction.java
// Source: Arc/extensions/flabel/src/arc/flabel/FLabel.java
use super::{network_widgets::DialogFrame, settings_menu_dialog::SettingsScroll as ScrollPane};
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
        menu_builder::MenuAssetSource,
    },
};

/// The source builds its labels, values and button listeners once, at shown().
pub struct RestartView<'a> {
    pub state: &'a mut GameState,
    pub saves: &'a Saves,
    pub planets: &'a Planets,
    pub presets: &'a SectorPresets,
    pub network_client: bool,
    pub high_score: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestartCommand {
    Won,
    Lost,
    ContinueCampaign(SectorId),
    Disconnect,
    Menu,
}

#[derive(Default)]
struct LabelTime {
    elapsed: f32,
    started: bool,
}

impl LabelTime {
    fn act(&mut self, delta: f32) {
        self.elapsed += delta;
        // FLabel starts at rawCharIndex -2. Its first progression resets the
        // cooldown and stops, even when the frame had more time available.
        if !self.started && self.elapsed > 0.035 {
            self.elapsed = 0.0;
            self.started = true;
        }
    }
}

enum StatPhase {
    Start,
    Delay,
    Reveal,
    Count,
}

struct StatLabel {
    label: String,
    value: i32,
    delay: f32,
    phase: StatPhase,
    time: f32,
    progress: f32,
    typing: LabelTime,
}

impl StatLabel {
    fn new(label: &str, value: i32, delay: f32) -> Self {
        Self {
            label: label.to_owned(),
            value,
            delay,
            phase: StatPhase::Start,
            time: 0.0,
            progress: 0.0,
            typing: LabelTime::default(),
        }
    }

    fn act(&mut self, delta: f32, ticks: f32) {
        // Each SequenceAction advances at most one action per Scene.act.
        // The child value label uses Time.delta, not the Scene's raw seconds.
        match self.phase {
            StatPhase::Start => self.phase = StatPhase::Delay,
            StatPhase::Delay => {
                self.time += delta;
                if self.time >= self.delay {
                    self.time = 0.0;
                    self.phase = StatPhase::Reveal;
                }
            }
            StatPhase::Reveal => {
                self.time += delta;
                if self.time >= 0.3 {
                    self.phase = StatPhase::Count;
                }
            }
            StatPhase::Count => {
                self.progress = (self.progress + ticks / 60.0).min(1.0);
                self.typing.act(delta);
            }
        }
    }

    fn draw(&self, list: &mut DrawList, bounds: Bounds, scale: f32) {
        let tween = match self.phase {
            StatPhase::Start | StatPhase::Delay => return,
            StatPhase::Reveal => Interp::POW3_OUT.apply(self.time / 0.3),
            StatPhase::Count => 1.0,
        };
        let mut transform = Mat::new();
        transform
            .translate(bounds.x, bounds.y)
            .scale(tween, 1.0)
            .translate(-bounds.x, -bounds.y);
        list.push_transform(transform);
        list.push_clip(bounds.rect());
        list.color = lerp_color(Pal::ACCENT, Pal::DARKEST_GRAY, tween);
        list.rect(bounds.x, bounds.y, bounds.width, bounds.height);
        if self.progress > 0.0 {
            let fraction = if self.value < 10 {
                self.progress
            } else {
                Interp::SLOW_FAST.apply(self.progress)
            };
            list.color = WHITE;
            list.text_wrapped(
                typed_label(&self.label, self.typing.elapsed),
                [bounds.x + 7.0 * scale, bounds.y + bounds.height / 2.0],
                (bounds.width - 14.0 * scale) / 2.0,
                scale,
                align::LEFT | align::CENTER,
                FontKind::Outline,
            );
            list.text(
                ((self.value as f32 * fraction) as i32).to_string(),
                [bounds.x + bounds.width - 7.0 * scale, bounds.y + bounds.height / 2.0],
                scale,
                0.0,
                align::RIGHT | align::CENTER,
                FontKind::Outline,
            );
        }
        list.pop_clip();
        list.pop_transform();
    }
}

#[derive(Default)]
pub struct RestartDialog {
    pub shown: bool,
    pub winner: Option<TeamId>,
    frame: DialogFrame,
    padding: [f32; 4],
    hud_before_show: Option<bool>,
    title: String,
    high_score: bool,
    sector: Option<SectorId>,
    waiting: bool,
    rows: Vec<StatLabel>,
    playtime: Option<(String, String)>,
    playtime_clock: LabelTime,
    scroll: ScrollPane,
}

impl RestartDialog {
    pub const SHOULD_PAUSE: bool = false;

    pub fn show(
        &mut self,
        winner: TeamId,
        player_team: TeamId,
        view: RestartView<'_>,
        bundle: &Bundle,
        hud_shown: &mut bool,
    ) -> RestartCommand {
        self.winner = Some(winner);
        view.state.after_game_over = true;
        self.hud_before_show = Some(*hud_shown);
        *hud_shown = false;
        self.scroll = ScrollPane::default();
        self.frame.pressed = None;
        self.shown = true;
        self.sector = view.state.rules.sector;
        self.high_score = view.high_score;
        self.waiting = view.state.is_campaign() && view.network_client;
        self.title = if view.state.rules.pvp {
            let winner = Team::get(i32::from(winner));
            bundle.format("gameover.pvp", &[&winner.colored_name(winner.localized(bundle))])
        } else if let Some(key) = self.sector {
            let planet = &view.planets.all[key.planet as usize];
            let sector = &planet.sectors[key.id as usize];
            let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
            bundle.format("sector.lost", &[&sector.name(planet, preset)])
        } else {
            bundle.resolve("@gameover").to_owned()
        };
        let stats = &view.state.stats;
        self.rows.clear();
        let mut add = |key, value, delay| {
            self.rows.push(StatLabel::new(bundle.resolve(key), value, delay));
        };
        if view.state.rules.waves {
            add("@stats.wave", stats.waves_lasted, 0.0);
        }
        add("@stats.unitsCreated", stats.units_created, 0.05);
        add("@stats.enemiesDestroyed", stats.enemy_units_destroyed, 0.1);
        add("@stats.built", stats.buildings_built, 0.15);
        add("@stats.destroyed", stats.buildings_destroyed, 0.2);
        add("@stats.deconstructed", stats.buildings_deconstructed, 0.25);
        self.playtime_clock = LabelTime::default();
        self.playtime = view.saves.get_current().map(|slot| {
            (
                bundle.resolve("@stats.playtime").to_owned(),
                slot.play_time(Some(slot.id), view.saves.get_total_playtime()),
            )
        });
        if winner == player_team {
            RestartCommand::Won
        } else {
            RestartCommand::Lost
        }
    }

    pub fn hide(&mut self, hud_shown: &mut bool) {
        self.shown = false;
        self.frame.pressed = None;
        self.scroll.release();
        if let Some(shown) = self.hud_before_show.take() {
            *hud_shown = shown;
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scroll.release();
    }

    pub fn prepare(&mut self, assets: &impl MenuAssetSource) {
        self.padding = assets.drawable_padding("window-empty");
    }

    pub fn update(&mut self, seconds: f32, ticks: f32) {
        if self.shown {
            self.scroll.act(seconds);
            for row in &mut self.rows {
                row.act(seconds, ticks);
            }
            if self.playtime.is_some() {
                self.playtime_clock.act(seconds);
            }
        }
    }

    fn body(&self) -> Bounds {
        let [left, right, top, bottom] = self.padding.map(|p| p * self.frame.scale);
        Bounds::new(left, bottom, self.frame.width - left - right, self.frame.height - top - bottom)
    }

    fn panel(&self, metrics: &impl TextMetrics) -> Bounds {
        // Dialog gives cont and buttons 3px cell padding. The button itself
        // has another 3px and its table a 10px margin, occupying 92px in all.
        let s = self.frame.scale;
        let body = self.body();
        let waiting = if self.waiting {
            metrics.line_height(FontKind::Default, s) + 23.0 * s
        } else {
            0.0
        };
        let w = (body.width - 12.0 * s).clamp(370.0 * s, 600.0 * s);
        let available = body.height - 104.0 * s - waiting;
        let h = available.min(550.0 * s);
        Bounds::new(
            body.x + (body.width - w) / 2.0,
            body.y + 98.0 * s + waiting + (available - h) / 2.0,
            w,
            h,
        )
    }

    fn pane(&self, metrics: &impl TextMetrics) -> Bounds {
        let panel = self.panel(metrics);
        let s = self.frame.scale;
        let row = metrics.line_height(FontKind::Default, s) + 12.0 * s;
        let header = if self.high_score { row * 2.0 } else { row };
        Bounds::new(
            panel.x + 12.0 * s,
            panel.y + 12.0 * s,
            panel.width - 24.0 * s,
            panel.height - header - 24.0 * s,
        )
    }

    fn content_height(&self, metrics: &impl TextMetrics) -> f32 {
        let s = self.frame.scale;
        let playtime_height = if self.playtime.is_some() {
            metrics.line_height(FontKind::Default, s) + 10.0 * s
        } else {
            0.0
        };
        self.rows.len() as f32 * 60.0 * s + playtime_height + 26.0 * s
    }

    fn button(&self) -> Bounds {
        let s = self.frame.scale;
        let body = self.body();
        let width = if self.sector.is_some() { 170.0 } else { 140.0 } * s;
        Bounds::new(
            body.x + (body.width - width) / 2.0,
            body.y + 16.0 * s,
            width,
            60.0 * s,
        )
    }

    pub fn input(&mut self, event: UiInput, metrics: &impl TextMetrics) -> Vec<RestartCommand> {
        let pane = self.pane(metrics);
        let content = self.content_height(metrics);
        match event {
            UiInput::PointerMoved { x, y } => {
                self.scroll.drag(self.frame.pointer, [x, y], pane, content, self.frame.scale);
                self.frame.pointer = [x, y];
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits([(0, self.button(), true)]);
                self.scroll.press(self.frame.pointer, pane, content, self.frame.scale);
            }
            UiInput::PointerUp => {
                self.scroll.release();
                if self.frame.pressed.take() == Some(0)
                    && self.frame.hits([(0, self.button(), true)]) == Some(0)
                {
                    return vec![match self.sector {
                        Some(_) if self.waiting => RestartCommand::Disconnect,
                        Some(sector) => RestartCommand::ContinueCampaign(sector),
                        None => RestartCommand::Menu,
                    }];
                }
            }
            UiInput::Scroll { amount } => self.scroll.wheel(amount, pane, content),
            // Only the difficulty guide installs Escape/Back listeners.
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
        let screen = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        let style = styles.get("defaultDialog");
        style.drawable("stageBackground").unwrap().draw(list, screen, s, 1.0);
        style.drawable("background").unwrap().draw(list, screen, s, 1.0);
        let panel = self.panel(metrics);
        let center = panel.x + panel.width / 2.0;
        let title_y = panel.y + panel.height - 6.0 * s;
        list.color = WHITE;
        list.text(&self.title, [center, title_y], s, 0.0, align::TOP | align::CENTER, FontKind::Default);
        if self.high_score {
            list.text(
                bundle.resolve("@highscore"),
                [center, title_y - metrics.line_height(FontKind::Default, s) - 12.0 * s],
                s,
                0.0,
                align::TOP | align::CENTER,
                FontKind::Default,
            );
        }
        let pane = self.pane(metrics);
        let content = self.content_height(metrics);
        let width = ScrollPane::content_width(pane, content, s);
        list.push_clip([pane.x, pane.y, width, pane.height]);
        list.color = rgba(0x0000004d);
        list.rect(pane.x, pane.y, width, pane.height);
        let scroll = self.scroll.offset(pane, content);
        let mut y = pane.y + pane.height + scroll - 18.0 * s;
        for row in &self.rows {
            let bounds = Bounds::new(pane.x + 18.0 * s, y - 50.0 * s, width - 36.0 * s, 50.0 * s);
            row.draw(list, bounds, s);
            y -= 60.0 * s;
        }
        if let Some((label, time)) = &self.playtime {
            let line_height = metrics.line_height(FontKind::Default, s);
            let y = pane.y + scroll - (content - pane.height).max(0.0) + 18.0 * s + line_height / 2.0;
            list.color = WHITE;
            list.text(
                typed_label(label, self.playtime_clock.elapsed),
                [pane.x + 18.0 * s, y],
                s,
                0.0,
                align::LEFT | align::CENTER,
                FontKind::Default,
            );
            list.color = Pal::ACCENT;
            list.text(
                typed_label(time, self.playtime_clock.elapsed),
                [pane.x + width - 18.0 * s, y],
                s,
                0.0,
                align::RIGHT | align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.scroll.draw(list, styles, pane, content, s);
        if self.waiting {
            list.color = WHITE;
            list.text(
                bundle.resolve("@gameover.waiting"),
                [center, self.body().y + 98.0 * s],
                s,
                0.0,
                align::BOTTOM | align::CENTER,
                FontKind::Default,
            );
        }
        let text = match self.sector {
            Some(_) if self.waiting => "@gameover.disconnect",
            Some(_) => "@continue",
            None => "@menu",
        };
        self.frame.button(list, bundle, styles, 0, self.button(), text, true);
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
    let mut remaining = elapsed_seconds - 0.035;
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
