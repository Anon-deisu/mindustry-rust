// Source: core/src/mindustry/ui/dialogs/MapPlayDialog.java
//! Map/mode selection and play dispatch. CustomRulesDialog controls are a separate pending port.
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, WHITE, rgba},
};
use crate::{
    game::Gamemode,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    maps::Map,
};

pub struct MapPlayDialog {
    pub shown: bool,
    pub selected_gamemode: Gamemode,
    pub last_map: Option<Map>,
    pub high_score: i32,
    pub preview: Option<TextureRegion>,
    pub help_shown: bool,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
}

impl Default for MapPlayDialog {
    fn default() -> Self {
        Self {
            shown: false,
            selected_gamemode: Gamemode::Survival,
            last_map: None,
            high_score: 0,
            preview: None,
            help_shown: false,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0, 0.0],
            pressed: None,
        }
    }
}
impl MapPlayDialog {
    pub fn show(&mut self, map: Map, preview: Option<TextureRegion>) {
        if !self.selected_gamemode.valid(map.spawns, map.teams.len()) {
            self.selected_gamemode = Gamemode::ALL
                .into_iter()
                .find(|mode| mode.valid(map.spawns, map.teams.len()))
                .unwrap_or(Gamemode::Survival);
        }
        self.last_map = Some(map);
        self.preview = preview;
        self.shown = true;
        self.help_shown = false;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn panel(&self) -> Bounds {
        Bounds::new(
            (self.width - 460.0 * self.scale) / 2.0,
            (self.height - 560.0 * self.scale) / 2.0,
            460.0 * self.scale,
            560.0 * self.scale,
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
                        p.y + p.height
                            - 135.0 * self.scale
                            - (index / 2) as f32 * 54.0 * self.scale,
                        140.0 * self.scale,
                        54.0 * self.scale,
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
                p.y + p.height - 189.0 * self.scale,
                50.0 * self.scale,
                108.0 * self.scale,
            ),
            "?".into(),
            true,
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
    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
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
                        Some(index) => self.selected_gamemode = Gamemode::ALL[index],
                        None => {}
                    }
                }
            }
            _ => {}
        }
        Vec::new()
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
            let (name, width, height) = self
                .preview
                .as_ref()
                .map(|region| (region.name.as_str(), region.width, region.height))
                .unwrap_or(("error", 1.0, 1.0));
            let fit = (250.0 * self.scale / width).min(250.0 * self.scale / height);
            list.sprite(
                name,
                self.width / 2.0,
                panel.y + 220.0 * self.scale,
                width * fit,
                height * fit,
                0.0,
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
    }
}
