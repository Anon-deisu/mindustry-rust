// Source: core/src/mindustry/ui/dialogs/MapPlayDialog.java
//! Map/mode selection, real map Rules customization, and play dispatch.
use super::{
    base_dialog::{BaseDialogLayout, DialogFade, draw_dialog_button},
    network_widgets::DialogFrame,
};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    bundle::FormatArgument,
    element::{Bounds, TextMetrics, WHITE},
    fonts::Cursor,
    fragments::menu_fragment::MenuPlatform,
    menu_builder::MenuAssetSource,
};
use crate::{
    arc::scene::ui::scroll_pane::ScrollPane,
    game::Gamemode,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    maps::Map,
};

const BACK: usize = 100;
const PLAY: usize = 101;
const HELP: usize = 102;
const CUSTOMIZE: usize = 103;
const OK: usize = 104;

#[derive(Default)]
struct ModeHelp {
    fade: DialogFade,
    pane: ScrollPane,
    ok: Bounds,
}

pub struct MapPlayDialog {
    pub custom_rules: super::custom_rules_dialog::CustomRulesDialog,
    prepared_rules: Option<crate::game::Rules>,
    reset_rules: Option<crate::game::Rules>,
    pub shown: bool,
    pub selected_gamemode: Gamemode,
    pub last_map: Option<Map>,
    pub high_score: i32,
    pub preview: Option<TextureRegion>,
    pub mobile: bool,
    frame: DialogFrame,
    buttons: Vec<(usize, Bounds, bool)>,
    help: ModeHelp,
}

