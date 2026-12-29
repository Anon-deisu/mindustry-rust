// Source: core/src/mindustry/ui/fragments/HudFragment.java
//! Wave controls, unit and payload display, pause state and spawn warnings.
mod core_info;
mod editor_blocks;
mod status_info;
pub use editor_blocks::{EditorBlockAction, EditorBlocks};
pub use status_info::HudMemory;

use crate::{
    arc::{graphics::Color, math::Mathf, util::Time},
    core::Logic,
    graphics::{
        Drawf, Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    ui::{
        Bundle, UiAction, UiInput,
        core_items_display::CoreItemsDisplay,
        element::{Bounds, TextMetrics, WHITE, alpha, lerp_color},
        fonts::icon_code,
        format::format_time,
        int_format::IntFormat,
        menu_builder::MenuAssetSource,
    },
    world::blocks::payloads::Payload,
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
    pub player_id: crate::EntityId,
    pub icon: &'a TextureRegion,
    pub health_fraction: f32,
    pub shield_fraction: Option<f32>,
    pub right_fraction: f32,
    pub right_color: Color,
    pub flash_right: bool,
    pub has_payloads: bool,
}

// IntFormat's one-argument overload supplies a converted String. Only the
// two-argument overload supplies Integer values to the locale formatter.
struct HudFormats {
    wave: IntFormat,
    capped: IntFormat,
    enemy: IntFormat,
    enemies: IntFormat,
    enemy_core: IntFormat,
    enemy_cores: IntFormat,
    waiting: IntFormat,
    fps: IntFormat,
    memory: IntFormat,
    memory_native: IntFormat,
    ping: IntFormat,
    tps: IntFormat,
}

impl Default for HudFormats {
    fn default() -> Self {
        Self {
            wave: IntFormat::new("wave"),
            capped: IntFormat::new("wave.cap"),
            enemy: IntFormat::new("wave.enemy"),
            enemies: IntFormat::new("wave.enemies"),
            enemy_core: IntFormat::new("wave.enemycore"),
            enemy_cores: IntFormat::new("wave.enemycores"),
            waiting: IntFormat::with_converter("wave.waiting", |seconds| {
                let minutes = seconds / 60;
                let rest = seconds % 60;
                if minutes > 0 {
                    format!("{minutes}:{rest:02}")
                } else {
                    rest.to_string()
                }
            }),
            fps: IntFormat::new("fps"),
            memory: IntFormat::new("memory"),
            memory_native: IntFormat::new("memory2"),
            ping: IntFormat::new("ping"),
            tps: IntFormat::new("tps"),
        }
    }
}

pub struct HudFragment {
    pub shown: bool,
    pub logic_hide_hud: bool,
    pub mobile: bool,
    margin_left: f32,
    margin_top: f32,
    margin_right: f32,
    margin_bottom: f32,
    pub network_active: bool,
    pub network_server: bool,
    pub player_admin: bool,
    pub waiting_for_players: bool,
    pause_disabled: bool,
    pause_label_alpha: f32,
    pub core_items: CoreItemsDisplay,
    pub editor_blocks: EditorBlocks,
    core_info: core_info::CoreInfo,
    status_info: status_info::StatusInfo,
    formats: HudFormats,
    wave_height: f32,
    hud_text: String,
    show_hud_text: bool,
    hud_alpha: f32,
    near_alpha: f32,
    width: f32,
    height: f32,
    scale: f32,
    delta: f32,
    pointer: [f32; 2],
    pressed: bool,
    visual_pressed_until: i64,
    health: SideBar,
    shields: SideBar,
    right: SideBar,
}
impl Default for HudFragment {
    fn default() -> Self {
        Self {
            shown: true,
            logic_hide_hud: false,
            mobile: false,
            margin_left: 0.0,
            margin_top: 0.0,
            margin_right: 0.0,
            margin_bottom: 0.0,
            network_active: false,
            network_server: false,
            player_admin: false,
            waiting_for_players: false,
            pause_disabled: false,
            pause_label_alpha: 1.0,
            core_items: CoreItemsDisplay::default(),
            editor_blocks: EditorBlocks::default(),
            core_info: core_info::CoreInfo::default(),
            status_info: status_info::StatusInfo::default(),
            formats: HudFormats::default(),
            wave_height: 84.0,
            hud_text: String::new(),
            show_hud_text: false,
            hud_alpha: 0.0,
            near_alpha: 0.0,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            delta: 1.0,
            pointer: [0.0, 0.0],
            pressed: false,
            visual_pressed_until: 0,
            health: SideBar::new(true, true, Pal::HEALTH),
            shields: SideBar::new(true, false, Pal::ACCENT),
            right: SideBar::new(false, true, Pal::HEALTH),
        }
    }
}
impl HudFragment {
    pub fn shown(&self) -> bool {
        self.shown && !self.logic_hide_hud
    }
    pub fn toggle_menus(&mut self) {
        self.shown = !self.shown;
    }
    pub fn show_pause_disabled(&mut self) {
        self.pause_disabled = true;
    }
    pub(crate) fn reset_world(&mut self) {
        self.core_items.reset_used();
        self.core_info.reset();
        self.status_info.reset();
        self.wave_height = 84.0 * self.scale;
        self.editor_blocks.reset_world();
        self.show_hud_text = false;
        self.hud_alpha = 0.0;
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
        self.wave_height = 84.0 * scale;
        self.editor_blocks.color_picker.resize(width, height, scale);
    }
    pub fn set_mobile_platform(&mut self, platform: super::menu_fragment::MenuPlatform) {
        self.mobile = platform.mobile;
        self.margin_left = platform.margin_left;
        self.margin_top = platform.margin_top;
        self.margin_right = platform.margin_right;
        self.margin_bottom = platform.margin_bottom;
        self.core_info.notch = platform.mac_notch_height;
    }
    fn center(&self) -> [f32; 2] {
        [
            (self.width + self.margin_left - self.margin_right) / 2.0,
            (self.height + self.margin_bottom - self.margin_top) / 2.0,
        ]
    }
    pub fn mobile_bar(&self) -> Bounds {
        Bounds::new(
            self.margin_left,
            self.height - self.margin_top - 65.0 * self.scale,
            329.0 * self.scale,
            65.0 * self.scale,
        )
    }
    pub fn update(&mut self, delta_seconds: f32) {
        self.delta = delta_seconds * 60.0;
        if self.pause_disabled {
            self.pause_label_alpha -= self.delta / 60.0;
            if self.pause_label_alpha <= 0.0 {
                self.pause_disabled = false;
            }
        } else {
            self.pause_label_alpha = 1.0;
        }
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
        &mut self,
        logic: &Logic,
        player_team: crate::TeamId,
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
        let activation = state.rules.unit_activation_delay(player_team);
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
                .filter(|team| **team != player_team)
                .map(|team| state.teams.cores(*team).len())
                .sum::<usize>()
                .max(1);
            result.push_str(if count > 1 {
                self.formats.enemy_cores.get(count as i32, bundle)
            } else {
                self.formats.enemy_core.get(count as i32, bundle)
            });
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
            result.push_str(self.formats.capped.get_two(state.wave, state.rules.win_wave, bundle));
        } else {
            result.push_str(self.formats.wave.get(state.wave, bundle));
        }
        result.push('\n');
        if state.enemies > 0 {
            result.push_str(if state.enemies == 1 {
                self.formats.enemy.get(state.enemies, bundle)
            } else {
                self.formats.enemies.get(state.enemies, bundle)
            });
            result.push('\n');
        }
        if state.rules.wave_timer {
            if logic.is_waiting_wave() {
                result.push_str(bundle.get("wave.waveInProgress").unwrap());
            } else {
                result.push_str(self.formats.waiting.get((state.wavetime / 60.0) as i32, bundle));
            }
        } else if state.enemies == 0 {
            result.push_str(bundle.get("waiting").unwrap());
        }
        result
    }
    fn skip_bounds(&self) -> Bounds {
        let top = if self.mobile {
            self.mobile_bar().y - 4.0 * self.scale
        } else {
            self.height - self.margin_top
        };
        Bounds::new(
            self.margin_left + 289.0 * self.scale,
            top - self.wave_height,
            40.0 * self.scale,
            self.wave_height,
        )
    }
    /// makeStatusTable's 120x80 player stack is actionable on mobile even
    /// when the input backend is switched to keyboard and mouse.
    pub fn mobile_player_hit(&self, point: [f32; 2], logic: &Logic) -> bool {
        if !self.mobile || !self.shown() || logic.state.is_editor() || logic.state.is_menu() {
            return false;
        }
        let skip = self.skip_bounds();
        Bounds::new(
            self.margin_left + 4.0 * self.scale,
            skip.y + (skip.height - 76.0 * self.scale) / 2.0,
            120.0 * self.scale,
            80.0 * self.scale,
        ).contains(point[0], point[1])
    }
    fn draw_payloads(&self, list: &mut DrawList, logic: &Logic, unit: &crate::entities::Unit) -> Bounds {
        if unit.payload_used(&logic.world.blocks) <= 0.0 {
            return Bounds::default();
        }
        let size = 16.0 * self.scale;
        let step = size.min(275.0 * self.scale / unit.payloads.len() as f32);
        let y = self.skip_bounds().y - size / 2.0;
        for (index, payload) in unit.payloads.iter().enumerate() {
            let icon = match payload {
                Payload::Unit(carried) => &logic.units.unit_type(carried.unit.type_id).full_icon,
                Payload::Build(carried) => {
                    &logic.world.resolve_block(&carried.build.block).full_icon
                }
            };
            list.sprite(
                &icon.as_ref().unwrap().name,
                self.margin_left + index as f32 * step + size / 2.0,
                y,
                size,
                size,
                0.0,
            );
        }
        Bounds::new(
            self.margin_left,
            y - size / 2.0,
            size + (unit.payloads.len() - 1) as f32 * step,
            size,
        )
    }
    /// makeStatusTable is touchable even without an enabled skip action; both
    /// the original wave pane and its button prevent clicks reaching the world.
    pub fn has_mouse(&self, point: [f32; 2], logic: &Logic) -> bool {
        if !self.shown() || logic.state.is_menu() {
            return false;
        }
        if self.core_info.has_mouse(point) {
            return true;
        }
        if logic.state.is_editor() {
            return self.editor_blocks.has_mouse(point);
        }
        let skip = self.skip_bounds();
        Bounds::new(self.margin_left, skip.y, 329.0 * self.scale, skip.height)
            .contains(point[0], point[1])
            || self.status_info.has_mouse(point)
    }
    /// The skip Button's ClickListener accepts left down even while disabled.
    /// The wave-status background is touchable but has no active click listener.
    pub fn consumes_pointer_down(&self, point: [f32; 2], logic: &Logic) -> bool {
        self.shown()
            && !logic.state.is_menu()
            && (self.core_attack_hit(point)
                || logic.state.is_editor() && self.editor_blocks.has_mouse(point)
                || !logic.state.is_editor()
                    && (self.skip_bounds().contains(point[0], point[1])
                        || self.status_info.status_hit(point)))
    }
    pub fn cancel_pointer(&mut self) {
        self.editor_blocks.cancel_pointer();
        self.pressed = false;
        self.visual_pressed_until = 0;
    }
    pub fn input(&mut self, event: &UiInput, logic: &Logic) -> Vec<UiAction> {
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [*x, *y];
        }
        if !self.shown() || logic.state.is_editor() || logic.state.is_menu() {
            self.pressed = false;
            self.visual_pressed_until = 0;
            return Vec::new();
        }
        match event {
            UiInput::PointerDown => {
                self.pressed = self
                    .skip_bounds()
                    .contains(self.pointer[0], self.pointer[1]);
                if self.pressed {
                    self.visual_pressed_until = Time::millis() + 100;
                }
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
        player: &HudPlayerDisplay<'_>,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
    ) {
        if logic.state.is_menu() {
            self.near_alpha = 0.0;
            return;
        }
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        if self.shown() && !logic.state.is_editor() {
            let local = logic.players.player(player.player_id);
            let enabled = self.can_skip_wave(logic);
            let status = self.status_text(logic, local.team, bundle, objective_texts);
            let text = label_text(bundle, &status);
            // makeStatusTable keeps wavepane's right inset, while the other
            // margins are explicit. The label may extend over a disabled skip.
            let right = atlas.drawable_padding("wavepane")[1];
            let pad = if enabled { 8.0 } else { -42.0 };
            let width = ((289.0 - 136.0 - right - pad) * self.scale).round();
            let text_height = metrics.wrapped_height(text, FontKind::Default, self.scale, width);
            self.wave_height = (text_height + 20.0 * self.scale).max(84.0 * self.scale).round();
            let skip = self.skip_bounds();
            // The skip button is sent to the back. The disabled label's
            // negative right padding lets it extend over the empty button.
            let over = skip.contains(self.pointer[0], self.pointer[1]);
            let region = if !enabled {
                "button-right-disabled"
            } else if (self.pressed && over) || self.visual_pressed_until > Time::millis() {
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
            let left = self.margin_left;
            list.nine_patch(
                "wavepane",
                [left, skip.y, skip.x - left, skip.height],
                self.scale,
            );
            let cy = skip.y + (skip.height + 4.0 * self.scale) / 2.0;
            {
                let cx = left + 64.0 * self.scale;
                let y = cy - 40.0 * self.scale;
                let radius = 80.0 * self.scale / 3.0_f32.sqrt();
                list.color = Pal::DARKER_GRAY;
                list.push(crate::graphics::draw::Primitive::Polygon(
                    (0..6)
                        .map(|index| {
                            let angle = index as f32 * 60.0 * Mathf::DEG_RAD;
                            [
                                cx + Mathf::cos(angle) * radius,
                                cy + Mathf::sin(angle) * radius,
                            ]
                        })
                        .collect(),
                ));
                Drawf::shadow(list, cx, cy, 80.0 * self.scale * 1.13, 1.0);
                self.health.draw(
                    list,
                    Bounds::new(
                        left + 4.0 * self.scale,
                        y,
                        40.0 * self.scale,
                        80.0 * self.scale,
                    ),
                    player.health_fraction,
                    true,
                    self.delta,
                    1.0,
                );
                if let Some(shield) = player.shield_fraction {
                    self.shields.draw_back = !player.has_payloads;
                    self.shields.draw(
                        list,
                        Bounds::new(
                            left + 4.0 * self.scale,
                            y,
                            40.0 * self.scale,
                            80.0 * self.scale,
                        ),
                        shield,
                        true,
                        self.delta,
                        1.0,
                    );
                }
                self.right.color = player.right_color;
                self.right.draw(
                    list,
                    Bounds::new(
                        left + 84.0 * self.scale,
                        y,
                        40.0 * self.scale,
                        80.0 * self.scale,
                    ),
                    player.right_fraction,
                    player.flash_right,
                    self.delta,
                    1.0,
                );
                list.color = WHITE;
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
                text,
                [left + 136.0 * self.scale, cy],
                width,
                self.scale,
                align::LEFT,
                FontKind::Default,
            );
            let unit = local.unit(&logic.world, &logic.units);
            self.status_info.payloads = unit
                .map(|unit| self.draw_payloads(list, logic, unit))
                .unwrap_or_default();
            self.status_info.draw(
                list,
                logic,
                unit.filter(|unit| unit.is_valid()),
                atlas,
                [left, skip.y],
                self.scale,
            );
        }
        list.reset();
    }

    /// The first four children of hudGroup precede the minimap, hints,
    /// configuration tables and overlaymarker (including the wave pane).
    pub fn draw_pause_state(
        &self,
        list: &mut DrawList,
        logic: &Logic,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        if self.shown()
            && logic.state.is_paused()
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
                self.margin_left + 329.0 * self.scale,
                self.height - self.margin_top - 36.0 * self.scale,
                self.width - self.margin_left - self.margin_right - 329.0 * self.scale,
                36.0 * self.scale,
            );
            list.color = WHITE;
            list.text(
                bundle.resolve(if logic.state.game_over && logic.state.is_campaign() {
                    "@sector.curlost"
                } else {
                    "@paused"
                }),
                [
                    self.width / 2.0,
                    self.height - self.margin_top - 18.0 * self.scale,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        if self.pause_disabled
            && self.shown()
            && !self.mobile
            && !self.waiting_for_players
            && !logic.state.is_paused()
            && !(logic.state.game_over && logic.state.is_campaign())
        {
            let height = 36.0 * self.scale;
            let top = self.height - self.margin_top;
            list.color = alpha(Color::BLACK, 0.6 * self.pause_label_alpha);
            list.rect(
                self.margin_left,
                top - height,
                self.width - self.margin_left - self.margin_right,
                height,
            );
            list.color = alpha(WHITE, self.pause_label_alpha);
            list.text(
                bundle.resolve("@pause.disabled"),
                [self.center()[0], top - height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        super::menu_fragment::draw_side_gutters(
            list,
            self.width,
            self.height,
            self.scale,
            self.margin_left,
            self.margin_right,
        );
        if self.shown() && logic.state.is_paused() && self.waiting_for_players {
            let text = bundle.resolve("@waiting.players");
            let center = self.center();
            let width = metrics.width(text, FontKind::Outline, self.scale) + 36.0 * self.scale;
            let height = metrics.wrapped_height(text, FontKind::Outline, self.scale, 0.0)
                + 36.0 * self.scale;
            list.color = alpha(Color::BLACK, 0.6);
            list.rect(center[0] - width / 2.0, center[1] - height / 2.0, width, height);
            list.color = WHITE;
            list.text(
                text,
                center,
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        list.reset();
    }

    /// The bottom saving label, like the spawn warning, is outside the wave pane.
    pub fn draw_saving(&self, list: &mut DrawList, bundle: &Bundle, saves: &crate::game::Saves) {
        if saves.is_saving() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@saving"),
                [self.center()[0], self.margin_bottom],
                self.scale,
                0.0,
                align::BOTTOM,
                FontKind::Outline,
            );
            list.reset();
        }
    }
}

// Arc Label.setText resolves both prefixes and keeps unknown in-map labels literal.
pub(crate) fn label_text<'a>(bundle: &'a Bundle, text: &'a str) -> &'a str {
    text.strip_prefix('@')
        .or_else(|| text.strip_prefix('$'))
        .and_then(|key| bundle.get(key))
        .unwrap_or(text)
}

#[cfg(test)]
mod hud_text_tests {
    use super::HudFragment;
    use crate::{
        io::type_io,
        net::{hud_calls::read_client, rpc::RpcPacket, rpc_schema::RpcId},
    };

    #[test]
    fn hud_text_overloads_hide_null_and_reset() -> std::io::Result<()> {
        let mut hud = HudFragment::default();
        let messages = Default::default();
        for rpc in [RpcId::SetHudText, RpcId::SetHudTextReliable] {
            let set = RpcPacket::new(rpc, |out| type_io::write_string(out, Some("visible")))?;
            let null = RpcPacket::new(rpc, |out| type_io::write_string(out, None))?;
            read_client(&mut hud, &messages, &set)?;
            read_client(&mut hud, &messages, &null)?;
            assert!(hud.show_hud_text);
            assert_eq!(hud.hud_text, "visible");
            hud.update(1.0 / 60.0);
            assert!(hud.hud_alpha > 0.0);
            let hide = RpcPacket::new(RpcId::HideHudText, |_| Ok(()))?;
            read_client(&mut hud, &messages, &hide)?;
            assert!(!hud.show_hud_text);
            assert!(hud.hud_alpha > 0.0);
            hud.reset_world();
            assert_eq!(hud.hud_alpha, 0.0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod margin_tests {
    use crate::{
        arc::settings::SettingValue,
        content::Blocks,
        ctype::{Content, ContentType},
        ui::{Bundle, Ui, UiAction, UiInput, dialogs::settings_menu_dialog::SettingsMenuDialog},
    };

    #[test]
    fn ui_edge_padding_tracks_loaded_settings_slider_and_resize() {
        let bundle = Bundle::default();
        let mut settings = SettingsMenuDialog::new(&bundle);
        settings.settings.put("uiEdgePadding", SettingValue::Int(7));
        settings.loaded();
        let stone = Content::new(Blocks::STONE, ContentType::Block).reference();
        let mut ui = Ui::new(bundle, String::new(), stone, settings);
        ui.resize(1200.0, 800.0, 1.5);
        assert_eq!(ui.hud.skip_bounds().x, 10.0 + 289.0 * 1.5);
        assert_eq!(ui.hud.skip_bounds().y, 800.0 - 84.0 * 1.5);
        let frame = ui.placement.frame();
        assert_eq!((frame.x + frame.width, frame.y), (1190.0, 0.0));

        ui.settings.change("uiEdgePadding", SettingValue::Int(15));
        ui.update_margins();
        ui.update_margins();
        let frame = ui.placement.frame();
        assert_eq!(frame.x + frame.width, 1178.0);
        assert_eq!(ui.hud.skip_bounds().x, 22.0 + 289.0 * 1.5);
        ui.menu.input(UiInput::PointerMoved { x: 1180.0, y: 5.0 });
        ui.menu.input(UiInput::PointerDown);
        assert!(ui.menu.input(UiInput::PointerUp).is_empty());

        ui.resize(800.0, 1200.0, 1.25);
        let frame = ui.placement.frame();
        assert_eq!((frame.x + frame.width, frame.y), (800.0, 18.0));
        assert_eq!(ui.hud.skip_bounds().x, 289.0 * 1.25);
        assert_eq!(ui.hud.skip_bounds().y, 1200.0 - 18.0 - 84.0 * 1.25);
        ui.menu.input(UiInput::PointerMoved { x: 795.0, y: 19.0 });
        ui.menu.input(UiInput::PointerDown);
        assert_eq!(ui.menu.input(UiInput::PointerUp), [UiAction::Discord]);

        ui.resize(800.0, 800.0, 1.0);
        assert_eq!(ui.hud.skip_bounds().x, 15.0 + 289.0);
        assert_eq!(ui.placement.frame().y, 0.0);
    }
}
