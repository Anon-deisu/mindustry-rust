// Source: core/src/mindustry/ui/dialogs/MapListDialog.java (showMapFilters)
use super::{
    base_dialog::{BaseDialogLayout, draw_dialog_button},
    map_list_dialog::{MapPriority, MapViewSettings, mode_icons},
    network_widgets::{DialogFrame, DialogTooltips},
};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::{scroll_pane::ScrollPane, tooltip::TooltipTarget},
    },
    game::Gamemode,
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{Cursor, icon_code},
        menu_builder::MenuAssetSource,
    },
};

pub(super) struct MapPlanet {
    pub name: String,
    pub localized_name: String,
    pub icon_color: Color,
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

const PRIORITIES: [(MapPriority, &str, &str); 4] = [
    (
        MapPriority::Name,
        "fileText",
        "@editor.filters.prioritize.name",
    ),
    (
        MapPriority::Custom,
        "players",
        "@editor.filters.prioritize.custom",
    ),
    (
        MapPriority::Builtin,
        "hammer",
        "@editor.filters.prioritize.builtin",
    ),
    (
        MapPriority::Recent,
        "play",
        "@editor.filters.prioritize.recent",
    ),
];

#[derive(Default)]
pub struct MapFiltersDialog {
    pub shown: bool,
    pub planets_shown: bool,
    pub save_requested: bool,
    frame: DialogFrame,
    buttons: Vec<(Hit, Bounds)>,
    pressed: Option<Hit>,
    right_pressed: bool,
    long_press: Option<([f32; 2], f32)>,
    planet_pane: ScrollPane,
    tips: DialogTooltips,
}
impl MapFiltersDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.planets_shown = false;
        self.right_pressed = false;
        self.pressed = None;
        self.long_press = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    fn hide(&mut self) {
        self.right_pressed = false;
        self.pressed = None;
        self.long_press = None;
        self.buttons.clear();
        if self.planets_shown {
            self.planets_shown = false;
        } else {
            self.shown = false;
            self.save_requested = true;
        }
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        self.buttons
            .iter()
            .find(|(hit, bounds)| {
                bounds.contains(x, y)
                    && (!matches!(hit, Hit::Planet(_)) || self.planet_pane.area.contains(x, y))
            })
            .map(|(hit, _)| *hit)
    }
    pub(super) fn tooltip_targets(&mut self, bundle: &Bundle) -> Vec<TooltipTarget> {
        self.buttons
            .iter()
            .enumerate()
            .filter_map(|(id, &(hit, bounds))| {
                let (text, mobile) = match hit {
                    Hit::Mode(mode) => (bundle.get(&mode.name_key()).unwrap(), false),
                    Hit::Priority(priority) => {
                        let (_, _, label) =
                            PRIORITIES.iter().find(|(p, _, _)| *p == priority).unwrap();
                        (bundle.resolve(label), true)
                    }
                    Hit::PlanetOpen => (bundle.resolve("@editor.filters.planetselect"), false),
                    _ => return None,
                };
                let target = self.tips.target(id, bounds, text);
                target.tooltip.set_allow_mobile(mobile);
                Some(target)
            })
            .collect()
    }
    pub(super) fn act(
        &mut self,
        delta: f32,
        settings: &mut MapViewSettings,
        planets: &[MapPlanet],
    ) {
        if self.planets_shown {
            self.planet_pane.act(delta);
        }
        // ElementGestureListener's default long-press duration is 1.1 s.
        if let Some((_, elapsed)) = &mut self.long_press {
            *elapsed += delta;
            if *elapsed >= 1.1 {
                self.long_press = None;
                self.pressed = None;
                Self::clear_planets(settings, planets);
            }
        }
    }
    fn clear_planets(settings: &mut MapViewSettings, planets: &[MapPlanet]) {
        settings
            .planets
            .retain(|name| !planets.iter().any(|p| &p.name == name));
    }
    pub(super) fn input(
        &mut self,
        event: UiInput,
        settings: &mut MapViewSettings,
        modes: &mut Vec<Gamemode>,
        planets: &[MapPlanet],
        mobile: bool,
    ) {
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.planets_shown && self.planet_pane.drag([x, y]) {
                    self.pressed = None;
                }
                if self
                    .long_press
                    .is_some_and(|([sx, sy], _)| (x - sx).abs() >= 20.0 || (y - sy).abs() >= 20.0)
                {
                    self.long_press = None;
                }
            }
            UiInput::KeyEscape => self.hide(),
            UiInput::PointerRightDown if !mobile => {
                self.right_pressed = self.hit() == Some(Hit::PlanetOpen);
            }
            UiInput::PointerRightUp if !mobile => {
                if self.right_pressed && self.hit() == Some(Hit::PlanetOpen) {
                    Self::clear_planets(settings, planets);
                }
                self.right_pressed = false;
            }
            UiInput::PointerDown => {
                self.pressed =
                    if self.planets_shown && self.planet_pane.press(self.frame.pointer, true) {
                        None
                    } else {
                        self.hit()
                    };
                if mobile && self.pressed == Some(Hit::PlanetOpen) {
                    self.long_press = Some((self.frame.pointer, 0.0));
                }
            }
            UiInput::PointerUp => {
                self.long_press = None;
                let pressed = self.pressed.take();
                if self.planets_shown && self.planet_pane.release(self.frame.pointer) {
                    return;
                }
                if pressed == self.hit() {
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
                            self.planets_shown = true;
                            self.buttons.clear();
                            self.planet_pane = ScrollPane::default();
                        }
                        Some(Hit::Planet(index)) => {
                            let name = &planets[index].name;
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
            UiInput::Scroll { amount } if self.planets_shown => self.planet_pane.wheel(0.0, amount),
            _ => {}
        }
    }