impl Default for MapPlayDialog {
    fn default() -> Self {
        Self {
            custom_rules: super::custom_rules_dialog::CustomRulesDialog::new(true),
            prepared_rules: None,
            reset_rules: None,
            shown: false,
            selected_gamemode: Gamemode::Survival,
            last_map: None,
            high_score: 0,
            preview: None,
            mobile: false,
            frame: DialogFrame::default(),
            buttons: Vec::new(),
            help: ModeHelp::default(),
        }
    }
}
impl MapPlayDialog {
    pub fn show(&mut self, map: Map, preview: Option<TextureRegion>, high_score: i32) {
        self.prepared_rules = None;
        self.reset_rules = None;
        self.custom_rules.changed = false;
        self.custom_rules.shown = false;
        if !self.selected_gamemode.valid(map.spawns, map.teams.len()) {
            self.selected_gamemode = Gamemode::ALL
                .into_iter()
                .find(|mode| mode.valid(map.spawns, map.teams.len()))
                .unwrap_or(Gamemode::Survival);
        }
        self.last_map = Some(map);
        self.preview = preview;
        self.high_score = high_score;
        self.shown = true;
        self.help = ModeHelp::default();
        self.frame.pressed = None;
        self.buttons.clear();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.custom_rules.resize(width, height, scale);
    }
    /// Prepares only from the real map tags/content registry, never from substitute defaults.
    pub fn prepare_rules(
        &mut self,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        waves: &mut crate::game::Waves,
        live_teams: &mut crate::game::TeamRules,
    ) -> Result<(), String> {
        if self.shown && self.prepared_rules.is_none() {
            let rules = self.last_map.as_ref().unwrap().apply_rules(
                self.selected_gamemode,
                registry,
                waves,
                live_teams,
            )?;
            self.reset_rules = Some(rules.copy(registry, blocks)?);
            self.prepared_rules = Some(rules);
        }
        Ok(())
    }
    /// Unedited maps use the control loader's standard applyRules path.
    pub fn rules(&self) -> Option<&crate::game::Rules> {
        if self.custom_rules.changed {
            self.prepared_rules.as_ref()
        } else {
            None
        }
    }
    pub fn open_rules_content(&mut self, logic: &crate::core::Logic) {
        if self.custom_rules.shown {
            self.custom_rules
                .open_content_child(self.prepared_rules.as_mut().unwrap(), logic);
        }
    }
    pub fn copy_rules_text(
        &self,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
    ) -> Result<String, String> {
        let mut rules = self.prepared_rules.as_ref().unwrap().clone();
        rules.spawns.clear();
        crate::io::json_io::write(&rules, registry, blocks)
    }
    pub fn paste_rules_text(
        &mut self,
        text: &str,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
    ) -> Result<(), String> {
        self.custom_rules.clipboard_completed();
        let mut rules: crate::game::Rules = crate::io::json_io::read(text, registry)?;
        let previous = self.prepared_rules.as_ref().unwrap();
        rules.spawns = previous.spawns.clone();
        rules.objectives = previous.objectives.clone();
        let rules = rules.copy(registry, blocks)?;
        self.custom_rules.changed = true;
        self.custom_rules.show(&rules);
        self.prepared_rules = Some(rules);
        Ok(())
    }
    pub fn hide_loadout(&mut self) {
        self.custom_rules.hide_loadout(self.prepared_rules.as_mut().unwrap());
    }
    pub fn input_rules_content(
        &mut self,
        event: UiInput,
        logic: &mut crate::core::Logic,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<super::custom_rules_dialog::RulesContentResponse> {
        self.custom_rules.input_content(
            event,
            self.prepared_rules.as_mut().unwrap(),
            logic,
            bundle,
            metrics,
        )
    }
    pub fn draw_rules_content(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        mobile: bool,
    ) {
        if self.custom_rules.shown {
            self.custom_rules.draw_content(
                list,
                self.prepared_rules.as_ref().unwrap(),
                logic,
                bundle,
                styles,
                metrics,
                assets,
                mobile,
            );
        }
    }
    pub fn help_shown(&self) -> bool {
        self.help.fade.active()
    }

    pub fn act(&mut self, delta: f32) {
        if self.help.fade.visible() {
            self.help.fade.act(delta);
            self.help.pane.act(delta);
        }
    }

    pub fn scroll_help_horizontal(&mut self, amount: f32) {
        self.help.pane.wheel(amount, 0.0);
    }

    fn hit(&self) -> Option<usize> {
        self.frame.hits(
            self.buttons
                .iter()
                .copied()
                .filter(|(id, _, _)| *id != CUSTOMIZE || self.prepared_rules.is_some()),
        )
    }

    fn help_input(&mut self, event: UiInput) {
        let hit = [(OK, self.help.ok, true)];
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.help.pane.drag([x, y]) {
                    self.frame.pressed = None;
                }
            }
            UiInput::PointerDown => {
                if !self.help.pane.press(self.frame.pointer, true) {
                    self.frame.pressed = self.frame.hits(hit);
                }
            }
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if !self.help.pane.release(self.frame.pointer)
                    && pressed == Some(OK)
                    && self.frame.hits(hit) == pressed
                {
                    self.help.fade.hide();
                }
            }
            UiInput::Scroll { amount } => self.help.pane.wheel(0.0, amount),
            // displayGameModeHelp adds only the OK listener, not closeOnBack.
            _ => {}
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if self.custom_rules.shown {
            let mut actions = self.custom_rules.input(
                event,
                self.prepared_rules.as_mut().unwrap(),
                self.reset_rules.as_ref().unwrap(),
                bundle,
                metrics,
            )?;
            if let Some(id) = self.custom_rules.take_planet_choice() {
                actions.push(UiAction::RulesPlanet(id));
            }
            if let Some(command) = self.custom_rules.take_clipboard_command() {
                actions.push(UiAction::RulesClipboard(command));
            }
            return Ok(actions);
        }
        if self.help.fade.visible() {
            if self.help_shown() {
                self.help_input(event);
            }
            return Ok(Vec::new());
        }
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::KeyEscape => self.shown = false,
            UiInput::PointerDown => self.frame.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(BACK) => self.shown = false,
                        Some(PLAY) => {
                            self.shown = false;
                            return Ok(vec![UiAction::PlayMap {
                                path: self.last_map.as_ref().unwrap().file.clone(),
                                mode: self.selected_gamemode,
                            }]);
                        }
                        Some(HELP) => {
                            self.help = ModeHelp {
                                fade: DialogFade::Queued,
                                ..ModeHelp::default()
                            };
                        }
                        Some(CUSTOMIZE) => self
                            .custom_rules
                            .show(self.prepared_rules.as_ref().unwrap()),
                        Some(index) => {
                            self.selected_gamemode = Gamemode::ALL[index];
                            self.prepared_rules = None;
                            self.reset_rules = None;
                            self.custom_rules.changed = false;
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        Ok(Vec::new())
    }
    pub fn apply_rules_planet(
        &mut self,
        planet: &crate::type_::Planet,
        registry: &crate::content::ContentRegistry,
    ) -> Result<(), String> {
        self.custom_rules
            .apply_planet(self.prepared_rules.as_mut().unwrap(), planet, registry)
    }
    // Both dialogs use setFillParent(false). Their footer tables are the
    // same height: 64 + 2*3 for Back/Play, 50 + 2*10 for the help dialog.
    fn panel(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        scene: Bounds,
        title: &str,
        [width, height]: [f32; 2],
    ) -> BaseDialogLayout {
        let s = self.frame.scale;
        let stage = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        let style = styles.get("defaultDialog");
        let font = style.font("titleFont").unwrap();
        let line = metrics.wrapped_height(title, font, s, f32::INFINITY);
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|v| v * s);
        let w = (width.max(metrics.width(title, font, s)) + left + right).min(scene.width);
        let h = (height + line + 93.0 * s + top + bottom).min(scene.height);
        let panel = Bounds::new(
            scene.x + ((scene.width - w) / 2.0).round(),
            scene.y + ((scene.height - h) / 2.0).round(),
            w,
            h,
        );
        list.cursor_hit(stage.rect(), Cursor::Arrow);
        style.drawable("stageBackground").unwrap().draw(list, stage, s, 1.0);
        style.drawable("background").unwrap().draw(list, panel, s, 1.0);
        let inner = Bounds::new(
            panel.x + left,
            panel.y + bottom,
            w - left - right,
            h - top - bottom,
        );
        let layout = BaseDialogLayout::new(inner, Some(line), s);
        layout.draw_title(list, styles, title, metrics);
        layout
    }

    fn draw_help(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        scene: Bounds,
    ) {
        let start = list.commands.len();
        let s = self.frame.scale;
        let font = FontKind::Default;
        let width = 400.0 * s;
        let rows = Gamemode::ALL
            .into_iter()
            .filter(|mode| !mode.hidden())
            .map(|mode| {
                let text = format!(
                    "[accent]{}:[] [lightgray]{}",
                    bundle.get(&mode.name_key()).unwrap(),
                    bundle.get(&mode.description_key()).unwrap()
                );
                let height = metrics.wrapped_height(&text, font, s, width);
                (text, height)
            })
            .collect::<Vec<_>>();
        let size = [
            width + 2.0 * s,
            rows.iter().map(|(_, height)| height + 2.0 * s).sum(),
        ];
        let style = styles.get("defaultPane");
        self.help.pane.set_style(style, assets, s);
        let [w, h] = self.help.pane.preferred_size(size);
        let layout = self.panel(
            list,
            styles,
            metrics,
            assets,
            scene,
            bundle.resolve("@mode.help.title"),
            [w + 12.0 * s, h + 6.0 * s],
        );
        let cont = layout.cont;
        let w = w.min(cont.width - 6.0 * s);
        let h = h.min(cont.height - 6.0 * s);
        let pane = Bounds::new(
            cont.x + (cont.width - w) / 2.0,
            cont.y + (cont.height - h) / 2.0,
            w,
            h,
        );
        let table = self.help.pane.layout(pane, size);
        let x = table.x + (table.width - width) / 2.0;
        let mut y = table.y + (table.height + size[1]) / 2.0;
        list.push_clip(self.help.pane.area.rect());
        list.color = WHITE;
        for (text, height) in rows {
            y -= s + height / 2.0;
            list.text_wrapped(text, [x, y], width, s, align::LEFT, font);
            y -= s + height / 2.0;
        }
        list.pop_clip();
        self.help.pane.draw_bars(list, style, s, WHITE);
        self.help.ok = Bounds::new(
            layout.close.x + 50.0 * s,
            layout.close.y + 7.0 * s,
            110.0 * s,
            50.0 * s,
        );
        draw_dialog_button(
            &self.frame,
            list,
            styles,
            bundle,
            metrics,
            assets,
            OK,
            self.help.ok,
            "@ok",
            None,
        );
        self.help.fade.apply(list, start);
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        platform: MenuPlatform,
    ) {
        let s = self.frame.scale;
        let scene = Bounds::new(
            platform.margin_left,
            platform.margin_bottom,
            self.frame.width - platform.margin_left - platform.margin_right,
            self.frame.height - platform.margin_bottom - platform.margin_top,
        );
        let map = self.last_map.as_ref().unwrap();
        let score = Gamemode::Survival
            .valid(map.spawns, map.teams.len())
            .then(|| {
                bundle.format_values(
                    "level.highscore",
                    &[FormatArgument::Integer(i64::from(self.high_score))],
                )
            });
        let font = FontKind::Default;
        let line = metrics.line_height(font, s);
        let button_h = if self.mobile { 44.0 } else { 54.0 } * s;
        let side = if self.mobile && self.frame.width >= self.frame.height {
            150.0
        } else {
            250.0
        } * s;
        let [left, right, top, bottom] = assets.drawable_padding("button").map(|v| v * s);
        let rows = Gamemode::ALL.iter().filter(|m| !m.hidden()).count().div_ceil(2);
        let modes_w = 280.0 * s + left + right;
        let modes_h = rows as f32 * button_h + top + bottom;
        // cont.defaults().pad(3) around the selector, customization, preview
        // and the optional high score. The two footer cells each add pad(3).
        let fixed = line + modes_h + 68.0 * s
            + if score.is_some() { line + 6.0 * s } else { 0.0 };
        let score_w = score.as_ref().map_or(0.0, |v| metrics.width(v, font, s));
        let layout = self.panel(
            list,
            styles,
            metrics,
            assets,
            scene,
            map.localized(bundle).name(),
            [(438.0 * s).max(score_w + 12.0 * s), fixed + side],
        );
        let cont = layout.cont;
        let cx = cont.x + cont.width / 2.0;
        let label_y = cont.y + cont.height - 3.0 * s - line / 2.0;
        list.color = WHITE;
        list.text(
            bundle.resolve("@level.mode"),
            [cx, label_y],
            s,
            0.0,
            align::CENTER,
            font,
        );
        let modes = Bounds::new(
            cx - (modes_w + 68.0 * s) / 2.0,
            label_y - line / 2.0 - modes_h,
            modes_w,
            modes_h,
        );
        list.nine_patch("button", modes.rect(), s);
        self.buttons.clear();
        let toggle = styles.get("flatToggleMenut");
        for (position, (id, mode)) in Gamemode::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, mode)| !mode.hidden())
            .enumerate()
        {
            let bounds = Bounds::new(
                modes.x + left + (position % 2) as f32 * 140.0 * s,
                modes.y + modes.height - top - (1 + position / 2) as f32 * button_h,
                140.0 * s,
                button_h,
            );
            let enabled = mode.valid(map.spawns, map.teams.len());
            self.buttons.push((id, bounds, enabled));
            if enabled {
                list.cursor_hit(bounds.rect(), Cursor::Hand);
            }
            let over = bounds.contains(self.frame.pointer[0], self.frame.pointer[1]);
            let state = if !enabled {
                "disabled"
            } else if over && self.frame.pressed == Some(id) {
                "down"
            } else if self.selected_gamemode == mode {
                "checked"
            } else if over {
                "over"
            } else {
                "up"
            };
            toggle.drawable(state).unwrap().draw(list, bounds, s, 1.0);
            list.color = toggle
                .color(if enabled { "fontColor" } else { "disabledFontColor" })
                .unwrap();
            list.text_wrapped(
                bundle.get(&mode.name_key()).unwrap(),
                [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0],
                bounds.width,
                s,
                align::CENTER,
                font,
            );
        }
        let help = Bounds::new(modes.x + modes.width + 18.0 * s, modes.y, 50.0 * s, modes_h);
        let customize = Bounds::new(cx - 115.0 * s, modes.y - 56.0 * s, 230.0 * s, 50.0 * s);
        let side = side.min((cont.height - fixed).max(0.0));
        let preview = Bounds::new(cx - side / 2.0, customize.y - 6.0 * s - side, side, side);
        crate::ui::border_image::BorderImage::new(3.0)
            .draw_map(list, self.preview.as_ref(), preview, s, false);
        if let Some(score) = score {
            list.color = WHITE;
            list.text(
                score,
                [cx, preview.y - 6.0 * s - line / 2.0],
                s,
                0.0,
                align::CENTER,
                font,
            );
        }
        let back = Bounds { x: cx - 213.0 * s, ..layout.close };
        let play = Bounds { x: cx + 3.0 * s, ..layout.close };
        for (id, bounds, label, icon) in [
            (HELP, help, "?", None),
            (CUSTOMIZE, customize, "@customize", Some("settings")),
            (BACK, back, "@back", Some("left")),
            (PLAY, play, "@play", Some("play")),
        ] {
            self.buttons.push((id, bounds, true));
            draw_dialog_button(
                &self.frame, list, styles, bundle, metrics, assets, id, bounds, label, icon,
            );
        }
        if self.help.fade.visible() {
            self.draw_help(list, bundle, styles, metrics, assets, scene);
        }
        list.reset();
        if self.custom_rules.shown {
            self.custom_rules.draw(
                list,
                self.prepared_rules.as_ref().unwrap(),
                bundle,
                styles,
                metrics,
                assets,
                platform.mobile,
            );
        }
    }
}
