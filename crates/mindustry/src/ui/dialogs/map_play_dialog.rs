// Source: core/src/mindustry/ui/dialogs/MapPlayDialog.java
//! Map/mode selection, real map Rules customization, and play dispatch.
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    menu_builder::MenuAssetSource,
};
use crate::{
    game::Gamemode,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    maps::Map,
};

pub struct MapPlayDialog {
    pub custom_rules: super::custom_rules_dialog::CustomRulesDialog,
    prepared_rules: Option<crate::game::Rules>,
    reset_rules: Option<crate::game::Rules>,
    pub shown: bool,
    pub selected_gamemode: Gamemode,
    pub last_map: Option<Map>,
    pub high_score: i32,
    pub preview: Option<TextureRegion>,
    pub help_shown: bool,
    pub mobile: bool,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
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
            help_shown: false,
            mobile: false,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0, 0.0],
            pressed: None,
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
        self.help_shown = false;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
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
    fn mode_height(&self) -> f32 {
        if self.mobile { 44.0 } else { 54.0 }
    }
    fn preview_side(&self) -> f32 {
        if self.mobile && self.width >= self.height { 150.0 } else { 250.0 }
    }
    fn panel(&self) -> Bounds {
        let height = if self.help_shown {
            620.0
        } else {
            262.0 + self.mode_height() * 2.0 + self.preview_side()
        } * self.scale;
        Bounds::new(
            (self.width - 460.0 * self.scale) / 2.0,
            (self.height - height) / 2.0,
            460.0 * self.scale,
            height,
        )
    }
    fn buttons(&self) -> Vec<(usize, Bounds, String, bool)> {
        let p = self.panel();
        let mut out = Vec::new();
        if self.help_shown {
            out.push((
                102,
                Bounds::new(
                    self.width / 2.0 - 55.0 * self.scale,
                    p.y + 18.0 * self.scale,
                    110.0 * self.scale,
                    50.0 * self.scale,
                ),
                "@ok".into(),
                true,
            ));
            return out;
        }
        let mode_height = self.mode_height() * self.scale;
        let mode_top = p.y + p.height - 81.0 * self.scale;
        if let Some(map) = &self.last_map {
            for (index, mode) in Gamemode::ALL
                .iter()
                .copied()
                .filter(|mode| !mode.hidden())
                .enumerate()
            {
                out.push((
                    index,
                    Bounds::new(
                        p.x + 45.0 * self.scale + (index % 2) as f32 * 140.0 * self.scale,
                        mode_top - (1 + index / 2) as f32 * mode_height,
                        140.0 * self.scale,
                        mode_height,
                    ),
                    format!("@{}", mode.name_key()),
                    mode.valid(map.spawns, map.teams.len()),
                ));
            }
        }
        out.push((
            102,
            Bounds::new(
                p.x + 343.0 * self.scale,
                mode_top - 2.0 * mode_height,
                50.0 * self.scale,
                2.0 * mode_height,
            ),
            "?".into(),
            true,
        ));
        out.push((
            103,
            Bounds::new(
                self.width / 2.0 - 115.0 * self.scale,
                p.y + (124.0 + self.preview_side()) * self.scale,
                230.0 * self.scale,
                50.0 * self.scale,
            ),
            "@customize".into(),
            self.prepared_rules.is_some(),
        ));
        out.push((
            100,
            Bounds::new(
                p.x + 15.0 * self.scale,
                p.y + 10.0 * self.scale,
                210.0 * self.scale,
                64.0 * self.scale,
            ),
            "@back".into(),
            true,
        ));
        out.push((
            101,
            Bounds::new(
                p.x + 235.0 * self.scale,
                p.y + 10.0 * self.scale,
                210.0 * self.scale,
                64.0 * self.scale,
            ),
            "@play".into(),
            true,
        ));
        out
    }
    fn hit(&self) -> Option<usize> {
        self.buttons()
            .into_iter()
            .find(|(_, bounds, _, enabled)| {
                *enabled && bounds.contains(self.pointer[0], self.pointer[1])
            })
            .map(|(index, _, _, _)| index)
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle) -> Vec<UiAction> {
        if self.custom_rules.shown {
            self.custom_rules.input(
                event,
                self.prepared_rules.as_mut().unwrap(),
                self.reset_rules.as_ref().unwrap(),
                bundle,
            );
            if let Some(id) = self.custom_rules.take_planet_choice() {
                return vec![UiAction::RulesPlanet(id)];
            }
            return self
                .custom_rules
                .take_clipboard_command()
                .map(UiAction::RulesClipboard)
                .into_iter()
                .collect();
        }
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => {
                if self.help_shown {
                    self.help_shown = false;
                } else {
                    self.shown = false;
                }
            }
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(100) => self.shown = false,
                        Some(101) => {
                            self.shown = false;
                            return vec![UiAction::PlayMap {
                                path: self.last_map.as_ref().unwrap().file.clone(),
                                mode: self.selected_gamemode,
                            }];
                        }
                        Some(102) => self.help_shown = !self.help_shown,
                        Some(103) => self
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
        Vec::new()
    }
    pub fn apply_rules_planet(
        &mut self,
        planet: &crate::type_::Planet,
        registry: &crate::content::ContentRegistry,
    ) -> Result<(), String> {
        self.custom_rules
            .apply_planet(self.prepared_rules.as_mut().unwrap(), planet, registry)
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        list.color = crate::arc::graphics::Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.9,
        };
        list.rect(0.0, 0.0, self.width, self.height);
        let panel = self.panel();
        list.color = WHITE;
        list.nine_patch("window-empty", panel.rect(), self.scale);
        list.color = rgba(0xffd37fff);
        let title = if self.help_shown {
            bundle.get("mode.help.title").unwrap()
        } else {
            self.last_map.as_ref().unwrap().name()
        };
        list.text(
            title,
            [self.width / 2.0, panel.y + panel.height - 26.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            panel.x + 12.0 * self.scale,
            panel.y + panel.height - 49.0 * self.scale,
            panel.width - 24.0 * self.scale,
            3.0 * self.scale,
        );
        if self.help_shown {
            for (index, mode) in Gamemode::ALL
                .iter()
                .copied()
                .filter(|mode| !mode.hidden())
                .enumerate()
            {
                list.color = WHITE;
                list.text_wrapped(
                    format!(
                        "[accent]{}:[] [lightgray]{}",
                        bundle.get(&mode.name_key()).unwrap(),
                        bundle.get(&mode.description_key()).unwrap()
                    ),
                    [
                        self.width / 2.0,
                        panel.y + panel.height
                            - 75.0 * self.scale
                            - index as f32 * 100.0 * self.scale,
                    ],
                    400.0 * self.scale,
                    self.scale,
                    align::CENTER | align::TOP,
                    FontKind::Default,
                );
            }
        } else {
            list.color = WHITE;
            list.text(
                bundle.resolve("@level.mode"),
                [self.width / 2.0, panel.y + panel.height - 67.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            let side = self.preview_side() * self.scale;
            crate::ui::border_image::BorderImage::new(3.0).draw_map(
                list,
                self.preview.as_ref(),
                Bounds::new((self.width - side) / 2.0, panel.y + 95.0 * self.scale, side, side),
                self.scale,
                false,
            );
            if Gamemode::Survival.valid(
                self.last_map.as_ref().unwrap().spawns,
                self.last_map.as_ref().unwrap().teams.len(),
            ) {
                list.text(
                    bundle.format("level.highscore", &[&self.high_score.to_string()]),
                    [self.width / 2.0, panel.y + 86.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        for (index, bounds, text, enabled) in self.buttons() {
            let style = styles.get(if index < 4 {
                "flatToggleMenut"
            } else {
                "defaultt"
            });
            let state = if !enabled {
                "disabled"
            } else if self.pressed == Some(index) {
                "down"
            } else if index < 4 && self.selected_gamemode == Gamemode::ALL[index] {
                "checked"
            } else if bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            style
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = if enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            list.text(
                bundle.resolve(&text),
                [
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
        if self.custom_rules.shown {
            self.custom_rules
                .draw(list, self.prepared_rules.as_ref().unwrap(), bundle, styles);
        }
    }
}
