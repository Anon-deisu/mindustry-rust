// Source: core/src/mindustry/ui/dialogs/MapListDialog.java
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    game::Gamemode,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    maps::{Map, map::MapRef},
};
use std::{collections::HashMap, path::PathBuf, time::UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapPriority {
    Name,
    Custom,
    Builtin,
    #[default]
    Recent,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MapViewSettings {
    pub show_built_in: bool,
    pub show_custom: bool,
    pub show_modded: bool,
    pub search_author: bool,
    pub search_description: bool,
    pub search_modname: bool,
    pub priority: MapPriority,
    pub planets: Vec<String>,
}

impl Default for MapViewSettings {
    fn default() -> Self {
        Self {
            show_built_in: true,
            show_custom: true,
            show_modded: true,
            search_author: false,
            search_description: false,
            search_modname: false,
            priority: MapPriority::Recent,
            planets: Vec::new(),
        }
    }
}

pub struct MapListDialog {
    pub filters: super::map_filters_dialog::MapFiltersDialog,
    pub shown: bool,
    pub title: String,
    pub display_type: bool,
    /// The inherited MapList footer starts with Back; subclasses append their own buttons.
    pub footer_slots: usize,
    pub maps: Vec<Map>,
    pub settings: MapViewSettings,
    pub modes: Vec<Gamemode>,
    pub search_string: String,
    pub previews: HashMap<MapRef, TextureRegion>,
    pub mod_names: HashMap<PathBuf, String>,
    pub map_planets: HashMap<PathBuf, String>,
    pub available_planets: Vec<String>,
    modified: HashMap<PathBuf, i64>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
    search_focused: bool,
}

impl MapListDialog {
    pub fn new(title: impl Into<String>, display_type: bool) -> Self {
        Self {
            filters: super::map_filters_dialog::MapFiltersDialog::default(),
            shown: false,
            title: title.into(),
            display_type,
            footer_slots: 1,
            maps: Vec::new(),
            settings: MapViewSettings::default(),
            modes: Vec::new(),
            search_string: String::new(),
            previews: HashMap::new(),
            mod_names: HashMap::new(),
            map_planets: HashMap::new(),
            available_planets: Vec::new(),
            modified: HashMap::new(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
            search_focused: true,
        }
    }
    pub fn set_maps(&mut self, maps: Vec<Map>) {
        self.modified.clear();
        for map in &maps {
            // Java File.lastModified returns zero when the file cannot be queried.
            let millis = map
                .file
                .metadata()
                .and_then(|data| data.modified())
                .ok()
                .map(|time| match time.duration_since(UNIX_EPOCH) {
                    Ok(value) => value.as_millis() as i64,
                    Err(value) => -(value.duration().as_millis() as i64),
                })
                .unwrap_or(0);
            self.modified.insert(map.file.clone(), millis);
        }
        self.maps = maps;
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.search_string.clear();
        self.scroll = 0.0;
        self.search_focused = true;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.filters.resize(width, height, scale);
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub(crate) fn set_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
    }
    pub fn filtered_indices(&self) -> Vec<usize> {
        let search = self.search_string.to_lowercase();
        let active_planets: Vec<_> = self
            .settings
            .planets
            .iter()
            .filter(|name| self.available_planets.contains(name))
            .collect();
        let mut result: Vec<_> = self
            .maps
            .iter()
            .enumerate()
            .filter(|(_, map)| {
                let modded = self.mod_names.contains_key(&map.file);
                if if modded {
                    !self.settings.show_modded
                } else if map.custom {
                    !self.settings.show_custom
                } else {
                    !self.settings.show_built_in
                } {
                    return false;
                }
                if self
                    .modes
                    .iter()
                    .any(|mode| !mode.valid(map.spawns, map.teams.len()))
                {
                    return false;
                }
                if !active_planets.is_empty()
                    && !self
                        .map_planets
                        .get(&map.file)
                        .is_some_and(|planet| active_planets.contains(&planet))
                {
                    return false;
                }
                search.is_empty()
                    || map.plain_name().to_lowercase().contains(&search)
                    || (self.settings.search_author
                        && map.plain_author().to_lowercase().contains(&search))
                    || (self.settings.search_description
                        && map.plain_description().to_lowercase().contains(&search))
                    || (self.settings.search_modname
                        && self
                            .mod_names
                            .get(&map.file)
                            .is_some_and(|name| name.to_lowercase().contains(&search)))
            })
            .map(|(index, _)| index)
            .collect();
        result.sort_by(|&a, &b| {
            let a = &self.maps[a];
            let b = &self.maps[b];
            let name = || a.name().encode_utf16().cmp(b.name().encode_utf16());
            let recent = || self.modified[&b.file].cmp(&self.modified[&a.file]);
            match self.settings.priority {
                MapPriority::Name => name(),
                MapPriority::Custom => b.custom.cmp(&a.custom).then_with(recent),
                MapPriority::Builtin => a.custom.cmp(&b.custom).then_with(recent),
                MapPriority::Recent => recent().then_with(name),
            }
        });
        result
    }
    fn columns(&self) -> usize {
        ((self.width / (230.0 * self.scale)) as usize).max(1)
    }
    fn pane(&self) -> Bounds {
        let extra = if self.portrait_footer() {
            64.0 * self.scale
        } else {
            0.0
        };
        Bounds::new(
            28.0 * self.scale,
            78.0 * self.scale + extra,
            self.width - 56.0 * self.scale,
            self.height - 202.0 * self.scale - extra,
        )
    }
    fn search_bounds(&self) -> Bounds {
        Bounds::new(
            60.0 * self.scale,
            self.height - 112.0 * self.scale,
            self.width - 160.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn filter_bounds(&self) -> Bounds {
        Bounds::new(
            self.width - 95.0 * self.scale,
            self.height - 112.0 * self.scale,
            40.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn back_bounds(&self) -> Bounds {
        self.footer_button_bounds(0)
    }
    fn portrait_footer(&self) -> bool {
        self.display_type && self.footer_slots > 1 && self.height > self.width
    }
    pub fn footer_button_bounds(&self, index: usize) -> Bounds {
        if self.portrait_footer() {
            if index == 0 {
                return Bounds::new(
                    (self.width - 420.0 * self.scale) / 2.0,
                    72.0 * self.scale,
                    420.0 * self.scale,
                    64.0 * self.scale,
                );
            }
            return Bounds::new(
                (self.width - 420.0 * self.scale) / 2.0 + (index - 1) as f32 * 210.0 * self.scale,
                8.0 * self.scale,
                210.0 * self.scale,
                64.0 * self.scale,
            );
        }
        Bounds::new(
            (self.width - 210.0 * self.scale * self.footer_slots as f32) / 2.0
                + index as f32 * 210.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn row_height(&self) -> f32 {
        (if self.display_type { 280.0 } else { 256.0 }) * self.scale
    }
    pub(super) fn clamp_scroll(&mut self) {
        let rows = self.filtered_indices().len().div_ceil(self.columns());
        let content_height = rows as f32 * self.row_height();
        self.scroll = self.scroll.clamp(0.0, (content_height - self.pane().height).max(0.0));
    }
    fn card(&self, visible_index: usize) -> Bounds {
        let pane = self.pane();
        let columns = self.columns();
        let stride = 216.0 * self.scale;
        let start = pane.x + (pane.width - columns as f32 * stride) / 2.0 + 8.0 * self.scale;
        Bounds::new(
            start + (visible_index % columns) as f32 * stride,
            pane.y + pane.height + self.scroll
                - (visible_index / columns + 1) as f32 * self.row_height(),
            200.0 * self.scale,
            self.row_height() - 16.0 * self.scale,
        )
    }
    pub(super) fn pointer_in_pane(&self) -> bool {
        self.pane().contains(self.pointer[0], self.pointer[1])
    }
    fn hit(&self) -> Option<usize> {
        if self
            .filter_bounds()
            .contains(self.pointer[0], self.pointer[1])
        {
            return Some(usize::MAX - 1);
        }
        if self
            .back_bounds()
            .contains(self.pointer[0], self.pointer[1])
        {
            return Some(usize::MAX);
        }
        if !self.pointer_in_pane() {
            return None;
        }
        self.filtered_indices()
            .iter()
            .enumerate()
            .find(|(visible, _)| {
                self.card(*visible)
                    .contains(self.pointer[0], self.pointer[1])
            })
            .map(|(_, index)| *index)
    }
    pub fn input(&mut self, input: UiInput) -> Option<usize> {
        if self.filters.shown {
            self.filters.input(
                input,
                &mut self.settings,
                &mut self.modes,
                &self.available_planets,
            );
            return None;
        }
        match input {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => {
                self.pressed = self.hit();
                self.search_focused = self
                    .search_bounds()
                    .contains(self.pointer[0], self.pointer[1]);
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    if pressed == Some(usize::MAX) {
                        self.shown = false;
                    } else if pressed == Some(usize::MAX - 1) {
                        self.filters.show();
                    } else {
                        return pressed;
                    }
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::Scroll { amount } => {
                self.scroll += amount * 40.0 * self.scale;
                self.clamp_scroll();
            }
            UiInput::Text(text) if self.search_focused => {
                for character in text.chars().filter(|character| !character.is_control()) {
                    if self.search_string.encode_utf16().count() + character.len_utf16() > 50 {
                        break;
                    }
                    self.search_string.push(character);
                }
                self.scroll = 0.0;
            }
            UiInput::KeyBackspace if self.search_focused => {
                self.search_string.pop();
                self.scroll = 0.0;
            }
            _ => {}
        }
        None
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        self.draw_with_card_hover(list, bundle, styles, true);
    }
    pub(super) fn draw_with_card_hover(
        &self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, hover_cards: bool,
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
            bundle.resolve(&self.title),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            28.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 56.0 * self.scale,
            3.0 * self.scale,
        );
        let search = self.search_bounds();
        let filter = self.filter_bounds();
        let filter_style = styles.get("emptyi");
        list.color = filter_style
            .color(if self.pressed == Some(usize::MAX - 1) {
                "imageDownColor"
            } else if filter.contains(self.pointer[0], self.pointer[1]) {
                "imageOverColor"
            } else {
                "imageUpColor"
            })
            .unwrap();
        crate::ui::icon_draw::centered(
            list,
            icon_code("filter").unwrap(),
            [
                filter.x + filter.width / 2.0,
                filter.y + filter.height / 2.0,
            ],
        );
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [search.x - 25.0 * self.scale, search.y + search.height / 2.0],
        );
        styles
            .get("defaultField")
            .drawable("background")
            .unwrap()
            .draw(list, search, self.scale, 1.0);
        list.color = if self.search_string.is_empty() {
            rgba(0x7f7f7fff)
        } else {
            WHITE
        };
        let text = if self.search_string.is_empty() {
            bundle.resolve("@editor.search")
        } else {
            &self.search_string
        };
        list.text(
            text,
            [search.x + 6.0 * self.scale, search.y + search.height / 2.0],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.push_clip(self.pane().rect());
        let indices = self.filtered_indices();
        for (visible, index) in indices.iter().copied().enumerate() {
            let map = &self.maps[index];
            let bounds = self.card(visible);
            let state = if self.pressed == Some(index) {
                "down"
            } else if hover_cards && bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("grayt")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            list.push_clip([
                bounds.x + 9.0 * self.scale,
                bounds.y,
                bounds.width - 18.0 * self.scale,
                bounds.height,
            ]);
            list.text(
                map.name(),
                [
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height - 35.0 * self.scale,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.pop_clip();
            list.color = rgba(0x454545ff);
            list.rect(
                bounds.x + 13.0 * self.scale,
                bounds.y + bounds.height - 51.0 * self.scale,
                bounds.width - 26.0 * self.scale,
                self.scale,
            );
            let preview = self.previews.get(&map.reference());
            let (name, width, height) = preview
                .map(|region| (region.name.as_str(), region.width, region.height))
                .unwrap_or(("error", 1.0, 1.0));
            let fit = (180.0 * self.scale / width).min(180.0 * self.scale / height);
            list.color = WHITE;
            list.sprite(
                name,
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height - 146.0 * self.scale,
                width * fit,
                height * fit,
                0.0,
            );
            list.color = rgba(0x454545ff);
            list.stroke = 4.0 * self.scale;
            list.push(crate::graphics::draw::Primitive::Polyline {
                points: vec![
                    [
                        bounds.x + 10.0 * self.scale,
                        bounds.y + bounds.height - 236.0 * self.scale,
                    ],
                    [
                        bounds.x + 190.0 * self.scale,
                        bounds.y + bounds.height - 236.0 * self.scale,
                    ],
                    [
                        bounds.x + 190.0 * self.scale,
                        bounds.y + bounds.height - 56.0 * self.scale,
                    ],
                    [
                        bounds.x + 10.0 * self.scale,
                        bounds.y + bounds.height - 56.0 * self.scale,
                    ],
                ],
                stroke: list.stroke,
                closed: true,
            });
            if self.display_type {
                let kind = if map.custom {
                    bundle.resolve("@custom")
                } else if map.workshop {
                    bundle.resolve("@workshop")
                } else if let Some(name) = self.mod_names.get(&map.file) {
                    name
                } else {
                    bundle.resolve("@builtin")
                };
                list.color = rgba(0x7f7f7fff);
                list.text(
                    kind,
                    [bounds.x + bounds.width / 2.0, bounds.y + 12.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        if indices.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@maps.none"),
                [self.width / 2.0, self.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        let back = self.back_bounds();
        let state = if self.pressed == Some(usize::MAX) {
            "down"
        } else if back.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, back, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@back"),
            [back.x + back.width / 2.0, back.y + back.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.reset();
        if self.filters.shown {
            self.filters.draw(
                list,
                &self.settings,
                &self.modes,
                &self.available_planets,
                bundle,
                styles,
            );
        }
    }
}
