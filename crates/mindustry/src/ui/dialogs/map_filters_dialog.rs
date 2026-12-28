// Source: core/src/mindustry/ui/dialogs/MapListDialog.java (showMapFilters)
use super::map_list_dialog::{MapPriority, MapViewSettings};
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    game::Gamemode,
    graphics::draw::{DrawList, FontKind, align},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Mode(Gamemode),
    Priority(MapPriority),
    PlanetOpen,
    Planet(usize),
    Type(usize),
    Search(usize),
}
#[derive(Clone)]
struct Button {
    hit: Hit,
    bounds: Bounds,
    text: String,
    icon: Option<&'static str>,
    checked: bool,
}

#[derive(Default)]
pub struct MapFiltersDialog {
    pub shown: bool,
    pub planets_shown: bool,
    pub save_requested: bool,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    right_pressed: bool,
}
impl MapFiltersDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.planets_shown = false;
        self.right_pressed = false;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.shown = false;
        self.planets_shown = false;
        self.right_pressed = false;
    }
    fn hide(&mut self) {
        self.right_pressed = false;
        if self.planets_shown {
            self.planets_shown = false;
        } else {
            self.shown = false;
            self.save_requested = true;
        }
    }
    fn buttons(
        &self,
        settings: &MapViewSettings,
        modes: &[Gamemode],
        planets: &[String],
    ) -> Vec<Button> {
        let s = self.scale;
        let mut buttons = Vec::new();
        buttons.push(Button {
            hit: Hit::Back,
            bounds: Bounds::new(self.width / 2.0 - 105.0 * s, 8.0 * s, 210.0 * s, 64.0 * s),
            text: "@back".into(),
            icon: Some("left"),
            checked: false,
        });
        if self.planets_shown {
            let top = self.height / 2.0 + planets.len() as f32 * 30.0 * s;
            for (index, planet) in planets.iter().enumerate() {
                buttons.push(Button {
                    hit: Hit::Planet(index),
                    bounds: Bounds::new(
                        self.width / 2.0 - 150.0 * s,
                        top - (index + 1) as f32 * 60.0 * s,
                        300.0 * s,
                        60.0 * s,
                    ),
                    text: if planet == "sun" {
                        "@rules.anyenv".into()
                    } else {
                        format!("@planet.{planet}.name")
                    },
                    icon: Some("planet"),
                    checked: settings.planets.contains(planet),
                });
            }
            return buttons;
        }
        let x = self.width / 2.0 - 325.0 * s;
        let y = self.height / 2.0 + 90.0 * s;
        for (index, (mode, icon)) in Gamemode::ALL
            .iter()
            .copied()
            .filter_map(|mode| {
                let icon = match mode {
                    Gamemode::Survival => "modeSurvival",
                    Gamemode::Sandbox => "modeSandbox",
                    Gamemode::Attack => "modeAttack",
                    Gamemode::Pvp => "modePvp",
                    Gamemode::Editor => "modeEditor",
                };
                // Original build shows only gamemodes with an actual registered Icon region.
                icon_code(icon).map(|_| (mode, icon))
            })
            .enumerate()
        {
            buttons.push(Button {
                hit: Hit::Mode(mode),
                bounds: Bounds::new(x + index as f32 * 60.0 * s, y, 60.0 * s, 60.0 * s),
                text: String::new(),
                icon: Some(icon),
                checked: modes.contains(&mode),
            });
        }
        for (index, priority) in [
            MapPriority::Name,
            MapPriority::Custom,
            MapPriority::Builtin,
            MapPriority::Recent,
        ]
        .into_iter()
        .enumerate()
        {
            buttons.push(Button {
                hit: Hit::Priority(priority),
                bounds: Bounds::new(
                    x + 320.0 * s + index as f32 * 60.0 * s,
                    y,
                    60.0 * s,
                    60.0 * s,
                ),
                text: String::new(),
                icon: Some(["fileText", "players", "hammer", "play"][index]),
                checked: settings.priority == priority,
            });
        }
        buttons.push(Button {
            hit: Hit::PlanetOpen,
            bounds: Bounds::new(x + 580.0 * s, y, 60.0 * s, 60.0 * s),
            text: String::new(),
            icon: Some("planet"),
            checked: settings
                .planets
                .iter()
                .any(|planet| planets.contains(planet)),
        });
        for (index, (text, checked)) in [
            ("@custom", settings.show_custom),
            ("@builtin", settings.show_built_in),
            ("@modded", settings.show_modded),
        ]
        .into_iter()
        .enumerate()
        {
            buttons.push(Button {
                hit: Hit::Type(index),
                bounds: Bounds::new(
                    self.width / 2.0 - 225.0 * s + index as f32 * 150.0 * s,
                    y - 105.0 * s,
                    150.0 * s,
                    60.0 * s,
                ),
                text: text.into(),
                icon: None,
                checked,
            });
        }
        for (index, (text, checked)) in [
            ("@editor.filters.author", settings.search_author),
            ("@editor.filters.description", settings.search_description),
            ("@editor.filters.modname", settings.search_modname),
        ]
        .into_iter()
        .enumerate()
        {
            buttons.push(Button {
                hit: Hit::Search(index),
                bounds: Bounds::new(
                    self.width / 2.0 - 225.0 * s + index as f32 * 150.0 * s,
                    y - 210.0 * s,
                    150.0 * s,
                    60.0 * s,
                ),
                text: text.into(),
                icon: None,
                checked,
            });
        }
        buttons
    }
    fn hit(
        &self,
        settings: &MapViewSettings,
        modes: &[Gamemode],
        planets: &[String],
    ) -> Option<Hit> {
        self.buttons(settings, modes, planets)
            .into_iter()
            .find(|button| button.bounds.contains(self.pointer[0], self.pointer[1]))
            .map(|button| button.hit)
    }
    pub fn input(
        &mut self,
        event: UiInput,
        settings: &mut MapViewSettings,
        modes: &mut Vec<Gamemode>,
        planets: &[String],
    ) {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.hide(),
            // The Java planet button's right-click listener fires only once
            // the pointer is released over the same button.
            UiInput::PointerRightDown => {
                self.right_pressed = self.hit(settings, modes, planets) == Some(Hit::PlanetOpen);
            }
            UiInput::PointerRightUp => {
                if self.right_pressed && self.hit(settings, modes, planets) == Some(Hit::PlanetOpen)
                {
                    self.clear_planets(settings, planets);
                }
                self.right_pressed = false;
            }
            UiInput::PointerDown => self.pressed = self.hit(settings, modes, planets),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(settings, modes, planets) {
                    match pressed {
                        Some(Hit::Back) => self.hide(),
                        Some(Hit::Mode(mode)) => {
                            if let Some(index) = modes.iter().position(|value| *value == mode) {
                                modes.remove(index);
                            } else {
                                modes.push(mode);
                            }
                        }
                        Some(Hit::Priority(priority)) => settings.priority = priority,
                        Some(Hit::PlanetOpen) => self.planets_shown = true,
                        Some(Hit::Planet(index)) => {
                            let name = &planets[index];
                            if let Some(index) =
                                settings.planets.iter().position(|value| value == name)
                            {
                                settings.planets.remove(index);
                            } else {
                                settings.planets.push(name.clone());
                            }
                        }
                        Some(Hit::Type(index)) => match index {
                            0 => settings.show_custom = !settings.show_custom,
                            1 => settings.show_built_in = !settings.show_built_in,
                            2 => settings.show_modded = !settings.show_modded,
                            _ => unreachable!(),
                        },
                        Some(Hit::Search(index)) => match index {
                            0 => settings.search_author = !settings.search_author,
                            1 => settings.search_description = !settings.search_description,
                            2 => settings.search_modname = !settings.search_modname,
                            _ => unreachable!(),
                        },
                        None => {}
                    }
                }
            }
            _ => {}
        }
    }
    pub fn clear_planets(&mut self, settings: &mut MapViewSettings, planets: &[String]) {
        settings.planets.retain(|planet| !planets.contains(planet));
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        settings: &MapViewSettings,
        modes: &[Gamemode],
        planets: &[String],
        bundle: &Bundle,
        styles: &Styles,
    ) {
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.width, self.height),
                self.scale,
                1.0,
            );
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve(if self.planets_shown {
                "@editor.filters.planetselect"
            } else {
                "@editor.filters"
            }),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
        if !self.planets_shown {
            let s = self.scale;
            let x = self.width / 2.0 - 325.0 * s;
            let y = self.height / 2.0 + 90.0 * s;
            list.color = WHITE;
            list.text(
                bundle.resolve("@editor.filters.mode"),
                [x + 150.0 * s, y + 82.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.text(
                bundle.resolve("@editor.filters.priorities"),
                [x + 440.0 * s, y + 82.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.text(
                bundle.resolve("@editor.filters.type"),
                [self.width / 2.0 - 225.0 * s, y - 25.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.text(
                bundle.resolve("@editor.filters.search"),
                [self.width / 2.0 - 225.0 * s, y - 130.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        for button in self.buttons(settings, modes, planets) {
            let style = styles.get(if button.hit == Hit::Back {
                "defaultt"
            } else if button.text.is_empty() {
                "emptyTogglei"
            } else {
                "flatTogglet"
            });
            let state = if self.pressed == Some(button.hit) {
                "down"
            } else if button.checked {
                "checked"
            } else if button.bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            if let Some(drawable) = style.drawable(state) {
                drawable.draw(list, button.bounds, self.scale, 1.0);
            }
            list.color = if button.text.is_empty() && !button.checked {
                crate::arc::graphics::Color::GRAY
            } else {
                WHITE
            };
            let center = [
                button.bounds.x + button.bounds.width / 2.0,
                button.bounds.y + button.bounds.height / 2.0,
            ];
            if let Some(icon) = button.icon {
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(icon).expect("Map filter icon exists"),
                    if button.text.is_empty() {
                        center
                    } else {
                        [button.bounds.x + 28.0 * self.scale, center[1]]
                    },
                );
            }
            if !button.text.is_empty() {
                list.text(
                    bundle.resolve(&button.text),
                    center,
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        list.reset();
    }
}