    fn icon_button(
        &mut self,
        list: &mut DrawList,
        styles: &Styles,
        hit: Hit,
        glyph: char,
        checked: bool,
        bounds: Bounds,
    ) {
        list.cursor_hit(bounds.rect(), Cursor::Hand);
        self.buttons.push((hit, bounds));
        let property = if self.pressed == Some(hit) {
            "imageDownColor"
        } else if checked {
            "imageCheckedColor"
        } else {
            "imageUpColor"
        };
        list.color = styles.get("emptyTogglei").color(property).unwrap();
        crate::ui::icon_draw::centered(
            list,
            glyph,
            [
                bounds.x + bounds.width * 0.5,
                bounds.y + bounds.height * 0.5,
            ],
        );
    }
    fn toggle(
        &mut self,
        list: &mut DrawList,
        styles: &Styles,
        hit: Hit,
        checked: bool,
        bounds: Bounds,
        text: &str,
    ) {
        list.cursor_hit(bounds.rect(), Cursor::Hand);
        self.buttons.push((hit, bounds));
        let state = if self.pressed == Some(hit) {
            "down"
        } else if checked {
            "checked"
        } else if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles.get("flatTogglet").drawable(state).unwrap().draw(
            list,
            bounds,
            self.frame.scale,
            1.0,
        );
        let shift = if matches!(hit, Hit::Planet(_)) {
            23.0 * self.frame.scale
        } else {
            0.0
        };
        list.color = WHITE;
        list.text(
            text,
            [
                bounds.x + bounds.width * 0.5 + shift,
                bounds.y + bounds.height * 0.5,
            ],
            self.frame.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    fn main_buttons(
        &mut self,
        list: &mut DrawList,
        settings: &MapViewSettings,
        modes: &[Gamemode],
        planets: &[MapPlanet],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        content: Bounds,
    ) {
        let s = self.frame.scale;
        let line = metrics.line_height(FontKind::Default, s);
        let cx = content.x + content.width * 0.5;
        let [left, right, top, bottom] = assets.drawable_padding("button").map(|p| p * s);
        let row_height = 60.0 * s + top + bottom;
        let row = row_height + line + 10.0 * s;
        let first_y = content.y + content.height * 0.5 + row * 0.5 + bottom;
        let w1 = mode_icons().count() as f32 * 60.0 * s + left + right;
        let w2 = PRIORITIES.len() as f32 * 60.0 * s + left + right;
        let w3 = 60.0 * s + left + right;
        let start = cx - (w1 + w2 + w3 + 20.0 * s) * 0.5;
        let priorities_x = start + w1 + 10.0 * s;
        let planet_x = priorities_x + w2 + 10.0 * s;
        for (x, width, label) in [
            (start, w1, "@editor.filters.mode"),
            (priorities_x, w2, "@editor.filters.priorities"),
            (planet_x, w3, ""),
        ] {
            list.color = WHITE;
            list.nine_patch("button", [x, first_y - bottom, width, row_height], s);
            if !label.is_empty() {
                list.text(
                    bundle.resolve(label),
                    [x + width * 0.5, first_y + 66.0 * s + top + line * 0.5],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        for (index, (mode, glyph)) in mode_icons().enumerate() {
            let bounds = Bounds::new(
                start + left + index as f32 * 60.0 * s,
                first_y,
                60.0 * s,
                60.0 * s,
            );
            self.icon_button(
                list,
                styles,
                Hit::Mode(mode),
                glyph,
                modes.contains(&mode),
                bounds,
            );
        }
        for (index, (priority, icon, _)) in PRIORITIES.into_iter().enumerate() {
            let bounds = Bounds::new(
                priorities_x + left + index as f32 * 60.0 * s,
                first_y,
                60.0 * s,
                60.0 * s,
            );
            self.icon_button(
                list,
                styles,
                Hit::Priority(priority),
                icon_code(icon).unwrap(),
                settings.priority == priority,
                bounds,
            );
        }
        let any = planets.iter().any(|p| settings.planets.contains(&p.name));
        self.icon_button(
            list,
            styles,
            Hit::PlanetOpen,
            icon_code("planet").unwrap(),
            any,
            Bounds::new(planet_x + left, first_y, 60.0 * s, 60.0 * s),
        );
        for (r, (title, buttons)) in [
            (
                "@editor.filters.type",
                [
                    ("@custom", settings.show_custom),
                    ("@builtin", settings.show_built_in),
                    ("@modded", settings.show_modded),
                ],
            ),
            (
                "@editor.filters.search",
                [
                    ("@editor.filters.author", settings.search_author),
                    ("@editor.filters.description", settings.search_description),
                    ("@editor.filters.modname", settings.search_modname),
                ],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = first_y - (r + 1) as f32 * row;
            let x = cx - (450.0 * s + left + right) * 0.5;
            list.color = WHITE;
            list.text(
                bundle.resolve(title),
                [start - 5.0 * s, y + 60.0 * s + top + line * 0.5],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.nine_patch(
                "button",
                [x, y - bottom, 450.0 * s + left + right, row_height],
                s,
            );
            for (index, (label, checked)) in buttons.into_iter().enumerate() {
                let bounds =
                    Bounds::new(x + left + index as f32 * 150.0 * s, y, 150.0 * s, 60.0 * s);
                let hit = if r == 0 {
                    Hit::Type(index)
                } else {
                    Hit::Search(index)
                };
                self.toggle(list, styles, hit, checked, bounds, bundle.resolve(label));
            }
        }
    }
    fn planet_buttons(
        &mut self,
        list: &mut DrawList,
        settings: &MapViewSettings,
        planets: &[MapPlanet],
        bundle: &Bundle,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        content: Bounds,
    ) {
        let s = self.frame.scale;
        let [left, right, top, bottom] = assets.drawable_padding("button").map(|p| p * s);
        let size = [
            300.0 * s + left + right,
            60.0 * s * planets.len() as f32 + top + bottom,
        ];
        let style = styles.get("defaultPane");
        self.planet_pane.set_style(style, assets, s);
        let preferred = self.planet_pane.preferred_size(size);
        let width = preferred[0].min(content.width);
        let height = preferred[1].min(content.height);
        let bounds = Bounds::new(
            content.x + (content.width - width) * 0.5,
            content.y + (content.height - height) * 0.5,
            width,
            height,
        );
        let widget = self.planet_pane.layout(bounds, size);
        let x = widget.x + (widget.width - size[0]) * 0.5;
        let y = widget.y + (widget.height - size[1]) * 0.5;
        list.push_clip(self.planet_pane.area.rect());
        list.color = WHITE;
        list.nine_patch("button", [x, y, size[0], size[1]], s);
        for (index, planet) in planets.iter().enumerate() {
            let bounds = Bounds::new(
                x + left,
                y + size[1] - top - (index + 1) as f32 * 60.0 * s,
                300.0 * s,
                60.0 * s,
            );
            let label = if index == 0 {
                bundle.resolve("@rules.anyenv")
            } else {
                &planet.localized_name
            };
            self.toggle(
                list,
                styles,
                Hit::Planet(index),
                settings.planets.contains(&planet.name),
                bounds,
                label,
            );
            let center = [bounds.x + 28.0 * s, bounds.y + 30.0 * s];
            let ui_icon = format!("{}-ui", planet.name);
            let region = if assets.has_region(&ui_icon) {
                &ui_icon
            } else {
                &planet.name
            };
            if index != 0 && assets.has_region(region) {
                list.color = WHITE;
                list.sprite(region, center[0], center[1], 32.0 * s, 32.0 * s, 0.0);
            } else {
                list.color = if index == 0 { WHITE } else { planet.icon_color };
                crate::ui::icon_draw::centered(list, icon_code("planet").unwrap(), center);
            }
        }
        list.pop_clip();
        self.planet_pane.draw_bars(list, style, s, WHITE);
    }
    pub(super) fn draw(
        &mut self,
        list: &mut DrawList,
        settings: &MapViewSettings,
        modes: &[Gamemode],
        planets: &[MapPlanet],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        inner: Bounds,
    ) {
        let s = self.frame.scale;
        let line = metrics.line_height(FontKind::Default, s);
        let layout = BaseDialogLayout::new(inner, Some(line), s);
        for planets_shown in [false, true] {
            if planets_shown && !self.planets_shown {
                break;
            }
            self.buttons.clear();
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
            let title = if planets_shown {
                "@editor.filters.planetselect"
            } else {
                "@editor.filters"
            };
            layout.draw_title(list, styles, bundle.resolve(title), metrics);
            if planets_shown {
                self.planet_buttons(list, settings, planets, bundle, styles, assets, layout.cont);
            } else {
                self.main_buttons(
                    list,
                    settings,
                    modes,
                    planets,
                    bundle,
                    styles,
                    metrics,
                    assets,
                    layout.cont,
                );
            }
            self.buttons.push((Hit::Back, layout.close));
            self.frame.pressed = (self.pressed == Some(Hit::Back)).then_some(0);
            draw_dialog_button(
                &self.frame,
                list,
                styles,
                bundle,
                metrics,
                assets,
                0,
                layout.close,
                "@back",
                Some("left"),
            );
        }
        list.reset();
    }
}
