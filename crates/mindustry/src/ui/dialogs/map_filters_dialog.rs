// Source: core/src/mindustry/ui/dialogs/MapListDialog.java (showMapFilters)
use super::map_list_dialog::{MapPriority, MapViewSettings};
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    arc::{graphics::Color, scene::ui::tooltip::{Tooltip, TooltipTarget}},
    game::Gamemode,
    graphics::draw::{DrawList, FontKind, RegionSource, align},
};

// UI.getIcon returns the atlas error region for an absent mode glyph.
// Both map cards and the filter row use only the registered icons.
pub(super) fn mode_icons() -> impl Iterator<Item = (Gamemode, &'static str)> {
    Gamemode::ALL.into_iter().filter_map(|mode| {
        let name = match mode {
            Gamemode::Survival => "modeSurvival",
            Gamemode::Sandbox => "modeSandbox",
            Gamemode::Attack => "modeAttack",
            Gamemode::Pvp => "modePvp",
            Gamemode::Editor => "modeEditor",
        };
        icon_code(name).map(|_| (mode, name))
    })
}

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
    right_planet: bool,
    planet_scroll: f32,
    planet_labels: Vec<(String, Color)>,
    tips: Vec<(Hit, Tooltip)>,
}
impl MapFiltersDialog {
    pub(super) fn set_desktop_filters(&mut self, planets: &crate::content::Planets, bundle: &Bundle) -> Vec<String> {
        self.tips = mode_icons().map(|(mode, _)| {
            (Hit::Mode(mode), Tooltip::new(bundle.get(&mode.name_key()).unwrap()))
        }).collect();
        for (priority, name) in [
            (MapPriority::Name, "name"), (MapPriority::Custom, "custom"),
            (MapPriority::Builtin, "builtin"), (MapPriority::Recent, "recent"),
        ] {
            let text = bundle.get(&format!("editor.filters.prioritize.{name}")).unwrap();
            self.tips.push((Hit::Priority(priority), Tooltip::new(text)));
        }
        self.tips.push((Hit::PlanetOpen, Tooltip::new(bundle.resolve("@editor.filters.planetselect"))));
        let mut names = vec![planets.all[crate::content::Planets::SUN as usize].name.clone()];
        self.planet_labels = vec![(bundle.resolve("@rules.anyenv").to_owned(), WHITE)];
        for planet in planets.all.iter().filter(|planet| planet.accessible) {
            names.push(planet.name.clone());
            self.planet_labels.push((planet.localized_name.clone(), planet.icon_color));
        }
        names
    }
    pub(super) fn tooltip_targets(&self, settings: &MapViewSettings, modes: &[Gamemode], planets: &[String]) -> Vec<TooltipTarget> {
        if self.planets_shown { return Vec::new(); }
        self.buttons(settings, modes, planets).into_iter().filter_map(|button| {
            let (_, tip) = self.tips.iter().find(|(hit, _)| *hit == button.hit)?;
            Some(TooltipTarget { tooltip: tip.clone(), bounds: button.bounds })
        }).collect()
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.planets_shown = false;
        self.pressed = None;
        self.right_planet = false;
    }
    pub(super) fn set_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        if self.planet_labels.is_empty() {
            self.shown = false;
            self.planets_shown = false;
        } else {
            self.planet_scroll = self.planet_scroll.min(self.planet_limit());
        }
    }
    fn hide(&mut self) {
        self.pressed = None;
        self.right_planet = false;
        if self.planets_shown {
            self.planets_shown = false;
        } else {
            self.shown = false;
            self.save_requested = true;
        }
    }
    fn planet_pane(&self) -> Bounds {
        Bounds::new(self.width / 2.0 - 150.0 * self.scale, 80.0 * self.scale,
            300.0 * self.scale, self.height - 148.0 * self.scale)
    }
    fn planet_limit(&self) -> f32 {
        (self.planet_labels.len() as f32 * 60.0 * self.scale - self.planet_pane().height).max(0.0)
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
            let mut top = self.height / 2.0 + planets.len() as f32 * 30.0 * s;
            if !self.planet_labels.is_empty() {
                let pane = self.planet_pane();
                top = pane.y + (pane.height + (planets.len() as f32 * 60.0 * s).min(pane.height)) / 2.0
                    + self.planet_scroll;
            }
            for (index, planet) in planets.iter().enumerate() {
                buttons.push(Button {
                    hit: Hit::Planet(index),
                    bounds: Bounds::new(
                        self.width / 2.0 - 150.0 * s,
                        top - (index + 1) as f32 * 60.0 * s,
                        300.0 * s,
                        60.0 * s,
                    ),
                    text: if !self.planet_labels.is_empty() {
                        self.planet_labels[index].0.clone()
                    } else if planet == "sun" {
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
        for (index, (mode, icon)) in mode_icons().enumerate()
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
            .find(|button| button.bounds.contains(self.pointer[0], self.pointer[1])
                && (!matches!(button.hit, Hit::Planet(_)) || self.planet_labels.is_empty()
                    || self.planet_pane().contains(self.pointer[0], self.pointer[1])))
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
            UiInput::PointerMoved { x, y } => self.set_pointer([x, y]),
            UiInput::KeyEscape => self.hide(),
            UiInput::PointerRightDown if !self.planet_labels.is_empty() => {
                self.right_planet = self.hit(settings, modes, planets) == Some(Hit::PlanetOpen);
            }
            UiInput::PointerRightUp if std::mem::take(&mut self.right_planet) => {
                if self.hit(settings, modes, planets) == Some(Hit::PlanetOpen) {
                    self.clear_planets(settings, planets);
                }
            }
            UiInput::Scroll { amount } if self.planets_shown && !self.planet_labels.is_empty() => {
                self.planet_scroll = (self.planet_scroll + amount * 60.0 * self.scale).clamp(0.0, self.planet_limit());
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
                        Some(Hit::PlanetOpen) => {
                            self.planet_scroll = 0.0;
                            self.planets_shown = true;
                        }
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
        self.draw_panel(list, settings, modes, planets, bundle, styles, None);
    }
    pub(super) fn draw_desktop(
        &self, list: &mut DrawList, settings: &MapViewSettings, modes: &[Gamemode],
        planets: &[String], bundle: &Bundle, styles: &Styles, assets: &impl RegionSource,
    ) {
        self.draw_panel(list, settings, modes, planets, bundle, styles, Some(assets));
    }
    fn draw_panel(
        &self, list: &mut DrawList, settings: &MapViewSettings, modes: &[Gamemode],
        planets: &[String], bundle: &Bundle, styles: &Styles, assets: Option<&dyn RegionSource>,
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
            let planet = if let (Hit::Planet(index), Some(atlas)) = (button.hit, assets) {
                list.push_clip(self.planet_pane().rect());
                Some((index, atlas))
            } else { None };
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
            if let Some((index, atlas)) = planet {
                let s = self.scale;
                let x = button.bounds.x + 28.0 * s;
                let region = (index != 0).then(|| {
                    let ui_name = format!("{}-ui", planets[index]);
                    atlas.region(if atlas.has_region(&ui_name) { &ui_name } else { &planets[index] })
                }).filter(|region| atlas.is_found(region));
                if let Some(region) = region {
                    list.sprite(region.name, x, center[1], 32.0 * s, 32.0 * s, 0.0);
                } else {
                    list.color = self.planet_labels[index].1;
                    list.glyph_region_fit(icon_code("planet").unwrap(), FontKind::Icon,
                        [x - 16.0 * s, center[1] - 16.0 * s, 32.0 * s, 32.0 * s]);
                }
                list.color = WHITE;
                list.text(&button.text, [center[0] + 22.0 * s, center[1]], s, 0.0, align::CENTER, FontKind::Default);
                list.pop_clip();
                continue;
            }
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
